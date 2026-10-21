//! Directory environment variables used by the clients themselves.
use std::path::PathBuf;

pub(crate) fn environment_dir(name: &str) -> Option<PathBuf> {
    // Isolated tests must not escape into a real client home.
    if std::env::var_os("CC_SWITCH_TEST_HOME").is_some() {
        return None;
    }
    let value = std::env::var(name).ok()?;
    let path = PathBuf::from(value.trim());
    path.is_absolute().then_some(path)
}
