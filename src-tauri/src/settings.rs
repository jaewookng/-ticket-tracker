//! App settings, stored as one JSON value in tickets.db.

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Follow-up rules.
    /// Minutes to wait after a voicemail or text before following up.
    pub followup_min: i64,
    /// Shorter wait used when the shift starts soon.
    pub urgent_followup_min: i64,
    /// A shift that starts within this many hours counts as soon.
    pub urgent_window_hours: i64,
    /// Default wait when someone says they will call back.
    pub callback_min: i64,

    // Privacy.
    /// Transcripts of memos and calls are cleared after this many days.
    pub transcript_retention_days: i64,

    // Speech to text (whisper.cpp command line).
    pub whisper_cli_path: String,
    pub whisper_model_path: String,

    // Local language model (Ollama). Only localhost addresses are allowed.
    pub ollama_enabled: bool,
    pub ollama_url: String,
    pub ollama_model: String,

    // Hotkeys.
    pub ptt_shortcut: String,
    pub type_shortcut: String,

    // Recording calls from the greeting.
    /// Must be ticked before greeting recording can be turned on.
    pub agency_approved_recording: bool,
    pub greeting_recording_enabled: bool,
    pub greeting_phrase: String,
    /// Command for a local wake-phrase listener. It prints a line containing
    /// WAKE when it hears the greeting.
    pub wake_command: String,
    /// Stop a call recording after this many seconds of silence.
    pub silence_stop_secs: u64,
    /// Microphone name. Empty means the Windows default.
    pub mic_device: String,

    // Link to the WellSky database made by the ingestion tool (read only).
    pub wellsky_db_path: String,
    /// A SELECT that returns columns named ref and name, and optionally phone
    /// and role (caregiver or client).
    pub wellsky_people_query: String,

    pub notifications_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            followup_min: 30,
            urgent_followup_min: 15,
            urgent_window_hours: 4,
            callback_min: 30,
            transcript_retention_days: 30,
            whisper_cli_path: String::new(),
            whisper_model_path: String::new(),
            ollama_enabled: false,
            ollama_url: "http://127.0.0.1:11434".into(),
            ollama_model: "llama3.2:3b".into(),
            ptt_shortcut: "Ctrl+Alt+Space".into(),
            type_shortcut: "Ctrl+Alt+Shift+Space".into(),
            agency_approved_recording: false,
            greeting_recording_enabled: false,
            greeting_phrase: "Thank you for calling Home Instead, this is Jay speaking".into(),
            wake_command: String::new(),
            silence_stop_secs: 45,
            mic_device: String::new(),
            wellsky_db_path: String::new(),
            wellsky_people_query: String::new(),
            notifications_enabled: true,
        }
    }
}

impl Settings {
    /// Checks the settings before they are saved. Returns a message the user
    /// can act on.
    pub fn validate(&self) -> Result<(), String> {
        let minutes = [
            ("Follow-up wait", self.followup_min),
            ("Urgent follow-up wait", self.urgent_followup_min),
            ("Call-back wait", self.callback_min),
        ];
        for (label, value) in minutes {
            if !(1..=24 * 60).contains(&value) {
                return Err(format!("{label} must be between 1 and 1440 minutes."));
            }
        }
        if !(0..=72).contains(&self.urgent_window_hours) {
            return Err("The urgent window must be between 0 and 72 hours.".into());
        }
        if !(1..=365).contains(&self.transcript_retention_days) {
            return Err("Transcripts must be kept between 1 and 365 days.".into());
        }
        if !(5..=600).contains(&self.silence_stop_secs) {
            return Err("Silence before stopping must be between 5 and 600 seconds.".into());
        }
        if self.greeting_recording_enabled && !self.agency_approved_recording {
            return Err(
                "Greeting recording stays off until you confirm the agency allows recording calls."
                    .into(),
            );
        }
        ensure_localhost(&self.ollama_url)?;
        if self.ptt_shortcut.trim().is_empty() || self.type_shortcut.trim().is_empty() {
            return Err("Both hotkeys need a value.".into());
        }
        if self
            .ptt_shortcut
            .trim()
            .eq_ignore_ascii_case(self.type_shortcut.trim())
        {
            return Err("The two hotkeys must be different.".into());
        }
        Ok(())
    }

    pub fn whisper_ready(&self) -> bool {
        !self.whisper_cli_path.trim().is_empty() && !self.whisper_model_path.trim().is_empty()
    }
}

/// Client data must never leave the laptop, so Ollama is only reached on
/// this machine.
pub fn ensure_localhost(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw.trim()).map_err(|_| format!("'{raw}' isn't a valid address."))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err("The Ollama address must start with http://".into());
    }
    let local = match url.host() {
        Some(url::Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    };
    if !local {
        return Err("Ollama must run on this laptop (localhost or 127.0.0.1).".into());
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_private() {
        let s = Settings::default();
        assert!(s.validate().is_ok());
        assert!(!s.greeting_recording_enabled);
        assert!(!s.ollama_enabled);
    }

    #[test]
    fn ollama_must_be_local() {
        assert!(ensure_localhost("http://127.0.0.1:11434").is_ok());
        assert!(ensure_localhost("http://localhost:11434").is_ok());
        assert!(ensure_localhost("http://[::1]:11434").is_ok());
        assert!(ensure_localhost("http://192.168.1.20:11434").is_err());
        assert!(ensure_localhost("https://api.example.com").is_err());
        assert!(ensure_localhost("file:///etc/passwd").is_err());
        assert!(ensure_localhost("http://localhost.example.com").is_err());
    }

    #[test]
    fn recording_needs_agency_ok() {
        let s = Settings {
            greeting_recording_enabled: true,
            ..Settings::default()
        };
        assert!(s.validate().is_err());
        let s = Settings {
            greeting_recording_enabled: true,
            agency_approved_recording: true,
            ..Settings::default()
        };
        assert!(s.validate().is_ok());
    }

    #[test]
    fn old_settings_json_gets_new_defaults() {
        let s: Settings = serde_json::from_str(r#"{"followup_min": 20}"#).unwrap();
        assert_eq!(s.followup_min, 20);
        assert_eq!(s.transcript_retention_days, 30);
    }
}
