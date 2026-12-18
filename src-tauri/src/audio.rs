//! Microphone capture. Audio is kept in memory, downsampled to 16 kHz mono
//! for whisper, and only written to disk right before transcribing.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};

use crate::error::{AppError, AppResult};

pub const TARGET_RATE: u32 = 16_000;
/// Longest recording kept, so a forgotten recording can't fill memory.
const MAX_SECONDS: usize = 20 * 60;
/// Level below which a moment counts as silence.
const SILENCE_RMS: f32 = 0.01;

/// Averages incoming mono samples down to 16 kHz.
#[derive(Debug)]
pub struct Downsampler {
    in_rate: u32,
    phase: u64,
    sum: f32,
    count: u32,
}

impl Downsampler {
    pub fn new(in_rate: u32) -> Self {
        Downsampler {
            in_rate: in_rate.max(1),
            phase: 0,
            sum: 0.0,
            count: 0,
        }
    }

    pub fn push(&mut self, sample: f32, out: &mut Vec<f32>) {
        self.sum += sample;
        self.count += 1;
        self.phase += u64::from(TARGET_RATE);
        while self.phase >= u64::from(self.in_rate) {
            self.phase -= u64::from(self.in_rate);
            out.push(self.sum / self.count.max(1) as f32);
            self.sum = 0.0;
            self.count = 0;
        }
    }
}

#[derive(Default)]
struct Shared {
    samples: Vec<f32>,
    last_sound: Option<Instant>,
    level: f32,
}

/// A recording in progress. Dropping it stops the microphone.
pub struct Recording {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    started: Instant,
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

impl Recording {
    /// Starts recording from the named microphone, or the default one.
    pub fn start(device_name: &str) -> AppResult<Recording> {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let device_name = device_name.trim().to_owned();

        // The audio stream lives on its own thread because it can't be moved
        // between threads on every platform.
        let thread = {
            let shared = Arc::clone(&shared);
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                let stream = match open_stream(&device_name, Arc::clone(&shared)) {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                if let Err(e) = stream.play() {
                    let _ = ready_tx.send(Err(format!("The microphone wouldn't start: {e}")));
                    return;
                }
                let _ = ready_tx.send(Ok(()));
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                drop(stream);
            })
        };

        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(Recording {
                shared,
                stop,
                thread: Some(thread),
                started: Instant::now(),
            }),
            Ok(Err(e)) => Err(AppError::Service(e)),
            Err(_) => {
                stop.store(true, Ordering::Relaxed);
                Err(AppError::Service("The microphone didn't respond.".into()))
            }
        }
    }

    /// Seconds since the last sound above the silence level.
    pub fn quiet_for(&self) -> Duration {
        let s = lock(&self.shared);
        s.last_sound.unwrap_or(self.started).elapsed()
    }

    /// Current input level, 0 to 1, for the listening bar.
    pub fn level(&self) -> f32 {
        lock(&self.shared).level
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// Stops the microphone and returns the 16 kHz samples.
    pub fn finish(mut self) -> Vec<f32> {
        self.stop_thread();
        std::mem::take(&mut lock(&self.shared).samples)
    }

    fn stop_thread(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.stop_thread();
        // Clear the audio from memory as well.
        lock(&self.shared).samples.clear();
    }
}

fn open_stream(device_name: &str, shared: Arc<Mutex<Shared>>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = if device_name.is_empty() {
        host.default_input_device()
    } else {
        host.input_devices()
            .map_err(|e| e.to_string())?
            .find(|d| d.name().is_ok_and(|n| n == device_name))
            .or_else(|| host.default_input_device())
    }
    .ok_or("No microphone was found.")?;
    let config = device
        .default_input_config()
        .map_err(|e| format!("The microphone isn't available: {e}"))?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, shared),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, shared),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, shared),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, shared),
        other => Err(format!(
            "This microphone's format ({other}) isn't supported."
        )),
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared: Arc<Mutex<Shared>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels.max(1));
    let mut down = Downsampler::new(config.sample_rate.0);
    let mut buf: Vec<f32> = Vec::with_capacity(4096);
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                buf.clear();
                let mut energy = 0.0_f32;
                for frame in data.chunks(channels) {
                    let mono =
                        frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32;
                    energy += mono * mono;
                    down.push(mono, &mut buf);
                }
                let frames = (data.len() / channels).max(1);
                let rms = (energy / frames as f32).sqrt();
                let mut s = lock(&shared);
                s.level = rms.min(1.0);
                if rms > SILENCE_RMS {
                    s.last_sound = Some(Instant::now());
                }
                let room = (MAX_SECONDS * TARGET_RATE as usize).saturating_sub(s.samples.len());
                let take = buf.len().min(room);
                s.samples.extend_from_slice(&buf[..take]);
            },
            |e| log::warn!("microphone error: {e}"),
            None,
        )
        .map_err(|e| format!("Couldn't open the microphone: {e}"))
}

/// Writes 16 kHz mono samples as a 16-bit WAV for whisper.
pub fn write_wav(path: &Path, samples: &[f32]) -> AppResult<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: TARGET_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec)
        .map_err(|e| AppError::Service(format!("Couldn't write the audio file: {e}")))?;
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        w.write_sample(v)
            .map_err(|e| AppError::Service(format!("Couldn't write the audio file: {e}")))?;
    }
    w.finalize()
        .map_err(|e| AppError::Service(format!("Couldn't write the audio file: {e}")))?;
    Ok(())
}

/// Names of the microphones Windows can see.
pub fn input_devices() -> Vec<String> {
    cpal::default_host()
        .input_devices()
        .map(|ds| ds.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsamples_48k_to_16k() {
        let mut d = Downsampler::new(48_000);
        let mut out = Vec::new();
        for i in 0..48_000 {
            d.push(if i % 2 == 0 { 0.5 } else { -0.5 }, &mut out);
        }
        assert_eq!(out.len(), 16_000);
        // Averaging three samples of +-0.5 stays small.
        assert!(out.iter().all(|s| s.abs() <= 0.5));
    }

    #[test]
    fn passes_16k_through() {
        let mut d = Downsampler::new(16_000);
        let mut out = Vec::new();
        for _ in 0..100 {
            d.push(0.25, &mut out);
        }
        assert_eq!(out, vec![0.25; 100]);
    }

    #[test]
    fn writes_a_valid_wav() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        write_wav(&path, &[0.0, 0.5, -0.5, 1.5]).unwrap();
        let r = hound::WavReader::open(&path).unwrap();
        assert_eq!(r.spec().sample_rate, 16_000);
        assert_eq!(r.len(), 4);
    }
}
