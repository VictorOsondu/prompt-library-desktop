pub mod recovery_inventory;
mod schema_validation;

use crate::{
    attachments::{
        is_content_addressed_filename, valid_filename, validate_stored_image, MAX_IMAGE_BYTES,
    },
    AppData, Folder, Prompt,
};
use rusqlite::{params, Connection, Transaction};

/// Values that the renderer interpolates into HTML attributes must not be able to
/// terminate the attribute and inject markup. This is deliberately a character
/// rule rather than a format rule: it has to accept every value a legitimate
/// library can already contain, including ones migrated from a legacy
/// `data.json`, because this same validation decides whether an automatic backup
/// is usable for recovery.
fn attribute_safe(value: &str) -> bool {
    !value.chars().any(|character| {
        matches!(character, '"' | '\'' | '<' | '>' | '&' | '`') || character.is_control()
    })
}

/// Identifiers are structural, so an unsafe one is rejected rather than repaired.
fn valid_identifier(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 128 && attribute_safe(value)
}

/// Colors reach the renderer inside inline `style` attributes.
fn valid_hex_color(value: &str) -> bool {
    let Some(digits) = value.strip_prefix('#') else {
        return false;
    };
    matches!(digits.len(), 3 | 6 | 8)
        && digits
            .chars()
            .all(|character| character.is_ascii_hexdigit())
}

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const DATABASE_FILENAME: &str = "library.sqlite3";
const LEGACY_FILENAME: &str = "data.json";
const BACKUP_FORMAT: &str = "prompt-library-backup";
const BACKUP_VERSION: u32 = 1;
const BACKUPS_TO_KEEP: usize = 10;
const PORTABLE_LIBRARY_ENTRY: &str = "library.json";
const PORTABLE_ATTACHMENTS_PREFIX: &str = "attachments/";
const AUTOMATIC_BACKUP_SUFFIX: &str = ".promptlibrary.zip";
const RESTORE_JOURNAL_FILENAME: &str = ".restore-journal.json";
const BACKUP_WARNING_FILENAME: &str = ".backup-warning";
const MAX_PORTABLE_BACKUP_BYTES: u64 = crate::backup_selection::MAX_BACKUP_BYTES;
const MAX_LIBRARY_JSON_BYTES: u64 = 50 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 100_001;
pub(crate) const MAX_IMPORTED_FOLDERS: usize = 2_000;
pub(crate) const MAX_IMPORTED_PROMPTS: usize = 20_000;
const MAX_PROMPT_TAGS: usize = 100;
const MAX_TAG_CHARS: usize = 500;
const MAX_PROMPT_IMAGES: usize = 50;

#[derive(Debug)]
pub struct StorageError {
    message: String,
}

impl StorageError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    fn context(message: &str, error: impl fmt::Display) -> Self {
        Self::new(format!("{message}: {error}"))
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for StorageError {}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::context("Database operation failed", error)
    }
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::context("File operation failed", error)
    }
}

impl From<serde_json::Error> for StorageError {
    fn from(error: serde_json::Error) -> Self {
        Self::context("Library data is not valid", error)
    }
}

#[derive(Debug, Clone)]
pub struct LibraryStorage {
    database_path: PathBuf,
    legacy_path: PathBuf,
    backup_dir: PathBuf,
}

#[derive(Serialize)]
struct BackupEnvelope<'a> {
    format: &'static str,
    version: u32,
    created_at: String,
    data: &'a AppData,
}

#[derive(Deserialize)]
struct OwnedBackupEnvelope {
    format: String,
    version: u32,
    #[allow(dead_code)]
    created_at: String,
    data: AppData,
}

#[derive(Serialize, Deserialize)]
struct RestoreJournal {
    id: String,
    had_database: bool,
    had_images: bool,
    recovering_startup: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PortableBackupSummary {
    pub path: String,
    pub folder_count: usize,
    pub prompt_count: usize,
    pub attachment_count: usize,
    pub missing_attachment_count: usize,
}

pub struct PortableRestoreOutcome {
    pub data: AppData,
    pub summary: PortableBackupSummary,
    pub preserved_database: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LibraryHealth {
    pub database_ok: bool,
    pub database_size_bytes: u64,
    pub attachment_size_bytes: u64,
    pub folder_count: usize,
    pub prompt_count: usize,
    pub attachment_count: usize,
    pub missing_attachment_count: usize,
    pub unusable_attachment_count: usize,
    pub automatic_backup_count: usize,
    pub latest_automatic_backup: Option<String>,
    pub backup_warning: Option<String>,
}

pub struct RecoveryOutcome {
    pub data: AppData,
    pub source: String,
    pub preserved_database: Option<String>,
}

impl LibraryStorage {
    pub fn for_directory(app_data_dir: &Path) -> Self {
        Self {
            database_path: app_data_dir.join(DATABASE_FILENAME),
            legacy_path: app_data_dir.join(LEGACY_FILENAME),
            backup_dir: app_data_dir.join("backups"),
        }
    }

    pub fn backup_date_for_filename(created_at: &str) -> String {
        let digits: String = created_at
            .chars()
            .filter(|character| character.is_ascii_digit())
            .take(8)
            .collect();
        if digits.len() == 8 {
            format!("{}-{}-{}", &digits[0..4], &digits[4..6], &digits[6..8])
        } else {
            "current".to_string()
        }
    }

    pub fn load_or_initialize(app_data_dir: &Path) -> Result<(Self, AppData), StorageError> {
        fs::create_dir_all(app_data_dir).map_err(|error| {
            StorageError::context("Could not create the application data folder", error)
        })?;

        let storage = Self::for_directory(app_data_dir);
        Self::reconcile_interrupted_restore(app_data_dir)?;

        if storage.database_path.exists() {
            let data = storage.load_database()?;
            return Ok((storage, data));
        }

        // Existing recovery material is evidence of a prior library. Never
        // migrate an older JSON source or initialize an empty replacement over it.
        let root = storage
            .database_path
            .parent()
            .ok_or_else(|| StorageError::new("The library folder could not be located"))?;
        if recovery_inventory::has_material(&root.join("backups"))?
            || recovery_inventory::has_material(&root.join("recovery"))?
            || (!storage.legacy_path.exists()
                && recovery_inventory::has_material(&root.join("images"))?)
        {
            return Err(StorageError::new("Your saved library file is missing, but earlier library material is still present. No empty library was created. Use library recovery to choose a backup or an original copy"));
        }

        let data = if storage.legacy_path.exists() {
            storage.read_legacy_data()?
        } else {
            AppData::default()
        };

        storage.initialize_database(&data)?;
        if let Err(error) = storage.write_backup(&data, &crate::now_iso()) {
            storage.record_backup_warning(&error);
        } else {
            storage.clear_backup_warning();
        }
        Ok((storage, data))
    }

    pub fn save(&self, data: &AppData) -> Result<(), StorageError> {
        if !self.database_path.is_file() {
            return Err(StorageError::new("Your saved library file is missing or unavailable. No replacement was created. Use library recovery before saving again"));
        }
        Self::save_database_at(&self.database_path, data)?;

        if let Err(error) = self.write_backup(data, &crate::now_iso()) {
            eprintln!("Automatic backup failed: {error}");
            self.record_backup_warning(&error);
        } else {
            self.clear_backup_warning();
        }

        Ok(())
    }

    pub fn reload(&self) -> Result<AppData, StorageError> {
        if self
            .database_path
            .parent()
            .is_some_and(|directory| directory.join(RESTORE_JOURNAL_FILENAME).exists())
        {
            return Err(StorageError::new(
                "An interrupted restore needs recovery before the library can be used",
            ));
        }
        self.load_database()
    }

    pub fn health(&self, data: &AppData, image_dir: &Path) -> Result<LibraryHealth, StorageError> {
        self.check_integrity(true)?;
        let referenced = Self::referenced_attachments(data);
        let mut attachment_count = 0;
        let mut missing_attachment_count = 0;
        let mut unusable_attachment_count = 0;
        let mut attachment_size_bytes = 0_u64;
        for filename in &referenced {
            if !valid_filename(filename) {
                unusable_attachment_count += 1;
                continue;
            }
            let path = image_dir.join(filename);
            match fs::metadata(&path) {
                Ok(metadata) if metadata.is_file() => {
                    attachment_count += 1;
                    attachment_size_bytes = attachment_size_bytes.saturating_add(metadata.len());
                    if crate::bounded_io::read_file(&path, MAX_IMAGE_BYTES as u64)
                        .ok()
                        .and_then(|bytes| validate_stored_image(filename, &bytes).ok())
                        .is_none()
                    {
                        unusable_attachment_count += 1;
                    }
                }
                _ => missing_attachment_count += 1,
            }
        }
        let backups = self.automatic_backup_paths()?;
        let recoverable_backup = self.load_latest_automatic_backup(image_dir).ok();
        let backup_warning = crate::bounded_io::read_file(&self.backup_warning_path(), 16 * 1024)
            .ok().and_then(|bytes| String::from_utf8(bytes).ok())
            .filter(|message| !message.is_empty())
            .or_else(|| {
                recoverable_backup.is_none().then(|| {
                    "No usable automatic backup is available. Save a prompt or make a portable backup from Settings."
                        .to_string()
                })
            });
        Ok(LibraryHealth {
            database_ok: true,
            database_size_bytes: fs::metadata(&self.database_path)
                .map(|metadata| metadata.len())
                .unwrap_or(0),
            attachment_size_bytes,
            folder_count: data.folders.len(),
            prompt_count: data.folders.iter().map(|folder| folder.prompts.len()).sum(),
            attachment_count,
            missing_attachment_count,
            unusable_attachment_count,
            automatic_backup_count: backups.len(),
            latest_automatic_backup: recoverable_backup
                .as_ref()
                .map(|(_, path)| path)
                .and_then(|path| path.file_name())
                .and_then(|name| name.to_str())
                .map(str::to_string),
            backup_warning,
        })
    }

    pub fn has_backup_warning(&self) -> bool {
        self.backup_warning_path().exists()
    }

    fn backup_warning_path(&self) -> PathBuf {
        self.database_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(BACKUP_WARNING_FILENAME)
    }

    fn record_backup_warning(&self, error: &StorageError) {
        if let Err(write_error) = fs::write(
            self.backup_warning_path(),
            format!("Your library was saved, but the automatic backup failed: {error}"),
        ) {
            eprintln!("Could not show the automatic backup warning: {write_error}");
        }
    }

    fn clear_backup_warning(&self) {
        match fs::remove_file(self.backup_warning_path()) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => eprintln!("Could not clear the automatic backup warning: {error}"),
        }
    }

    pub fn has_recoverable_automatic_backup(&self, image_dir: &Path) -> bool {
        self.load_latest_automatic_backup(image_dir).is_ok()
    }

    pub fn recover_latest_automatic_backup(
        &self,
        image_dir: &Path,
    ) -> Result<RecoveryOutcome, StorageError> {
        let (candidate_data, source) = self.load_latest_automatic_backup(image_dir)?;
        let (data, preserved_database) =
            if source.to_string_lossy().ends_with(AUTOMATIC_BACKUP_SUFFIX) {
                let restored =
                    self.restore_portable(&source, &AppData::default(), image_dir, true, false)?;
                (restored.data, restored.preserved_database)
            } else {
                self.preserve_attachments_for_recovery(image_dir)?;
                let preserved = self
                    .replace_database_for_recovery(&candidate_data)?
                    .map(|path| path.to_string_lossy().to_string());
                (candidate_data, preserved)
            };
        if let Err(error) = self.write_backup(&data, &crate::now_iso()) {
            eprintln!("Could not refresh automatic backup after recovery: {error}");
            self.record_backup_warning(&error);
        } else {
            self.clear_backup_warning();
        }
        Ok(RecoveryOutcome {
            data,
            source: source.to_string_lossy().to_string(),
            preserved_database,
        })
    }

    /// Keep a complete, app-restorable copy outside automatic backup rotation.
    /// Failure must stop a healthy-library reset before any live files move.
    pub fn backup_before_clear(
        &self,
        data: &AppData,
        image_dir: &Path,
    ) -> Result<PathBuf, StorageError> {
        self.create_retained_snapshot("before-clear", data, image_dir)
    }

    pub fn keep_recovery_copy(
        &self,
        data: &AppData,
        image_dir: &Path,
    ) -> Result<PathBuf, StorageError> {
        self.create_retained_snapshot("kept", data, image_dir)
    }

    fn create_retained_snapshot(
        &self,
        prefix: &str,
        data: &AppData,
        image_dir: &Path,
    ) -> Result<PathBuf, StorageError> {
        let directory = self.database_path.parent().unwrap().join("recovery");
        fs::create_dir_all(&directory)?;
        if !fs::symlink_metadata(&directory)?.file_type().is_dir() {
            return Err(StorageError::new(
                "The recovery folder is a link or is not a folder. Your library was not changed",
            ));
        }
        let path = directory.join(format!(
            "{prefix}-{}-{}.promptlibrary.zip",
            Self::backup_timestamp(&crate::now_iso()),
            uuid::Uuid::new_v4()
        ));
        let summary = self.export_portable(&path, data, image_dir)?;
        if summary.missing_attachment_count != 0
            || self.preview_portable(&path)?.missing_attachment_count != 0
        {
            return Err(StorageError::new(
                "The operation stopped because a complete safety backup could not be made. Your library was not changed. Check its images and try again",
            ));
        }
        Ok(path)
    }

    pub fn start_fresh_for_recovery(&self) -> Result<RecoveryOutcome, StorageError> {
        self.protect_automatic_backups_for_recovery()?;
        self.start_fresh_after_backup()
    }

    pub(crate) fn start_fresh_after_backup(&self) -> Result<RecoveryOutcome, StorageError> {
        let data = AppData::default();
        let preserved = self.replace_database_for_recovery(&data)?;
        if let Err(error) = self.write_backup(&data, &crate::now_iso()) {
            self.record_backup_warning(&error);
        } else {
            self.clear_backup_warning();
        }
        Ok(RecoveryOutcome {
            data,
            source: "A new empty library".to_string(),
            preserved_database: preserved.map(|path| path.to_string_lossy().to_string()),
        })
    }

    pub fn preserve_database_for_recovery(&self) -> Result<Option<PathBuf>, StorageError> {
        if !self.database_path.exists() {
            return Ok(None);
        }
        let recovery_dir = self
            .database_path
            .parent()
            .ok_or_else(|| StorageError::new("The application data folder could not be located"))?
            .join("recovery");
        fs::create_dir_all(&recovery_dir).map_err(|error| {
            StorageError::context("Could not create the recovery folder", error)
        })?;
        let destination = recovery_dir.join(format!(
            "library-preserved-{}-{}.sqlite3",
            Self::backup_timestamp(&crate::now_iso()),
            &uuid::Uuid::new_v4().to_string()[..8]
        ));
        fs::rename(&self.database_path, &destination).map_err(|error| {
            StorageError::context("Could not preserve the existing library database", error)
        })?;
        Self::sync_directory(&recovery_dir)?;
        Self::sync_directory(self.database_path.parent().ok_or_else(|| {
            StorageError::new("The application data folder could not be located")
        })?)?;
        Ok(Some(destination))
    }

    pub fn preserve_attachments_for_recovery(
        &self,
        image_dir: &Path,
    ) -> Result<Option<PathBuf>, StorageError> {
        if !image_dir.exists() {
            return Ok(None);
        }
        let files = fs::read_dir(image_dir)
            .map_err(|error| StorageError::context("Could not inspect attachments", error))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| StorageError::context("Could not completely inspect attachments; recovery was stopped before replacing your library", error))?;
        for entry in &files {
            let kind = entry.file_type().map_err(|error| {
                StorageError::context(
                    "An attachment could not be inspected; your library was not replaced",
                    error,
                )
            })?;
            if !kind.is_file() {
                return Err(StorageError::new("The image folder contains a folder or link that cannot be preserved safely. Your library was not replaced. Keep these files and contact support"));
            }
        }
        if files.is_empty() {
            return Ok(None);
        }

        let recovery_dir = self
            .database_path
            .parent()
            .ok_or_else(|| StorageError::new("The application data folder could not be located"))?
            .join("recovery");
        fs::create_dir_all(&recovery_dir).map_err(|error| {
            StorageError::context("Could not create the recovery folder", error)
        })?;
        let destination = recovery_dir.join(format!(
            "attachments-preserved-{}-{}",
            Self::backup_timestamp(&crate::now_iso()),
            &uuid::Uuid::new_v4().to_string()[..8]
        ));
        let temporary =
            recovery_dir.join(format!(".attachments-preserving-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&temporary).map_err(|error| {
            StorageError::context("Could not prepare attachment recovery", error)
        })?;
        let copied = (|| -> Result<(), StorageError> {
            for entry in files {
                let target = temporary.join(entry.file_name());
                let mut options = fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut output = options.open(&target)?;
                let mut source = File::open(entry.path())?;
                std::io::copy(&mut source, &mut output).map_err(|error| {
                    StorageError::context("Could not preserve an attachment for recovery", error)
                })?;
                // Flush the writable handle: a read-only handle cannot be
                // flushed with FlushFileBuffers on Windows. Do not inherit a
                // read-only source attribute before the copy is safely written.
                output.sync_all()?;
                drop(output);
                #[cfg(test)]
                crate::fault_injection::checkpoint("preserve.attachment-synced")?;
            }
            Self::sync_directory(&temporary)?;
            #[cfg(test)]
            crate::fault_injection::checkpoint("preserve.attachments-staged")?;
            fs::rename(&temporary, &destination).map_err(|error| {
                StorageError::context("Could not finish preserving attachments", error)
            })?;
            Self::sync_directory(&recovery_dir)?;
            Ok(())
        })();
        if let Err(error) = copied {
            let _ = fs::remove_dir_all(&temporary);
            return Err(error);
        }
        Ok(Some(destination))
    }

    pub fn export_portable(
        &self,
        destination: &Path,
        data: &AppData,
        image_dir: &Path,
    ) -> Result<PortableBackupSummary, StorageError> {
        self.export_portable_with_limit(
            destination,
            data,
            image_dir,
            MAX_PORTABLE_BACKUP_BYTES,
            &crate::now_iso(),
        )
    }

    fn export_portable_with_limit(
        &self,
        destination: &Path,
        data: &AppData,
        image_dir: &Path,
        byte_limit: u64,
        created_at: &str,
    ) -> Result<PortableBackupSummary, StorageError> {
        let parent = destination
            .parent()
            .ok_or_else(|| StorageError::new("Choose a folder where the backup can be saved"))?;
        fs::create_dir_all(parent)
            .map_err(|error| StorageError::context("Could not open the backup folder", error))?;
        if destination.is_dir() {
            return Err(StorageError::new(
                "Choose a file name for the backup, rather than an existing folder",
            ));
        }

        let temporary = parent.join(format!(
            ".prompt-library-export-{}.tmp",
            uuid::Uuid::new_v4()
        ));
        let result =
            self.write_portable_archive(&temporary, data, image_dir, byte_limit, created_at);
        let summary = match result {
            Ok(summary) => summary,
            Err(error) => {
                let _ = fs::remove_file(&temporary);
                return Err(error);
            }
        };

        let previous = parent.join(format!(
            ".prompt-library-previous-{}.tmp",
            uuid::Uuid::new_v4()
        ));
        let replaced_existing = destination.exists();
        if replaced_existing {
            if let Err(error) = fs::rename(destination, &previous) {
                let _ = fs::remove_file(&temporary);
                return Err(StorageError::context(
                    "Could not protect the existing backup file",
                    error,
                ));
            }
        }
        if let Err(error) = fs::rename(&temporary, destination) {
            if replaced_existing {
                if let Err(rollback) = fs::rename(&previous, destination) {
                    let _ = fs::remove_file(&temporary);
                    return Err(StorageError::new(format!(
                        "The backup could not be saved and the previous backup could not be put back. It is preserved at '{}': {rollback}", previous.display()
                    )));
                }
            }
            let _ = fs::remove_file(&temporary);
            return Err(StorageError::context(
                "Could not finish saving the backup",
                error,
            ));
        }
        if replaced_existing {
            let _ = fs::remove_file(&previous);
        }

        Ok(PortableBackupSummary {
            path: destination.to_string_lossy().to_string(),
            ..summary
        })
    }

    pub fn restore_portable(
        &self,
        source: &Path,
        current_data: &AppData,
        image_dir: &Path,
        recovering_startup: bool,
        allow_incomplete: bool,
    ) -> Result<PortableRestoreOutcome, StorageError> {
        let source_size = fs::metadata(source)
            .map_err(|error| StorageError::context("Could not open the selected backup", error))?
            .len();
        if source_size > MAX_PORTABLE_BACKUP_BYTES {
            return Err(StorageError::new(
                "This backup is too large to restore safely (maximum 512 MB)",
            ));
        }

        let app_data_dir = self
            .database_path
            .parent()
            .ok_or_else(|| StorageError::new("The application data folder could not be located"))?;
        let restore_id = uuid::Uuid::new_v4().to_string();
        let stage_root = app_data_dir.join(format!(".restore-stage-{restore_id}"));
        let stage_images = stage_root.join("images");
        fs::create_dir_all(&stage_images).map_err(|error| {
            StorageError::context("Could not prepare the backup for restore", error)
        })?;

        let prepared = self.prepare_portable_restore(source, &stage_images);
        let (data, mut summary) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                let _ = fs::remove_dir_all(&stage_root);
                return Err(error);
            }
        };
        if summary.missing_attachment_count != 0 && !allow_incomplete {
            let _ = fs::remove_dir_all(&stage_root);
            return Err(StorageError::new(
                "This backup is missing images. No library data was changed; choose it again and explicitly allow an incomplete restore if you want to continue",
            ));
        }

        // Build and validate the replacement database before moving either live
        // component. The journal below only covers the short commit window.
        let stage_database = stage_root.join(DATABASE_FILENAME);
        if let Err(error) = Self::save_database_at(&stage_database, &data) {
            let _ = fs::remove_dir_all(&stage_root);
            return Err(StorageError::context(
                "Could not prepare the restored database",
                error,
            ));
        }
        let staged_storage = Self {
            database_path: stage_database.clone(),
            legacy_path: self.legacy_path.clone(),
            backup_dir: self.backup_dir.clone(),
        };
        if let Err(error) = staged_storage.check_integrity(true) {
            let _ = fs::remove_dir_all(&stage_root);
            return Err(StorageError::context(
                "The prepared backup did not pass its database check",
                error,
            ));
        }

        if recovering_startup {
            if let Err(error) = self.preserve_attachments_for_recovery(image_dir) {
                let _ = fs::remove_dir_all(&stage_root);
                return Err(error);
            }
        } else {
            if let Err(error) = fs::create_dir_all(&self.backup_dir) {
                let _ = fs::remove_dir_all(&stage_root);
                return Err(StorageError::context(
                    "Could not create the safety backup folder",
                    error,
                ));
            }
            let safety_backup = self.backup_dir.join(format!(
                "before-restore-{}-{}.promptlibrary.zip",
                Self::backup_timestamp(&crate::now_iso()),
                &uuid::Uuid::new_v4().to_string()[..8]
            ));
            let safety_result = self
                .export_portable(&safety_backup, current_data, image_dir)
                .and_then(|summary| {
                    if summary.missing_attachment_count != 0 {
                        return Err(StorageError::new(
                            "The current library has missing images, so a complete safety backup could not be created",
                        ));
                    }
                    let verified = self.preview_portable(&safety_backup)?;
                    if verified.missing_attachment_count != 0 {
                        return Err(StorageError::new(
                            "The safety backup could not be verified as complete",
                        ));
                    }
                    Ok(())
                });
            if let Err(error) = safety_result {
                let _ = fs::remove_dir_all(&stage_root);
                return Err(StorageError::context(
                    "Restore was stopped before replacing your library",
                    error,
                ));
            }
        }

        let journal = RestoreJournal {
            id: restore_id,
            had_database: self.database_path.exists(),
            had_images: image_dir.exists(),
            recovering_startup,
        };
        if let Err(error) = self.write_restore_journal(&journal) {
            let _ = fs::remove_dir_all(&stage_root);
            return Err(error);
        }
        let old_database =
            app_data_dir.join(format!(".library-before-restore-{}.sqlite3", journal.id));
        let old_images = app_data_dir.join(format!(".images-before-restore-{}", journal.id));
        let preserved_database = app_data_dir
            .join("recovery")
            .join(format!("library-preserved-restore-{}.sqlite3", journal.id));
        let commit = (|| -> Result<(), StorageError> {
            #[cfg(test)]
            crate::fault_injection::checkpoint("restore.journal")?;
            if journal.had_database {
                fs::rename(&self.database_path, &old_database).map_err(|error| {
                    StorageError::context("Could not protect the current database", error)
                })?;
            }
            #[cfg(test)]
            crate::fault_injection::checkpoint("restore.old-database")?;
            if journal.had_images {
                fs::rename(image_dir, &old_images).map_err(|error| {
                    StorageError::context("Could not protect the current attachments", error)
                })?;
            }
            #[cfg(test)]
            crate::fault_injection::checkpoint("restore.old-images")?;
            fs::rename(&stage_database, &self.database_path).map_err(|error| {
                StorageError::context("Could not install the restored database", error)
            })?;
            #[cfg(test)]
            crate::fault_injection::checkpoint("restore.new-database")?;
            fs::rename(&stage_images, image_dir).map_err(|error| {
                StorageError::context("Could not install the restored attachments", error)
            })?;
            #[cfg(test)]
            crate::fault_injection::checkpoint("restore.new-images")?;
            self.check_integrity(true)?;
            if recovering_startup && journal.had_database {
                fs::create_dir_all(app_data_dir.join("recovery"))?;
                fs::rename(&old_database, &preserved_database).map_err(|error| {
                    StorageError::context("Could not preserve the damaged database", error)
                })?;
                Self::sync_directory(&app_data_dir.join("recovery"))?;
            }
            #[cfg(test)]
            crate::fault_injection::checkpoint("restore.preserved")?;
            Self::sync_directory(app_data_dir)?;
            #[cfg(test)]
            crate::fault_injection::checkpoint("restore.before-commit")?;
            fs::remove_file(app_data_dir.join(RESTORE_JOURNAL_FILENAME)).map_err(|error| {
                StorageError::context("Could not finish the restore transaction", error)
            })?;
            if let Err(error) = Self::sync_directory(app_data_dir) {
                eprintln!("Could not sync the completed restore directory: {error}");
            }
            Ok(())
        })();
        if let Err(error) = commit {
            if let Err(rollback_error) = self.rollback_interrupted_restore(&journal, image_dir) {
                return Err(StorageError::new(format!(
                    "Restore stopped, and the previous library could not be put back automatically: {error}; {rollback_error}"
                )));
            }
            let _ = fs::remove_file(app_data_dir.join(RESTORE_JOURNAL_FILENAME));
            let _ = fs::remove_dir_all(&stage_root);
            return Err(error);
        }

        #[cfg(test)]
        crate::fault_injection::checkpoint("restore.committed")?;
        if journal.had_database && !recovering_startup {
            if let Err(error) = fs::remove_file(&old_database) {
                eprintln!("Could not clean up the database from before restore: {error}");
            }
        }
        if journal.had_images {
            if let Err(error) = fs::remove_dir_all(&old_images) {
                eprintln!("Could not clean up attachments from before restore: {error}");
            }
        }
        let _ = fs::remove_dir_all(&stage_root);
        summary.path = source.to_string_lossy().to_string();

        Ok(PortableRestoreOutcome {
            data,
            summary,
            preserved_database: (recovering_startup && journal.had_database)
                .then(|| preserved_database.to_string_lossy().to_string()),
        })
    }

    pub fn preview_portable(&self, source: &Path) -> Result<PortableBackupSummary, StorageError> {
        let source_size = fs::metadata(source)
            .map_err(|error| StorageError::context("Could not open the selected backup", error))?
            .len();
        if source_size > MAX_PORTABLE_BACKUP_BYTES {
            return Err(StorageError::new(
                "This backup is too large to restore safely (maximum 512 MB)",
            ));
        }
        let parent = self
            .database_path
            .parent()
            .ok_or_else(|| StorageError::new("The application data folder could not be located"))?;
        let stage = parent.join(format!(".restore-preview-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&stage)?;
        let inspected = self.prepare_portable_restore(source, &stage);
        let _ = fs::remove_dir_all(&stage);
        inspected.map(|(_, mut summary)| {
            summary.path = source.to_string_lossy().to_string();
            summary
        })
    }

    fn write_restore_journal(&self, journal: &RestoreJournal) -> Result<(), StorageError> {
        let parent = self
            .database_path
            .parent()
            .ok_or_else(|| StorageError::new("The application data folder could not be located"))?;
        let destination = parent.join(RESTORE_JOURNAL_FILENAME);
        if destination.exists() {
            return Err(StorageError::new(
                "A previous restore needs recovery before another restore can begin",
            ));
        }
        let temporary = parent.join(format!(".restore-journal-{}.tmp", journal.id));
        let mut file = File::create(&temporary)?;
        file.write_all(&serde_json::to_vec(journal)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &destination).map_err(|error| {
            StorageError::context("Could not protect the restore transaction", error)
        })?;
        Self::sync_directory(parent)
    }

    #[cfg(unix)]
    fn sync_directory(path: &Path) -> Result<(), StorageError> {
        File::open(path)?.sync_all()?;
        Ok(())
    }

    #[cfg(not(unix))]
    fn sync_directory(_path: &Path) -> Result<(), StorageError> {
        Ok(())
    }

    fn rollback_interrupted_restore(
        &self,
        journal: &RestoreJournal,
        image_dir: &Path,
    ) -> Result<(), StorageError> {
        #[cfg(test)]
        crate::fault_injection::checkpoint("restore.rollback")?;
        let parent = self
            .database_path
            .parent()
            .ok_or_else(|| StorageError::new("The application data folder could not be located"))?;
        let old_images = parent.join(format!(".images-before-restore-{}", journal.id));
        let old_database = parent.join(format!(".library-before-restore-{}.sqlite3", journal.id));
        let preserved_database = parent
            .join("recovery")
            .join(format!("library-preserved-restore-{}.sqlite3", journal.id));

        if old_images.exists() {
            if image_dir.exists() {
                fs::remove_dir_all(image_dir)?;
            }
            fs::rename(&old_images, image_dir)?;
        } else if !journal.had_images && image_dir.exists() {
            fs::remove_dir_all(image_dir)?;
        }

        let previous = if old_database.exists() {
            Some(old_database)
        } else if preserved_database.exists() {
            Some(preserved_database)
        } else {
            None
        };
        if let Some(previous) = previous {
            if self.database_path.exists() {
                fs::remove_file(&self.database_path)?;
            }
            fs::rename(previous, &self.database_path)?;
        } else if !journal.had_database && self.database_path.exists() {
            fs::remove_file(&self.database_path)?;
        }
        Ok(())
    }

    fn reconcile_interrupted_restore(app_data_dir: &Path) -> Result<(), StorageError> {
        let journal_path = app_data_dir.join(RESTORE_JOURNAL_FILENAME);
        if !journal_path.exists() {
            return Ok(());
        }
        let bytes = crate::bounded_io::read_file(&journal_path, 1024)?;
        if bytes.len() > 1024 {
            return Err(StorageError::new(
                "An interrupted restore record is invalid",
            ));
        }
        let journal: RestoreJournal = serde_json::from_slice(&bytes)
            .map_err(|_| StorageError::new("An interrupted restore record is invalid"))?;
        uuid::Uuid::parse_str(&journal.id)
            .map_err(|_| StorageError::new("An interrupted restore record is invalid"))?;
        let storage = Self::for_directory(app_data_dir);
        storage
            .rollback_interrupted_restore(&journal, &app_data_dir.join("images"))
            .map_err(|error| {
                StorageError::context("Could not finish recovering an interrupted restore", error)
            })?;
        fs::remove_file(&journal_path)?;
        let stage = app_data_dir.join(format!(".restore-stage-{}", journal.id));
        if stage.exists() {
            let _ = fs::remove_dir_all(stage);
        }
        Ok(())
    }

    fn write_portable_archive(
        &self,
        destination: &Path,
        data: &AppData,
        image_dir: &Path,
        byte_limit: u64,
        created_at: &str,
    ) -> Result<PortableBackupSummary, StorageError> {
        // A successful export must satisfy the same structural contract as a
        // restore. Cosmetic normalization may not silently orphan archived images.
        let mut checked = data.clone();
        Self::validate_and_normalize_data(&mut checked)?;
        if Self::referenced_attachments(&checked) != Self::referenced_attachments(data) {
            return Err(StorageError::new(
                "Some background image settings cannot be backed up safely. Open Settings and save your appearance choices before trying again. Your library was not changed",
            ));
        }
        // Serialize the validated cosmetic defaults too. Serializing the original
        // NaN/Infinity values would emit null and make a successful backup unreadable.
        let data = &checked;
        let file = File::create(destination)
            .map_err(|error| StorageError::context("Could not create the backup file", error))?;
        let mut archive = ZipWriter::new(file);
        let library_options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o600);
        // Accepted image formats are already compressed. Recompressing every
        // image on every automatic snapshot adds CPU work with little benefit.
        let image_options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o600);
        let envelope = BackupEnvelope {
            format: BACKUP_FORMAT,
            version: BACKUP_VERSION,
            created_at: created_at.to_string(),
            data,
        };
        let library_json = serde_json::to_vec_pretty(&envelope)?;
        if library_json.len() as u64 > MAX_LIBRARY_JSON_BYTES {
            return Err(StorageError::new(
                "The library text is larger than the 50 MB backup limit",
            ));
        }
        if library_json.len() as u64 > byte_limit {
            return Err(StorageError::new(
                "This library exceeds the portable backup size limit",
            ));
        }
        let referenced = Self::referenced_attachments(data);
        if referenced.len() + 1 > MAX_ARCHIVE_ENTRIES {
            return Err(StorageError::new(
                "The library has too many distinct images for one backup",
            ));
        }
        archive
            .start_file(PORTABLE_LIBRARY_ENTRY, library_options)
            .map_err(|error| StorageError::context("Could not start the backup", error))?;
        archive
            .write_all(&library_json)
            .map_err(|error| StorageError::context("Could not write the library backup", error))?;

        let mut attachment_count = 0;
        let mut missing_attachment_count = 0;
        let mut total_archive_data = library_json.len() as u64;
        for filename in referenced {
            if !valid_filename(&filename) {
                missing_attachment_count += 1;
                continue;
            }
            let path = image_dir.join(&filename);
            let metadata = match fs::metadata(&path) {
                Ok(metadata) if metadata.is_file() => metadata,
                _ => {
                    missing_attachment_count += 1;
                    continue;
                }
            };
            if metadata.len() > MAX_IMAGE_BYTES as u64 {
                return Err(StorageError::new(format!(
                    "The attachment '{filename}' is larger than the 25 MB backup limit"
                )));
            }
            let bytes = match crate::bounded_io::read_file(&path, MAX_IMAGE_BYTES as u64) {
                Ok(bytes) if validate_stored_image(&filename, &bytes).is_ok() => bytes,
                _ => {
                    missing_attachment_count += 1;
                    continue;
                }
            };
            total_archive_data = total_archive_data.saturating_add(bytes.len() as u64);
            if total_archive_data > byte_limit {
                return Err(StorageError::new(
                    "This library is larger than the 512 MB portable backup limit",
                ));
            }
            archive
                .start_file(
                    format!("{PORTABLE_ATTACHMENTS_PREFIX}{filename}"),
                    image_options,
                )
                .map_err(|error| {
                    StorageError::context("Could not add an attachment to the backup", error)
                })?;
            archive.write_all(&bytes).map_err(|error| {
                StorageError::context("Could not copy an attachment into the backup", error)
            })?;
            attachment_count += 1;
        }

        let mut file = archive
            .finish()
            .map_err(|error| StorageError::context("Could not finish the backup archive", error))?;
        file.flush()
            .map_err(|error| StorageError::context("Could not flush the backup archive", error))?;
        if file.metadata()?.len() > byte_limit {
            return Err(StorageError::new(
                "The completed archive exceeds the portable backup size limit. Your previous backup was not replaced",
            ));
        }
        file.sync_all()
            .map_err(|error| StorageError::context("Could not safely save the backup", error))?;

        Ok(PortableBackupSummary {
            path: String::new(),
            folder_count: data.folders.len(),
            prompt_count: data.folders.iter().map(|folder| folder.prompts.len()).sum(),
            attachment_count,
            missing_attachment_count,
        })
    }

    fn prepare_portable_restore(
        &self,
        source: &Path,
        stage_images: &Path,
    ) -> Result<(AppData, PortableBackupSummary), StorageError> {
        let mut file = File::open(source)
            .map_err(|error| StorageError::context("Could not read the selected backup", error))?;
        crate::archive_safety::preflight(&mut file, MAX_ARCHIVE_ENTRIES, MAX_PORTABLE_BACKUP_BYTES)
            .map_err(StorageError::new)?;
        let mut archive = ZipArchive::new(file).map_err(|error| {
            StorageError::context("This file is not a valid Prompt Library backup", error)
        })?;
        if archive.is_empty() || archive.len() > MAX_ARCHIVE_ENTRIES {
            return Err(StorageError::new(
                "This backup contains an unsafe number of files",
            ));
        }
        let mut library_entry_count = 0;
        for index in 0..archive.len() {
            let entry = archive.by_index(index).map_err(|error| {
                StorageError::context("Could not inspect the backup archive", error)
            })?;
            let name = entry.name().map_err(|error| {
                StorageError::context("The backup contains an unreadable filename", error)
            })?;
            if name.as_ref() == PORTABLE_LIBRARY_ENTRY {
                library_entry_count += 1;
            }
        }
        if library_entry_count != 1 {
            return Err(StorageError::new(
                "This backup must contain exactly one library.json file",
            ));
        }

        let envelope: OwnedBackupEnvelope = {
            let mut library_file = archive.by_name(PORTABLE_LIBRARY_ENTRY).map_err(|_| {
                StorageError::new("This backup does not contain a library.json file")
            })?;
            if library_file.size() > MAX_LIBRARY_JSON_BYTES {
                return Err(StorageError::new(
                    "The library data in this backup is too large",
                ));
            }
            let mut library_json = Vec::with_capacity(library_file.size() as usize);
            library_file
                .by_ref()
                .take(MAX_LIBRARY_JSON_BYTES + 1)
                .read_to_end(&mut library_json)
                .map_err(|error| {
                    StorageError::context("Could not read the backup library", error)
                })?;
            if library_json.len() as u64 > MAX_LIBRARY_JSON_BYTES {
                return Err(StorageError::new("The expanded library data is too large"));
            }
            serde_json::from_slice(&library_json).map_err(|error| {
                StorageError::context("The backup library data is not valid", error)
            })?
        };
        if envelope.format != BACKUP_FORMAT {
            return Err(StorageError::new(
                "This file was not created by Prompt Library Desktop",
            ));
        }
        if envelope.version != BACKUP_VERSION {
            let detail = if envelope.version > BACKUP_VERSION {
                "a newer app version"
            } else {
                "an unsupported older app version"
            };
            return Err(StorageError::new(format!(
                "This backup was created by {detail} (backup version {})",
                envelope.version
            )));
        }

        let mut data = envelope.data;
        Self::validate_and_normalize_data(&mut data)?;
        let referenced = Self::referenced_attachments(&data);
        let mut restored_names = HashSet::new();
        let mut total_uncompressed = archive
            .by_name(PORTABLE_LIBRARY_ENTRY)
            .map_err(|error| StorageError::context("Could not inspect library data", error))?
            .size();

        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(|error| {
                StorageError::context("Could not inspect a file in the backup", error)
            })?;
            let name = entry
                .name()
                .map_err(|error| {
                    StorageError::context("The backup contains an unreadable filename", error)
                })?
                .into_owned();
            if name == PORTABLE_LIBRARY_ENTRY {
                continue;
            }
            let Some(filename) = name.strip_prefix(PORTABLE_ATTACHMENTS_PREFIX) else {
                return Err(StorageError::new(format!(
                    "The backup contains an unexpected file: {name}"
                )));
            };
            if entry.is_dir() || !valid_filename(filename) {
                return Err(StorageError::new(
                    "The backup contains an invalid attachment path",
                ));
            }
            if !referenced.contains(filename) {
                return Err(StorageError::new(format!(
                    "The backup contains an attachment that is not used by the library: {filename}"
                )));
            }
            if !restored_names.insert(filename.to_string()) {
                return Err(StorageError::new(
                    "The backup contains the same attachment more than once",
                ));
            }
            if entry.size() > MAX_IMAGE_BYTES as u64 {
                return Err(StorageError::new(format!(
                    "The attachment '{filename}' exceeds the 25 MB restore limit"
                )));
            }
            total_uncompressed = total_uncompressed.saturating_add(entry.size());
            if total_uncompressed > MAX_PORTABLE_BACKUP_BYTES {
                return Err(StorageError::new(
                    "The expanded backup exceeds the 512 MB restore limit",
                ));
            }

            let mut bytes = Vec::with_capacity(entry.size() as usize);
            entry
                .by_ref()
                .take(MAX_IMAGE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| {
                    StorageError::context("Could not read a restored attachment", error)
                })?;
            validate_stored_image(filename, &bytes).map_err(|error| {
                StorageError::context(
                    &format!("The backup attachment '{filename}' is not valid"),
                    error,
                )
            })?;
            let destination = stage_images.join(filename);
            let mut output = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&destination)
                .map_err(|error| {
                    StorageError::context("Could not prepare a unique restored attachment", error)
                })?;
            output
                .write_all(&bytes)
                .map_err(|error| StorageError::context("Could not restore an attachment", error))?;
            output.sync_all().map_err(|error| {
                StorageError::context("Could not safely prepare an attachment", error)
            })?;
        }

        let missing_attachment_count = referenced
            .iter()
            .filter(|filename| !restored_names.contains(*filename))
            .count();
        Ok((
            data.clone(),
            PortableBackupSummary {
                path: String::new(),
                folder_count: data.folders.len(),
                prompt_count: data.folders.iter().map(|folder| folder.prompts.len()).sum(),
                attachment_count: restored_names.len(),
                missing_attachment_count,
            },
        ))
    }

    fn referenced_attachments(data: &AppData) -> BTreeSet<String> {
        let mut referenced = BTreeSet::new();
        for folder in &data.folders {
            for prompt in &folder.prompts {
                referenced.extend(prompt.images.iter().cloned());
            }
        }
        if !data.sidebar_background.is_empty() {
            referenced.insert(data.sidebar_background.clone());
        }
        if !data.main_background.is_empty() {
            referenced.insert(data.main_background.clone());
        }
        referenced
    }

    /// Identifiers are interpolated into HTML attributes by the renderer, so they
    /// are restricted to characters that cannot terminate an attribute value.
    /// The app generates them from UUIDs, so this rejects nothing it produces.
    pub(crate) fn validate_and_normalize_data(data: &mut AppData) -> Result<(), StorageError> {
        if data.folders.is_empty() {
            return Err(StorageError::new("The backup does not contain any folders"));
        }
        if data.folders.len() > MAX_IMPORTED_FOLDERS
            || data
                .folders
                .iter()
                .map(|folder| folder.prompts.len())
                .sum::<usize>()
                > MAX_IMPORTED_PROMPTS
        {
            return Err(StorageError::new(
                "The backup contains more folders or prompts than this app can restore safely",
            ));
        }
        let mut attachment_spellings = HashMap::new();
        for filename in Self::referenced_attachments(data) {
            if let Some(previous) =
                attachment_spellings.insert(filename.to_lowercase(), filename.clone())
            {
                if previous != filename {
                    return Err(StorageError::new("The backup contains image names that differ only by letter case and cannot be restored safely on every supported computer"));
                }
            }
        }
        let mut folder_ids = HashSet::new();
        let mut prompt_ids = HashSet::new();
        let normalized_at = crate::now_iso();
        for folder in &mut data.folders {
            if !valid_identifier(&folder.id) || !folder_ids.insert(folder.id.clone()) {
                return Err(StorageError::new(
                    "The backup contains a missing or duplicate folder identifier",
                ));
            }
            if folder.name.trim().is_empty() || folder.name.chars().count() > 100 {
                return Err(StorageError::new(
                    "The backup contains an invalid folder name",
                ));
            }
            // A color is cosmetic, so an unusable one is dropped rather than
            // failing the whole library.
            if !folder.color.is_empty() && !valid_hex_color(&folder.color) {
                folder.color = String::new();
            }
            for prompt in &mut folder.prompts {
                if !valid_identifier(&prompt.id) || !prompt_ids.insert(prompt.id.clone()) {
                    return Err(StorageError::new(
                        "The backup contains a missing or duplicate prompt identifier",
                    ));
                }
                if prompt.name.trim().is_empty() || prompt.name.chars().count() > 200 {
                    return Err(StorageError::new(
                        "The backup contains an invalid prompt name",
                    ));
                }
                if prompt.text.trim().is_empty() || prompt.text.chars().count() > 100_000 {
                    return Err(StorageError::new("The backup contains invalid prompt text"));
                }
                if prompt.tags.len() > MAX_PROMPT_TAGS
                    || prompt
                        .tags
                        .iter()
                        .any(|tag| tag.chars().count() > MAX_TAG_CHARS)
                {
                    return Err(StorageError::new("The backup contains invalid prompt tags"));
                }
                if prompt.images.len() > MAX_PROMPT_IMAGES {
                    return Err(StorageError::new(
                        "The backup contains too many images on one prompt",
                    ));
                }
                if prompt
                    .images
                    .iter()
                    .any(|name| !valid_filename(name) || !attribute_safe(name))
                {
                    return Err(StorageError::new(
                        "The backup contains an invalid attachment name",
                    ));
                }
                if prompt.created_at.is_empty() {
                    prompt.created_at = normalized_at.clone();
                }
                if prompt.updated_at.is_empty() {
                    prompt.updated_at = prompt.created_at.clone();
                }
            }
        }
        // Backgrounds and the accent color are cosmetic. Drop unusable values so a
        // recoverable library is never discarded over decoration.
        for background in [&mut data.sidebar_background, &mut data.main_background] {
            let usable = background.is_empty()
                || (valid_filename(background) && is_content_addressed_filename(background));
            if !usable {
                background.clear();
            }
        }
        if !valid_hex_color(&data.accent_color) {
            data.accent_color = crate::default_accent_color();
        }
        Self::normalize_appearance(data);
        if data.theme != "dark" && data.theme != "light" {
            data.theme = "dark".to_string();
        }
        Ok(())
    }

    fn check_integrity(&self, thorough: bool) -> Result<(), StorageError> {
        if !self.database_path.exists() {
            return Err(StorageError::new("The library database is missing"));
        }
        let connection = Self::open_database(&self.database_path)?;
        Self::check_connection_integrity(&connection, thorough)
    }

    fn check_connection_integrity(
        connection: &Connection,
        thorough: bool,
    ) -> Result<(), StorageError> {
        schema_validation::validate(connection)?;
        let pragma = if thorough {
            "PRAGMA integrity_check"
        } else {
            "PRAGMA quick_check"
        };
        let result: String =
            connection
                .query_row(pragma, [], |row| row.get(0))
                .map_err(|error| {
                    StorageError::context(
                        "The library database integrity check could not run",
                        error,
                    )
                })?;
        if result != "ok" {
            return Err(StorageError::new(format!(
                "The library database did not pass its integrity check: {result}"
            )));
        }

        let mut foreign_keys = connection
            .prepare("PRAGMA foreign_key_check")
            .map_err(|error| {
                StorageError::context("Could not check library relationships", error)
            })?;
        let mut rows = foreign_keys.query([]).map_err(|error| {
            StorageError::context("Could not check library relationships", error)
        })?;
        if rows
            .next()
            .map_err(|error| StorageError::context("Could not check library relationships", error))?
            .is_some()
        {
            return Err(StorageError::new(
                "The library database contains broken relationships",
            ));
        }
        Ok(())
    }

    fn automatic_backup_paths(&self) -> Result<Vec<PathBuf>, StorageError> {
        let mut backups = Vec::new();
        for (scanned, entry) in fs::read_dir(&self.backup_dir)
            .map_err(|error| StorageError::context("Could not inspect automatic backups", error))?
            .enumerate()
        {
            let entry = entry.map_err(|error| {
                StorageError::context(
                    "Could not inspect every automatic backup; files were left unchanged",
                    error,
                )
            })?;
            if scanned >= 4096 {
                return Err(StorageError::new(
                    "There are too many backup entries to check safely. Files were left unchanged",
                ));
            }
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.starts_with("backup-")
                && (name.ends_with(".json") || name.ends_with(AUTOMATIC_BACKUP_SUFFIX))
            {
                if !fs::symlink_metadata(entry.path())?.file_type().is_file() {
                    return Err(StorageError::new(
                        "An automatic backup is a link or folder. Files were left unchanged",
                    ));
                }
                backups.push(entry.path());
            }
        }
        backups.sort();
        Ok(backups)
    }

    pub(crate) fn protect_automatic_backups_for_recovery(&self) -> Result<(), StorageError> {
        match fs::symlink_metadata(&self.backup_dir) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
            Ok(metadata) if metadata.file_type().is_file() => return Ok(()),
            Ok(metadata) if !metadata.file_type().is_dir() => {
                return Err(StorageError::new(
                    "The backup folder is a link. No files were changed",
                ))
            }
            Ok(_) => {}
        }
        for source in self.automatic_backup_paths()? {
            let suffix = if source.extension().and_then(|value| value.to_str()) == Some("json") {
                ".json"
            } else {
                AUTOMATIC_BACKUP_SUFFIX
            };
            let destination = self.backup_dir.join(format!(
                "before-clear-missing-{}{}",
                uuid::Uuid::new_v4(),
                suffix
            ));
            #[cfg(test)]
            crate::fault_injection::checkpoint("recovery.protect-backup-before-rename")?;
            fs::rename(&source, &destination).map_err(|error| StorageError::context("Could not keep an earlier backup outside automatic rotation; starting fresh stopped", error))?;
            #[cfg(test)]
            crate::fault_injection::checkpoint("recovery.protect-backup-after-rename")?;
        }
        Self::sync_directory(&self.backup_dir)
    }

    fn load_latest_automatic_backup(
        &self,
        image_dir: &Path,
    ) -> Result<(AppData, PathBuf), StorageError> {
        let backups = self.automatic_backup_paths()?;
        for path in backups.into_iter().rev() {
            if path.to_string_lossy().ends_with(AUTOMATIC_BACKUP_SUFFIX) {
                let stage = self
                    .database_path
                    .parent()
                    .ok_or_else(|| {
                        StorageError::new("The application data folder could not be located")
                    })?
                    .join(format!(".backup-check-{}", uuid::Uuid::new_v4()));
                fs::create_dir_all(&stage)?;
                let checked = self.prepare_portable_restore(&path, &stage);
                let _ = fs::remove_dir_all(&stage);
                if let Ok((data, summary)) = checked {
                    if summary.missing_attachment_count == 0 {
                        return Ok((data, path));
                    }
                }
                continue;
            }
            let content = match crate::bounded_io::read_file(&path, MAX_LIBRARY_JSON_BYTES) {
                Ok(content) if content.len() as u64 <= MAX_LIBRARY_JSON_BYTES => content,
                Err(_) => continue,
                _ => continue,
            };
            let envelope: OwnedBackupEnvelope = match serde_json::from_slice(&content) {
                Ok(envelope) => envelope,
                Err(_) => continue,
            };
            if envelope.format != BACKUP_FORMAT || envelope.version != BACKUP_VERSION {
                continue;
            }
            let mut data = envelope.data;
            if Self::validate_and_normalize_data(&mut data).is_ok()
                && Self::referenced_attachments(&data).iter().all(|filename| {
                    crate::bounded_io::read_file(&image_dir.join(filename), MAX_IMAGE_BYTES as u64)
                        .is_ok_and(|bytes| validate_stored_image(filename, &bytes).is_ok())
                })
            {
                return Ok((data, path));
            }
        }
        Err(StorageError::new(
            "No usable automatic backup could be found",
        ))
    }

    fn replace_database_for_recovery(
        &self,
        data: &AppData,
    ) -> Result<Option<PathBuf>, StorageError> {
        let preserved = self.preserve_database_for_recovery()?;
        let replacement = (|| -> Result<(), StorageError> {
            #[cfg(test)]
            crate::fault_injection::checkpoint("recovery.preserved")?;
            self.initialize_database(data)?;
            self.check_integrity(true)?;
            #[cfg(test)]
            crate::fault_injection::checkpoint("recovery.verified")?;
            Ok(())
        })();
        if let Err(error) = replacement {
            if self.database_path.exists() {
                fs::remove_file(&self.database_path).map_err(|rollback| StorageError::new(format!(
                    "Recovery stopped. The previous library is preserved, but the incomplete database could not be removed: {error}; {rollback}"
                )))?;
            }
            if let Some(previous) = &preserved {
                #[cfg(test)]
                crate::fault_injection::checkpoint("recovery.rollback")?;
                fs::rename(previous, &self.database_path).map_err(|rollback| StorageError::new(format!(
                    "Recovery stopped. The previous library is preserved at '{}', but could not be put back: {error}; {rollback}", previous.display()
                )))?;
            }
            return Err(StorageError::context(
                "Could not create the recovered library",
                error,
            ));
        }
        Ok(preserved)
    }

    fn initialize_database(&self, data: &AppData) -> Result<(), StorageError> {
        let temporary_path = self.database_path.with_extension("sqlite3.migrating");
        if temporary_path.exists() {
            fs::remove_file(&temporary_path).map_err(|error| {
                StorageError::context("Could not clear an incomplete database migration", error)
            })?;
        }

        Self::save_database_at(&temporary_path, data)?;
        #[cfg(test)]
        crate::fault_injection::checkpoint("database.staged")?;
        fs::rename(&temporary_path, &self.database_path).map_err(|error| {
            StorageError::context("Could not finish creating the library database", error)
        })?;
        Self::sync_directory(self.database_path.parent().ok_or_else(|| {
            StorageError::new("The application data folder could not be located")
        })?)?;
        #[cfg(test)]
        crate::fault_injection::checkpoint("database.installed")?;
        Ok(())
    }

    fn read_legacy_data(&self) -> Result<AppData, StorageError> {
        Self::read_legacy_data_from(&self.legacy_path)
    }

    fn read_legacy_data_from(path: &Path) -> Result<AppData, StorageError> {
        let content =
            crate::bounded_io::read_file(path, MAX_LIBRARY_JSON_BYTES).map_err(|error| {
                StorageError::context("Could not read the existing prompt library", error)
            })?;

        let mut data: AppData = serde_json::from_slice(&content).map_err(|error| {
            StorageError::context(
                "The existing prompt library could not be migrated; the original file was left untouched",
                error,
            )
        })?;

        let migrated_at = crate::now_iso();
        for folder in &mut data.folders {
            for prompt in &mut folder.prompts {
                if prompt.created_at.is_empty() {
                    prompt.created_at = migrated_at.clone();
                }
                if prompt.updated_at.is_empty() {
                    prompt.updated_at = prompt.created_at.clone();
                }
            }
        }
        Ok(data)
    }

    fn open_database(path: &Path) -> Result<Connection, StorageError> {
        let connection = Connection::open(path).map_err(|error| {
            StorageError::context("Could not open the prompt library database", error)
        })?;
        use rusqlite::limits::Limit;
        connection.set_limit(
            Limit::SQLITE_LIMIT_LENGTH,
            i32::try_from(MAX_LIBRARY_JSON_BYTES).map_err(|error| {
                StorageError::context("The configured library size limit is invalid", error)
            })?,
        )?;
        connection.set_limit(
            Limit::SQLITE_LIMIT_SQL_LENGTH,
            schema_validation::MAX_SCHEMA_SQL_BYTES,
        )?;
        connection.set_limit(Limit::SQLITE_LIMIT_COLUMN, 32)?;
        connection
            .execute_batch(
                "PRAGMA trusted_schema = OFF;
                 PRAGMA foreign_keys = ON;
                 PRAGMA journal_mode = DELETE;
                 PRAGMA synchronous = FULL;",
            )
            .map_err(|error| {
                StorageError::context("Could not configure the prompt library database", error)
            })?;
        Ok(connection)
    }

    fn ensure_schema(connection: &Connection) -> Result<(), StorageError> {
        let migration = connection.unchecked_transaction().map_err(|error| {
            StorageError::context("Could not begin checking the library schema", error)
        })?;
        migration
            .execute_batch(schema_validation::SCHEMA_SQL)
            .map_err(|error| {
                StorageError::context("Could not prepare the library database", error)
            })?;
        #[cfg(test)]
        crate::fault_injection::checkpoint("schema.before-commit")?;
        migration.commit().map_err(|error| {
            StorageError::context("Could not finish updating the library schema", error)
        })
    }

    fn save_database_at(path: &Path, data: &AppData) -> Result<(), StorageError> {
        let existing = path.exists();
        let mut connection = Self::open_database(path)?;
        if existing {
            Self::check_connection_integrity(&connection, false)?;
        }
        Self::ensure_schema(&connection)?;

        let transaction = connection.transaction().map_err(|error| {
            StorageError::context("Could not begin saving the prompt library", error)
        })?;
        Self::replace_library(&transaction, data)?;
        // A committed library must remain readable under the same aggregate
        // limits used at startup. Reject within the transaction so both the
        // database and the previous automatic backup remain recoverable.
        schema_validation::validate_read_limits(&transaction)?;
        #[cfg(test)]
        crate::fault_injection::checkpoint("save.before-commit")?;
        transaction.commit().map_err(|error| {
            StorageError::context("Could not finish saving the prompt library", error)
        })?;
        Ok(())
    }

    fn replace_library(transaction: &Transaction<'_>, data: &AppData) -> Result<(), StorageError> {
        transaction.execute("DELETE FROM folders", [])?;
        transaction.execute("DELETE FROM settings", [])?;
        #[cfg(test)]
        crate::fault_injection::checkpoint("save.after-delete")?;

        for (folder_index, folder) in data.folders.iter().enumerate() {
            transaction
                .prepare_cached(
                    "INSERT INTO folders(id, name, color, sort_order) VALUES (?1, ?2, ?3, ?4)",
                )?
                .execute(params![
                    folder.id,
                    folder.name,
                    folder.color,
                    folder_index as i64
                ])?;

            for (prompt_index, prompt) in folder.prompts.iter().enumerate() {
                transaction
                    .prepare_cached(
                        "INSERT INTO prompts(
                        id, folder_id, name, text, created_at, updated_at, favorite, sort_order
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    )?
                    .execute(params![
                        prompt.id,
                        folder.id,
                        prompt.name,
                        prompt.text,
                        prompt.created_at,
                        prompt.updated_at,
                        prompt.favorite,
                        prompt_index as i64
                    ])?;

                for (tag_index, tag) in prompt.tags.iter().enumerate() {
                    transaction
                        .prepare_cached(
                            "INSERT INTO prompt_tags(prompt_id, tag, sort_order)
                         VALUES (?1, ?2, ?3)",
                        )?
                        .execute(params![prompt.id, tag, tag_index as i64])?;
                }

                for (image_index, filename) in prompt.images.iter().enumerate() {
                    transaction
                        .prepare_cached(
                            "INSERT INTO prompt_images(prompt_id, filename, sort_order)
                         VALUES (?1, ?2, ?3)",
                        )?
                        .execute(params![prompt.id, filename, image_index as i64])?;
                }
            }
        }

        let settings = [
            ("theme", data.theme.clone()),
            ("shortcut", data.shortcut.clone()),
            ("quickcopy_shortcut", data.quickcopy_shortcut.clone()),
            ("sidebar_background", data.sidebar_background.clone()),
            ("main_background", data.main_background.clone()),
            ("glass_mode", data.glass_mode.clone()),
            ("surface_opacity", data.surface_opacity.to_string()),
            ("surface_brightness", data.surface_brightness.to_string()),
            ("card_opacity", data.card_opacity.to_string()),
            ("glass_blur", data.glass_blur.to_string()),
            (
                "background_visibility",
                data.background_visibility.to_string(),
            ),
            ("accent_color", data.accent_color.clone()),
        ];

        for (key, value) in settings {
            transaction
                .prepare_cached("INSERT INTO settings(key, value) VALUES (?1, ?2)")?
                .execute(params![key, value])?;
        }

        Ok(())
    }

    fn load_database(&self) -> Result<AppData, StorageError> {
        self.check_integrity(false)?;
        let connection = Self::open_database(&self.database_path)?;
        schema_validation::validate_read_limits(&connection)?;
        Self::ensure_schema(&connection)?;

        let mut folders = Vec::new();
        let mut folder_statement = connection
            .prepare("SELECT id, name, color FROM folders ORDER BY sort_order ASC, rowid ASC")?;
        let folder_rows = folder_statement.query_map([], |row| {
            Ok(Folder {
                id: row.get(0)?,
                name: row.get(1)?,
                color: row.get(2)?,
                prompts: Vec::new(),
            })
        })?;

        for folder_row in folder_rows {
            folders.push(folder_row?);
        }
        drop(folder_statement);

        let folder_indexes: HashMap<String, usize> = folders
            .iter()
            .enumerate()
            .map(|(index, folder)| (folder.id.clone(), index))
            .collect();
        let mut prompt_indexes = HashMap::new();
        let mut prompt_statement = connection.prepare(
            "SELECT id, folder_id, name, text, created_at, updated_at, favorite
             FROM prompts ORDER BY folder_id ASC, sort_order ASC, rowid ASC",
        )?;
        let prompt_rows = prompt_statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                Prompt {
                    id: row.get(0)?,
                    name: row.get(2)?,
                    text: row.get(3)?,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                    favorite: row.get(6)?,
                    tags: Vec::new(),
                    images: Vec::new(),
                },
            ))
        })?;
        for row in prompt_rows {
            let (folder_id, prompt) = row?;
            let folder_index = *folder_indexes.get(&folder_id).ok_or_else(|| {
                StorageError::new("The library contains a prompt without a folder")
            })?;
            let prompt_index = folders[folder_index].prompts.len();
            prompt_indexes.insert(prompt.id.clone(), (folder_index, prompt_index));
            folders[folder_index].prompts.push(prompt);
        }
        drop(prompt_statement);

        for (query, is_tag) in [
            (
                "SELECT prompt_id, tag FROM prompt_tags ORDER BY prompt_id ASC, sort_order ASC, rowid ASC",
                true,
            ),
            (
                "SELECT prompt_id, filename FROM prompt_images ORDER BY prompt_id ASC, sort_order ASC, rowid ASC",
                false,
            ),
        ] {
            let mut statement = connection.prepare(query)?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            for row in rows {
                let (prompt_id, value) = row?;
                let (folder_index, prompt_index) = *prompt_indexes.get(&prompt_id).ok_or_else(|| {
                    StorageError::new("The library contains an image or tag without a prompt")
                })?;
                let prompt = &mut folders[folder_index].prompts[prompt_index];
                if is_tag {
                    prompt.tags.push(value);
                } else {
                    prompt.images.push(value);
                }
            }
        }

        let mut data = AppData {
            folders,
            ..AppData::default()
        };
        Self::load_settings(&connection, &mut data)?;
        Self::normalize_appearance(&mut data);
        Ok(data)
    }

    fn load_settings(connection: &Connection, data: &mut AppData) -> Result<(), StorageError> {
        let mut statement = connection.prepare("SELECT key, value FROM settings")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;

        for row in rows {
            let (key, value) = row?;
            match key.as_str() {
                "theme" => data.theme = value,
                "shortcut" => data.shortcut = value,
                "quickcopy_shortcut" => data.quickcopy_shortcut = value,
                "sidebar_background" => data.sidebar_background = value,
                "main_background" => data.main_background = value,
                "glass_mode" => data.glass_mode = value,
                "surface_opacity" => data.surface_opacity = Self::parse_setting(&key, &value)?,
                "surface_brightness" => {
                    data.surface_brightness = Self::parse_setting(&key, &value)?
                }
                "card_opacity" => data.card_opacity = Self::parse_setting(&key, &value)?,
                "glass_blur" => data.glass_blur = Self::parse_setting(&key, &value)?,
                "background_visibility" => {
                    data.background_visibility = Self::parse_setting(&key, &value)?
                }
                "accent_color" => data.accent_color = value,
                _ => {}
            }
        }

        Ok(())
    }

    fn normalize_appearance(data: &mut AppData) {
        for (value, default, minimum, maximum) in [
            (
                &mut data.surface_opacity,
                crate::default_surface_opacity(),
                0.08,
                0.98,
            ),
            (
                &mut data.surface_brightness,
                crate::default_surface_brightness(),
                0.72,
                1.38,
            ),
            (
                &mut data.card_opacity,
                crate::default_card_opacity(),
                0.18,
                0.96,
            ),
            (&mut data.glass_blur, crate::default_glass_blur(), 6.0, 26.0),
            (
                &mut data.background_visibility,
                crate::default_background_visibility(),
                0.0,
                1.0,
            ),
        ] {
            *value = if value.is_finite() {
                value.clamp(minimum, maximum)
            } else {
                default
            };
        }
    }

    fn parse_setting(key: &str, value: &str) -> Result<f32, StorageError> {
        let default = match key {
            "surface_opacity" => crate::default_surface_opacity(),
            "surface_brightness" => crate::default_surface_brightness(),
            "card_opacity" => crate::default_card_opacity(),
            "glass_blur" => crate::default_glass_blur(),
            "background_visibility" => crate::default_background_visibility(),
            _ => {
                return Err(StorageError::new(
                    "An unknown appearance setting could not be read",
                ))
            }
        };
        Ok(value
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())
            .unwrap_or(default))
    }

    fn write_backup(&self, data: &AppData, created_at: &str) -> Result<(), StorageError> {
        fs::create_dir_all(&self.backup_dir)
            .map_err(|error| StorageError::context("Could not create the backup folder", error))?;

        let filename = format!(
            "backup-{}-{:020}-{}{}",
            Self::backup_timestamp(created_at),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
            uuid::Uuid::new_v4(),
            AUTOMATIC_BACKUP_SUFFIX
        );
        let destination = self.backup_dir.join(filename);
        let temporary = self
            .backup_dir
            .join(format!(".backup-{}.tmp", uuid::Uuid::new_v4()));
        let image_dir = self
            .database_path
            .parent()
            .ok_or_else(|| StorageError::new("The application data folder could not be located"))?
            .join("images");
        let prepared = self.write_portable_archive(
            &temporary,
            data,
            &image_dir,
            MAX_PORTABLE_BACKUP_BYTES,
            created_at,
        );
        let summary = match prepared {
            Ok(summary) => summary,
            Err(error) => {
                let _ = fs::remove_file(&temporary);
                return Err(error);
            }
        };
        if summary.missing_attachment_count != 0 {
            let _ = fs::remove_file(&temporary);
            return Err(StorageError::new(
                "An automatic backup could not include every referenced attachment",
            ));
        }
        if let Err(error) = fs::rename(&temporary, &destination) {
            let _ = fs::remove_file(&temporary);
            return Err(StorageError::context(
                "Could not store the automatic backup",
                error,
            ));
        }
        self.rotate_backups()?;
        Ok(())
    }

    fn backup_timestamp(created_at: &str) -> String {
        let digits: String = created_at
            .chars()
            .filter(|character| character.is_ascii_digit())
            .take(14)
            .collect();
        if digits.len() == 14 {
            format!(
                "{}-{}-{}-{}{}{}",
                &digits[0..4],
                &digits[4..6],
                &digits[6..8],
                &digits[8..10],
                &digits[10..12],
                &digits[12..14]
            )
        } else {
            "current".to_string()
        }
    }

    fn rotate_backups(&self) -> Result<(), StorageError> {
        let mut backups = self.automatic_backup_paths()?;
        backups.sort();

        let remove_count = backups.len().saturating_sub(BACKUPS_TO_KEEP);
        for old_backup in backups.into_iter().take(remove_count) {
            fs::remove_file(&old_backup).map_err(|error| {
                StorageError::context("Could not remove an expired automatic backup", error)
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_database_never_reinitializes_over_prior_library_material() {
        for material in ["backups/unknown", "recovery/unknown", "images/keep.png"] {
            let directory = temporary_directory("missing-library");
            let (storage, data) = LibraryStorage::load_or_initialize(&directory).unwrap();
            fs::remove_dir_all(directory.join("backups")).unwrap();
            fs::remove_file(&storage.database_path).unwrap();
            let path = directory.join(material);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"earlier library material").unwrap();
            if !material.starts_with("images/") {
                fs::write(&storage.legacy_path, serde_json::to_vec(&data).unwrap()).unwrap();
            }
            assert!(LibraryStorage::load_or_initialize(&directory).is_err());
            assert!(storage.save(&data).is_err());
            assert!(!storage.database_path.exists());
            assert_eq!(fs::read(path).unwrap(), b"earlier library material");
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn save_over_aggregate_read_limit_rolls_back_and_keeps_original_backup() {
        let directory = temporary_directory("save-read-limit");
        let (storage, original) = LibraryStorage::load_or_initialize(&directory).unwrap();
        let before = fs::read(&storage.database_path).unwrap();
        let backup = storage.automatic_backup_paths().unwrap().remove(0);
        let before_backup = fs::read(&backup).unwrap();
        let mut oversized = image_library(vec![]);
        oversized.folders[0].prompts[0].text = "x".repeat(26 * 1024 * 1024);
        let mut second = oversized.folders[0].prompts[0].clone();
        second.id = "second-large-prompt".into();
        oversized.folders[0].prompts.push(second);
        let error = storage.save(&oversized).unwrap_err().to_string();
        assert!(error.contains("size limits"), "{error}");
        assert_eq!(fs::read(&storage.database_path).unwrap(), before);
        assert_eq!(fs::read(backup).unwrap(), before_backup);
        assert_eq!(storage.reload().unwrap().folders, original.folders);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn recovery_protects_automatic_copies_even_when_renaming_is_interrupted() {
        use crate::fault_injection::{self, Action};
        for checkpoint in [
            "recovery.protect-backup-before-rename",
            "recovery.protect-backup-after-rename",
        ] {
            let directory = temporary_directory("protect-automatic");
            let (storage, _) = LibraryStorage::load_or_initialize(&directory).unwrap();
            let source = storage.automatic_backup_paths().unwrap().remove(0);
            let before = fs::read(&source).unwrap();
            let database = fs::read(&storage.database_path).unwrap();
            assert!(
                fault_injection::scoped(&[checkpoint], Action::Error, || storage
                    .start_fresh_for_recovery())
                .is_err()
            );
            assert_eq!(fs::read(&storage.database_path).unwrap(), database);
            assert!(fs::read_dir(&storage.backup_dir)
                .unwrap()
                .any(|entry| fs::read(entry.unwrap().path()).ok().as_deref()
                    == Some(before.as_slice())));
            storage.start_fresh_for_recovery().unwrap();
            let protected = storage
                .recovery_inventory()
                .unwrap()
                .entries
                .into_iter()
                .find(|entry| entry.name.starts_with("before-clear-missing-"))
                .unwrap();
            assert!(protected.can_remove);
            assert_eq!(
                fs::read(storage.backup_dir.join(&protected.name)).unwrap(),
                before
            );
            for _ in 0..12 {
                storage.save(&AppData::default()).unwrap();
            }
            assert_eq!(
                fs::read(storage.backup_dir.join(protected.name)).unwrap(),
                before
            );
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn invalid_cosmetic_values_cannot_make_a_successful_backup_unrestorable() {
        let directory = temporary_directory("finite-appearance");
        let images = directory.join("images");
        fs::create_dir_all(&images).unwrap();
        let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
        data.surface_opacity = f32::NAN;
        data.card_opacity = f32::INFINITY;
        data.glass_blur = -100.0;
        let destination = directory.join("finite.zip");
        storage
            .export_portable(&destination, &data, &images)
            .unwrap();
        storage.preview_portable(&destination).unwrap();
        let restored = storage
            .restore_portable(&destination, &AppData::default(), &images, false, false)
            .unwrap();
        assert!(restored.data.surface_opacity.is_finite());
        assert!(restored.data.card_opacity.is_finite());
        assert_eq!(restored.data.glass_blur, 6.0);
        assert!(data.surface_opacity.is_nan());
        for value in ["NaN", "inf", "-inf", "broken"] {
            let connection = Connection::open(&storage.database_path).unwrap();
            connection
                .execute(
                    "UPDATE settings SET value=?1 WHERE key='surface_opacity'",
                    [value],
                )
                .unwrap();
            drop(connection);
            let before = fs::read(&storage.database_path).unwrap();
            assert!(storage.load_database().unwrap().surface_opacity.is_finite());
            assert_eq!(fs::read(&storage.database_path).unwrap(), before);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    fn temporary_directory(test_name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "prompt-library-{test_name}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&path).expect("create test directory");
        path
    }

    fn test_png() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(std::io::Cursor::new(&mut bytes), 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("write PNG header");
            writer
                .write_image_data(&[20, 80, 160, 255])
                .expect("write PNG pixel");
        }
        bytes
    }

    fn image_library(names: Vec<String>) -> AppData {
        let mut data = AppData::default();
        data.folders[0].prompts.push(Prompt {
            id: "image-fixture".into(),
            name: "Image fixture".into(),
            text: "Keep all images".into(),
            tags: vec![],
            images: names,
            created_at: crate::now_iso(),
            updated_at: crate::now_iso(),
            favorite: false,
        });
        data
    }

    #[test]
    fn export_accounts_for_zip_overhead_and_preserves_existing_destination_on_failure() {
        let directory = temporary_directory("archive-overhead");
        let images = directory.join("images");
        fs::create_dir_all(&images).unwrap();
        let (storage, _) = LibraryStorage::load_or_initialize(&directory).unwrap();
        let names: Vec<String> = (0..20)
            .map(|index| format!("{}-{index}.png", "x".repeat(180)))
            .collect();
        let data = image_library(names.clone());
        for name in &names {
            fs::write(images.join(name), test_png()).unwrap();
        }
        let destination = directory.join("keep.zip");
        let created_at = "2026-11-09T12:00:00Z";
        storage
            .export_portable_with_limit(
                &destination,
                &data,
                &images,
                MAX_PORTABLE_BACKUP_BYTES,
                created_at,
            )
            .unwrap();
        let original = fs::read(&destination).unwrap();
        let expanded = serde_json::to_vec_pretty(&BackupEnvelope {
            format: BACKUP_FORMAT,
            version: BACKUP_VERSION,
            created_at: created_at.into(),
            data: &data,
        })
        .unwrap()
        .len() as u64
            + names.len() as u64 * test_png().len() as u64;
        assert!(
            original.len() as u64 > expanded,
            "fixture must exercise ZIP overhead"
        );
        // The final archive fits exactly, but is rejected one byte below that size.
        storage
            .export_portable_with_limit(
                &destination,
                &data,
                &images,
                original.len() as u64,
                created_at,
            )
            .unwrap();
        let error = storage
            .export_portable_with_limit(
                &destination,
                &data,
                &images,
                original.len() as u64 - 1,
                created_at,
            )
            .unwrap_err();
        assert!(error.to_string().contains("completed archive"), "{error}");
        assert_eq!(fs::read(&destination).unwrap(), original);
        assert_eq!(
            storage
                .preview_portable(&destination)
                .unwrap()
                .attachment_count,
            names.len()
        );
        assert!(!fs::read_dir(&directory).unwrap().any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".prompt-library-export-")));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn hostile_archive_corpus_preserves_live_database_and_images() {
        let directory = temporary_directory("archive-corpus");
        let images = directory.join("images");
        fs::create_dir_all(&images).unwrap();
        let (storage, current) = LibraryStorage::load_or_initialize(&directory).unwrap();
        fs::write(images.join("keep.png"), test_png()).unwrap();
        let database_before = fs::read(&storage.database_path).unwrap();
        for case in [
            "case-alias",
            "duplicate-library",
            "bad-crc",
            "new-version",
            "traversal",
            "unexpected",
            "windows-stream",
        ] {
            let archive_path = directory.join(format!("{case}.zip"));
            let names = match case {
                "case-alias" => vec!["Photo.png".to_string(), "photo.png".to_string()],
                "windows-stream" => vec!["image.png:stream".to_string()],
                _ => vec!["photo.png".to_string()],
            };
            let data = image_library(names.clone());
            let mut archive = ZipWriter::new(File::create(&archive_path).unwrap());
            let options =
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            let envelope = BackupEnvelope {
                format: BACKUP_FORMAT,
                version: if case == "new-version" {
                    99
                } else {
                    BACKUP_VERSION
                },
                created_at: crate::now_iso(),
                data: &data,
            };
            let json = serde_json::to_vec(&envelope).unwrap();
            archive.start_file(PORTABLE_LIBRARY_ENTRY, options).unwrap();
            archive.write_all(&json).unwrap();
            if case == "duplicate-library" {
                archive.start_file("librarx.json", options).unwrap();
                archive.write_all(&json).unwrap();
            }
            for name in names {
                let name = if case == "traversal" {
                    "../escape.png".to_string()
                } else {
                    format!("attachments/{name}")
                };
                archive.start_file(name, options).unwrap();
                archive.write_all(&test_png()).unwrap();
            }
            if case == "unexpected" {
                archive.start_file("extra.txt", options).unwrap();
                archive.write_all(b"unexpected").unwrap();
            }
            archive.finish().unwrap();
            if case == "duplicate-library" || case == "bad-crc" {
                let mut bytes = fs::read(&archive_path).unwrap();
                if case == "duplicate-library" {
                    for index in 0..=bytes.len() - 12 {
                        if &bytes[index..index + 12] == b"librarx.json" {
                            bytes[index + 6] = b'y';
                        }
                    }
                } else {
                    let pixel = bytes
                        .windows(8)
                        .position(|window| window == b"\x89PNG\r\n\x1a\n")
                        .unwrap();
                    bytes[pixel + 8] ^= 1;
                }
                fs::write(&archive_path, bytes).unwrap();
            }
            assert!(
                storage.preview_portable(&archive_path).is_err(),
                "preview accepted {case}"
            );
            assert!(
                storage
                    .restore_portable(&archive_path, &current, &images, false, false)
                    .is_err(),
                "restore accepted {case}"
            );
            assert_eq!(
                fs::read(&storage.database_path).unwrap(),
                database_before,
                "{case}"
            );
            assert_eq!(
                fs::read(images.join("keep.png")).unwrap(),
                test_png(),
                "{case}"
            );
            assert!(!directory.join("escape.png").exists());
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn export_rejects_case_alias_models_without_replacing_previous_backup() {
        let directory = temporary_directory("export-alias");
        let (storage, current) = LibraryStorage::load_or_initialize(&directory).unwrap();
        let destination = directory.join("keep.zip");
        fs::write(&destination, b"previous backup").unwrap();
        let data = image_library(vec!["Photo.png".into(), "photo.png".into()]);
        assert!(storage
            .export_portable(&destination, &data, &directory.join("images"))
            .is_err());
        assert_eq!(fs::read(destination).unwrap(), b"previous backup");
        assert_eq!(storage.reload().unwrap().folders, current.folders);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn export_never_moves_an_existing_directory_to_replace_it_with_a_backup() {
        let directory = temporary_directory("backup-directory");
        let (storage, data) = LibraryStorage::load_or_initialize(&directory).unwrap();
        let destination = directory.join("user-folder");
        fs::create_dir_all(&destination).unwrap();
        fs::write(destination.join("keep.txt"), b"user contents").unwrap();
        assert!(storage
            .export_portable(&destination, &data, &directory.join("images"))
            .is_err());
        assert_eq!(
            fs::read(destination.join("keep.txt")).unwrap(),
            b"user contents"
        );
        assert!(!fs::read_dir(&directory).unwrap().any(|entry| entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".prompt-library-")));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn durable_save_survives_automatic_backup_failure_and_reports_degraded_health() {
        let directory = temporary_directory("backup-failure");
        let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
        fs::remove_dir_all(&storage.backup_dir).unwrap();
        fs::write(&storage.backup_dir, b"blocked folder").unwrap();
        data.folders[0].name = "Committed edit".into();
        storage.save(&data).unwrap();
        assert_eq!(storage.reload().unwrap().folders, data.folders);
        assert!(storage.backup_warning_path().exists());
        fs::remove_file(&storage.backup_dir).unwrap();
        storage.save(&data).unwrap();
        assert!(!storage.backup_warning_path().exists());
        assert!(storage.has_recoverable_automatic_backup(&directory.join("images")));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn clear_safety_backup_is_restorable_after_reset_and_outside_rotation() {
        let directory = temporary_directory("clear-safety");
        let images = directory.join("images");
        fs::create_dir_all(&images).unwrap();
        let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
        crate::starter::merge_into(&mut data.folders, &crate::now_iso());
        data.folders[0].prompts.push(Prompt {
            id: "clear-image".into(),
            name: "Image".into(),
            text: "Keep this".into(),
            tags: vec![],
            images: vec!["photo.png".into()],
            created_at: crate::now_iso(),
            updated_at: crate::now_iso(),
            favorite: false,
        });
        fs::write(images.join("photo.png"), test_png()).unwrap();
        storage.save(&data).unwrap();
        let backup = storage.backup_before_clear(&data, &images).unwrap();
        assert_eq!(backup.parent(), Some(directory.join("recovery").as_path()));
        let empty = storage.start_fresh_for_recovery().unwrap();
        let restored = storage
            .restore_portable(&backup, &empty.data, &images, false, false)
            .unwrap();
        assert_eq!(restored.data.folders, data.folders);
        assert_eq!(fs::read(images.join("photo.png")).unwrap(), test_png());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_clear_backup_preserves_database_and_attachments() {
        let directory = temporary_directory("clear-failure");
        let images = directory.join("images");
        fs::create_dir_all(&images).unwrap();
        let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
        data.main_background = "missing.png".into();
        storage.save(&data).unwrap();
        let before = fs::read(&storage.database_path).unwrap();
        fs::write(images.join("untouched.png"), test_png()).unwrap();
        assert!(storage.backup_before_clear(&data, &images).is_err());
        assert_eq!(fs::read(&storage.database_path).unwrap(), before);
        assert_eq!(fs::read(images.join("untouched.png")).unwrap(), test_png());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn initializes_and_round_trips_a_library() {
        let directory = temporary_directory("round-trip");
        let (storage, mut data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");

        assert_eq!(data.folders.len(), 1);
        assert!(data.folders[0].prompts.is_empty());

        data.folders[0].prompts.push(Prompt {
            id: "test-prompt".into(),
            name: "Test Prompt".into(),
            text: "Explain this clearly.".into(),
            tags: vec!["writing".into(), "clear".into()],
            images: vec!["example.png".into()],
            created_at: "2026-08-24T10:00:00Z".into(),
            updated_at: "2026-08-24T11:00:00Z".into(),
            favorite: true,
        });
        storage.save(&data).expect("save library");

        let (_, loaded) = LibraryStorage::load_or_initialize(&directory).expect("reload storage");
        assert_eq!(loaded.folders, data.folders);

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn quickcopy_shortcut_round_trips() {
        let directory = temporary_directory("quickcopy-round-trip");
        let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
        data.quickcopy_shortcut = "Alt+Q".into();
        storage.save(&data).unwrap();
        let (_, loaded) = LibraryStorage::load_or_initialize(&directory).unwrap();
        assert_eq!(loaded.quickcopy_shortcut, "Alt+Q");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn library_without_quickcopy_row_gets_default() {
        let directory = temporary_directory("quickcopy-missing-row");
        let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
        data.quickcopy_shortcut = "Alt+Q".into();
        storage.save(&data).unwrap();
        Connection::open(&storage.database_path)
            .unwrap()
            .execute("DELETE FROM settings WHERE key = 'quickcopy_shortcut'", [])
            .unwrap();
        let (_, loaded) = LibraryStorage::load_or_initialize(&directory).unwrap();
        assert_eq!(
            loaded.quickcopy_shortcut,
            crate::default_quickcopy_shortcut()
        );
        assert_eq!(loaded.shortcut, data.shortcut);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn disabled_quickcopy_shortcut_round_trips() {
        let directory = temporary_directory("quickcopy-disabled");
        let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
        data.quickcopy_shortcut = String::new();
        storage.save(&data).unwrap();
        let (_, loaded) = LibraryStorage::load_or_initialize(&directory).unwrap();
        assert_eq!(loaded.quickcopy_shortcut, "");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn legacy_json_without_quickcopy_key_gets_default() {
        let mut legacy = serde_json::to_value(AppData::default()).unwrap();
        legacy.as_object_mut().unwrap().remove("quickcopy_shortcut");
        let data: AppData = serde_json::from_value(legacy).unwrap();
        assert_eq!(data.quickcopy_shortcut, crate::default_quickcopy_shortcut());
    }

    #[test]
    fn portable_restore_keeps_or_defaults_the_quickcopy_shortcut() {
        let directory = temporary_directory("portable-quickcopy");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).unwrap();
        let (storage, current) = LibraryStorage::load_or_initialize(&directory).unwrap();
        for (stored, expected) in [
            (None, crate::default_quickcopy_shortcut().as_str()),
            (Some("Alt+Q"), "Alt+Q"),
            (Some(""), ""),
        ] {
            let mut envelope = serde_json::to_value(BackupEnvelope {
                format: BACKUP_FORMAT,
                version: BACKUP_VERSION,
                created_at: crate::now_iso(),
                data: &AppData::default(),
            })
            .unwrap();
            let fields = envelope["data"].as_object_mut().unwrap();
            match stored {
                Some(value) => {
                    fields.insert("quickcopy_shortcut".into(), value.into());
                }
                None => {
                    fields.remove("quickcopy_shortcut");
                }
            }
            let archive_path = directory.join(format!("quickcopy-{}.zip", expected.len()));
            let mut archive = ZipWriter::new(File::create(&archive_path).unwrap());
            archive
                .start_file(PORTABLE_LIBRARY_ENTRY, SimpleFileOptions::default())
                .unwrap();
            archive
                .write_all(&serde_json::to_vec(&envelope).unwrap())
                .unwrap();
            archive.finish().unwrap();

            let restored = storage
                .restore_portable(&archive_path, &current, &image_dir, false, false)
                .unwrap();
            assert_eq!(restored.data.quickcopy_shortcut, expected);
            assert_eq!(storage.reload().unwrap().quickcopy_shortcut, expected);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn batched_load_keeps_folder_prompt_tag_and_image_order() {
        let directory = temporary_directory("batched-load-order");
        let (storage, mut data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        data.folders.push(Folder {
            id: "second-folder".into(),
            name: "Second".into(),
            color: String::new(),
            prompts: vec![],
        });
        for folder_index in 0..2 {
            for prompt_index in 0..3 {
                data.folders[folder_index].prompts.push(Prompt {
                    id: format!("prompt-{folder_index}-{prompt_index}"),
                    name: format!("Prompt {prompt_index}"),
                    text: "Ordered text".into(),
                    tags: vec!["second".into(), "first".into()],
                    images: vec!["second.png".into(), "first.png".into()],
                    created_at: "2026-01-01T00:00:00Z".into(),
                    updated_at: "2026-01-01T00:00:00Z".into(),
                    favorite: false,
                });
            }
        }
        LibraryStorage::save_database_at(&storage.database_path, &data)
            .expect("save ordered library");
        assert_eq!(
            storage.reload().expect("reload ordered library").folders,
            data.folders
        );
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn rejects_oversized_import_relationships_before_replacing_data() {
        let directory = temporary_directory("oversized-import");
        let image_dir = directory.join("images");
        let (storage, original) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        let mut oversized = original.clone();
        oversized.folders[0].prompts.push(Prompt {
            id: "oversized-tags".into(),
            name: "Oversized tags".into(),
            text: "Keep this text.".into(),
            tags: vec!["tag".into(); MAX_PROMPT_TAGS + 1],
            images: vec![],
            created_at: String::new(),
            updated_at: String::new(),
            favorite: false,
        });
        assert!(LibraryStorage::validate_and_normalize_data(&mut oversized).is_err());

        let archive_path = directory.join("too-many-tags.promptlibrary.zip");
        assert!(storage
            .export_portable(&archive_path, &oversized, &image_dir)
            .is_err());
        // Construct the hostile fixture directly: the real exporter must not
        // claim to produce an archive that this version cannot restore.
        let mut archive = ZipWriter::new(File::create(&archive_path).unwrap());
        archive
            .start_file(PORTABLE_LIBRARY_ENTRY, SimpleFileOptions::default())
            .unwrap();
        archive
            .write_all(
                &serde_json::to_vec(&BackupEnvelope {
                    format: BACKUP_FORMAT,
                    version: BACKUP_VERSION,
                    created_at: crate::now_iso(),
                    data: &oversized,
                })
                .unwrap(),
            )
            .unwrap();
        archive.finish().unwrap();
        assert!(storage
            .restore_portable(&archive_path, &original, &image_dir, false, false)
            .is_err());
        assert_eq!(
            storage.reload().expect("reload original").folders,
            original.folders
        );
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn migrates_legacy_json_without_deleting_it() {
        let directory = temporary_directory("legacy");
        let mut legacy = AppData {
            theme: "light".into(),
            ..AppData::default()
        };
        legacy.folders[0].prompts.push(Prompt {
            id: "legacy-prompt".into(),
            name: "Legacy Prompt".into(),
            text: "Preserve this prompt.".into(),
            tags: vec![],
            images: vec![],
            created_at: "2025-01-02T03:04:05Z".into(),
            updated_at: String::new(),
            favorite: false,
        });
        fs::write(
            directory.join(LEGACY_FILENAME),
            serde_json::to_vec_pretty(&legacy).expect("serialize legacy data"),
        )
        .expect("write legacy data");

        let (_, loaded) =
            LibraryStorage::load_or_initialize(&directory).expect("migrate legacy data");

        assert_eq!(loaded.theme, "light");
        assert_eq!(
            loaded.folders[0].prompts[0].updated_at,
            "2025-01-02T03:04:05Z"
        );
        assert!(directory.join(LEGACY_FILENAME).exists());
        assert!(directory.join(DATABASE_FILENAME).exists());

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn refuses_invalid_legacy_json_and_preserves_the_source() {
        let directory = temporary_directory("invalid-legacy");
        let legacy_path = directory.join(LEGACY_FILENAME);
        fs::write(&legacy_path, b"not valid json").expect("write invalid legacy data");

        let result = LibraryStorage::load_or_initialize(&directory);

        assert!(result.is_err());
        assert_eq!(
            fs::read(&legacy_path).expect("read legacy data"),
            b"not valid json"
        );
        assert!(!directory.join(DATABASE_FILENAME).exists());

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn refuses_a_corrupted_database_without_overwriting_it() {
        let directory = temporary_directory("corrupt-database");
        LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        let database_path = directory.join(DATABASE_FILENAME);
        let corrupted = b"this is not a SQLite database";
        fs::write(&database_path, corrupted).expect("corrupt database");

        let result = LibraryStorage::load_or_initialize(&directory);
        assert!(result.is_err());
        assert_eq!(fs::read(&database_path).expect("read database"), corrupted);

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn refuses_a_database_with_broken_folder_relationships() {
        let directory = temporary_directory("broken-relationships");
        LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        let connection =
            Connection::open(directory.join(DATABASE_FILENAME)).expect("open database");
        connection
            .execute_batch("PRAGMA foreign_keys = OFF;")
            .expect("disable relationship enforcement for corruption test");
        connection
            .execute(
                "INSERT INTO prompts(
                    id, folder_id, name, text, created_at, updated_at, favorite, sort_order
                 ) VALUES ('orphan', 'missing-folder', 'Orphan', 'Broken relation',
                           '2030-01-02T03:00:00Z', '2030-01-02T03:00:00Z', 0, 0)",
                [],
            )
            .expect("insert broken relationship");
        drop(connection);

        let result = LibraryStorage::load_or_initialize(&directory);
        assert!(result.is_err());

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn recovers_from_the_latest_valid_automatic_backup_and_preserves_corruption() {
        let directory = temporary_directory("automatic-recovery");
        let image_dir = directory.join("images");
        let (storage, mut data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        data.folders[0].prompts.push(Prompt {
            id: "recovered-prompt".into(),
            name: "Recovered Prompt".into(),
            text: "Recover this from an automatic backup.".into(),
            tags: vec!["recovery".into()],
            images: vec![],
            created_at: "2030-01-02T03:00:00Z".into(),
            updated_at: "2030-01-02T03:00:00Z".into(),
            favorite: false,
        });
        storage
            .write_backup(&data, "2030-01-02T03:04:05Z")
            .expect("write recovery backup");
        let corrupted = b"damaged SQLite bytes";
        fs::write(directory.join(DATABASE_FILENAME), corrupted).expect("corrupt database");

        let recovered = storage
            .recover_latest_automatic_backup(&image_dir)
            .expect("recover automatic backup");
        assert_eq!(recovered.data.folders, data.folders);
        let preserved = recovered
            .preserved_database
            .expect("preserved database path");
        assert_eq!(
            fs::read(preserved).expect("read preserved database"),
            corrupted
        );
        let loaded = storage.reload().expect("load recovered database");
        assert_eq!(loaded.folders, data.folders);

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn automatic_backup_restores_an_attachment_removed_from_the_live_library() {
        let directory = temporary_directory("automatic-attachment-recovery");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, mut data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        let image = test_png();
        let filename = "remember.png";
        fs::write(image_dir.join(filename), &image).expect("save attachment");
        data.folders[0].prompts.push(Prompt {
            id: "remember-prompt".into(),
            name: "Remember".into(),
            text: "Keep this image.".into(),
            tags: vec![],
            images: vec![filename.into()],
            created_at: "2030-01-02T03:00:00Z".into(),
            updated_at: "2030-01-02T03:00:00Z".into(),
            favorite: false,
        });
        storage
            .write_backup(&data, "2030-01-02T03:04:05Z")
            .expect("write complete automatic backup");
        fs::remove_file(image_dir.join(filename)).expect("remove live attachment");
        fs::write(&storage.database_path, b"damaged database").expect("damage database");

        assert!(storage.has_recoverable_automatic_backup(&image_dir));
        let recovered = storage
            .recover_latest_automatic_backup(&image_dir)
            .expect("recover automatic backup");
        assert_eq!(recovered.data.folders, data.folders);
        assert_eq!(
            fs::read(image_dir.join(filename)).expect("read recovered image"),
            image
        );

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn old_json_backup_is_only_offered_when_its_images_are_still_valid() {
        let directory = temporary_directory("legacy-automatic-images");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, mut data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        data.folders[0].prompts.push(Prompt {
            id: "old-backup-prompt".into(),
            name: "Old backup prompt".into(),
            text: "Keep my image.".into(),
            tags: vec![],
            images: vec!["old.png".into()],
            created_at: "2030-01-02T03:00:00Z".into(),
            updated_at: "2030-01-02T03:00:00Z".into(),
            favorite: false,
        });
        fs::write(image_dir.join("old.png"), test_png()).expect("write old image");
        let old_backup = directory.join("backups/backup-2030-01-02-03.json");
        let envelope = BackupEnvelope {
            format: BACKUP_FORMAT,
            version: BACKUP_VERSION,
            created_at: "2030-01-02T03:00:00Z".into(),
            data: &data,
        };
        fs::write(
            &old_backup,
            serde_json::to_vec(&envelope).expect("serialize backup"),
        )
        .expect("write old backup");

        let (_, chosen) = storage
            .load_latest_automatic_backup(&image_dir)
            .expect("find complete old backup");
        assert_eq!(chosen, old_backup);
        fs::remove_file(image_dir.join("old.png")).expect("remove old image");
        let (_, chosen) = storage
            .load_latest_automatic_backup(&image_dir)
            .expect("fall back to complete backup");
        assert_ne!(chosen, old_backup);

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn recovery_copies_attachments_without_removing_the_originals() {
        let directory = temporary_directory("attachment-recovery-copy");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        fs::write(image_dir.join("keep.png"), b"preserve these bytes").expect("write attachment");
        let storage = LibraryStorage::for_directory(&directory);

        let preserved = storage
            .preserve_attachments_for_recovery(&image_dir)
            .expect("preserve attachments")
            .expect("preserved attachment directory");
        assert_eq!(
            fs::read(preserved.join("keep.png")).expect("read preserved attachment"),
            b"preserve these bytes"
        );
        assert_eq!(
            fs::read(image_dir.join("keep.png")).expect("read original attachment"),
            b"preserve these bytes"
        );

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn health_reports_database_size_backups_and_missing_attachments() {
        let directory = temporary_directory("library-health");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, mut data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        data.folders[0].prompts.push(Prompt {
            id: "health-prompt".into(),
            name: "Health Prompt".into(),
            text: "Check attachment health.".into(),
            tags: vec![],
            images: vec!["missing.png".into()],
            created_at: "2030-01-02T03:00:00Z".into(),
            updated_at: "2030-01-02T03:00:00Z".into(),
            favorite: false,
        });
        storage.save(&data).expect("save health data");

        let health = storage.health(&data, &image_dir).expect("check health");
        assert!(health.database_ok);
        assert!(health.database_size_bytes > 0);
        assert_eq!(health.prompt_count, 1);
        assert_eq!(health.attachment_count, 0);
        assert_eq!(health.missing_attachment_count, 1);
        assert!(health.automatic_backup_count >= 1);
        assert!(health.backup_warning.is_some());

        fs::write(image_dir.join("missing.png"), test_png()).expect("repair missing image");
        storage.save(&data).expect("save with complete attachments");
        assert!(storage
            .health(&data, &image_dir)
            .expect("check repaired library")
            .backup_warning
            .is_none());

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn health_decodes_referenced_images_and_preserves_damaged_files() {
        let directory = temporary_directory("image-health");
        let images = directory.join("images");
        fs::create_dir_all(&images).unwrap();
        let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
        data.main_background = "background.png".into();
        data.sidebar_background = "background.png".into();
        fs::write(images.join("background.png"), test_png()).unwrap();
        storage.save(&data).unwrap();
        let healthy = storage.health(&data, &images).unwrap();
        assert_eq!(healthy.attachment_count, 1, "references are deduplicated");
        assert_eq!(healthy.unusable_attachment_count, 0);
        fs::write(images.join("background.png"), b"damaged image").unwrap();
        let damaged = storage.health(&data, &images).unwrap();
        assert_eq!(damaged.attachment_count, 1);
        assert_eq!(damaged.unusable_attachment_count, 1);
        assert_eq!(damaged.missing_attachment_count, 0);
        assert_eq!(
            fs::read(images.join("background.png")).unwrap(),
            b"damaged image"
        );
        assert_eq!(storage.reload().unwrap().main_background, "background.png");
        fs::remove_file(images.join("background.png")).unwrap();
        let missing = storage.health(&data, &images).unwrap();
        assert_eq!(missing.missing_attachment_count, 1);
        assert_eq!(missing.unusable_attachment_count, 0);
        // Invalid imported names must never make the health check read outside images/.
        data.main_background = "../outside.png".into();
        data.sidebar_background.clear();
        fs::write(directory.join("outside.png"), test_png()).unwrap();
        assert_eq!(
            storage
                .health(&data, &images)
                .unwrap()
                .unusable_attachment_count,
            1
        );
        assert_eq!(fs::read(directory.join("outside.png")).unwrap(), test_png());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn health_warns_when_snapshot_files_are_unusable() {
        let directory = temporary_directory("unusable-health-backup");
        let image_dir = directory.join("images");
        let (storage, data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        for path in storage.automatic_backup_paths().expect("list backups") {
            fs::write(path, b"corrupted backup").expect("damage backup");
        }
        let health = storage
            .health(&data, &image_dir)
            .expect("check backup health");
        assert!(health.backup_warning.is_some());
        assert!(health.latest_automatic_backup.is_none());
        assert!(health.automatic_backup_count > 0);
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn creates_a_versioned_automatic_backup() {
        let directory = temporary_directory("backup");
        let (storage, data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");

        storage
            .write_backup(&data, "2030-01-02T03:04:05Z")
            .expect("write backup");

        let backup = storage
            .automatic_backup_paths()
            .expect("list automatic backups")
            .into_iter()
            .find(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("backup-2030-01-02-030405-"))
            })
            .expect("find dated automatic backup");
        let mut archive = ZipArchive::new(File::open(backup).expect("open backup"))
            .expect("read automatic backup archive");
        let mut json = Vec::new();
        archive
            .by_name(PORTABLE_LIBRARY_ENTRY)
            .expect("find library data")
            .read_to_end(&mut json)
            .expect("read library data");
        let parsed: serde_json::Value = serde_json::from_slice(&json).expect("parse backup");
        assert_eq!(parsed["format"], BACKUP_FORMAT);
        assert_eq!(parsed["version"], BACKUP_VERSION);

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn portable_backup_round_trip_includes_attachments_and_makes_a_safety_copy() {
        let directory = temporary_directory("portable-round-trip");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, mut original) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        original.folders[0].prompts.push(Prompt {
            id: "portable-prompt".into(),
            name: "Portable Prompt".into(),
            text: "Keep this prompt and its attachment.".into(),
            tags: vec!["portable".into()],
            images: vec!["evidence.png".into()],
            created_at: "2026-08-24T10:00:00Z".into(),
            updated_at: "2026-08-24T10:00:00Z".into(),
            favorite: true,
        });
        let attachment_bytes = test_png();
        fs::write(image_dir.join("evidence.png"), &attachment_bytes).expect("write attachment");
        storage.save(&original).expect("save original library");

        let portable_path = directory.join("library.promptlibrary.zip");
        let exported = storage
            .export_portable(&portable_path, &original, &image_dir)
            .expect("export portable backup");
        assert_eq!(exported.prompt_count, 1);
        assert_eq!(exported.attachment_count, 1);
        assert_eq!(exported.missing_attachment_count, 0);

        let replacement = AppData::default();
        fs::write(image_dir.join("not-in-backup.png"), b"temporary")
            .expect("write replacement attachment");
        storage
            .save(&replacement)
            .expect("save replacement library");
        let restored = storage
            .restore_portable(&portable_path, &replacement, &image_dir, false, false)
            .expect("restore portable backup");

        assert_eq!(restored.data.folders, original.folders);
        assert_eq!(
            fs::read(image_dir.join("evidence.png")).expect("read restored attachment"),
            attachment_bytes
        );
        assert!(!image_dir.join("not-in-backup.png").exists());
        let persisted = storage.reload().expect("reload restored database");
        assert_eq!(persisted.folders, original.folders);
        let safety_backups = fs::read_dir(directory.join("backups"))
            .expect("read backup folder")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("before-restore-")
            })
            .count();
        assert_eq!(safety_backups, 1);

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn portable_restore_rejects_unsafe_attachment_paths() {
        let directory = temporary_directory("portable-path-safety");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, mut data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        data.folders[0].prompts.push(Prompt {
            id: "unsafe-prompt".into(),
            name: "Unsafe Prompt".into(),
            text: "This archive must be rejected.".into(),
            tags: vec![],
            images: vec!["unsafe.png".into()],
            created_at: "2026-08-24T10:00:00Z".into(),
            updated_at: "2026-08-24T10:00:00Z".into(),
            favorite: false,
        });

        let archive_path = directory.join("unsafe.promptlibrary.zip");
        let archive_file = File::create(&archive_path).expect("create unsafe archive");
        let mut archive = ZipWriter::new(archive_file);
        let options = SimpleFileOptions::default();
        let envelope = BackupEnvelope {
            format: BACKUP_FORMAT,
            version: BACKUP_VERSION,
            created_at: crate::now_iso(),
            data: &data,
        };
        archive
            .start_file(PORTABLE_LIBRARY_ENTRY, options)
            .expect("start library entry");
        archive
            .write_all(&serde_json::to_vec(&envelope).expect("serialize library"))
            .expect("write library entry");
        archive
            .start_file("attachments/../unsafe.png", options)
            .expect("start unsafe entry");
        archive.write_all(b"unsafe").expect("write unsafe entry");
        archive.finish().expect("finish unsafe archive");

        let result = storage.restore_portable(&archive_path, &data, &image_dir, false, false);
        assert!(result.is_err());
        assert!(!directory.join("unsafe.png").exists());

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn incomplete_backup_needs_an_explicit_restore_choice() {
        let directory = temporary_directory("incomplete-restore-choice");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, current) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        let mut incomplete = current.clone();
        incomplete.folders[0].prompts.push(Prompt {
            id: "incomplete-prompt".into(),
            name: "Incomplete".into(),
            text: "The referenced image is absent.".into(),
            tags: vec![],
            images: vec!["absent.png".into()],
            created_at: "2030-01-02T03:00:00Z".into(),
            updated_at: "2030-01-02T03:00:00Z".into(),
            favorite: false,
        });
        let archive_path = directory.join("incomplete.promptlibrary.zip");
        storage
            .export_portable(&archive_path, &incomplete, &image_dir)
            .expect("write incomplete backup for test");

        let preview = storage
            .preview_portable(&archive_path)
            .expect("preview incomplete backup");
        assert_eq!(preview.missing_attachment_count, 1);
        assert!(storage
            .restore_portable(&archive_path, &current, &image_dir, false, false)
            .is_err());
        assert_eq!(
            storage.reload().expect("reload current library").folders,
            current.folders
        );
        let restored = storage
            .restore_portable(&archive_path, &current, &image_dir, false, true)
            .expect("restore after explicit incomplete choice");
        assert_eq!(restored.summary.missing_attachment_count, 1);
        assert_eq!(
            storage.reload().expect("reload restored library").folders,
            incomplete.folders
        );

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn restore_stops_if_current_library_cannot_be_backed_up_completely() {
        let directory = temporary_directory("safety-backup-failure");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, mut current) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        let incoming = current.clone();
        let archive_path = directory.join("incoming.promptlibrary.zip");
        storage
            .export_portable(&archive_path, &incoming, &image_dir)
            .expect("write complete incoming backup");
        current.folders[0].prompts.push(Prompt {
            id: "current-prompt".into(),
            name: "Current prompt".into(),
            text: "Its image has gone missing.".into(),
            tags: vec![],
            images: vec!["missing.png".into()],
            created_at: "2030-01-02T03:00:00Z".into(),
            updated_at: "2030-01-02T03:00:00Z".into(),
            favorite: false,
        });
        storage.save(&current).expect("save current library");

        assert!(storage
            .restore_portable(&archive_path, &current, &image_dir, false, false)
            .is_err());
        assert_eq!(
            storage.reload().expect("reload current library").folders,
            current.folders
        );

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn failed_startup_restore_keeps_the_damaged_database_in_place() {
        let directory = temporary_directory("failed-startup-restore");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, _) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        let damaged = b"damaged database that must remain visible to recovery";
        fs::write(&storage.database_path, damaged).expect("damage database");
        let archive_path = directory.join("invalid.promptlibrary.zip");
        fs::write(&archive_path, b"not a backup").expect("write invalid archive");

        assert!(storage
            .restore_portable(&archive_path, &AppData::default(), &image_dir, true, false)
            .is_err());
        assert_eq!(
            fs::read(&storage.database_path).expect("read database"),
            damaged
        );
        assert!(LibraryStorage::load_or_initialize(&directory).is_err());
        assert_eq!(
            fs::read(&storage.database_path).expect("read database after restart"),
            damaged
        );

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn successful_startup_restore_preserves_the_damaged_database() {
        let directory = temporary_directory("successful-startup-restore");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, mut desired) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        desired.folders[0].name = "Restored prompts".into();
        let archive_path = directory.join("valid.promptlibrary.zip");
        storage
            .export_portable(&archive_path, &desired, &image_dir)
            .expect("create valid backup");
        let damaged = b"damaged database to preserve";
        fs::write(&storage.database_path, damaged).expect("damage database");

        let restored = storage
            .restore_portable(&archive_path, &AppData::default(), &image_dir, true, false)
            .expect("restore from startup recovery");
        assert_eq!(restored.data.folders, desired.folders);
        assert_eq!(
            storage.reload().expect("reload restored database").folders,
            desired.folders
        );
        let preserved = fs::read_dir(directory.join("recovery"))
            .expect("read recovery directory")
            .filter_map(Result::ok)
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("library-preserved-")
            })
            .expect("find preserved database");
        assert_eq!(
            fs::read(preserved.path()).expect("read preserved database"),
            damaged
        );

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn failed_startup_restore_commit_puts_the_damaged_database_back() {
        let directory = temporary_directory("failed-startup-commit");
        let image_dir = directory.join("missing-parent").join("images");
        let (storage, desired) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        let archive_path = directory.join("valid.promptlibrary.zip");
        storage
            .export_portable(&archive_path, &desired, &image_dir)
            .expect("create valid backup without attachments");
        let damaged = b"damaged database to put back after failed commit";
        fs::write(&storage.database_path, damaged).expect("damage database");

        assert!(storage
            .restore_portable(&archive_path, &AppData::default(), &image_dir, true, false)
            .is_err());
        assert_eq!(
            fs::read(&storage.database_path).expect("read database"),
            damaged
        );
        assert!(LibraryStorage::load_or_initialize(&directory).is_err());
        assert_eq!(
            fs::read(&storage.database_path).expect("read database after restart"),
            damaged
        );

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn interrupted_recovery_does_not_initialize_an_empty_library() {
        let directory = temporary_directory("interrupted-recovery");
        let (storage, _) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
        let preserved = storage
            .preserve_database_for_recovery()
            .expect("preserve database")
            .expect("preserved database path");
        assert!(!storage.database_path.exists());

        let error = LibraryStorage::load_or_initialize(&directory)
            .expect_err("interrupted recovery must open the recovery screen");
        assert!(error.to_string().contains("No empty library was created"));
        assert!(!storage.database_path.exists());
        assert!(preserved.exists());

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn interrupted_portable_restore_rolls_back_at_every_commit_boundary() {
        for step in 0..=5 {
            let directory = temporary_directory(&format!("restore-crash-{step}"));
            let image_dir = directory.join("images");
            fs::create_dir_all(&image_dir).expect("create image directory");
            let (storage, mut original) =
                LibraryStorage::load_or_initialize(&directory).expect("initialize storage");
            original.folders[0].name = "Original library".into();
            storage.save(&original).expect("save original library");
            fs::write(image_dir.join("old.png"), b"old image").expect("save old image");

            let mut replacement = original.clone();
            replacement.folders[0].name = "Replacement library".into();
            let id = uuid::Uuid::new_v4().to_string();
            let stage = directory.join(format!(".restore-stage-{id}"));
            let stage_images = stage.join("images");
            fs::create_dir_all(&stage_images).expect("create stage images");
            fs::write(stage_images.join("new.png"), b"new image").expect("save new image");
            let stage_database = stage.join(DATABASE_FILENAME);
            LibraryStorage::save_database_at(&stage_database, &replacement)
                .expect("prepare replacement database");
            let journal = RestoreJournal {
                id: id.clone(),
                had_database: true,
                had_images: true,
                recovering_startup: true,
            };
            storage
                .write_restore_journal(&journal)
                .expect("write restore journal");
            let old_database = directory.join(format!(".library-before-restore-{id}.sqlite3"));
            let old_images = directory.join(format!(".images-before-restore-{id}"));
            let preserved_database = directory
                .join("recovery")
                .join(format!("library-preserved-restore-{id}.sqlite3"));

            if step >= 1 {
                fs::rename(&storage.database_path, &old_database).expect("move old database");
            }
            if step >= 2 {
                fs::rename(&image_dir, &old_images).expect("move old images");
            }
            if step >= 3 {
                fs::rename(&stage_database, &storage.database_path).expect("install new database");
            }
            if step >= 4 {
                fs::rename(&stage_images, &image_dir).expect("install new images");
            }
            if step >= 5 {
                fs::create_dir_all(directory.join("recovery")).expect("create recovery directory");
                fs::rename(&old_database, &preserved_database).expect("preserve old database");
            }

            let (_, loaded) = LibraryStorage::load_or_initialize(&directory)
                .expect("rollback interrupted restore on restart");
            assert_eq!(loaded.folders, original.folders, "commit step {step}");
            assert_eq!(
                fs::read(image_dir.join("old.png")).expect("read old image"),
                b"old image",
                "commit step {step}"
            );
            assert!(!image_dir.join("new.png").exists(), "commit step {step}");
            assert!(!directory.join(RESTORE_JOURNAL_FILENAME).exists());

            fs::remove_dir_all(directory).expect("remove test directory");
        }
    }

    #[test]
    fn portable_restore_rejects_markup_in_identifiers_colors_and_attachment_names() {
        let directory = temporary_directory("portable-markup-safety");
        let image_dir = directory.join("images");
        fs::create_dir_all(&image_dir).expect("create image directory");
        let (storage, data) =
            LibraryStorage::load_or_initialize(&directory).expect("initialize storage");

        // Every value below is interpolated into an HTML attribute by the renderer.
        // A quote in any of them terminates the attribute and injects markup into a
        // webview that exposes the full Tauri IPC surface.
        let folder_id_payload = "f\" onmouseover=\"alert(1)";
        let prompt_id_payload = "p\" onmouseover=\"alert(1)";
        let attachment_payload = "x\" onerror=\"alert(1)\" data-x=\".png";

        // Structural values cannot be repaired, so a hostile one fails the restore.
        for (label, hostile) in [
            ("folder id", {
                let mut hostile = data.clone();
                hostile.folders[0].id = folder_id_payload.into();
                hostile
            }),
            ("prompt id", {
                let mut hostile = data.clone();
                hostile.folders[0].prompts.push(Prompt {
                    id: prompt_id_payload.into(),
                    name: "Markup Prompt".into(),
                    text: "This archive must be rejected.".into(),
                    tags: vec![],
                    images: vec![],
                    created_at: "2026-08-24T10:00:00Z".into(),
                    updated_at: "2026-08-24T10:00:00Z".into(),
                    favorite: false,
                });
                hostile
            }),
            ("attachment name", {
                let mut hostile = data.clone();
                hostile.folders[0].prompts.push(Prompt {
                    id: "markup-prompt".into(),
                    name: "Markup Prompt".into(),
                    text: "This archive must be rejected.".into(),
                    tags: vec![],
                    images: vec![attachment_payload.into()],
                    created_at: "2026-08-24T10:00:00Z".into(),
                    updated_at: "2026-08-24T10:00:00Z".into(),
                    favorite: false,
                });
                hostile
            }),
        ] {
            let archive_path = directory.join(format!("markup-{}.zip", label.replace(' ', "-")));
            let archive_file = File::create(&archive_path).expect("create markup archive");
            let mut archive = ZipWriter::new(archive_file);
            let options = SimpleFileOptions::default();
            let envelope = BackupEnvelope {
                format: BACKUP_FORMAT,
                version: BACKUP_VERSION,
                created_at: crate::now_iso(),
                data: &hostile,
            };
            archive
                .start_file(PORTABLE_LIBRARY_ENTRY, options)
                .expect("start library entry");
            archive
                .write_all(&serde_json::to_vec(&envelope).expect("serialize library"))
                .expect("write library entry");
            if label == "attachment name" {
                archive
                    .start_file(format!("attachments/{attachment_payload}"), options)
                    .expect("start markup attachment");
                archive.write_all(&test_png()).expect("write attachment");
            }
            archive.finish().expect("finish markup archive");

            assert!(
                storage
                    .restore_portable(&archive_path, &data, &image_dir, false, false)
                    .is_err(),
                "restore accepted markup in {label}"
            );
        }

        // Cosmetic values are repaired instead, so decoration never costs a library.
        let mut cosmetic = data.clone();
        cosmetic.folders[0].color = "red\" onmouseover=\"alert(1)".into();
        cosmetic.accent_color = "blue\" onmouseover=\"alert(1)".into();
        cosmetic.main_background = "bg\" onerror=\"alert(1)\" data-x=\".png".into();
        LibraryStorage::validate_and_normalize_data(&mut cosmetic)
            .expect("normalize cosmetic data");
        assert_eq!(cosmetic.folders[0].color, "");
        assert_eq!(cosmetic.accent_color, crate::default_accent_color());
        assert_eq!(cosmetic.main_background, "");

        // A legacy library whose attachments predate content addressing still has to
        // survive validation, because this decides whether a backup can be recovered.
        let mut legacy = data.clone();
        legacy.folders[0].prompts.push(Prompt {
            id: "legacy-prompt".into(),
            name: "Legacy Prompt".into(),
            text: "Migrated from data.json.".into(),
            tags: vec![],
            images: vec!["my-holiday-photo.png".into()],
            created_at: "2026-08-24T10:00:00Z".into(),
            updated_at: "2026-08-24T10:00:00Z".into(),
            favorite: false,
        });
        LibraryStorage::validate_and_normalize_data(&mut legacy)
            .expect("legacy attachment names must remain valid");

        fs::remove_dir_all(directory).expect("remove test directory");
    }
}

#[cfg(test)]
mod crash_tests;

#[cfg(test)]
mod performance_tests;

#[cfg(test)]
mod schema_tests;

#[cfg(test)]
mod compatibility_tests;
