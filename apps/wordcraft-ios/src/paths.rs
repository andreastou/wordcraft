//! Where the iPhone app keeps its files, all inside the app's sandbox container (`HOME`).
//!
//! `Documents` is the user's: Info.plist shares it with the Files app (On My iPhone › WordCraft),
//! so documents saved there can be opened, moved and shared from other apps. Settings, the
//! custom dictionary, fonts, templates and recovery files live in `Library/Application Support/WordCraft`,
//! which the Files app does not show.

use std::path::{Path, PathBuf};

/// The container's `Documents` folder.
pub fn documents(home: &Path) -> PathBuf {
    home.join("Documents")
}

/// The settings folder, beside the other private files.
pub fn settings(home: &Path) -> PathBuf {
    home.join("Library").join("Application Support").join("WordCraft")
}

/// The sandbox container, from `HOME` (iOS always sets it for an app).
#[cfg(target_os = "ios")]
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_not_in_the_shared_documents_folder() {
        let home = Path::new("/container");
        assert!(!settings(home).starts_with(documents(home)));
    }
}
