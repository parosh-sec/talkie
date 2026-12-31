use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub lang: String,
    pub hotkey: String,
    pub beam: usize,
    pub threads: usize,
    pub auto_paste: bool,
    pub remove_fillers: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            lang: "en".to_string(),
            hotkey: "<Control><Shift>space".to_string(),
            beam: 4,
            threads: 2,
            auto_paste: true,
            remove_fillers: true,
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("talkie").join("config.toml");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".config").join("talkie").join("config.toml")
}

impl AppConfig {
    pub fn load() -> Self {
        let path = config_path();
        let Ok(content) = fs::read_to_string(&path) else {
            return Self::default();
        };
        Self::parse(&content)
    }

    pub fn parse(content: &str) -> Self {
        let mut cfg = Self::default();
        for raw_line in content.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            match key {
                "lang" if !val.is_empty() => cfg.lang = val.to_string(),
                "hotkey" if !val.is_empty() => cfg.hotkey = val.to_string(),
                "beam" => {
                    if let Ok(n) = val.parse::<usize>() {
                        cfg.beam = n.max(1);
                    }
                }
                "threads" => {
                    if let Ok(n) = val.parse::<usize>() {
                        cfg.threads = n.max(1);
                    }
                }
                "auto_paste" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.auto_paste = b;
                    }
                }
                "remove_fillers" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.remove_fillers = b;
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn save(&self) -> Result<PathBuf, String> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        let body = format!(
            "# talkie configuration\n\
             lang = \"{}\"\n\
             hotkey = \"{}\"\n\
             beam = {}\n\
             threads = {}\n\
             auto_paste = {}\n\
             remove_fillers = {}\n",
            self.lang, self.hotkey, self.beam, self.threads, self.auto_paste, self.remove_fillers
        );
        fs::write(&path, body).map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
        Ok(path)
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::AppConfig;

    #[test]
    fn parses_config_lines() {
        let cfg = AppConfig::parse(
            "# comment\nlang = \"en\"\nhotkey = \"<Super>h\"\nbeam = 1\nthreads = 4\nauto_paste = false\nremove_fillers = true\n",
        );
        assert_eq!(cfg.lang, "en");
        assert_eq!(cfg.hotkey, "<Super>h");
        assert_eq!(cfg.beam, 1);
        assert_eq!(cfg.threads, 4);
        assert!(!cfg.auto_paste);
        assert!(cfg.remove_fillers);
    }
}
