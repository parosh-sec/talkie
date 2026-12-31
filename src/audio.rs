use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub const SAMPLE_RATE: u32 = tinyasr::SAMPLE_RATE;

/// Records 16 kHz mono 16-bit PCM to a temporary WAV file using PipeWire (`pw-record`)
/// with fallback to ALSA (`arecord`). Zero extra C dev libraries needed on Linux.
///
/// For Phase 3 cross-platform (Windows/macOS), swap in a `cpal` backend behind this same API.
pub struct Recorder {
    child: Child,
    out_path: PathBuf,
    backend: &'static str,
}

impl Recorder {
    pub fn start(out_path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create dir: {e}"))?;
        }
        let _ = fs::remove_file(&out_path);

        if command_exists("pw-record") {
            let child = Command::new("pw-record")
                .args([
                    "--rate",
                    "16000",
                    "--channels",
                    "1",
                    "--format",
                    "s16",
                    out_path.to_str().ok_or("Invalid output path")?,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Failed to start pw-record: {e}"))?;
            return Ok(Self {
                child,
                out_path,
                backend: "pw-record",
            });
        }

        if command_exists("arecord") {
            let child = Command::new("arecord")
                .args([
                    "-q",
                    "-f",
                    "S16_LE",
                    "-r",
                    "16000",
                    "-c",
                    "1",
                    "-t",
                    "wav",
                    out_path.to_str().ok_or("Invalid output path")?,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Failed to start arecord: {e}"))?;
            return Ok(Self {
                child,
                out_path,
                backend: "arecord",
            });
        }

        Err("No audio recorder found. Install PipeWire (`pw-record`) or ALSA (`arecord`).".into())
    }

    pub fn backend(&self) -> &'static str {
        self.backend
    }

    pub fn stop(mut self) -> Result<Vec<f32>, String> {
        stop_pid(self.child.id());
        let _ = self.child.wait();
        let samples = read_wav_mono_f32(&self.out_path)?;
        let _ = fs::remove_file(&self.out_path);
        Ok(samples)
    }
}

pub fn stop_pid(pid: u32) {
    // Send SIGTERM so pw-record/arecord exits cleanly and flushes the WAV header.
    // (pw-record ignores SIGINT in non-interactive sessions.)
    let _ = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Reads a 16-bit PCM WAV file into mono f32 samples in [-1.0, 1.0].
pub fn read_wav_mono_f32(path: &Path) -> Result<Vec<f32>, String> {
    let mut data = Vec::new();
    File::open(path)
        .map_err(|e| format!("Cannot open {}: {e}", path.display()))?
        .read_to_end(&mut data)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;

    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(format!("{} is not a valid WAV file", path.display()));
    }

    let mut pos = 12usize;
    let mut channels = 1u16;
    let mut sample_rate = SAMPLE_RATE;
    let mut bits_per_sample = 16u16;
    let mut audio_format = 1u16;
    let mut pcm_bytes: Option<&[u8]> = None;

    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        pos += 8;
        let end = pos.saturating_add(size).min(data.len());
        if id == b"fmt " && end - pos >= 16 {
            audio_format = u16::from_le_bytes([data[pos], data[pos + 1]]);
            channels = u16::from_le_bytes([data[pos + 2], data[pos + 3]]);
            sample_rate =
                u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
            bits_per_sample = u16::from_le_bytes([data[pos + 14], data[pos + 15]]);
        } else if id == b"data" {
            pcm_bytes = Some(&data[pos..end]);
            break;
        }
        // Chunks are padded to even byte boundaries.
        pos = end + (size % 2);
    }

    if sample_rate != SAMPLE_RATE {
        return Err(format!(
            "Expected {SAMPLE_RATE} Hz WAV, got {sample_rate} Hz."
        ));
    }

    let pcm = pcm_bytes.ok_or("WAV file has no data chunk")?;
    let ch = channels.max(1) as usize;

    let samples: Vec<f32> = match (audio_format, bits_per_sample) {
        (1, 16) => {
            let frame_bytes = 2 * ch;
            pcm.chunks_exact(frame_bytes)
                .map(|frame| {
                    let mut sum = 0.0f32;
                    for c in 0..ch {
                        let s = i16::from_le_bytes([frame[c * 2], frame[c * 2 + 1]]);
                        sum += s as f32 / 32768.0;
                    }
                    sum / ch as f32
                })
                .collect()
        }
        (3, 32) => {
            let frame_bytes = 4 * ch;
            pcm.chunks_exact(frame_bytes)
                .map(|frame| {
                    let mut sum = 0.0f32;
                    for c in 0..ch {
                        let b = [
                            frame[c * 4],
                            frame[c * 4 + 1],
                            frame[c * 4 + 2],
                            frame[c * 4 + 3],
                        ];
                        sum += f32::from_le_bytes(b);
                    }
                    sum / ch as f32
                })
                .collect()
        }
        _ => {
            return Err(format!(
                "Unsupported WAV format={audio_format}, bits={bits_per_sample} (expected 16-bit PCM or 32-bit float)."
            ));
        }
    };

    Ok(samples)
}

fn command_exists(cmd: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {cmd} >/dev/null 2>&1")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
