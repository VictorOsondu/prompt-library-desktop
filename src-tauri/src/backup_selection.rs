//! A restore confirmation is bound to a private, bounded copy of the selected
//! file. Rechecking an external path alone leaves a change-before-open race.
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const MAX_BACKUP_BYTES: u64 = 512 * 1024 * 1024;
const SNAPSHOT_PREFIX: &str = ".restore-selection-";

pub struct BackupSelection {
    source: PathBuf,
    snapshot: PathBuf,
    digest: [u8; 32],
}

impl BackupSelection {
    pub fn capture(source: &Path, directory: &Path) -> Result<Self, String> {
        Self::capture_with_limit(source, directory, MAX_BACKUP_BYTES)
    }

    pub(crate) fn capture_with_limit(
        source: &Path,
        directory: &Path,
        limit: u64,
    ) -> Result<Self, String> {
        if limit > MAX_BACKUP_BYTES {
            return Err("The selected-copy size limit is not supported".into());
        }
        let source_file = open_backup(source, limit)?;
        let snapshot = directory.join(format!("{SNAPSHOT_PREFIX}{}.tmp", uuid::Uuid::new_v4()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut output = options.open(&snapshot).map_err(|_| {
            "The selected backup could not be prepared. Your library was not changed".to_string()
        })?;
        // Own the file immediately so every subsequent error removes the copy.
        let mut selection = Self {
            source: source.to_path_buf(),
            snapshot,
            digest: [0; 32],
        };
        selection.digest = (move || -> Result<[u8; 32], String> {
            let mut input = source_file.take(limit + 1);
            let mut digest = Sha256::new();
            let mut copied = 0_u64;
            let mut buffer = [0_u8; 64 * 1024];
            loop {
                let count = input
                    .read(&mut buffer)
                    .map_err(|_| "The selected backup could not be read".to_string())?;
                if count == 0 {
                    break;
                }
                copied += count as u64;
                if copied > limit {
                    return Err("The selected backup is too large to restore safely".into());
                }
                output.write_all(&buffer[..count])
                .map_err(|_| "There was not enough space to prepare the selected backup. Your library was not changed".to_string())?;
                digest.update(&buffer[..count]);
            }
            output.sync_all().map_err(|_| {
                "The selected backup could not be safely prepared. Your library was not changed"
                    .to_string()
            })?;
            drop(output);
            Ok(digest.finalize().into())
        })()?;
        if backup_digest_with_limit(source, limit)? != selection.digest {
            return Err(
                "The selected backup changed while it was being checked. Choose it again.".into(),
            );
        }
        Ok(selection)
    }

    pub fn path(&self) -> &Path {
        &self.snapshot
    }
    pub fn source(&self) -> &Path {
        &self.source
    }

    pub fn verify(&self) -> Result<(), String> {
        if backup_digest(&self.source)? != self.digest
            || backup_digest(&self.snapshot)? != self.digest
        {
            return Err(
                "The selected backup changed after preview. Choose it again before restoring."
                    .into(),
            );
        }
        Ok(())
    }

    /// Called at startup after single-instance ownership, before any selections
    /// exist. Remove only recognizable, regular temporary files we own.
    pub fn cleanup_abandoned(directory: &Path) -> Result<(), std::io::Error> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(id) = name
                .strip_prefix(SNAPSHOT_PREFIX)
                .and_then(|s| s.strip_suffix(".tmp"))
            else {
                continue;
            };
            if uuid::Uuid::parse_str(id).is_ok() && entry.file_type()?.is_file() {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }
}

impl Drop for BackupSelection {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.snapshot);
    }
}

fn open_backup(path: &Path, limit: u64) -> Result<File, String> {
    let file = File::open(path).map_err(|_| "The selected backup could not be read".to_string())?;
    let metadata = file
        .metadata()
        .map_err(|_| "The selected backup could not be read".to_string())?;
    if !metadata.is_file() {
        return Err("Choose a backup file to restore".into());
    }
    if metadata.len() > limit {
        return Err("The selected backup is too large to restore safely".into());
    }
    Ok(file)
}

pub fn backup_digest(path: &Path) -> Result<[u8; 32], String> {
    backup_digest_with_limit(path, MAX_BACKUP_BYTES)
}

fn backup_digest_with_limit(path: &Path, limit: u64) -> Result<[u8; 32], String> {
    let mut reader = open_backup(path, limit)?.take(limit + 1);
    let mut digest = Sha256::new();
    let mut read = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|_| "The selected backup could not be read".to_string())?;
        if count == 0 {
            break;
        }
        read += count as u64;
        if read > limit {
            return Err("The selected backup is too large to restore safely".into());
        }
        digest.update(&buffer[..count]);
    }
    Ok(digest.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory() -> PathBuf {
        let path = std::env::temp_dir().join(format!("backup-selection-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn confirmed_copy_stays_stable_when_external_source_changes_and_is_cleaned_on_drop() {
        let directory = directory();
        let source = directory.join("chosen.zip");
        fs::write(&source, b"previewed contents").unwrap();
        let selected = BackupSelection::capture(&source, &directory).unwrap();
        selected.verify().unwrap();
        let snapshot = selected.path().to_path_buf();
        // Even a change after verify cannot change the bytes consumed by restore.
        fs::write(&source, b"changed contents").unwrap();
        assert_eq!(fs::read(selected.path()).unwrap(), b"previewed contents");
        assert!(selected.verify().is_err());
        drop(selected);
        assert!(!snapshot.exists());
        assert_eq!(fs::read(source).unwrap(), b"changed contents");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn capture_enforces_exact_byte_limit_and_preserves_source_on_failure() {
        let directory = directory();
        let source = directory.join("chosen.zip");
        fs::write(&source, b"12345").unwrap();
        assert!(BackupSelection::capture_with_limit(&source, &directory, 4).is_err());
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        let selected = BackupSelection::capture_with_limit(&source, &directory, 5).unwrap();
        assert_eq!(fs::read(selected.path()).unwrap(), b"12345");
        drop(selected);
        assert!(BackupSelection::capture(&source, &directory.join("absent")).is_err());
        assert_eq!(fs::read(&source).unwrap(), b"12345");
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn startup_cleanup_removes_only_owned_abandoned_files() {
        let directory = directory();
        let abandoned = directory.join(format!("{SNAPSHOT_PREFIX}{}.tmp", uuid::Uuid::new_v4()));
        fs::write(&abandoned, b"abandoned").unwrap();
        fs::write(directory.join(".restore-selection-not-a-uuid.tmp"), b"keep").unwrap();
        fs::write(directory.join("library.sqlite3"), b"keep").unwrap();
        BackupSelection::cleanup_abandoned(&directory).unwrap();
        assert!(!abandoned.exists());
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
        fs::remove_dir_all(directory).unwrap();
    }
}
