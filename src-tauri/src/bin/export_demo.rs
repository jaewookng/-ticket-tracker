//! Writes the sample data, as the Rust back end computes it, to a JSON file
//! that the front end's browser preview uses. Run:
//! `cargo run --bin export-demo -- ../src/lib/demo-data.json`

use chrono::{TimeZone, Utc};
use serde_json::json;
use ticket_tracker_lib::db::Store;
use ticket_tracker_lib::models::TicketType;
use ticket_tracker_lib::settings::Settings;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "../src/lib/demo-data.json".into());
    // 2:40 PM in Austin on a weekday.
    let now = Utc.with_ymd_and_hms(2026, 12, 17, 20, 40, 0).unwrap();
    let store = Store::open_in_memory()?;
    ticket_tracker_lib::demo::seed(&store, now)?;

    let board = store.board(now)?;
    let mut details = serde_json::Map::new();
    let mut ids: Vec<i64> = store.active_tickets()?.iter().map(|t| t.id).collect();
    ids.extend(
        store
            .closed_since(now - chrono::Duration::days(1))?
            .iter()
            .map(|t| t.id),
    );
    for id in ids {
        details.insert(id.to_string(), serde_json::to_value(store.detail(id)?)?);
    }
    let data = json!({
        "now": now,
        "board": board,
        "details": details,
        "closed_today": store.closed_since(now - chrono::Duration::hours(12))?,
        "plans": store.plans(now)?,
        "templates": TicketType::ALL
            .iter()
            .map(|k| (k.as_str(), ticket_tracker_lib::plan::template(*k)))
            .collect::<std::collections::BTreeMap<_, _>>(),
        "cascade_template": ticket_tracker_lib::plan::cascade_template(),
        "settings": Settings::default(),
    });
    std::fs::write(&out, serde_json::to_string_pretty(&data)? + "\n")?;
    println!("wrote {out}");
    Ok(())
}
