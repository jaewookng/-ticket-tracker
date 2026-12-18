//! Push-to-talk memos and greeting-started call recordings.
//!
//! Flow: record in memory, write a temporary WAV, transcribe with whisper.cpp,
//! delete the WAV, fill a draft, show the confirm card. Nothing is saved to
//! a ticket until you confirm.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::audio::{self, Recording};
use crate::error::{AppError, AppResult};
use crate::settings::Settings;
use crate::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Held hotkey memo.
    Memo,
    /// Call recording started by the greeting or the Record call button.
    Call,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceStatus {
    pub active: bool,
    pub mode: Option<Mode>,
    pub started_at: Option<DateTime<Utc>>,
    /// Set while a finished recording is being turned into text.
    pub transcribing: bool,
    pub wake_listener_running: bool,
}

struct Active {
    mode: Mode,
    started_at: DateTime<Utc>,
    recording: Recording,
}

#[derive(Default)]
struct Inner {
    active: Option<Active>,
    transcribing: bool,
    wake: Option<Child>,
}

#[derive(Default)]
pub struct Voice {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Debug, Clone, Serialize)]
struct Problem {
    message: String,
}

const BADGE: &str = "badge";

impl Voice {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> VoiceStatus {
        let mut inner = self.lock();
        let wake_listener_running = match inner.wake.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        };
        VoiceStatus {
            active: inner.active.is_some(),
            mode: inner.active.as_ref().map(|a| a.mode),
            started_at: inner.active.as_ref().map(|a| a.started_at),
            transcribing: inner.transcribing,
            wake_listener_running,
        }
    }

    pub fn mode(&self) -> Option<Mode> {
        self.lock().active.as_ref().map(|a| a.mode)
    }

    /// Starts recording. Does nothing if a recording is already running.
    pub fn start(&self, app: &AppHandle, mode: Mode, settings: &Settings) -> AppResult<()> {
        if mode == Mode::Call
            && !(settings.agency_approved_recording && settings.greeting_recording_enabled)
        {
            return Err(AppError::Invalid(
                "Call recording is off. Turn it on in Settings once the agency says it's OK."
                    .into(),
            ));
        }
        {
            let mut inner = self.lock();
            if inner.active.is_some() {
                return Ok(());
            }
            let recording = Recording::start(&settings.mic_device)?;
            inner.active = Some(Active {
                mode,
                started_at: Utc::now(),
                recording,
            });
        }
        if mode == Mode::Call {
            show_badge(app);
        }
        emit_status(app, self.status());
        self.watch(app.clone(), settings.silence_stop_secs);
        Ok(())
    }

    /// Sends the input level to the screen, and ends a call recording after
    /// a stretch of silence.
    fn watch(&self, app: AppHandle, silence_secs: u64) {
        let inner = Arc::clone(&self.inner);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(150));
            let (level, silent) = {
                let guard = inner.lock().unwrap_or_else(|e| e.into_inner());
                let Some(active) = guard.active.as_ref() else {
                    return;
                };
                let silent = active.mode == Mode::Call
                    && active.recording.quiet_for() >= Duration::from_secs(silence_secs);
                (active.recording.level(), silent)
            };
            let _ = app.emit("voice-level", level);
            if silent {
                let state = app.state::<AppState>();
                state.voice.stop(&app, true);
                return;
            }
        });
    }

    /// Stops recording. With `keep`, the audio is transcribed and a draft is
    /// sent to the confirm card; without it, the audio is thrown away.
    pub fn stop(&self, app: &AppHandle, keep: bool) {
        let active = self.lock().active.take();
        close_badge(app);
        let Some(active) = active else {
            emit_status(app, self.status());
            return;
        };
        if !keep {
            drop(active.recording); // clears the samples
            emit_status(app, self.status());
            let _ = app.emit("voice-discarded", ());
            return;
        }
        let mode = active.mode;
        let started_at = active.started_at;
        let samples = active.recording.finish();
        self.lock().transcribing = true;
        emit_status(app, self.status());

        let app = app.clone();
        let inner = Arc::clone(&self.inner);
        std::thread::spawn(move || {
            let result = transcribe_samples(&app, samples, mode, started_at);
            inner.lock().unwrap_or_else(|e| e.into_inner()).transcribing = false;
            let state = app.state::<AppState>();
            emit_status(&app, state.voice.status());
            show_main(&app);
            match result {
                Ok(draft) => {
                    let _ = app.emit("memo-draft", draft);
                }
                Err(e) => {
                    let _ = app.emit(
                        "voice-error",
                        Problem {
                            message: e.to_string(),
                        },
                    );
                }
            }
        });
    }

    /// Starts or stops the wake-phrase listener to match the settings.
    pub fn sync_wake_listener(&self, app: &AppHandle, settings: &Settings) {
        let mut inner = self.lock();
        if let Some(mut child) = inner.wake.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let wanted = settings.agency_approved_recording
            && settings.greeting_recording_enabled
            && !settings.wake_command.trim().is_empty();
        if !wanted {
            return;
        }
        match spawn_wake_listener(&settings.wake_command, &settings.greeting_phrase) {
            Ok(mut child) => {
                if let Some(out) = child.stdout.take() {
                    let app = app.clone();
                    std::thread::spawn(move || {
                        for line in BufReader::new(out).lines() {
                            let Ok(line) = line else { break };
                            if line.to_uppercase().contains("WAKE") {
                                let state = app.state::<AppState>();
                                if let Ok(settings) = state.store.settings() {
                                    if let Err(e) = state.voice.start(&app, Mode::Call, &settings) {
                                        let _ = app.emit(
                                            "voice-error",
                                            Problem {
                                                message: e.to_string(),
                                            },
                                        );
                                    }
                                }
                            }
                        }
                    });
                }
                inner.wake = Some(child);
            }
            Err(e) => {
                let _ = app.emit(
                    "voice-error",
                    Problem {
                        message: format!("The greeting listener didn't start: {e}"),
                    },
                );
            }
        }
    }

    pub fn shutdown(&self) {
        let mut inner = self.lock();
        inner.active = None;
        if let Some(mut child) = inner.wake.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Splits a command line on spaces, keeping "quoted parts" together.
pub fn split_command(line: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    parts.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    parts
}

fn spawn_wake_listener(command: &str, phrase: &str) -> std::io::Result<Child> {
    let parts = split_command(command);
    let (program, args) = parts
        .split_first()
        .ok_or_else(|| std::io::Error::other("no command given"))?;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env("TT_WAKE_PHRASE", phrase)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.spawn()
}

fn transcribe_samples(
    app: &AppHandle,
    samples: Vec<f32>,
    mode: Mode,
    started_at: DateTime<Utc>,
) -> AppResult<crate::memo::MemoDraft> {
    let min_samples = (audio::TARGET_RATE as usize * 6) / 10;
    if samples.len() < min_samples {
        return Err(AppError::Invalid(
            "That was too short to hear. Hold the key while you talk.".into(),
        ));
    }
    let state = app.state::<AppState>();
    let settings = state.store.settings()?;
    let people = state.people();
    let hints: Vec<String> = people.iter().map(|p| p.name.clone()).collect();

    let wav = temp_wav(&state.data_dir)?;
    let result = audio::write_wav(&wav, &samples)
        .and_then(|()| crate::whisper::transcribe(&settings, &wav, &hints));
    // The audio is deleted as soon as it's transcribed, whatever happened.
    let _ = std::fs::remove_file(&wav);
    drop(samples);
    let transcript = result?;

    let mut draft = state.build_draft(&settings, &transcript, &people);
    if mode == Mode::Call && draft.at.is_none() {
        draft.at = Some(started_at);
    }
    Ok(draft)
}

fn temp_wav(data_dir: &std::path::Path) -> AppResult<PathBuf> {
    let dir = data_dir.join("tmp");
    std::fs::create_dir_all(&dir)?;
    let name = format!("clip-{:016x}.wav", rand::random::<u64>());
    Ok(dir.join(name))
}

/// Removes audio left behind if the app was closed mid-transcription.
pub fn sweep_temp_audio(data_dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(data_dir.join("tmp")) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("txt"))
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn emit_status(app: &AppHandle, status: VoiceStatus) {
    let _ = app.emit("voice-state", status);
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn show_badge(app: &AppHandle) {
    if app.get_webview_window(BADGE).is_some() {
        return;
    }
    let (w, h) = (340.0, 64.0);
    let mut builder =
        WebviewWindowBuilder::new(app, BADGE, WebviewUrl::App("index.html#badge".into()))
            .title("Recording")
            .inner_size(w, h)
            .resizable(false)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false);
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let scale = monitor.scale_factor();
        let size = monitor.size().to_logical::<f64>(scale);
        builder = builder.position(size.width - w - 24.0, 24.0);
    }
    if let Err(e) = builder.build() {
        log::warn!("couldn't open the recording badge: {e}");
    }
}

fn close_badge(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(BADGE) {
        let _ = w.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_commands_with_quotes() {
        assert_eq!(
            split_command(r#""C:\Program Files\wake\wake.exe" --phrase  jay"#),
            vec![r"C:\Program Files\wake\wake.exe", "--phrase", "jay"]
        );
        assert!(split_command("   ").is_empty());
    }

    #[test]
    fn sweep_removes_leftover_audio() {
        let dir = tempfile::tempdir().unwrap();
        let tmp = dir.path().join("tmp");
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("clip-1.wav"), b"x").unwrap();
        std::fs::write(tmp.join("clip-1.txt"), b"x").unwrap();
        std::fs::write(tmp.join("keep.log"), b"x").unwrap();
        sweep_temp_audio(dir.path());
        let left: Vec<_> = std::fs::read_dir(&tmp).unwrap().flatten().collect();
        assert_eq!(left.len(), 1);
    }
}
