use super::*;
use crate::fault_injection::{self, Action};

fn version_one_fixture() -> (PathBuf, LibraryStorage, AppData) {
    let directory =
        std::env::temp_dir().join(format!("prompt-library-schema-{}", uuid::Uuid::new_v4()));
    let (storage, mut data) = LibraryStorage::load_or_initialize(&directory).unwrap();
    data.folders[0].prompts.push(Prompt {
        id: "kept".into(),
        name: "Preserve this prompt".into(),
        text: "Original text".into(),
        tags: vec!["original".into()],
        images: vec!["legacy.png".into()],
        favorite: true,
        created_at: "2026-11-09T12:00:00Z".into(),
        updated_at: "2026-11-09T12:00:00Z".into(),
    });
    storage.save(&data).unwrap();
    let connection = LibraryStorage::open_database(&storage.database_path).unwrap();
    connection
        .execute_batch(
            "DROP INDEX idx_prompts_folder_id; DELETE FROM schema_migrations WHERE version = 2",
        )
        .unwrap();
    drop(connection);
    (directory, storage, data)
}

#[test]
fn folder_index_migration_is_versioned_idempotent_and_preserves_all_library_fields() {
    let (directory, storage, data) = version_one_fixture();
    fs::write(directory.join("data.json"), b"legacy recovery source").unwrap();
    for _ in 0..2 {
        let loaded = storage.load_database().unwrap();
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&data).unwrap()
        );
    }
    let connection = LibraryStorage::open_database(&storage.database_path).unwrap();
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 2",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    let plan: String = connection
        .query_row(
            "EXPLAIN QUERY PLAN SELECT id FROM prompts WHERE folder_id = 'default'",
            [],
            |row| row.get(3),
        )
        .unwrap();
    assert!(plan.contains("idx_prompts_folder_id"), "{plan}");
    assert_eq!(
        fs::read(directory.join("data.json")).unwrap(),
        b"legacy recovery source"
    );
    drop(connection);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn failed_index_migration_rolls_back_schema_and_original_database_bytes() {
    let (directory, storage, data) = version_one_fixture();
    let original = fs::read(&storage.database_path).unwrap();
    assert!(
        fault_injection::scoped(&["schema.before-commit"], Action::Error, || storage
            .load_database())
        .is_err()
    );
    assert_eq!(fs::read(&storage.database_path).unwrap(), original);
    let connection = Connection::open_with_flags(
        &storage.database_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM schema_migrations WHERE version = 2",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'idx_prompts_folder_id'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
    drop(connection);
    assert_eq!(storage.reload().unwrap().folders, data.folders);
    fs::remove_dir_all(directory).unwrap();
}
