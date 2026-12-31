use std::io::Write;
use std::process::{Command, Stdio};

use super::Platform;

const GNOME_KEYBINDINGS_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const GNOME_CUSTOM_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
const TALKIE_SLOT: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/talkie/";

pub struct LinuxPlatform {
    is_wayland: bool,
}

impl LinuxPlatform {
    pub fn detect() -> Self {
        let is_wayland = std::env::var("XDG_SESSION_TYPE")
            .map(|v| v.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
            || std::env::var("WAYLAND_DISPLAY").is_ok();
        Self { is_wayland }
    }
}

impl Platform for LinuxPlatform {
    fn copy_to_clipboard(&self, text: &str) -> Result<(), String> {
        let (bin, args): (&str, &[&str]) = if self.is_wayland && cmd_exists("wl-copy") {
            ("wl-copy", &[])
        } else if cmd_exists("xclip") {
            ("xclip", &["-selection", "clipboard"])
        } else if cmd_exists("xsel") {
            ("xsel", &["--clipboard", "--input"])
        } else {
            return Err("No clipboard tool found (need wl-copy, xclip, or xsel).".into());
        };

        let mut child = Command::new(bin)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to spawn {bin}: {e}"))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(text.as_bytes())
                .map_err(|e| format!("Failed to write to {bin}: {e}"))?;
        }
        let status = child
            .wait()
            .map_err(|e| format!("Failed waiting for {bin}: {e}"))?;
        if !status.success() {
            return Err(format!("{bin} exited with {status}"));
        }
        Ok(())
    }

    fn paste_active_window(&self) -> Result<(), String> {
        if self.is_wayland {
            if cmd_exists("ydotool") {
                let mut cmd = Command::new("ydotool");
                // Detect ydotoold socket (systemd user service creates $XDG_RUNTIME_DIR/.ydotool_socket).
                if let Some(sock) = find_ydotool_socket() {
                    cmd.env("YDOTOOL_SOCKET", sock);
                }
                // Ctrl+V via ydotool (evdev keycodes: 29 = KEY_LEFTCTRL, 47 = KEY_V)
                let output = cmd
                    .args(["key", "29:1", "47:1", "47:0", "29:0"])
                    .output()
                    .map_err(|e| format!("ydotool failed: {e}"))?;
                if output.status.success() {
                    return Ok(());
                }
                let err = String::from_utf8_lossy(&output.stderr);
                return Err(format!("ydotool failed: {}", err.trim()));
            }
            return Err("Text copied to clipboard (install & enable ydotool for auto-paste on GNOME Wayland).".into());
        }

        if cmd_exists("xdotool") {
            let status = Command::new("xdotool")
                .args(["key", "--clearmodifiers", "ctrl+v"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| format!("xdotool failed: {e}"))?;
            if status.success() {
                return Ok(());
            }
        }
        Err("Text copied to clipboard (install xdotool for auto-paste on X11).".into())
    }

    fn notify(&self, title: &str, body: &str) {
        if cmd_exists("notify-send") {
            let _ = Command::new("notify-send")
                .args(["-a", "talkie", "-t", "2000", title, body])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }

    fn setup_hotkey(&self, command: &str, binding: &str) -> Result<String, String> {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        if !desktop.to_ascii_lowercase().contains("gnome") || !cmd_exists("gsettings") {
            return Ok(format!(
                "Automatic hotkey registration is currently supported on GNOME. Bind `{command}` manually to `{binding}` in your desktop shortcut settings."
            ));
        }

        let mut slots = read_gnome_custom_slots()?;
        if !slots.iter().any(|s| s == TALKIE_SLOT) {
            slots.push(TALKIE_SLOT.to_string());
            write_gnome_custom_slots(&slots)?;
        }

        let schema_path = format!("{GNOME_CUSTOM_SCHEMA}:{TALKIE_SLOT}");
        gsettings_set(&schema_path, "name", "'Talkie Voice Dictation'")?;
        gsettings_set(&schema_path, "command", &format!("'{command}'"))?;
        gsettings_set(&schema_path, "binding", &format!("'{binding}'"))?;

        Ok(format!("Registered GNOME shortcut `{binding}` -> `{command}`"))
    }

    fn remove_hotkey(&self) -> Result<String, String> {
        if !cmd_exists("gsettings") {
            return Ok("No GNOME gsettings found; nothing to unregister.".into());
        }
        let mut slots = read_gnome_custom_slots()?;
        let before = slots.len();
        slots.retain(|s| s != TALKIE_SLOT);
        if slots.len() != before {
            write_gnome_custom_slots(&slots)?;
            let schema_path = format!("{GNOME_CUSTOM_SCHEMA}:{TALKIE_SLOT}");
            let _ = Command::new("gsettings")
                .args(["reset-recursively", &schema_path])
                .status();
            return Ok("Removed GNOME custom shortcut for talkie.".into());
        }
        Ok("No GNOME shortcut for talkie was registered.".into())
    }
}

fn read_gnome_custom_slots() -> Result<Vec<String>, String> {
    let out = Command::new("gsettings")
        .args(["get", GNOME_KEYBINDINGS_SCHEMA, "custom-keybindings"])
        .output()
        .map_err(|e| format!("Failed to read gsettings: {e}"))?;
    if !out.status.success() {
        return Err("gsettings get custom-keybindings failed".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut slots = Vec::new();
    for part in text.split('\'').skip(1).step_by(2) {
        if !part.is_empty() {
            slots.push(part.to_string());
        }
    }
    Ok(slots)
}

fn write_gnome_custom_slots(slots: &[String]) -> Result<(), String> {
    let value = if slots.is_empty() {
        "@as []".to_string()
    } else {
        let inner: Vec<String> = slots.iter().map(|s| format!("'{s}'")).collect();
        format!("[{}]", inner.join(", "))
    };
    gsettings_set(GNOME_KEYBINDINGS_SCHEMA, "custom-keybindings", &value)
}

fn gsettings_set(schema: &str, key: &str, value: &str) -> Result<(), String> {
    let status = Command::new("gsettings")
        .args(["set", schema, key, value])
        .status()
        .map_err(|e| format!("Failed to run gsettings set: {e}"))?;
    if !status.success() {
        return Err(format!("gsettings set {schema} {key} {value} failed"));
    }
    Ok(())
}

fn find_ydotool_socket() -> Option<String> {
    if let Ok(env_sock) = std::env::var("YDOTOOL_SOCKET") {
        if std::path::Path::new(&env_sock).exists() {
            return Some(env_sock);
        }
    }
    if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
        let p = format!("{xdg}/.ydotool_socket");
        if std::path::Path::new(&p).exists() {
            return Some(p);
        }
    }
    if std::path::Path::new("/tmp/.ydotool_socket").exists() {
        return Some("/tmp/.ydotool_socket".to_string());
    }
    None
}

fn cmd_exists(cmd: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {cmd} >/dev/null 2>&1")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
