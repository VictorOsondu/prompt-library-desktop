//! App-owned retained copies. Paths stay in backend memory; every use rechecks
//! the directory boundary and the reviewed content before destructive work.
use super::*;
use crate::backup_selection::BackupSelection;
use sha2::{Digest, Sha256};
use std::time::UNIX_EPOCH;

const MAX_INVENTORY_ENTRIES: usize = 4096;
const MAX_IMAGE_ENTRIES: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyKind {
    Portable,
    Legacy,
    Database,
    Images,
}

#[derive(Clone, Serialize)]
pub struct RetainedCopy {
    pub id: String,
    pub name: String,
    pub origin: String,
    pub kind: CopyKind,
    pub size_bytes: u64,
    pub modified_seconds: Option<u64>,
    pub can_remove: bool,
    #[serde(skip)]
    path: PathBuf,
    #[serde(skip)]
    stamp: Vec<(String, u64, u128)>,
}

#[derive(Serialize)]
pub struct RecoveryInventory {
    pub entries: Vec<RetainedCopy>,
    pub known_size_bytes: u64,
    pub unrecognized_entries: usize,
}

pub struct RemovalReview {
    pub entry: RetainedCopy,
    digest: [u8; 32],
}

fn classify(name: &str, in_backups: bool) -> Option<(CopyKind, &'static str)> {
    if !valid_filename(name) {
        return None;
    }
    if let Some(original) = name.strip_prefix(".removal-pending-").and_then(|s| {
        let (id, rest) = s.split_at_checked(36)?;
        uuid::Uuid::parse_str(id).ok()?;
        rest.strip_prefix('-')
    }) {
        if !original.starts_with(".removal-pending-") && !original.starts_with("backup-") {
            return classify(original, in_backups).map(|(kind, _)| (kind, "Interrupted removal"));
        }
        return None;
    }
    if in_backups {
        if name.starts_with("before-clear-missing-") {
            if name.ends_with(AUTOMATIC_BACKUP_SUFFIX) {
                return Some((CopyKind::Portable, "Kept before starting fresh"));
            }
            if name.ends_with(".json") {
                return Some((CopyKind::Legacy, "Kept before starting fresh"));
            }
        }
        if name.starts_with("backup-") {
            if name.ends_with(AUTOMATIC_BACKUP_SUFFIX) {
                return Some((CopyKind::Portable, "Automatic backup"));
            }
            if name.ends_with(".json") {
                return Some((CopyKind::Legacy, "Older automatic backup"));
            }
        }
        // Existing releases keep these non-rotating snapshots in backups/.
        if name.starts_with("before-restore-") && name.ends_with(AUTOMATIC_BACKUP_SUFFIX) {
            return Some((CopyKind::Portable, "Before restoring"));
        }
        return None;
    }
    for (prefix, label) in [
        ("before-clear-", "Before clearing"),
        ("before-restore-", "Before restoring"),
        ("converted-", "Prepared recovery backup"),
        ("kept-", "Saved recovery copy"),
    ] {
        if name.starts_with(prefix) && name.ends_with(AUTOMATIC_BACKUP_SUFFIX) {
            return Some((CopyKind::Portable, label));
        }
    }
    if name.starts_with("library-preserved-") && name.ends_with(".sqlite3") {
        return Some((CopyKind::Database, "Preserved database"));
    }
    if name.starts_with("attachments-preserved-") {
        return Some((CopyKind::Images, "Preserved images"));
    }
    None
}

// A missing database plus existing app-owned material is recovery, not first run.
// Fail incomplete scans and ignore only harmless operating-system metadata.
pub(super) fn has_material(path: &Path) -> Result<bool, StorageError> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
        Ok(metadata) if !metadata.file_type().is_dir() => return Ok(true),
        Ok(_) => {}
    }
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if !matches!(
            entry.file_name().to_str(),
            Some(".DS_Store" | "Thumbs.db" | "desktop.ini")
        ) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn checked_directory(path: &Path) -> Result<(), StorageError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_dir() {
        return Err(StorageError::new("A retained-copy folder is a link or is not a folder. Nothing was removed. Keep the files and contact support"));
    }
    Ok(())
}

fn stamp(path: &Path, kind: CopyKind) -> Result<Vec<(String, u64, u128)>, StorageError> {
    let metadata = fs::symlink_metadata(path)?;
    let mut files = Vec::new();
    if kind == CopyKind::Images {
        checked_directory(path)?;
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if files.len() >= MAX_IMAGE_ENTRIES {
                return Err(StorageError::new(
                    "There are too many retained image files to check safely. Nothing was removed",
                ));
            }
            let name = entry.file_name().into_string().map_err(|_| {
                StorageError::new("A retained image name could not be checked. Nothing was removed")
            })?;
            if !valid_filename(&name) {
                return Err(StorageError::new(
                    "A retained image name is unsafe. Nothing was removed",
                ));
            }
            let metadata = fs::symlink_metadata(entry.path())?;
            if !metadata.file_type().is_file() {
                return Err(StorageError::new(
                    "Retained images contain a folder or link. Nothing was removed",
                ));
            }
            files.push((
                name,
                metadata.len(),
                metadata
                    .modified()?
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos(),
            ));
        }
    } else {
        if !metadata.file_type().is_file() {
            return Err(StorageError::new(
                "A retained copy is a folder or link. Nothing was removed",
            ));
        }
        files.push((
            String::new(),
            metadata.len(),
            metadata
                .modified()?
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
        ));
    }
    files.sort();
    Ok(files)
}

impl LibraryStorage {
    fn inventory_root(&self) -> Result<&Path, StorageError> {
        self.database_path
            .parent()
            .ok_or_else(|| StorageError::new("The library folder could not be located"))
    }

    fn check_copy(&self, entry: &RetainedCopy) -> Result<(), StorageError> {
        let root = self.inventory_root()?;
        if entry.path == self.legacy_path
            && entry.kind == CopyKind::Legacy
            && !entry.can_remove
            && entry.name == LEGACY_FILENAME
        {
            checked_directory(root)?;
            if stamp(&entry.path, entry.kind)? != entry.stamp {
                return Err(StorageError::new(
                    "The original source changed. Refresh the retained copies before continuing",
                ));
            }
            return Ok(());
        }
        let parent = entry
            .path
            .parent()
            .ok_or_else(|| StorageError::new("Refresh the retained copies before continuing"))?;
        if parent != root.join("backups") && parent != root.join("recovery") {
            return Err(StorageError::new("This is not an app-owned retained copy"));
        }
        checked_directory(parent)?;
        let (kind, _) = classify(&entry.name, parent == root.join("backups"))
            .ok_or_else(|| StorageError::new("This retained copy is not recognized"))?;
        if kind != entry.kind
            || entry.path.file_name().and_then(|s| s.to_str()) != Some(&entry.name)
            || stamp(&entry.path, entry.kind)? != entry.stamp
        {
            return Err(StorageError::new("The retained copy changed. Refresh the list and review it again. Nothing was removed"));
        }
        Ok(())
    }

    pub fn recovery_inventory(&self) -> Result<RecoveryInventory, StorageError> {
        let root = self.inventory_root()?;
        let mut entries = Vec::new();
        let mut known_size_bytes = 0_u64;
        let mut unrecognized_entries = 0;
        let mut scanned = 0;
        for (folder, automatic) in [("backups", true), ("recovery", false)] {
            let directory = root.join(folder);
            match fs::symlink_metadata(&directory) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
                Ok(_) => checked_directory(&directory)?,
            }
            for entry in fs::read_dir(&directory)? {
                let entry = entry?;
                scanned += 1;
                if scanned > MAX_INVENTORY_ENTRIES {
                    return Err(StorageError::new("There are too many retained copies to list safely. No files were changed. Keep the files and contact support"));
                }
                let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                    unrecognized_entries += 1;
                    continue;
                };
                let Some((kind, origin)) = classify(&name, automatic) else {
                    unrecognized_entries += 1;
                    continue;
                };
                // Fail rather than provide retention controls based on a partial scan.
                let stamp = stamp(&entry.path(), kind)?;
                let size_bytes = stamp
                    .iter()
                    .try_fold(0_u64, |sum, (_, size, _)| sum.checked_add(*size))
                    .ok_or_else(|| {
                        StorageError::new("Retained-copy sizes could not be counted safely")
                    })?;
                known_size_bytes = known_size_bytes.checked_add(size_bytes).ok_or_else(|| {
                    StorageError::new("Retained-copy sizes could not be counted safely")
                })?;
                let modified_seconds = fs::symlink_metadata(entry.path())?
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map(|time| time.as_secs());
                let can_remove = !automatic || !name.starts_with("backup-");
                entries.push(RetainedCopy {
                    id: uuid::Uuid::new_v4().to_string(),
                    name,
                    origin: origin.into(),
                    kind,
                    size_bytes,
                    modified_seconds,
                    can_remove,
                    path: entry.path(),
                    stamp,
                });
            }
        }
        match fs::symlink_metadata(&self.legacy_path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
            Ok(metadata) if metadata.file_type().is_file() => {
                let size_bytes = metadata.len();
                known_size_bytes = known_size_bytes.checked_add(size_bytes).ok_or_else(|| {
                    StorageError::new("Retained-copy sizes could not be counted safely")
                })?;
                entries.push(RetainedCopy {
                    id: uuid::Uuid::new_v4().to_string(),
                    name: LEGACY_FILENAME.into(),
                    origin: "Original migration source".into(),
                    kind: CopyKind::Legacy,
                    size_bytes,
                    modified_seconds: metadata
                        .modified()
                        .ok()
                        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                        .map(|time| time.as_secs()),
                    can_remove: false,
                    path: self.legacy_path.clone(),
                    stamp: stamp(&self.legacy_path, CopyKind::Legacy)?,
                });
            }
            Ok(_) => {
                unrecognized_entries += 1;
            }
        }
        entries.sort_by(|a, b| {
            b.modified_seconds
                .cmp(&a.modified_seconds)
                .then(a.name.cmp(&b.name))
        });
        Ok(RecoveryInventory {
            entries,
            known_size_bytes,
            unrecognized_entries,
        })
    }

    /// Raw originals are read only through a private copy. Image source choice is
    /// explicit: timestamp proximity is never treated as proof of association.
    pub fn prepare_retained_restore(
        &self,
        entry: &RetainedCopy,
        images: Option<&RetainedCopy>,
        use_live_images: bool,
    ) -> Result<(BackupSelection, PortableBackupSummary), StorageError> {
        self.check_copy(entry)?;
        let root = self.inventory_root()?;
        if entry.kind == CopyKind::Images {
            return Err(StorageError::new(
                "Choose a preserved database first, then select these images",
            ));
        }
        if entry.kind == CopyKind::Portable {
            let selection =
                BackupSelection::capture(&entry.path, root).map_err(StorageError::new)?;
            let mut summary = self.preview_portable(selection.path())?;
            self.check_copy(entry)?;
            summary.path = entry.name.clone();
            return Ok((selection, summary));
        }
        let image_dir = match (images, use_live_images) {
            (Some(images), false) if images.kind == CopyKind::Images => {
                self.check_copy(images)?;
                images.path.clone()
            }
            (None, true) => {
                let path = root.join("images");
                checked_directory(&path)?;
                path
            }
            _ => {
                return Err(StorageError::new(
                    "Choose which images belong to this preserved library before preparing it",
                ))
            }
        };
        let mut data = match entry.kind {
            CopyKind::Legacy => {
                let copy =
                    BackupSelection::capture_with_limit(&entry.path, root, MAX_LIBRARY_JSON_BYTES)
                        .map_err(StorageError::new)?;
                if entry.path == self.legacy_path {
                    Self::read_legacy_data_from(copy.path())?
                } else {
                    let bytes = crate::bounded_io::read_file(copy.path(), MAX_LIBRARY_JSON_BYTES)?;
                    let envelope: OwnedBackupEnvelope = serde_json::from_slice(&bytes)?;
                    if envelope.version != BACKUP_VERSION || envelope.format != BACKUP_FORMAT {
                        return Err(StorageError::new("This older backup format is not supported. The original was left unchanged"));
                    }
                    envelope.data
                }
            }
            CopyKind::Database => {
                if entry.size_bytes > MAX_PORTABLE_BACKUP_BYTES {
                    return Err(StorageError::new("This preserved database is too large to check safely. The original was left unchanged"));
                }
                let copy =
                    BackupSelection::capture(&entry.path, root).map_err(StorageError::new)?;
                let copied_storage = LibraryStorage {
                    database_path: copy.path().into(),
                    legacy_path: root.join(".unused-legacy"),
                    backup_dir: root.join(".unused-backups"),
                };
                // Bound row cardinality before collecting SQL rows into memory.
                let connection = LibraryStorage::open_database(copy.path())?;
                super::schema_validation::validate(&connection)?;
                #[cfg(test)]
                crate::fault_injection::checkpoint("recovery.before-row-count")?;
                for (table, limit) in [
                    ("folders", MAX_IMPORTED_FOLDERS),
                    ("prompts", MAX_IMPORTED_PROMPTS),
                    ("prompt_tags", MAX_IMPORTED_PROMPTS * MAX_PROMPT_TAGS),
                    ("prompt_images", MAX_IMPORTED_PROMPTS * MAX_PROMPT_IMAGES),
                ] {
                    let row_bound = i64::try_from(limit + 1).map_err(|error| {
                        StorageError::context("The preserved-library row limit is invalid", error)
                    })?;
                    let count: i64 = connection.query_row(
                        &format!("SELECT COUNT(*) FROM (SELECT 1 FROM {table} LIMIT ?1)"),
                        params![row_bound],
                        |row| row.get(0),
                    )?;
                    let count = usize::try_from(count).map_err(|_| {
                        StorageError::new("The preserved library contains an invalid row count. The original was left unchanged")
                    })?;
                    if count > limit {
                        return Err(StorageError::new("This preserved library exceeds the supported limits. The original was left unchanged"));
                    }
                }
                drop(connection);
                copied_storage.load_database()?
            }
            _ => unreachable!(),
        };
        Self::validate_and_normalize_data(&mut data)?;
        self.check_copy(entry)?;
        if let Some(images) = images {
            self.check_copy(images)?;
        }
        // A prepared conversion is retained even if the user cancels replacement.
        let destination = root.join("recovery").join(format!(
            "converted-{}-{}.promptlibrary.zip",
            Self::backup_timestamp(&crate::now_iso()),
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(destination.parent().unwrap())?;
        checked_directory(destination.parent().unwrap())?;
        self.export_portable(&destination, &data, &image_dir)?;
        let selection = BackupSelection::capture(&destination, root).map_err(StorageError::new)?;
        let mut summary = self.preview_portable(selection.path())?;
        summary.path = entry.name.clone();
        Ok((selection, summary))
    }

    pub fn review_retained_removal(
        &self,
        entry: &RetainedCopy,
    ) -> Result<RemovalReview, StorageError> {
        self.check_removal_allowed(entry)?;
        Ok(RemovalReview {
            entry: entry.clone(),
            digest: content_digest(&entry.path, entry.kind)?,
        })
    }

    fn check_removal_allowed(&self, entry: &RetainedCopy) -> Result<(), StorageError> {
        self.check_copy(entry)?;
        if !entry.can_remove {
            return Err(StorageError::new("Automatic backups rotate on their own. Only separately retained recovery copies can be removed here"));
        }
        match fs::symlink_metadata(self.inventory_root()?.join(RESTORE_JOURNAL_FILENAME)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
            Ok(_) => return Err(StorageError::new("Finish recovery from the interrupted restore before removing retained copies")),
            Err(_) => return Err(StorageError::new("The restore status could not be checked. No copies were removed. Keep the files and try again or contact support")),
        }
        // Keep a complete independent recovery source outside automatic rotation.
        let inventory = self.recovery_inventory()?;
        for other in inventory.entries {
            if other.path != entry.path && other.can_remove && other.kind == CopyKind::Portable {
                self.check_copy(&other)?;
                if let Ok(selection) = BackupSelection::capture(&other.path, self.inventory_root()?)
                {
                    if self
                        .preview_portable(selection.path())
                        .is_ok_and(|summary| summary.missing_attachment_count == 0)
                        && selection.verify().is_ok()
                    {
                        return Ok(());
                    }
                }
            }
        }
        Err(StorageError::new("Keep at least one complete recovery backup outside automatic rotation. Prepare or keep another complete safety copy before removing this one"))
    }

    pub fn remove_retained_copy(&self, review: RemovalReview) -> Result<u64, StorageError> {
        self.check_removal_allowed(&review.entry)?;
        if content_digest(&review.entry.path, review.entry.kind)? != review.digest {
            return Err(StorageError::new("The retained copy changed after review. Nothing was removed. Refresh and review it again"));
        }
        #[cfg(test)]
        crate::fault_injection::checkpoint("retention.before-move")?;
        let parent = review.entry.path.parent().unwrap();
        let original_name = review
            .entry
            .name
            .strip_prefix(".removal-pending-")
            .and_then(|s| s.get(37..))
            .unwrap_or(&review.entry.name);
        let quarantine = parent.join(format!(
            ".removal-pending-{}-{original_name}",
            uuid::Uuid::new_v4()
        ));
        fs::rename(&review.entry.path, &quarantine)?;
        let verified = (|| -> Result<(), StorageError> {
            Self::sync_directory(parent)?;
            #[cfg(test)]
            crate::fault_injection::checkpoint("retention.after-move")?;
            if content_digest(&quarantine, review.entry.kind)? != review.digest {
                return Err(StorageError::new(
                    "The retained copy changed during removal",
                ));
            }
            Ok(())
        })();
        if let Err(error) = verified {
            return match fs::rename(&quarantine, &review.entry.path) { Ok(()) => Err(error), Err(_) => Err(StorageError::new("Removal stopped. The copy is preserved as an interrupted removal; refresh the retained-copy list")) };
        }
        #[cfg(test)]
        let remove_ready = crate::fault_injection::checkpoint("retention.before-delete");
        #[cfg(not(test))]
        let remove_ready: std::io::Result<()> = Ok(());
        let removed = remove_ready.and_then(|()| {
            if review.entry.kind == CopyKind::Images {
                fs::remove_dir_all(&quarantine)
            } else {
                fs::remove_file(&quarantine)
            }
        });
        removed.map_err(|_| StorageError::new("Removal did not finish. Remaining files are preserved as an interrupted removal; refresh the list before retrying"))?;
        Self::sync_directory(parent).map_err(|_| StorageError::new("The copy was removed, but the folder could not be synced. Your current library and other copies were kept. Refresh the list before continuing"))?;
        Ok(review.entry.size_bytes)
    }
}

fn content_digest(path: &Path, kind: CopyKind) -> Result<[u8; 32], StorageError> {
    let before = stamp(path, kind)?;
    let mut hash = Sha256::new();
    let mut total = 0_u64;
    for (name, size, _) in &before {
        total = total
            .checked_add(*size)
            .ok_or_else(|| StorageError::new("The retained copy is too large to check safely"))?;
        if total > MAX_PORTABLE_BACKUP_BYTES {
            return Err(StorageError::new("This retained copy is too large to check safely (maximum 512 MB). Nothing was removed"));
        }
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name.as_bytes());
        hash.update(size.to_le_bytes());
        let source = if kind == CopyKind::Images {
            path.join(name)
        } else {
            path.into()
        };
        let mut file = File::open(source)?.take(size + 1);
        let mut read = 0_u64;
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            read += count as u64;
            if read > *size {
                return Err(StorageError::new("The retained copy changed during review"));
            }
            hash.update(&buffer[..count]);
        }
        if read != *size {
            return Err(StorageError::new("The retained copy changed during review"));
        }
    }
    if stamp(path, kind)? != before {
        return Err(StorageError::new("The retained copy changed during review"));
    }
    Ok(hash.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault_injection::{self, Action};

    fn fixture() -> (PathBuf, LibraryStorage, AppData) {
        let root = std::env::temp_dir().join(format!("retained-copies-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("images")).unwrap();
        let (storage, data) = LibraryStorage::load_or_initialize(&root).unwrap();
        (root, storage, data)
    }
    fn safety(storage: &LibraryStorage, data: &AppData) -> PathBuf {
        storage
            .backup_before_clear(data, &storage.inventory_root().unwrap().join("images"))
            .unwrap()
    }
    fn find(storage: &LibraryStorage, name: &str) -> RetainedCopy {
        storage
            .recovery_inventory()
            .unwrap()
            .entries
            .into_iter()
            .find(|entry| entry.name == name)
            .unwrap()
    }
    fn database(root: &Path) -> PathBuf {
        let path = root.join("recovery/library-preserved-fixture.sqlite3");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(root.join(DATABASE_FILENAME), &path).unwrap();
        path
    }

    #[test]
    fn inventory_counts_owned_files_without_touching_unknown_or_live_files() {
        let (root, storage, data) = fixture();
        let archive = safety(&storage, &data);
        let raw = database(&root);
        let images = root.join("recovery/attachments-preserved-fixture");
        fs::create_dir(&images).unwrap();
        fs::write(images.join("keep.png"), b"forensic bytes").unwrap();
        fs::write(root.join("recovery/user-note.txt"), b"unknown bytes").unwrap();
        let inventory = storage.recovery_inventory().unwrap();
        assert_eq!(inventory.unrecognized_entries, 1);
        assert_eq!(
            inventory
                .entries
                .iter()
                .filter(|entry| entry.can_remove)
                .count(),
            3
        );
        assert_eq!(
            inventory.known_size_bytes,
            inventory
                .entries
                .iter()
                .map(|entry| entry.size_bytes)
                .sum::<u64>()
        );
        let public = serde_json::to_string(&inventory).unwrap();
        assert!(!public.contains(&root.to_string_lossy().to_string()));
        assert!(!public.contains("stamp"));
        assert!(archive.exists() && raw.exists() && root.join(DATABASE_FILENAME).exists());
        assert_eq!(
            fs::read(images.join("keep.png")).unwrap(),
            b"forensic bytes"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn original_migration_source_can_be_prepared_but_never_removed() {
        let (root, storage, mut data) = fixture();
        data.folders[0].name = "Original library".into();
        let original = serde_json::to_vec(&data).unwrap();
        fs::write(&storage.legacy_path, &original).unwrap();
        let entry = find(&storage, LEGACY_FILENAME);
        assert_eq!(entry.origin, "Original migration source");
        assert!(!entry.can_remove);
        let (selection, summary) = storage
            .prepare_retained_restore(&entry, None, true)
            .unwrap();
        assert_eq!(summary.folder_count, 1);
        storage.preview_portable(selection.path()).unwrap();
        assert_eq!(fs::read(&storage.legacy_path).unwrap(), original);
        drop(selection);
        // A changed source invalidates the reviewed entry instead of restoring
        // a different library from the same filename.
        fs::write(&storage.legacy_path, b"{}").unwrap();
        assert!(storage
            .prepare_retained_restore(&entry, None, true)
            .is_err());
        assert_eq!(fs::read(&storage.legacy_path).unwrap(), b"{}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn selected_portable_copy_uses_existing_preview_and_preserves_source_on_restore_failure() {
        let (root, storage, data) = fixture();
        let archive = safety(&storage, &data);
        let original = fs::read(&archive).unwrap();
        let entry = find(&storage, archive.file_name().unwrap().to_str().unwrap());
        let (selection, summary) = storage
            .prepare_retained_restore(&entry, None, false)
            .unwrap();
        assert_eq!(summary.folder_count, 1);
        assert_eq!(summary.missing_attachment_count, 0);
        storage
            .restore_portable(selection.path(), &data, &root.join("images"), false, false)
            .unwrap();
        assert_eq!(fs::read(&archive).unwrap(), original);
        let broken = root.join("recovery/before-clear-broken.promptlibrary.zip");
        fs::write(&broken, b"bad archive").unwrap();
        let entry = find(&storage, broken.file_name().unwrap().to_str().unwrap());
        let live = fs::read(root.join(DATABASE_FILENAME)).unwrap();
        assert!(storage
            .prepare_retained_restore(&entry, None, false)
            .is_err());
        assert_eq!(fs::read(&broken).unwrap(), b"bad archive");
        assert_eq!(fs::read(root.join(DATABASE_FILENAME)).unwrap(), live);
        drop(selection);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unsupported_raw_schema_is_rejected_before_row_counts_and_preserves_both_libraries() {
        let (root, storage, _) = fixture();
        let raw = database(&root);
        let external = Connection::open(&raw).unwrap();
        external.execute_batch("DROP TABLE prompt_tags; CREATE VIEW prompt_tags AS WITH RECURSIVE x(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM x) SELECT 'p' AS prompt_id, 'tag' AS tag, n AS sort_order FROM x").unwrap();
        drop(external);
        let before_raw = fs::read(&raw).unwrap();
        let before_live = fs::read(root.join(DATABASE_FILENAME)).unwrap();
        let entry = find(&storage, raw.file_name().unwrap().to_str().unwrap());
        // If the schema check is removed, this hook fails before a regression
        // could run a costly/infinite query and hang the test suite.
        let error = fault_injection::scoped(&["recovery.before-row-count"], Action::Error, || {
            storage.prepare_retained_restore(&entry, None, true)
        })
        .err()
        .unwrap();
        assert!(error.to_string().contains("structure"));
        assert_eq!(fs::read(&raw).unwrap(), before_raw);
        assert_eq!(fs::read(root.join(DATABASE_FILENAME)).unwrap(), before_live);
        assert!(storage.reload().is_ok());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn raw_database_conversion_requires_explicit_image_choice_and_never_edits_original() {
        let (root, storage, data) = fixture();
        let raw = database(&root);
        let bytes = fs::read(&raw).unwrap();
        let entry = find(&storage, raw.file_name().unwrap().to_str().unwrap());
        assert!(storage
            .prepare_retained_restore(&entry, None, false)
            .is_err());
        let (selection, summary) = storage
            .prepare_retained_restore(&entry, None, true)
            .unwrap();
        assert_eq!(summary.prompt_count, 0);
        assert_eq!(fs::read(&raw).unwrap(), bytes);
        assert!(selection
            .source()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("converted-"));
        storage
            .restore_portable(selection.path(), &data, &root.join("images"), false, false)
            .unwrap();
        assert_eq!(fs::read(&raw).unwrap(), bytes);
        drop(selection);
        fs::write(&raw, b"damaged database").unwrap();
        let entry = find(&storage, raw.file_name().unwrap().to_str().unwrap());
        assert!(storage
            .prepare_retained_restore(&entry, None, true)
            .is_err());
        assert_eq!(fs::read(&raw).unwrap(), b"damaged database");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_conversion_validates_envelope_and_preserves_originals() {
        let (root, storage, data) = fixture();
        let path = root.join("backups/backup-older.json");
        fs::write(
            &path,
            serde_json::to_vec(&BackupEnvelope {
                format: BACKUP_FORMAT,
                version: BACKUP_VERSION,
                created_at: crate::now_iso(),
                data: &data,
            })
            .unwrap(),
        )
        .unwrap();
        let original = fs::read(&path).unwrap();
        let entry = find(&storage, "backup-older.json");
        let (selection, summary) = storage
            .prepare_retained_restore(&entry, None, true)
            .unwrap();
        assert_eq!(summary.folder_count, 1);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!entry.can_remove);
        drop(selection);
        fs::write(&path, b"{}").unwrap();
        let entry = find(&storage, "backup-older.json");
        assert!(storage
            .prepare_retained_restore(&entry, None, true)
            .is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn removal_keeps_last_independent_complete_source_and_requires_unchanged_review() {
        let (root, storage, data) = fixture();
        let first = safety(&storage, &data);
        let entry = find(&storage, first.file_name().unwrap().to_str().unwrap());
        assert!(
            storage.review_retained_removal(&entry).is_err(),
            "rotating automatic copies are not independent retained safety copies"
        );
        let second = safety(&storage, &data);
        let review = storage.review_retained_removal(&entry).unwrap();
        fs::write(&first, b"changed after review").unwrap();
        assert!(storage.remove_retained_copy(review).is_err());
        assert_eq!(fs::read(&first).unwrap(), b"changed after review");
        let entry = find(&storage, first.file_name().unwrap().to_str().unwrap());
        let review = storage.review_retained_removal(&entry).unwrap();
        let size = fs::metadata(&first).unwrap().len();
        assert_eq!(storage.remove_retained_copy(review).unwrap(), size);
        assert!(!first.exists());
        let entry = find(&storage, second.file_name().unwrap().to_str().unwrap());
        assert!(storage.review_retained_removal(&entry).is_err());
        assert!(second.exists() && root.join(DATABASE_FILENAME).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn removal_failure_and_interrupted_removal_preserve_reviewed_files() {
        let (root, storage, data) = fixture();
        safety(&storage, &data);
        let raw = database(&root);
        let original = fs::read(&raw).unwrap();
        for checkpoint in ["retention.before-move", "retention.after-move"] {
            let entry = find(&storage, raw.file_name().unwrap().to_str().unwrap());
            let review = storage.review_retained_removal(&entry).unwrap();
            assert!(
                fault_injection::scoped(&[checkpoint], Action::Error, || storage
                    .remove_retained_copy(review))
                .is_err()
            );
            assert_eq!(fs::read(&raw).unwrap(), original);
        }
        let pending = root.join("recovery").join(format!(
            ".removal-pending-{}-{}",
            uuid::Uuid::new_v4(),
            raw.file_name().unwrap().to_str().unwrap()
        ));
        fs::rename(&raw, &pending).unwrap();
        let entry = find(&storage, pending.file_name().unwrap().to_str().unwrap());
        assert_eq!(entry.origin, "Interrupted removal");
        let review = storage.review_retained_removal(&entry).unwrap();
        storage.remove_retained_copy(review).unwrap();
        assert!(!pending.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn image_removal_preserves_live_images_and_failed_complete_scan_disables_actions() {
        let (root, storage, data) = fixture();
        safety(&storage, &data);
        let images = root.join("recovery/attachments-preserved-fixture");
        fs::create_dir(&images).unwrap();
        fs::write(images.join("keep.png"), b"saved copy").unwrap();
        fs::write(root.join("images/keep.png"), b"live image").unwrap();
        let entry = find(&storage, "attachments-preserved-fixture");
        let review = storage.review_retained_removal(&entry).unwrap();
        storage.remove_retained_copy(review).unwrap();
        assert_eq!(
            fs::read(root.join("images/keep.png")).unwrap(),
            b"live image"
        );
        fs::create_dir_all(images.join("unexpected-folder")).unwrap();
        assert!(storage.recovery_inventory().is_err());
        assert!(images.join("unexpected-folder").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pending_restore_and_missing_independent_backup_block_removal() {
        let (root, storage, data) = fixture();
        let other = safety(&storage, &data);
        let raw = database(&root);
        let entry = find(&storage, raw.file_name().unwrap().to_str().unwrap());
        let review = storage.review_retained_removal(&entry).unwrap();
        fs::remove_file(other).unwrap();
        assert!(storage.remove_retained_copy(review).is_err());
        assert!(raw.exists());
        safety(&storage, &data);
        fs::write(root.join(RESTORE_JOURNAL_FILENAME), b"pending").unwrap();
        assert!(storage.review_retained_removal(&entry).is_err());
        assert!(raw.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_directory_substitution_and_unsafe_paths_cannot_reach_other_files() {
        let (root, storage, data) = fixture();
        safety(&storage, &data);
        let raw = database(&root);
        let entry = find(&storage, raw.file_name().unwrap().to_str().unwrap());
        let other = root.join("other.sqlite3");
        fs::write(&other, b"outside bytes").unwrap();
        fs::remove_file(&raw).unwrap();
        std::os::unix::fs::symlink(&other, &raw).unwrap();
        assert!(storage.review_retained_removal(&entry).is_err());
        assert!(storage.recovery_inventory().is_err());
        assert_eq!(fs::read(&other).unwrap(), b"outside bytes");
        fs::remove_file(&raw).unwrap();
        fs::rename(root.join("recovery"), root.join("recovery-original")).unwrap();
        std::os::unix::fs::symlink(root.join("recovery-original"), root.join("recovery")).unwrap();
        assert!(storage.recovery_inventory().is_err());
        assert_eq!(fs::read(&other).unwrap(), b"outside bytes");
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod preservation_edges {
    use super::*;
    use crate::fault_injection::{self, Action};

    #[test]
    fn preserved_images_are_explicit_and_damaged_live_files_are_reported_missing() {
        let root = std::env::temp_dir().join(format!("retained-pairing-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("images")).unwrap();
        let (storage, mut data) = LibraryStorage::load_or_initialize(&root).unwrap();
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(1, 1)
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        let png = encoded.into_inner();
        let stored = crate::attachments::AttachmentStore::new(root.join("images"))
            .unwrap()
            .store(&png)
            .unwrap();
        let filename = stored.filename;
        data.main_background = filename.clone();
        storage.save(&data).unwrap();
        fs::create_dir_all(root.join("recovery/attachments-preserved-pairing")).unwrap();
        fs::write(
            root.join("recovery/attachments-preserved-pairing")
                .join(&filename),
            &png,
        )
        .unwrap();
        let raw = root.join("recovery/library-preserved-pairing.sqlite3");
        fs::copy(root.join(DATABASE_FILENAME), &raw).unwrap();
        let original = fs::read(&raw).unwrap();
        let inventory = storage.recovery_inventory().unwrap();
        let database = inventory
            .entries
            .iter()
            .find(|entry| entry.kind == CopyKind::Database)
            .unwrap();
        let images = inventory
            .entries
            .iter()
            .find(|entry| entry.kind == CopyKind::Images)
            .unwrap();
        fs::write(root.join("images").join(&filename), b"damaged live file").unwrap();
        let (incomplete, summary) = storage
            .prepare_retained_restore(database, None, true)
            .unwrap();
        assert_eq!(
            summary.missing_attachment_count, 1,
            "damaged source bytes are omitted and require incomplete-restore confirmation"
        );
        assert_eq!(summary.attachment_count, 0);
        drop(incomplete);
        let (selection, summary) = storage
            .prepare_retained_restore(database, Some(images), false)
            .unwrap();
        assert_eq!(summary.attachment_count, 1);
        assert_eq!(summary.missing_attachment_count, 0);
        assert_eq!(
            fs::read(root.join("images").join(&filename)).unwrap(),
            b"damaged live file"
        );
        assert_eq!(fs::read(&raw).unwrap(), original);
        drop(selection);
        fs::remove_file(root.join("images").join(&filename)).unwrap();
        let (selection, summary) = storage
            .prepare_retained_restore(database, None, true)
            .unwrap();
        assert_eq!(
            summary.missing_attachment_count, 1,
            "missing images must reach explicit incomplete restore confirmation"
        );
        drop(selection);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_delete_keeps_visible_interrupted_material_and_incomplete_backups_do_not_satisfy_guard(
    ) {
        let root = std::env::temp_dir().join(format!("retained-delete-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("images")).unwrap();
        let (storage, data) = LibraryStorage::load_or_initialize(&root).unwrap();
        fs::create_dir_all(root.join("recovery")).unwrap();
        let raw = root.join("recovery/library-preserved-delete.sqlite3");
        fs::copy(root.join(DATABASE_FILENAME), &raw).unwrap();
        let original = fs::read(&raw).unwrap();
        let mut incomplete = data.clone();
        incomplete.main_background = format!("{}.png", "a".repeat(64));
        storage
            .export_portable(
                &root.join("recovery/before-clear-incomplete.promptlibrary.zip"),
                &incomplete,
                &root.join("images"),
            )
            .unwrap();
        let entry = storage
            .recovery_inventory()
            .unwrap()
            .entries
            .into_iter()
            .find(|entry| entry.kind == CopyKind::Database)
            .unwrap();
        assert!(storage.review_retained_removal(&entry).is_err());
        storage
            .backup_before_clear(&data, &root.join("images"))
            .unwrap();
        let review = storage.review_retained_removal(&entry).unwrap();
        assert!(
            fault_injection::scoped(&["retention.before-delete"], Action::Error, || storage
                .remove_retained_copy(review))
            .is_err()
        );
        let pending = storage
            .recovery_inventory()
            .unwrap()
            .entries
            .into_iter()
            .find(|entry| entry.origin == "Interrupted removal")
            .unwrap();
        assert_eq!(fs::read(&pending.path).unwrap(), original);
        let review = storage.review_retained_removal(&pending).unwrap();
        storage.remove_retained_copy(review).unwrap();
        assert!(root.join(DATABASE_FILENAME).exists());
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod kept_copy_tests {
    use super::*;

    #[test]
    fn kept_current_copy_is_complete_independent_of_rotation_and_failure_preserves_live_data() {
        let root = std::env::temp_dir().join(format!("retained-kept-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("images")).unwrap();
        let (storage, mut data) = LibraryStorage::load_or_initialize(&root).unwrap();
        let kept = storage
            .keep_recovery_copy(&data, &root.join("images"))
            .unwrap();
        assert_eq!(
            storage
                .preview_portable(&kept)
                .unwrap()
                .missing_attachment_count,
            0
        );
        let inventory = storage.recovery_inventory().unwrap();
        assert!(inventory
            .entries
            .iter()
            .any(|entry| entry.origin == "Saved recovery copy" && entry.can_remove));
        for _ in 0..12 {
            storage.save(&data).unwrap();
        }
        assert!(kept.exists());
        assert_eq!(
            storage
                .recovery_inventory()
                .unwrap()
                .entries
                .iter()
                .filter(|entry| !entry.can_remove)
                .count(),
            10
        );
        let before = fs::read(root.join(DATABASE_FILENAME)).unwrap();
        data.main_background = format!("{}.png", "a".repeat(64));
        assert!(storage
            .keep_recovery_copy(&data, &root.join("images"))
            .is_err());
        assert_eq!(fs::read(root.join(DATABASE_FILENAME)).unwrap(), before);
        assert!(kept.exists());
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod inventory_limit_tests {
    use super::*;

    #[test]
    fn incomplete_over_limit_inventory_is_rejected_without_changing_any_files() {
        let root = std::env::temp_dir().join(format!("retained-limit-{}", uuid::Uuid::new_v4()));
        let (storage, _) = LibraryStorage::load_or_initialize(&root).unwrap();
        fs::create_dir_all(root.join("recovery")).unwrap();
        // Initialization creates one automatic snapshot.
        for index in 0..MAX_INVENTORY_ENTRIES - 1 {
            fs::write(
                root.join("recovery").join(format!("unknown-{index}.txt")),
                b"keep",
            )
            .unwrap();
        }
        assert_eq!(
            storage.recovery_inventory().unwrap().unrecognized_entries,
            MAX_INVENTORY_ENTRIES - 1
        );
        fs::write(root.join("recovery/one-too-many.txt"), b"preserve overflow").unwrap();
        assert!(storage.recovery_inventory().is_err());
        assert_eq!(
            fs::read(root.join("recovery/one-too-many.txt")).unwrap(),
            b"preserve overflow"
        );
        assert!(root.join(DATABASE_FILENAME).exists());
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod before_restore_location_tests {
    use super::*;
    use crate::fault_injection::{self, Action};

    #[test]
    fn actual_before_restore_copies_are_discoverable_non_rotating_and_safely_removable() {
        let root =
            std::env::temp_dir().join(format!("retained-before-restore-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("images")).unwrap();
        let (storage, data) = LibraryStorage::load_or_initialize(&root).unwrap();
        let kept = storage
            .keep_recovery_copy(&data, &root.join("images"))
            .unwrap();
        storage
            .restore_portable(&kept, &data, &root.join("images"), false, false)
            .unwrap();
        let entry = storage
            .recovery_inventory()
            .unwrap()
            .entries
            .into_iter()
            .find(|entry| entry.origin == "Before restoring")
            .unwrap();
        assert_eq!(entry.path.parent().unwrap(), root.join("backups"));
        assert!(entry.can_remove);
        for _ in 0..12 {
            storage.save(&data).unwrap();
        }
        assert!(
            entry.path.exists(),
            "automatic rotation must not remove a before-restore copy"
        );
        let (selection, summary) = storage
            .prepare_retained_restore(&entry, None, false)
            .unwrap();
        assert_eq!(summary.missing_attachment_count, 0);
        drop(selection);
        let review = storage.review_retained_removal(&entry).unwrap();
        assert!(
            fault_injection::scoped(&["retention.before-delete"], Action::Error, || storage
                .remove_retained_copy(review))
            .is_err()
        );
        let pending = storage
            .recovery_inventory()
            .unwrap()
            .entries
            .into_iter()
            .find(|entry| entry.origin == "Interrupted removal")
            .unwrap();
        assert_eq!(pending.path.parent().unwrap(), root.join("backups"));
        assert!(pending.can_remove);
        let review = storage.review_retained_removal(&pending).unwrap();
        storage.remove_retained_copy(review).unwrap();
        assert!(kept.exists());
        assert!(storage
            .recovery_inventory()
            .unwrap()
            .entries
            .iter()
            .filter(|entry| entry.origin == "Automatic backup")
            .all(|entry| !entry.can_remove));
        fs::remove_dir_all(root).unwrap();
    }
}
