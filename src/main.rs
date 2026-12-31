mod asr;
mod audio;
mod cleanup;
mod config;
mod platform;

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use config::AppConfig;

fn runtime_dir() -> PathBuf {
    let base = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(base).join("talkie")
}

fn install_bin_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local").join("bin").join("talkie")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_usage();
        return;
    }

    let base_cfg = AppConfig::load();
    let cmd = args[0].as_str();
    let res = match cmd {
        "once" => {
            let (cfg, _) = parse_flags(&args[1..], base_cfg);
            cmd_once(&cfg)
        }
        "toggle" => {
            let (cfg, _) = parse_flags(&args[1..], base_cfg);
            cmd_toggle(&cfg)
        }
        "file" => {
            let (cfg, rest) = parse_flags(&args[1..], base_cfg);
            let Some(path) = rest.first() else {
                eprintln!("Usage: talkie file <path.wav> [--lang en|hi] [--beam N] [--threads N]");
                std::process::exit(1);
            };
            cmd_file(&cfg, PathBuf::from(path))
        }
        "setup" => {
            let (cfg, _) = parse_flags(&args[1..], base_cfg);
            cmd_setup(&cfg)
        }
        "uninstall" => cmd_uninstall(),
        "config" => cmd_config(&base_cfg),
        "models" => cmd_models(),
        other => Err(format!("Unknown command '{other}'. Run `talkie --help`.")),
    };

    if let Err(err) = res {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

fn parse_flags(args: &[String], mut cfg: AppConfig) -> (AppConfig, Vec<String>) {
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--lang" | "-l" if i + 1 < args.len() => {
                cfg.lang = args[i + 1].clone();
                i += 2;
            }
            "--hotkey" | "-k" if i + 1 < args.len() => {
                cfg.hotkey = args[i + 1].clone();
                i += 2;
            }
            "--beam" | "-b" if i + 1 < args.len() => {
                if let Ok(b) = args[i + 1].parse::<usize>() {
                    cfg.beam = b.max(1);
                }
                i += 2;
            }
            "--threads" | "-t" if i + 1 < args.len() => {
                if let Ok(t) = args[i + 1].parse::<usize>() {
                    cfg.threads = t.max(1);
                }
                i += 2;
            }
            "--no-paste" => {
                cfg.auto_paste = false;
                i += 1;
            }
            "--no-clean" => {
                cfg.remove_fillers = false;
                i += 1;
            }
            other => {
                rest.push(other.to_string());
                i += 1;
            }
        }
    }
    (cfg, rest)
}

fn cmd_setup(cfg: &AppConfig) -> Result<(), String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Cannot locate current binary: {e}"))?;
    let target = install_bin_path();
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create bin dir: {e}"))?;
    }
    if current_exe != target {
        fs::copy(&current_exe, &target)
            .map_err(|e| format!("Failed to install binary to {}: {e}", target.display()))?;
        println!("Installed binary: {}", target.display());
    } else {
        println!("Binary already installed: {}", target.display());
    }

    let cfg_path = cfg.save()?;
    println!("Saved config: {}", cfg_path.display());

    let plat = platform::current();
    let toggle_cmd = format!("{} toggle", target.display());
    let hotkey_msg = plat.setup_hotkey(&toggle_cmd, &cfg.hotkey)?;
    println!("{hotkey_msg}");

    match asr::resolve_model_paths(&cfg.lang) {
        Ok((asr_path, vad_path)) => {
            println!("Models ready: {}, {}", asr_path.display(), vad_path.display());
        }
        Err(e) => {
            println!("Warning: {e}");
        }
    }

    println!("\nDone! Press `{}` anywhere to start/stop dictation.", cfg.hotkey);
    Ok(())
}

fn cmd_uninstall() -> Result<(), String> {
    let plat = platform::current();
    println!("{}", plat.remove_hotkey()?);
    let target = install_bin_path();
    if target.exists() {
        fs::remove_file(&target)
            .map_err(|e| format!("Failed to remove {}: {e}", target.display()))?;
        println!("Removed binary: {}", target.display());
    }
    println!(
        "Note: models in {} and config in {} were kept (delete them manually if desired).",
        asr::models_dir().display(),
        config::config_path().display()
    );
    Ok(())
}

fn cmd_config(cfg: &AppConfig) -> Result<(), String> {
    println!("Config path: {}", config::config_path().display());
    println!("  lang           = {}", cfg.lang);
    println!("  hotkey         = {}", cfg.hotkey);
    println!("  beam           = {}", cfg.beam);
    println!("  threads        = {}", cfg.threads);
    println!("  auto_paste     = {}", cfg.auto_paste);
    println!("  remove_fillers = {}", cfg.remove_fillers);
    Ok(())
}

fn cmd_models() -> Result<(), String> {
    let dir = asr::models_dir();
    println!("Models directory: {}", dir.display());
    let items = asr::list_installed_models();
    if items.is_empty() {
        println!("  (no models found)");
        return Ok(());
    }
    for (name, size) in items {
        println!("  {name:<24} {:>6.1} MB", size as f64 / (1024.0 * 1024.0));
    }
    Ok(())
}

fn cmd_file(cfg: &AppConfig, path: PathBuf) -> Result<(), String> {
    let engine = asr::AsrEngine::load(&cfg.lang, Some(cfg.beam), cfg.threads)?;
    println!("Loaded {}", engine.info());
    let samples = audio::read_wav_mono_f32(&path)?;
    let result = engine.transcribe(&samples)?;
    let text = cleanup::clean_text(&result.text, cfg.remove_fillers);
    println!("{text}");
    eprintln!(
        "[stats] audio={:.2}s decode={:.3}s rtf={:.3}x",
        result.audio_secs, result.decode_secs, result.rtf
    );
    Ok(())
}

fn cmd_once(cfg: &AppConfig) -> Result<(), String> {
    let engine = asr::AsrEngine::load(&cfg.lang, Some(cfg.beam), cfg.threads)?;
    let plat = platform::current();
    let wav_path = runtime_dir().join("once.wav");

    println!("Loaded {}", engine.info());
    print!("Recording started (press Enter to stop)... ");
    io::stdout().flush().ok();

    let rec = audio::Recorder::start(wav_path)?;
    let backend = rec.backend();
    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);

    let samples = rec.stop()?;
    eprintln!("[rec] backend={backend} samples={}", samples.len());

    let result = engine.transcribe(&samples)?;
    let text = cleanup::clean_text(&result.text, cfg.remove_fillers);
    if text.is_empty() {
        println!("(no speech detected)");
        return Ok(());
    }

    println!("\n{text}\n");
    eprintln!(
        "[stats] audio={:.2}s decode={:.3}s rtf={:.3}x",
        result.audio_secs, result.decode_secs, result.rtf
    );

    if let Err(e) = plat.copy_to_clipboard(&text) {
        eprintln!("[clipboard] {e}");
    } else if cfg.auto_paste {
        if let Err(e) = plat.paste_active_window() {
            eprintln!("[paste] {e}");
        }
    }
    Ok(())
}

/// Ideal for a GNOME Wayland custom shortcut:
/// - 1st call starts recording in the background
/// - 2nd call stops recording, transcribes, copies to clipboard, and pastes if available
fn cmd_toggle(cfg: &AppConfig) -> Result<(), String> {
    let dir = runtime_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create runtime dir: {e}"))?;
    let pid_file = dir.join("rec.pid");
    let wav_file = dir.join("rec.wav");
    let plat = platform::current();

    if pid_file.exists() {
        let pid_str = fs::read_to_string(&pid_file).unwrap_or_default();
        let _ = fs::remove_file(&pid_file);
        if let Ok(pid) = pid_str.trim().parse::<u32>() {
            audio::stop_pid(pid);
            // Give pw-record/arecord a moment to flush WAV header.
            thread::sleep(Duration::from_millis(180));
        }

        let samples = audio::read_wav_mono_f32(&wav_file)?;
        let _ = fs::remove_file(&wav_file);

        let engine = asr::AsrEngine::load(&cfg.lang, Some(cfg.beam), cfg.threads)?;
        let result = engine.transcribe(&samples)?;
        let text = cleanup::clean_text(&result.text, cfg.remove_fillers);
        if text.is_empty() {
            plat.notify("Talkie", "No speech detected");
            return Ok(());
        }

        plat.copy_to_clipboard(&text)?;
        if cfg.auto_paste {
            if let Err(e) = plat.paste_active_window() {
                plat.notify("Talkie (copied)", &text);
                eprintln!("[paste] {e}");
            } else {
                plat.notify("Talkie", &text);
            }
        } else {
            plat.notify("Talkie (copied)", &text);
        }
        println!("{text}");
        return Ok(());
    }

    // Start recording detached so the hotkey shortcut exits immediately.
    let _ = fs::remove_file(&wav_file);
    let child = if cmd_exists("pw-record") {
        Command::new("pw-record")
            .args([
                "--rate",
                "16000",
                "--channels",
                "1",
                "--format",
                "s16",
                wav_file.to_str().ok_or("Invalid wav path")?,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to start pw-record: {e}"))?
    } else if cmd_exists("arecord") {
        Command::new("arecord")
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
                wav_file.to_str().ok_or("Invalid wav path")?,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to start arecord: {e}"))?
    } else {
        return Err("No audio recorder found (need pw-record or arecord).".into());
    };

    fs::write(&pid_file, child.id().to_string())
        .map_err(|e| format!("Failed to write pid file: {e}"))?;
    plat.notify("Talkie", &format!("Listening ({})...", cfg.lang));
    Ok(())
}

fn cmd_exists(cmd: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {cmd} >/dev/null 2>&1")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn print_usage() {
    println!(
        "talkie — offline, ultra-lightweight voice-to-text powered by TinyASR

USAGE:
    talkie setup [OPTIONS]         Install binary, save config & register GNOME hotkey
    talkie toggle [OPTIONS]        Start/stop recording (bound to your hotkey)
    talkie once [OPTIONS]          Record until Enter, transcribe, copy/paste
    talkie file <WAV> [OPTIONS]    Transcribe a 16 kHz WAV file
    talkie config                  Show active configuration
    talkie models                  List installed models
    talkie uninstall               Remove installed binary & GNOME hotkey

OPTIONS:
    -l, --lang <en|hi>             Language code (default: en)
    -k, --hotkey <BINDING>         GNOME shortcut for setup (default: <Control><Shift>space)
    -b, --beam <N>                 Beam width (default: 4; 1 = fastest greedy)
    -t, --threads <N>              CPU threads (default: 2)
        --no-paste                 Only copy to clipboard, don't auto-paste
        --no-clean                 Keep filler words (uh, um)"
    );
}
