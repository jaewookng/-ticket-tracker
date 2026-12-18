//! Reads people from the SQLite database that the WellSky ingestion tool
//! builds. The file is opened read-only, and its layout isn't assumed: you
//! give a SELECT in Settings that returns the columns this needs.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::error::{AppError, AppResult};
use crate::matching::{Person, Role};

const MAX_PEOPLE: usize = 20_000;

/// Runs the people query against the WellSky database.
///
/// The query must return a column named `name`, and may return `ref`,
/// `phone` and `role` (caregiver or client). For example:
///
/// ```sql
/// SELECT caregiver_id AS ref, full_name AS name, mobile AS phone, 'caregiver' AS role FROM caregivers
/// UNION ALL
/// SELECT client_id, client_name, home_phone, 'client' FROM clients
/// ```
pub fn load_people(db_path: &str, query: &str) -> AppResult<Vec<Person>> {
    let path = Path::new(db_path.trim());
    if db_path.trim().is_empty() || query.trim().is_empty() {
        return Ok(Vec::new());
    }
    if !path.is_file() {
        return Err(AppError::Invalid(format!(
            "Couldn't find the WellSky database at {}.",
            path.display()
        )));
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    // Belt and braces: refuse writes even if the query tries one.
    conn.pragma_update(None, "query_only", true)?;

    let mut stmt = conn
        .prepare(query)
        .map_err(|e| AppError::Invalid(format!("The WellSky people query didn't run: {e}")))?;
    let names: Vec<String> = stmt
        .column_names()
        .iter()
        .map(|c| c.to_lowercase())
        .collect();
    let col = |want: &str| names.iter().position(|n| n == want);
    let name_i = col("name").ok_or_else(|| {
        AppError::Invalid("The WellSky people query needs a column named name.".into())
    })?;
    let (ref_i, phone_i, role_i) = (col("ref"), col("phone"), col("role"));

    let mut people = Vec::new();
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        if people.len() >= MAX_PEOPLE {
            break;
        }
        let text = |i: Option<usize>| -> Option<String> {
            let i = i?;
            let v: rusqlite::types::Value = row.get(i).ok()?;
            match v {
                rusqlite::types::Value::Text(s) => Some(s),
                rusqlite::types::Value::Integer(n) => Some(n.to_string()),
                rusqlite::types::Value::Real(f) => Some(f.to_string()),
                _ => None,
            }
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
        };
        let Some(name) = text(Some(name_i)) else {
            continue;
        };
        let role = match text(role_i).map(|r| r.to_lowercase()).as_deref() {
            Some(r) if r.starts_with("care") => Role::Caregiver,
            Some(r) if r.starts_with("client") => Role::Client,
            _ => Role::Other,
        };
        people.push(Person {
            person_ref: text(ref_i),
            name,
            phone: text(phone_i),
            role,
        });
    }
    Ok(people)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_db() -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wellsky.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE caregivers (cg_id INTEGER, full_name TEXT, mobile TEXT);
             INSERT INTO caregivers VALUES (101, 'Dana Pruitt', '555-0101'), (102, 'Omar Fields', NULL);
             CREATE TABLE clients (client_id TEXT, client_name TEXT);
             INSERT INTO clients VALUES ('C-9', 'Ruth Alder');",
        )
        .unwrap();
        (dir, path.to_string_lossy().into_owned())
    }

    #[test]
    fn reads_people_with_any_column_names() {
        let (_dir, path) = sample_db();
        let people = load_people(
            &path,
            "SELECT cg_id AS ref, full_name AS name, mobile AS phone, 'caregiver' AS role FROM caregivers
             UNION ALL SELECT client_id, client_name, NULL, 'client' FROM clients",
        )
        .unwrap();
        assert_eq!(people.len(), 3);
        assert_eq!(people[0].person_ref.as_deref(), Some("101"));
        assert_eq!(people[0].phone.as_deref(), Some("555-0101"));
        assert_eq!(people[2].role, Role::Client);
    }

    #[test]
    fn refuses_writes_and_missing_name_column() {
        let (_dir, path) = sample_db();
        assert!(load_people(&path, "DELETE FROM caregivers").is_err());
        assert!(load_people(&path, "SELECT full_name FROM caregivers").is_err());
        let conn = Connection::open(&path).unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM caregivers", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn empty_settings_mean_no_link() {
        assert!(load_people("", "").unwrap().is_empty());
        assert!(load_people("C:/nope/wellsky.db", "SELECT 1 AS name").is_err());
    }
}
