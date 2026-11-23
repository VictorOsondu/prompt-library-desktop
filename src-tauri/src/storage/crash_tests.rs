//! Execute the real persistence path in an isolated test process, terminate
//! without Rust destructors, then launch storage again against those files.
use super::*;
use crate::fault_injection::{self, Action};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const RESTORE_POINTS: &[&str] = &[
    "restore.journal",
    "restore.old-database",
    "restore.old-images",
    "restore.new-database",
    "restore.new-images",
    "restore.preserved",
    "restore.before-commit",
    "restore.committed",
];

fn directory() -> PathBuf {
    let path = std::env::temp_dir().join(format!("readiness-crash-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(path.join("images")).unwrap();
    path
}
fn png(pixel: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(std::io::Cursor::new(&mut bytes), 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[pixel, 20, 30, 255])
        .unwrap();
    bytes
}
fn library(label: &str, filename: &str) -> AppData {
    let mut data = AppData::default();
    data.folders[0].name = label.into();
    data.folders[0].prompts.push(Prompt {
        id: "fixture-prompt".into(),
        name: label.into(),
        text: format!("Keep {label}"),
        tags: vec!["fixture".into()],
        images: vec![filename.into()],
        created_at: "2026-11-09T12:00:00Z".into(),
        updated_at: "2026-11-09T12:00:00Z".into(),
        favorite: true,
    });
    data
}
fn prepare(path: &Path) -> (LibraryStorage, AppData, AppData) {
    let (storage, _) = LibraryStorage::load_or_initialize(path).unwrap();
    let old = library("Original", "old.png");
    let new = library("Incoming", "new.png");
    fs::write(path.join("images/old.png"), png(10)).unwrap();
    storage.save(&old).unwrap();
    let incoming = path.join("incoming-images");
    fs::create_dir_all(&incoming).unwrap();
    fs::write(incoming.join("new.png"), png(200)).unwrap();
    storage
        .export_portable(&path.join("incoming.zip"), &new, &incoming)
        .unwrap();
    (storage, old, new)
}
fn crash(path: &Path, operation: &str, point: &str) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "storage::crash_tests::persistence_crash_child",
            "--ignored",
            "--nocapture",
        ])
        .env("PROMPT_LIBRARY_TEST_DIRECTORY", path)
        .env("PROMPT_LIBRARY_TEST_OPERATION", operation)
        .env("PROMPT_LIBRARY_TEST_POINT", point)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let output = child.wait_with_output().unwrap();
            panic!(
                "Timed out at {operation}/{point}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(86),
        "checkpoint not reached: {operation}/{point}: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
fn preserved_bytes(path: &Path, original: &[u8]) -> bool {
    fs::read_dir(path.join("recovery"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("library-preserved-")
                && fs::read(entry.path()).is_ok_and(|bytes| bytes == original)
        })
}

#[test]
#[ignore = "subprocess fixture; invoked only by persistence crash matrix"]
fn persistence_crash_child() {
    let path = PathBuf::from(
        std::env::var_os("PROMPT_LIBRARY_TEST_DIRECTORY").expect("isolated fixture directory"),
    );
    assert!(path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("readiness-crash-"));
    let operation = std::env::var("PROMPT_LIBRARY_TEST_OPERATION").unwrap();
    let point = std::env::var("PROMPT_LIBRARY_TEST_POINT").unwrap();
    let storage = LibraryStorage::for_directory(&path);
    if operation == "migration" {
        fault_injection::scoped(&[&point], Action::Exit, || {
            LibraryStorage::load_or_initialize(&path)
        })
        .unwrap();
    } else {
        let current = if operation == "startup-restore" {
            AppData::default()
        } else {
            storage.reload().unwrap()
        };
        fault_injection::scoped(&[&point], Action::Exit, || match operation.as_str() {
            "restore" | "startup-restore" => storage
                .restore_portable(
                    &path.join("incoming.zip"),
                    &current,
                    &path.join("images"),
                    operation == "startup-restore",
                    false,
                )
                .map(|_| ()),
            "reset" => {
                storage.backup_before_clear(&current, &path.join("images"))?;
                storage.preserve_attachments_for_recovery(&path.join("images"))?;
                storage.start_fresh_for_recovery().map(|_| ())
            }
            "retention" => {
                let entry = storage
                    .recovery_inventory()?
                    .entries
                    .into_iter()
                    .find(|entry| entry.name == "library-preserved-retention.sqlite3")
                    .unwrap();
                let review = storage.review_retained_removal(&entry)?;
                storage.remove_retained_copy(review).map(|_| ())
            }
            "save" => storage.save(&library("Changed", "old.png")),
            _ => panic!("unknown fixture operation"),
        })
        .unwrap();
    }
    panic!("checkpoint was not reached: {operation}/{point}");
}

#[test]
fn subprocess_restore_crashes_recover_a_complete_old_or_new_library() {
    for startup in [false, true] {
        for point in RESTORE_POINTS {
            let path = directory();
            let (storage, old, new) = prepare(&path);
            if startup {
                fs::write(&storage.database_path, b"damaged database fixture").unwrap();
            }
            let original_bytes = fs::read(&storage.database_path).unwrap();
            crash(
                &path,
                if startup {
                    "startup-restore"
                } else {
                    "restore"
                },
                point,
            );
            let loaded = LibraryStorage::load_or_initialize(&path);
            if *point == "restore.committed" {
                let (_, data) = loaded.unwrap();
                assert_eq!(data.folders, new.folders, "{startup}/{point}");
                assert_eq!(fs::read(path.join("images/new.png")).unwrap(), png(200));
                assert!(!path.join("images/old.png").exists());
                if startup {
                    assert!(preserved_bytes(&path, &original_bytes));
                }
            } else {
                if startup {
                    assert!(
                        loaded.is_err(),
                        "corrupt original must require recovery: {point}"
                    );
                    assert_eq!(fs::read(&storage.database_path).unwrap(), original_bytes);
                } else {
                    assert_eq!(loaded.unwrap().1.folders, old.folders, "{point}");
                }
                assert_eq!(fs::read(path.join("images/old.png")).unwrap(), png(10));
                assert!(!path.join("images/new.png").exists());
            }
            fs::remove_dir_all(path).unwrap();
        }
    }
}

#[test]
fn subprocess_reset_and_migration_crashes_preserve_originals() {
    for operation in ["reset", "migration"] {
        let points: &[&str] = if operation == "reset" {
            &[
                "recovery.preserved",
                "database.staged",
                "database.installed",
                "recovery.verified",
            ]
        } else {
            &[
                "save.after-delete",
                "save.before-commit",
                "database.staged",
                "database.installed",
            ]
        };
        for point in points {
            let path = directory();
            let (storage, old, _) = prepare(&path);
            let database_bytes = fs::read(&storage.database_path).unwrap();
            let legacy = serde_json::to_vec(&old).unwrap();
            if operation == "migration" {
                // A genuine first SQLite migration has no SQLite-era snapshots.
                // Missing-database recovery with retained backups has separate tests.
                fs::remove_dir_all(&storage.backup_dir).unwrap();
                fs::remove_file(&storage.database_path).unwrap();
                fs::write(&storage.legacy_path, &legacy).unwrap();
            }
            crash(&path, operation, point);
            let loaded = LibraryStorage::load_or_initialize(&path);
            if operation == "migration" {
                assert_eq!(loaded.unwrap().1.folders, old.folders, "{point}");
                assert_eq!(fs::read(&storage.legacy_path).unwrap(), legacy);
            } else {
                if let Ok((_, data)) = loaded {
                    assert_eq!(data.folders, AppData::default().folders);
                }
                assert!(preserved_bytes(&path, &database_bytes), "{point}");
                let recovery = fs::read_dir(path.join("recovery")).unwrap();
                assert!(recovery
                    .filter_map(Result::ok)
                    .any(|entry| fs::read(entry.path().join("old.png"))
                        .is_ok_and(|bytes| bytes == png(10))));
            }
            assert_eq!(fs::read(path.join("images/old.png")).unwrap(), png(10));
            fs::remove_dir_all(path).unwrap();
        }
    }
}

#[test]
fn subprocess_sqlite_transaction_crashes_roll_back_deleted_rows() {
    for point in ["save.after-delete", "save.before-commit"] {
        let path = directory();
        let (_, old, _) = prepare(&path);
        crash(&path, "save", point);
        let (_, loaded) = LibraryStorage::load_or_initialize(&path).unwrap();
        assert_eq!(loaded.folders, old.folders, "{point}");
        assert_eq!(fs::read(path.join("images/old.png")).unwrap(), png(10));
        fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn injected_restore_and_reset_failures_roll_back_without_losing_bytes() {
    for point in &RESTORE_POINTS[..RESTORE_POINTS.len() - 1] {
        let path = directory();
        let (storage, old, _) = prepare(&path);
        let original = fs::read(&storage.database_path).unwrap();
        assert!(
            fault_injection::scoped(&[point], Action::Error, || storage.restore_portable(
                &path.join("incoming.zip"),
                &old,
                &path.join("images"),
                false,
                false
            ))
            .is_err()
        );
        assert_eq!(storage.reload().unwrap().folders, old.folders, "{point}");
        assert_eq!(
            fs::read(&storage.database_path).unwrap(),
            original,
            "{point}"
        );
        assert_eq!(fs::read(path.join("images/old.png")).unwrap(), png(10));
        fs::remove_dir_all(path).unwrap();
    }
    for point in [
        "recovery.preserved",
        "database.staged",
        "database.installed",
        "recovery.verified",
    ] {
        let path = directory();
        let (storage, old, _) = prepare(&path);
        let original = fs::read(&storage.database_path).unwrap();
        assert!(fault_injection::scoped(&[point], Action::Error, || storage
            .start_fresh_for_recovery())
        .is_err());
        assert_eq!(storage.reload().unwrap().folders, old.folders, "{point}");
        assert_eq!(
            fs::read(&storage.database_path).unwrap(),
            original,
            "{point}"
        );
        fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn failed_rollback_keeps_journal_and_originals_until_restart_reconciliation() {
    let path = directory();
    let (storage, old, _) = prepare(&path);
    let original = fs::read(&storage.database_path).unwrap();
    let result = fault_injection::scoped(
        &["restore.new-images", "restore.rollback"],
        Action::Error,
        || {
            storage.restore_portable(
                &path.join("incoming.zip"),
                &old,
                &path.join("images"),
                false,
                false,
            )
        },
    );
    assert!(result.is_err());
    assert!(path.join(RESTORE_JOURNAL_FILENAME).exists());
    assert!(storage.reload().is_err());
    let (_, loaded) = LibraryStorage::load_or_initialize(&path).unwrap();
    assert_eq!(loaded.folders, old.folders);
    assert_eq!(fs::read(&storage.database_path).unwrap(), original);
    assert_eq!(fs::read(path.join("images/old.png")).unwrap(), png(10));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn attachment_preservation_failures_leave_originals_and_no_partial_recovery_copy() {
    for point in ["preserve.attachment-synced", "preserve.attachments-staged"] {
        let path = directory();
        let (storage, old, _) = prepare(&path);
        let original = fs::read(&storage.database_path).unwrap();
        assert!(fault_injection::scoped(&[point], Action::Error, || storage
            .preserve_attachments_for_recovery(&path.join("images")))
        .is_err());
        assert_eq!(storage.reload().unwrap().folders, old.folders);
        assert_eq!(fs::read(&storage.database_path).unwrap(), original);
        assert_eq!(fs::read(path.join("images/old.png")).unwrap(), png(10));
        assert_eq!(fs::read_dir(path.join("recovery")).unwrap().count(), 0);
        fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn unexpected_attachment_entries_stop_replacement_without_discarding_originals() {
    for linked in [false, true] {
        #[cfg(not(unix))]
        if linked {
            continue;
        }
        let path = directory();
        let (storage, old, _) = prepare(&path);
        let original = fs::read(&storage.database_path).unwrap();
        if linked {
            #[cfg(unix)]
            std::os::unix::fs::symlink(
                path.join("incoming.zip"),
                path.join("images/unexpected-link"),
            )
            .unwrap();
        } else {
            fs::create_dir_all(path.join("images/unexpected-folder")).unwrap();
            fs::write(
                path.join("images/unexpected-folder/keep.txt"),
                b"preserve me",
            )
            .unwrap();
        }
        assert!(storage
            .preserve_attachments_for_recovery(&path.join("images"))
            .is_err());
        assert_eq!(storage.reload().unwrap().folders, old.folders);
        assert_eq!(fs::read(&storage.database_path).unwrap(), original);
        assert_eq!(fs::read(path.join("images/old.png")).unwrap(), png(10));
        if !linked {
            assert_eq!(
                fs::read(path.join("images/unexpected-folder/keep.txt")).unwrap(),
                b"preserve me"
            );
        }
        fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn recovery_copies_read_only_images_using_a_writable_destination_handle() {
    let path = directory();
    let (storage, old, _) = prepare(&path);
    let image = path.join("images/old.png");
    let original_permissions = fs::metadata(&image).unwrap().permissions();
    let mut read_only = original_permissions.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&image, read_only).unwrap();
    let copy = storage
        .preserve_attachments_for_recovery(&path.join("images"))
        .unwrap()
        .unwrap();
    fs::set_permissions(&image, original_permissions).unwrap();
    assert_eq!(fs::read(copy.join("old.png")).unwrap(), png(10));
    assert_eq!(fs::read(image).unwrap(), png(10));
    assert_eq!(storage.reload().unwrap().folders, old.folders);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn subprocess_retention_interruption_keeps_recovery_material_discoverable() {
    for point in ["retention.before-move", "retention.after-move"] {
        let path = directory();
        let (storage, old, _) = prepare(&path);
        storage
            .backup_before_clear(&old, &path.join("images"))
            .unwrap();
        let raw = path.join("recovery/library-preserved-retention.sqlite3");
        fs::copy(path.join(DATABASE_FILENAME), &raw).unwrap();
        let original = fs::read(&raw).unwrap();
        crash(&path, "retention", point);
        let (restarted, current) = LibraryStorage::load_or_initialize(&path).unwrap();
        assert_eq!(current.folders, old.folders);
        let inventory = restarted.recovery_inventory().unwrap();
        let copy = inventory
            .entries
            .into_iter()
            .find(|entry| entry.kind == recovery_inventory::CopyKind::Database)
            .unwrap();
        assert_eq!(
            copy.origin,
            if point == "retention.after-move" {
                "Interrupted removal"
            } else {
                "Preserved database"
            }
        );
        // The raw bytes survive process exit and a normal storage restart.
        let preserved = fs::read_dir(path.join("recovery"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|entry| entry.extension().is_some_and(|ext| ext == "sqlite3"))
            .unwrap();
        assert_eq!(fs::read(preserved).unwrap(), original);
        let review = restarted.review_retained_removal(&copy).unwrap();
        restarted.remove_retained_copy(review).unwrap();
        assert!(restarted
            .recovery_inventory()
            .unwrap()
            .entries
            .iter()
            .any(|entry| entry.kind == recovery_inventory::CopyKind::Portable && entry.can_remove));
        fs::remove_dir_all(path).unwrap();
    }
}
