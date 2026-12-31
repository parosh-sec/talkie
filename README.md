# Talkie

<p align="center">
  <img src="icons/talkie.svg" alt="Talkie icon" width="88" />
</p>

An ultra-lightweight, 100% offline voice-to-text dictation app built in Rust and powered by Telegram's [TinyASR](https://github.com/dkaraush/tinyasr).

- **1.4 MB Rust engine** (`talkie`) with zero external Rust crates beyond `tinyasr`
- **34 MB all-in-one `.deb` installer** — English model & Silero VAD included, works offline immediately
- **~56 MiB RAM** when loaded *(vs. ~220–320 MiB for Whisper Tiny / Moonshine Tiny)*
- **0% idle CPU** — launches on hotkey and exits cleanly after pasting
- **Live floating pill** — animated audio waveform bars + real-time streaming text while you speak
- **100% offline & private** — no cloud APIs, no subscriptions, no GPU required

---

## Install (Recommended — `.deb`)

For Ubuntu, Debian, Kali, Mint, Pop!_OS, and other Debian-based distros:

1. Download **`talkie_0.1.0_amd64.deb`** from [Releases](https://github.com/parosh-sec/talkie/releases).
2. Install it:
   ```bash
   sudo apt install ./talkie_0.1.0_amd64.deb
   ```
3. Register the global hotkey (**`Ctrl+Shift+Space`** on GNOME Wayland/X11):
   ```bash
   talkie setup
   ```
4. *(Optional, for automatic `Ctrl+V` pasting into browsers/apps on Wayland)*:
   ```bash
   sudo apt install ydotool
   systemctl --user enable --now ydotool
   ```

You're done — **no need to keep any window open.**

---

## How to Use

1. Click inside any text box (Chrome, WhatsApp, VS Code, terminal, etc.).
2. Press **`Ctrl+Shift+Space`**.
   - A small dark floating pill appears with a pulsing red dot and live waveform bars.
3. Speak — words appear live inside the pill as you talk.
4. Press **`Ctrl+Shift+Space`** again (or click **Stop** / press `Enter` or `Esc`).
   - The pill hides immediately so focus returns to your cursor, and Talkie pastes your text straight in.

### Settings App
Open **Talkie** from your application menu (or run `talkie-gui`) to:
- Switch language (**English** / **Hindi**)
- Change the global hotkey (click **Change** → press any key combo — auto-applies immediately)
- Toggle **Auto-paste (`Ctrl+V`)** and **Remove fillers (`uh`, `um`)**

### CLI Commands
```bash
talkie setup                              # Register GNOME shortcut & save config
talkie setup --hotkey "<Super><Alt>space" # Use a custom hotkey
talkie toggle                             # Start/stop live dictation pill
talkie once                               # Record in terminal until Enter
talkie file sample.wav                    # Transcribe a 16 kHz mono WAV file
talkie config                             # Show active configuration
talkie models                             # List installed models
talkie uninstall                          # Remove GNOME shortcut & local binary
```

### Configuration File
Stored at `~/.config/talkie/config.toml`:

```toml
lang = "en"
hotkey = "<Control><Shift>space"
beam = 4            # 4 = accurate (default), 1 = fastest greedy
threads = 2         # CPU threads during decoding
auto_paste = true
remove_fillers = true
```

---

## Adding Hindi (Optional)

Talkie loads **only one language at a time**, so adding Hindi costs **0 MB extra RAM** and **~41 MB** of disk space. Click **Download Hindi Pack** inside the **Talkie** settings window, or download it manually:

```bash
mkdir -p ~/.local/share/talkie/models
curl -fsSL "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/hi-mr-ur.tzf.gz" \
  | gzip -d > ~/.local/share/talkie/models/hi-mr-ur.tzf
```

Then select **Hindi** inside the **Talkie** settings window (or pass `--lang hi`).

---

## Building from Source / Rebuilding the `.deb`

Requirements: Rust 1.85+ (edition 2024), `cargo`, `dpkg-deb`, and the `tinyasr` source in `vendor/tinyasr` *(do not keep the 1.3 GB `models/` folder — only English + Silero VAD are needed)*.

```bash
# Build release binary (~1.4 MB)
cargo build --release

# Build all-in-one .deb (~34 MB)
./scripts/build-deb.sh
```

---

## Uninstall

If installed via `.deb`:
```bash
talkie uninstall
sudo apt remove talkie
```

If installed manually in `~/.local/`:
```bash
talkie uninstall
rm -f ~/.local/bin/talkie ~/.local/bin/talkie-gui ~/.local/bin/talkie-pill
rm -f ~/.local/share/applications/talkie.desktop
rm -f ~/.local/share/icons/hicolor/scalable/apps/talkie.svg
rm -rf ~/.local/share/talkie ~/.config/talkie
```

---

## Project Structure

```text
talkie/
├── Cargo.toml
├── icons/talkie.svg         # Custom vector app icon
├── install.sh               # Source installer script
├── scripts/build-deb.sh     # Builds all-in-one .deb package
├── talkie-gui               # Minimal GTK4 settings window
├── talkie-pill              # Animated floating listening pill
├── talkie.desktop           # Linux app menu entry
└── src/
    ├── main.rs              # CLI, setup, toggle, live stream
    ├── asr.rs               # TinyASR wrapper & LiveTranscript
    ├── audio.rs             # PipeWire/ALSA 16 kHz capture
    ├── cleanup.rs           # Rule-based filler removal
    ├── config.rs            # Zero-dep config reader/writer
    └── platform/
        ├── mod.rs           # Cross-platform OS trait
        └── linux.rs         # Wayland/X11 clipboard, ydotool & GNOME shortcuts
```

## How It Compares

| Project | Engine | Footprint | Notes |
| :--- | :--- | :--- | :--- |
| **Talkie** | TinyASR (Rust) | **1.4 MB binary + 39 MB model** | 0% idle CPU, live pill, 34 MB all-in-one `.deb` |
| [Nevisa](https://github.com/mrebrahimi16/nevisa) | TinyASR (Rust) | Small | Desktop dictation app powered by TinyASR |
| [Handy](https://handy.computer) | Whisper variants | Larger | Polished GUI desktop app |
| [Voxtype](https://voxtype.io) | Whisper / local | Medium | Great Wayland compositor dictation utility |
| [Nerd-dictation](https://github.com/ideasman42/nerd-dictation) | VOSK (Python) | Small | Classic lightweight Python script |

## License

Apache-2.0 — see [LICENSE](LICENSE). Powered by [TinyASR](https://github.com/dkaraush/tinyasr) (Apache-2.0).
