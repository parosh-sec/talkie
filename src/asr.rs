use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tinyasr::{DEFAULT_BEAM, Event, Models, Options, Session, Transcription, Word};

pub struct AsrEngine {
    models: Models,
    lang: String,
    beam: usize,
    threads: usize,
}

pub struct TranscribeResult {
    pub text: String,
    pub audio_secs: f32,
    pub decode_secs: f32,
    pub rtf: f32,
}

pub fn models_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("talkie").join("models");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local").join("share").join("talkie").join("models")
}

pub fn resolve_model_paths(lang: &str) -> Result<(PathBuf, PathBuf), String> {
    let dirs = [models_dir(), PathBuf::from("/usr/share/talkie/models")];
    let vad = dirs
        .iter()
        .map(|d| d.join("silero_vad.onnx"))
        .find(|p| p.exists())
        .ok_or_else(|| {
            format!(
                "Missing Silero VAD model. Expected silero_vad.onnx in {} or /usr/share/talkie/models.",
                dirs[0].display()
            )
        })?;

    let asr_file = match lang.to_ascii_lowercase().as_str() {
        "en" | "ru" | "uk" => "en-ru-uk.tzf",
        "hi" | "mr" | "ur" => "hi-mr-ur.tzf",
        other => {
            return Err(format!(
                "Unsupported language '{other}'. Use 'en' or 'hi' (or add its .tzf pack to {}).",
                dirs[0].display()
            ));
        }
    };

    let asr = dirs
        .iter()
        .map(|d| d.join(asr_file))
        .find(|p| p.exists())
        .ok_or_else(|| {
            format!(
                "Missing ASR model pack '{asr_file}' in {} or /usr/share/talkie/models.",
                dirs[0].display()
            )
        })?;

    Ok((asr, vad))
}

pub fn list_installed_models() -> Vec<(String, u64)> {
    let dir = models_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            items.push((name, size));
        }
    }
    items.sort_by(|a, b| a.0.cmp(&b.0));
    items
}

impl AsrEngine {
    pub fn load(lang: &str, beam: Option<usize>, threads: usize) -> Result<Self, String> {
        let (asr_path, vad_path) = resolve_model_paths(lang)?;
        Self::load_from_paths(&asr_path, &vad_path, lang, beam, threads)
    }

    pub fn load_from_paths(
        asr_path: &Path,
        vad_path: &Path,
        lang: &str,
        beam: Option<usize>,
        threads: usize,
    ) -> Result<Self, String> {
        let mut models = Models::load_file(asr_path, vad_path).map_err(|e| e.to_string())?;
        if threads > 1 {
            models.set_threads(threads);
        }
        Ok(Self {
            models,
            lang: lang.to_string(),
            beam: beam.unwrap_or(DEFAULT_BEAM).max(1),
            threads,
        })
    }

    pub fn transcribe(&self, samples: &[f32]) -> Result<TranscribeResult, String> {
        let audio_secs = samples.len() as f32 / tinyasr::SAMPLE_RATE as f32;
        if samples.is_empty() {
            return Ok(TranscribeResult {
                text: String::new(),
                audio_secs: 0.0,
                decode_secs: 0.0,
                rtf: 0.0,
            });
        }

        let t0 = Instant::now();
        let mut tx = Transcription::new(&self.models, &self.lang, self.beam)?;
        tx.push(samples);
        tx.finish();

        let mut all_words = Vec::new();
        for piece in tx {
            all_words.extend(piece);
        }
        let decode_secs = t0.elapsed().as_secs_f32();
        let rtf = if audio_secs > 0.0 {
            decode_secs / audio_secs
        } else {
            0.0
        };

        Ok(TranscribeResult {
            text: join_words(&all_words),
            audio_secs,
            decode_secs,
            rtf,
        })
    }

    pub fn info(&self) -> String {
        format!(
            "lang={} beam={} threads={} (available in pack: {})",
            self.lang,
            self.beam,
            self.threads,
            self.models.langs().join(", ")
        )
    }

    pub fn new_session(&self) -> Result<Session<'_>, String> {
        let opts = Options {
            beam: self.beam,
            low_cpu: true,
            ..Default::default()
        };
        Session::new(&self.models, &self.lang, opts)
    }
}

/// Tracks committed + live partial text emitted by a streaming `tinyasr::Session`.
#[derive(Default)]
pub struct LiveTranscript {
    committed: Vec<Word>,
    partial: Vec<Word>,
}

impl LiveTranscript {
    pub fn apply(&mut self, events: Vec<Event>) -> bool {
        let mut changed = false;
        for ev in events {
            match ev {
                Event::Commit(words) => {
                    self.committed.extend(words);
                    self.partial.clear();
                    changed = true;
                }
                Event::Replace(words) => {
                    self.committed = words;
                    self.partial.clear();
                    changed = true;
                }
                Event::Partial { open, tail } => {
                    let mut p = open;
                    p.extend(tail);
                    self.partial = p;
                    changed = true;
                }
                Event::Eou { .. } => {}
            }
        }
        changed
    }

    pub fn full_text(&self) -> String {
        let mut all = self.committed.clone();
        all.extend(self.partial.iter().cloned());
        join_words(&all)
    }
}

fn join_words(words: &[Word]) -> String {
    let mut out = String::new();
    for w in words {
        if !out.is_empty() && !w.join {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
    out
}
