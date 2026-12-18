//! Speech to text with the whisper.cpp command-line program, on the laptop.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{AppError, AppResult};
use crate::settings::Settings;

/// Builds the whisper.cpp arguments. Known names go in as a prompt so they're
/// spelled the way WellSky spells them.
pub fn args(model: &str, wav: &Path, out_base: &Path, hint_names: &[String]) -> Vec<String> {
    let mut a = vec![
        "-m".to_owned(),
        model.to_owned(),
        "-f".to_owned(),
        wav.to_string_lossy().into_owned(),
        "-l".to_owned(),
        "en".to_owned(),
        "-otxt".to_owned(),
        "-of".to_owned(),
        out_base.to_string_lossy().into_owned(),
        "-nt".to_owned(),
        "-np".to_owned(),
    ];
    if !hint_names.is_empty() {
        let mut prompt = String::from("Names: ");
        for name in hint_names {
            if prompt.len() + name.len() > 600 {
                break;
            }
            prompt.push_str(name);
            prompt.push_str(", ");
        }
        a.push("--prompt".to_owned());
        a.push(prompt.trim_end_matches([',', ' ']).to_owned());
    }
    a
}

/// Joins whisper's text output into one clean line.
pub fn tidy(raw: &str) -> String {
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "[BLANK_AUDIO]")
        .collect::<Vec<_>>()
        .join(" ")
}

/// Transcribes a WAV file. The caller deletes the WAV afterwards.
pub fn transcribe(settings: &Settings, wav: &Path, hint_names: &[String]) -> AppResult<String> {
    if !settings.whisper_ready() {
        return Err(AppError::Service(
            "Speech to text isn't set up yet. Add whisper.cpp in Settings, or type the memo."
                .into(),
        ));
    }
    let out_base: PathBuf = wav.with_extension("");
    let txt = out_base.with_extension("txt");
    let mut cmd = Command::new(settings.whisper_cli_path.trim());
    cmd.args(args(
        settings.whisper_model_path.trim(),
        wav,
        &out_base,
        hint_names,
    ));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd
        .output()
        .map_err(|e| AppError::Service(format!("Couldn't start whisper.cpp: {e}")))?;
    let text = fs::read_to_string(&txt);
    // The transcript file holds client details, so it never stays on disk.
    let _ = fs::remove_file(&txt);
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let last = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("no details");
        return Err(AppError::Service(format!("whisper.cpp failed: {last}")));
    }
    let text = tidy(&text.map_err(|e| AppError::Service(format!("No transcript came back: {e}")))?);
    if text.is_empty() {
        return Err(AppError::Service(
            "I didn't catch any words. Try again a bit closer to the mic.".into(),
        ));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_arguments_with_name_prompt() {
        let a = args(
            "ggml-base.en.bin",
            Path::new("memo.wav"),
            Path::new("memo"),
            &["Dana Pruitt".into(), "Omar Fields".into()],
        );
        assert!(a.contains(&"-otxt".to_owned()));
        assert_eq!(a.last().unwrap(), "Names: Dana Pruitt, Omar Fields");
    }

    #[test]
    fn tidy_drops_blank_markers() {
        assert_eq!(
            tidy(" Called Dana.\n[BLANK_AUDIO]\n Left voicemail.\n"),
            "Called Dana. Left voicemail."
        );
    }

    #[test]
    fn not_configured_is_a_clear_message() {
        let err = transcribe(&Settings::default(), Path::new("x.wav"), &[]).unwrap_err();
        assert!(err.to_string().contains("Settings"));
    }
}
