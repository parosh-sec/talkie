# talkie

An ultra-lightweight, 100% offline voice-to-text dictation app built in Rust and powered by Telegram's [TinyASR](https://github.com/dkaraush/tinyasr).

- **Tiny binary:** **1.4 MB** Rust engine + **~9 KB** native GTK4 desktop window (zero extra crates, zero Electron/WebKit!)
- **Tiny model:** **~39 MB** for English (`en-ru-uk.tzf` + `silero_vad.onnx`), or **~80 MB** with Hindi (`hi-mr-ur.tzf`)
- **Low RAM:** **~56 MiB** peak RSS when loaded (only one language is loaded at a time, so adding Hindi costs **0 MB extra RAM**)
- **0% idle CPU:** Runs on demand when you hit your hotkey and exits immediately after
- **100% offline & private:** No cloud APIs, no subscriptions, no GPU required

---

## Quick Install (Linux — `.deb`, Recommended)

Download **`talkie_0.1.0_amd64.deb`** from [Releases](https://github.com/parosh-sec/talkie/releases) (includes the English model — works 100% offline immediately!):

```bash
sudo apt install ./talkie_0.1.0_amd64.deb
```

Then open **Talkie** from your app menu (or run `talkie setup` to bind **`Ctrl+Shift+Space`** automatically).

### Optional: Build the `.deb` or Install from Source

### Requirements
- Rust toolchain (`cargo`, edition 2024 — Rust 1.85+)
- Audio recorder: `pw-record` (PipeWire) or `arecord` (ALSA)
- Clipboard: `wl-copy` (Wayland) or `xclip`/`xsel` (X11)
- *(Optional)* `ydotool` (Wayland) or `xdotool` (X11) for automatic `Ctrl+V` paste
- *(Optional)* `notify-send` for listening/done notifications

### 1. Build & download **only** the English model (~39 MB)

> Do **not** clone the full TinyASR repo unless you want all 1.3 GB of other languages. Use `install.sh` to grab only the English pack + Silero VAD directly from Hugging Face.

```bash
./install.sh
```

Or manually:

```bash
# Download only English + Silero VAD (~39 MB extracted)
mkdir -p ~/.local/share/talkie/models
curl -L "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/en-ru-uk.tzf.gz" | gzip -d > ~/.local/share/talkie/models/en-ru-uk.tzf
curl -L "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/silero_vad.onnx.gz" | gzip -d > ~/.local/share/talkie/models/silero_vad.onnx

# Build & install binary + register GNOME shortcut (default: Ctrl+Shift+Space)
cargo build --release
./target/release/talkie setup
```

---

## Usage

Once `talkie setup` finishes:
- Press **`Ctrl+Shift+Space`** anywhere (browser, editor, chat app) → notification says **Listening...**
- Speak your sentence
- Press **`Ctrl+Shift+Space`** again → text is transcribed, copied to clipboard, and pasted into the active window (if `ydotool`/`xdotool` is available)

Other commands:

```bash
talkie setup --hotkey "<Super><Alt>space"  # Change the GNOME global shortcut
talkie once                        # Record in terminal until Enter
talkie file sample.wav             # Transcribe a 16 kHz mono WAV file
talkie config                      # View active configuration
talkie models                      # List installed models
talkie uninstall                   # Remove binary & GNOME hotkey
```

### Configuration

`talkie setup` creates `~/.config/talkie/config.toml`:

```toml
lang = "en"
hotkey = "<Control><Shift>space"
beam = 4            # 4 = accurate (default), 1 = fastest greedy
threads = 2         # CPU threads during decoding
auto_paste = true   # requires ydotool (Wayland) or xdotool (X11)
remove_fillers = true
```

---

## How It Compares

| Project | Engine | Footprint | Notes |
| :--- | :--- | :--- | :--- |
| **talkie** | TinyASR (Rust) | **1.4 MB binary + 39 MB model** | Minimal CLI + hotkey toggle, zero extra crates, 0% idle CPU |
| [Nevisa](https://github.com/mrebrahimi16/nevisa) | TinyASR (Rust) | Small | Desktop dictation app powered by TinyASR (Linux/Windows/macOS) |
| [Handy](https://handy.computer) | Whisper variants | Larger | Polished GUI desktop app |
| [Voxtype](https://voxtype.io) | Whisper / local | Medium | Great Wayland compositor dictation utility |
| [Nerd-dictation](https://github.com/ideasman42/nerd-dictation) | VOSK (Python) | Small | Classic lightweight Python script; older, no smart punctuation |

---

## Auto-Paste on GNOME Wayland

Copying to the clipboard works out of the box via `wl-copy`. If you also want `talkie` to automatically press `Ctrl+V` after transcribing on GNOME Wayland, install and enable `ydotool`. On X11, install `xdotool`.

## Adding Another Language (Optional)

You can drop any other `.tzf` language pack from `TelegramMessenger/TinyASR` on Hugging Face into `~/.local/share/talkie/models/` (for example `hi-mr-ur.tzf` for Hindi) and run:

```bash
talkie once --lang hi
```

## Roadmap

- [x] Linux (PipeWire/ALSA + Wayland/X11 clipboard & paste)
- [x] Zero-dependency config & automatic GNOME hotkey setup
- [ ] Live streaming partial text (`tinyasr::Session`)
- [ ] Windows & macOS platform backends (`src/platform/`)
- [ ] Optional tiny floating listening indicator

## License

Apache-2.0 — see [LICENSE](LICENSE). Powered by [TinyASR](https://github.com/dkaraush/tinyasr) (Apache-2.0).
