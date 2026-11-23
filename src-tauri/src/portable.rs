//! Portable mode: when `portable.txt` sits beside the executable, the library
//! lives in a `data` folder next to it instead of the per-user application-data
//! directory. Only the Windows release ships the marker.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const MARKER_FILENAME: &str = "portable.txt";
pub const DATA_DIRNAME: &str = "data";
const PROBE_FILENAME: &str = ".write-check";

/// The portable data directory for an executable in `exe_dir`, or `None` when
/// the marker file is absent. The marker must be a regular file.
pub fn data_dir(exe_dir: &Path) -> Option<PathBuf> {
    exe_dir
        .join(MARKER_FILENAME)
        .is_file()
        .then(|| exe_dir.join(DATA_DIRNAME))
}

/// Creates the portable data directory and proves it can be written to.
/// Nothing outside `dir` is touched, and an existing library in it is not read.
/// The empty probe file is removed again on a best-effort basis: a leftover
/// probe does not make the folder unwritable, so that failure is ignored.
pub fn prepare(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let probe = dir.join(PROBE_FILENAME);
    fs::write(&probe, b"")?;
    let _ = fs::remove_file(&probe);
    Ok(())
}

/// Plain-language startup error for a portable folder that cannot be written.
pub fn unwritable_message(dir: &Path) -> String {
    format!(
        "Prompt Library could not save to its own folder:\n\n{}\n\nNo library was changed. Move the whole Prompt Library Desktop folder somewhere you can save files, such as Documents or a USB drive, then open it again.",
        dir.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_directory(test_name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "prompt-library-portable-{test_name}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&path).expect("create test directory");
        path
    }

    #[test]
    fn marker_file_selects_the_data_folder_beside_the_executable() {
        let exe_dir = temporary_directory("marker");
        fs::write(exe_dir.join(MARKER_FILENAME), b"").unwrap();
        assert_eq!(data_dir(&exe_dir), Some(exe_dir.join("data")));
        fs::remove_dir_all(exe_dir).unwrap();
    }

    #[test]
    fn no_marker_or_a_marker_directory_keeps_the_standard_location() {
        let exe_dir = temporary_directory("no-marker");
        assert_eq!(data_dir(&exe_dir), None);
        fs::create_dir(exe_dir.join(MARKER_FILENAME)).unwrap();
        assert_eq!(data_dir(&exe_dir), None);
        fs::remove_dir_all(exe_dir).unwrap();
    }

    #[test]
    fn prepare_creates_the_folder_and_leaves_existing_files_alone() {
        let exe_dir = temporary_directory("prepare");
        let dir = exe_dir.join(DATA_DIRNAME);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("library.sqlite3"), b"existing").unwrap();
        prepare(&dir).unwrap();
        let names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["library.sqlite3"]);
        assert_eq!(fs::read(dir.join("library.sqlite3")).unwrap(), b"existing");
        fs::remove_dir_all(exe_dir).unwrap();
    }

    #[test]
    fn prepare_fails_without_creating_anything_when_the_folder_is_unusable() {
        let exe_dir = temporary_directory("unusable");
        // A file where the data folder should be stands in for a location the
        // user cannot write to.
        let dir = exe_dir.join(DATA_DIRNAME);
        fs::write(&dir, b"not a folder").unwrap();
        assert!(prepare(&dir).is_err());
        assert_eq!(fs::read(&dir).unwrap(), b"not a folder");
        assert_eq!(fs::read_dir(&exe_dir).unwrap().count(), 1);
        fs::remove_dir_all(exe_dir).unwrap();
    }

    #[test]
    fn unwritable_message_names_the_folder_and_says_data_is_safe() {
        let message = unwritable_message(Path::new("X:/apps/data"));
        assert!(message.contains("X:/apps/data"));
        assert!(message.contains("No library was changed"));
    }
}
