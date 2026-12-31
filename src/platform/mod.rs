pub mod linux;

/// Cross-platform OS integration boundary.
/// Windows and macOS backends can implement this same trait later.
pub trait Platform {
    fn copy_to_clipboard(&self, text: &str) -> Result<(), String>;
    fn paste_active_window(&self) -> Result<(), String>;
    #[allow(dead_code)]
    fn notify(&self, title: &str, body: &str);
    fn setup_hotkey(&self, command: &str, binding: &str) -> Result<String, String>;
    fn remove_hotkey(&self) -> Result<String, String>;
}

pub fn current() -> Box<dyn Platform> {
    Box::new(linux::LinuxPlatform::detect())
}
