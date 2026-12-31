mod asr;
mod audio;
mod cleanup;
mod config;
mod platform;

use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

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
        "stream" => {
            let (cfg, _) = parse_flags(&args[1..], base_cfg);
            cmd_stream(&cfg)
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
    let is_system_install = current_exe.starts_with("/usr/") || current_exe.starts_with("/bin/");

    let target = if is_system_install {
        println!("Using system binary: {}", current_exe.display());
        current_exe
    } else {
        let local_target = install_bin_path();
        if let Some(parent) = local_target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create bin dir: {e}"))?;
        }
        if current_exe != local_target {
            fs::copy(&current_exe, &local_target)
                .map_err(|e| format!("Failed to install binary to {}: {e}", local_target.display()))?;
            println!("Installed binary: {}", local_target.display());
        } else {
            println!("Binary already installed: {}", local_target.display());
        }
        local_target
    };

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
/// - 1st call opens the live animated listening pill (streaming words as you speak!)
/// - 2nd call tells the pill to stop, finish transcribing, copy/paste, and close
fn cmd_toggle(cfg: &AppConfig) -> Result<(), String> {
    let dir = runtime_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create runtime dir: {e}"))?;
    let pill_pid_file = dir.join("pill.pid");
    let stop_file = dir.join("stop");

    if pill_pid_file.exists() {
        let pid_str = fs::read_to_string(&pill_pid_file).unwrap_or_default();
        if let Ok(pid) = pid_str.trim().parse::<u32>() {
            if pid_is_alive(pid) {
                let _ = fs::write(&stop_file, "1");
                return Ok(());
            }
        }
        let _ = fs::remove_file(&pill_pid_file);
    }

    let _ = fs::remove_file(&stop_file);
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let pill_candidates = [
        PathBuf::from(&home).join(".local").join("bin").join("talkie-pill"),
        PathBuf::from("/usr/bin/talkie-pill"),
    ];
    if let Some(pill_bin) = pill_candidates.iter().find(|p| p.exists()) {
        let child = Command::new(pill_bin)
            .args(["--lang", &cfg.lang])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to launch {}: {e}", pill_bin.display()))?;
        fs::write(&pill_pid_file, child.id().to_string())
            .map_err(|e| format!("Failed to write pill pid file: {e}"))?;
        return Ok(());
    }

    // Fallback if talkie-pill isn't installed: run headless stream directly.
    cmd_stream(cfg)
}

/// Live streaming transcription over PipeWire/ALSA stdout.
/// Emits simple line-based events: `READY`, `LEVEL:<0..1>`, `TEXT:<live>`, `DONE:<final>`.
fn cmd_stream(cfg: &AppConfig) -> Result<(), String> {
    let dir = runtime_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create runtime dir: {e}"))?;
    let stop_file = dir.join("stop");
    let _ = fs::remove_file(&stop_file);

    let engine = asr::AsrEngine::load(&cfg.lang, Some(cfg.beam), cfg.threads)?;
    let mut session = engine.new_session()?;
    let mut live = asr::LiveTranscript::default();
    let plat = platform::current();

    let mut rec = if cmd_exists("pw-record") {
        Command::new("pw-record")
            .args(["--raw", "--rate", "16000", "--channels", "1", "--format", "s16", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to start pw-record: {e}"))?
    } else if cmd_exists("arecord") {
        Command::new("arecord")
            .args(["-q", "-f", "S16_LE", "-r", "16000", "-c", "1", "-t", "raw", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to start arecord: {e}"))?
    } else {
        return Err("No audio recorder found (need pw-record or arecord).".into());
    };

    let mut stdout = rec.stdout.take().ok_or("No audio stdout")?;
    let rec_pid = rec.id();
    let out = io::stdout();

    {
        let mut handle = out.lock();
        let _ = writeln!(handle, "READY");
        let _ = handle.flush();
    }

    // 160 ms chunks of 16 kHz mono s16le (2560 samples = 5120 bytes)
    let mut buf = [0u8; 5120];
    let mut samples = Vec::with_capacity(2560);
    let mut last_level = Instant::now();
    let mut last_text = String::new();

    // Watch for stop file in a helper thread so blocking `read` unblocks cleanly.
    let stop_clone = stop_file.clone();
    let _watcher = thread::spawn(move || loop {
        if stop_clone.exists() {
            audio::stop_pid(rec_pid);
            break;
        }
        thread::sleep(Duration::from_millis(80));
    });

    loop {
        if stop_file.exists() {
            break;
        }
        let n = match stdout.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        let aligned = n - (n % 2);
        if aligned == 0 {
            continue;
        }
        samples.clear();
        let mut sum_sq = 0.0f32;
        for pair in buf[..aligned].chunks_exact(2) {
            let s = i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0;
            sum_sq += s * s;
            samples.push(s);
        }
        let rms = (sum_sq / samples.len().max(1) as f32).sqrt();
        let level = (rms * 6.0).clamp(0.0, 1.0);
        if last_level.elapsed() >= Duration::from_millis(60) {
            let mut handle = out.lock();
            let _ = writeln!(handle, "LEVEL:{level:.3}");
            let _ = handle.flush();
            last_level = Instant::now();
        }

        let events = session.push(&samples);
        if live.apply(events) {
            let text = cleanup::clean_text(&live.full_text(), cfg.remove_fillers);
            if text != last_text {
                let mut handle = out.lock();
                let _ = writeln!(handle, "TEXT:{text}");
                let _ = handle.flush();
                last_text = text;
            }
        }
    }

    audio::stop_pid(rec_pid);
    let _ = rec.wait();
    let _ = fs::remove_file(&stop_file);

    live.apply(session.finish());
    let final_text = cleanup::clean_text(&live.full_text(), cfg.remove_fillers);

    if !final_text.is_empty() {
        let _ = plat.copy_to_clipboard(&final_text);
        // Tell talkie-pill to hide FIRST so GNOME returns keyboard focus
        // back to the user's browser/editor cursor before we paste.
        {
            let mut handle = out.lock();
            let _ = writeln!(handle, "HIDE");
            let _ = handle.flush();
        }
        if cfg.auto_paste {
            thread::sleep(Duration::from_millis(240));
            if let Err(e) = plat.paste_active_window() {
                eprintln!("[paste] {e}");
            }
        }
    }

    let mut handle = out.lock();
    let _ = writeln!(handle, "DONE:{final_text}");
    let _ = handle.flush();
    Ok(())
}

fn pid_is_alive(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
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
