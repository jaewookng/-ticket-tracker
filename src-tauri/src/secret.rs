//! The key that encrypts tickets.db when the app is built with SQLCipher.
//! It's made once and kept in Windows Credential Manager, tied to your
//! Windows sign-in, so it never sits next to the database file.

/// Returns the database key, or None when encryption isn't built in.
pub fn database_key() -> Result<Option<String>, String> {
    #[cfg(all(windows, feature = "sqlcipher"))]
    {
        let entry = keyring::Entry::new("Ticket Tracker", "tickets.db")
            .map_err(|e| format!("Couldn't open Windows Credential Manager: {e}"))?;
        match entry.get_password() {
            Ok(key) => return Ok(Some(key)),
            Err(keyring::Error::NoEntry) => {
                let key: String = (0..32)
                    .map(|_| format!("{:02x}", rand::random::<u8>()))
                    .collect();
                entry
                    .set_password(&key)
                    .map_err(|e| format!("Couldn't save the database key: {e}"))?;
                return Ok(Some(key));
            }
            Err(e) => return Err(format!("Couldn't read the database key: {e}")),
        }
    }
    #[allow(unreachable_code)]
    Ok(None)
}
