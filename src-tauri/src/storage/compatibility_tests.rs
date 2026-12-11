use super::*;
use crate::fault_injection::{self, Action};

const INDEPENDENT_OLD_SQLITE: &[u8] = include_bytes!("fixtures/sqlite-pre-3.54-schema1.sqlite3");

#[test]
fn bundled_sqlite_is_patched_and_reads_and_writes_an_independent_older_database() {
    assert!(rusqlite::version_number() >= 3_054_000);
    let old_writer = u32::from_be_bytes(INDEPENDENT_OLD_SQLITE[96..100].try_into().unwrap());
    assert!(
        old_writer < 3_054_000,
        "Fixture must come from an older engine"
    );
    let directory = std::env::temp_dir().join(format!("sqlite-upgrade-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(directory.join("images")).unwrap();
    fs::write(directory.join(DATABASE_FILENAME), INDEPENDENT_OLD_SQLITE).unwrap();
    fs::write(directory.join("data.json"), b"preserved legacy source").unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(1, 1)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    fs::write(directory.join("images/legacy.png"), png.get_ref()).unwrap();

    let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
    assert_eq!(data.folders.len(), 1);
    assert_eq!(data.folders[0].name, "Fixture folder");
    let prompt = &data.folders[0].prompts[0];
    assert_eq!(prompt.name, "Original fixture");
    assert_eq!(prompt.text, "Explain {{topic}} with an example.");
    assert_eq!(prompt.tags, ["fixture", "compatibility"]);
    assert_eq!(prompt.images, ["legacy.png"]);
    assert!(prompt.favorite);
    assert_eq!(prompt.created_at, "2026-11-09T12:00:00Z");
    assert_eq!(prompt.updated_at, "2026-11-09T13:00:00Z");
    assert_eq!(data.theme, "light");
    assert_eq!(data.shortcut, "Ctrl+Shift+P");
    // Written before quick copy existed: the missing row means the default.
    assert_eq!(data.quickcopy_shortcut, crate::default_quickcopy_shortcut());
    assert_eq!(data.surface_opacity, 0.42);
    data.folders[0].prompts[0].name = "Saved using patched engine".into();
    storage.save(&data).unwrap();
    assert_eq!(storage.reload().unwrap().folders, data.folders);
    assert!(!storage.has_backup_warning());
    assert_eq!(
        fs::read(directory.join("images/legacy.png")).unwrap(),
        *png.get_ref()
    );
    assert_eq!(
        fs::read(directory.join("data.json")).unwrap(),
        b"preserved legacy source"
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn failed_migration_of_independent_old_sqlite_preserves_database_and_legacy_bytes() {
    let directory =
        std::env::temp_dir().join(format!("sqlite-upgrade-failure-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&directory).unwrap();
    let database = directory.join(DATABASE_FILENAME);
    fs::write(&database, INDEPENDENT_OLD_SQLITE).unwrap();
    fs::write(directory.join("data.json"), b"preserved legacy source").unwrap();
    assert!(
        fault_injection::scoped(&["schema.before-commit"], Action::Error, || {
            LibraryStorage::load_or_initialize(&directory)
        })
        .is_err()
    );
    assert_eq!(fs::read(&database).unwrap(), INDEPENDENT_OLD_SQLITE);
    assert_eq!(
        fs::read(directory.join("data.json")).unwrap(),
        b"preserved legacy source"
    );
    let (storage, data) = LibraryStorage::load_or_initialize(&directory).unwrap();
    assert_eq!(data.folders[0].prompts[0].name, "Original fixture");
    storage.check_integrity(true).unwrap();
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn independent_format_one_zip_restores_and_truncated_input_preserves_the_library() {
    let original = include_bytes!("fixtures/portable-v1-independent.zip");
    let directory = std::env::temp_dir().join(format!("zip-upgrade-{}", uuid::Uuid::new_v4()));
    let (storage, current) = LibraryStorage::load_or_initialize(&directory).unwrap();
    let archive = directory.join("independent.zip");
    fs::write(&archive, original).unwrap();
    let preview = storage.preview_portable(&archive).unwrap();
    assert_eq!(preview.prompt_count, 1);
    assert_eq!(preview.attachment_count, 1);
    assert_eq!(preview.missing_attachment_count, 0);
    let images = directory.join("images");
    let restored = storage
        .restore_portable(&archive, &current, &images, false, false)
        .unwrap();
    assert_eq!(
        restored.data.folders[0].prompts[0].name,
        "Independent portable fixture"
    );
    assert_eq!(
        restored.data.folders[0].prompts[0].tags,
        ["fixture", "compatibility"]
    );
    assert_eq!(restored.data.folders[0].prompts[0].images, ["legacy.png"]);
    assert_eq!(restored.data.theme, "light");
    assert_eq!(
        restored.data.quickcopy_shortcut,
        crate::default_quickcopy_shortcut()
    );
    let before_database = fs::read(&storage.database_path).unwrap();
    let before_image = fs::read(images.join("legacy.png")).unwrap();
    let truncated = directory.join("truncated.zip");
    fs::write(&truncated, &original[..original.len() / 2]).unwrap();
    assert!(storage
        .restore_portable(&truncated, &restored.data, &images, false, false)
        .is_err());
    assert_eq!(fs::read(&storage.database_path).unwrap(), before_database);
    assert_eq!(fs::read(images.join("legacy.png")).unwrap(), before_image);
    assert_eq!(storage.reload().unwrap().folders, restored.data.folders);
    fs::remove_dir_all(directory).unwrap();
}
