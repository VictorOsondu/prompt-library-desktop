use super::*;
use std::sync::OnceLock;

pub(super) const SCHEMA_SQL: &str = "CREATE TABLE IF NOT EXISTS schema_migrations (
                    version INTEGER PRIMARY KEY,
                    applied_at TEXT NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS folders (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    color TEXT NOT NULL DEFAULT '',
                    sort_order INTEGER NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS prompts (
                    id TEXT PRIMARY KEY,
                    folder_id TEXT NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
                    name TEXT NOT NULL,
                    text TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    favorite INTEGER NOT NULL DEFAULT 0,
                    sort_order INTEGER NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS prompt_tags (
                    prompt_id TEXT NOT NULL REFERENCES prompts(id) ON DELETE CASCADE,
                    tag TEXT NOT NULL,
                    sort_order INTEGER NOT NULL,
                    PRIMARY KEY (prompt_id, sort_order)
                 );

                 CREATE TABLE IF NOT EXISTS prompt_images (
                    prompt_id TEXT NOT NULL REFERENCES prompts(id) ON DELETE CASCADE,
                    filename TEXT NOT NULL,
                    sort_order INTEGER NOT NULL,
                    PRIMARY KEY (prompt_id, sort_order)
                 );

                 CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                 );

                 INSERT OR IGNORE INTO schema_migrations(version, applied_at)
                 VALUES (1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));

                 CREATE INDEX IF NOT EXISTS idx_prompts_folder_id ON prompts(folder_id);
                 INSERT OR IGNORE INTO schema_migrations(version, applied_at)
                 VALUES (2, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));";

pub(super) const MAX_SCHEMA_SQL_BYTES: i32 = 65_536;
const MAX_SCHEMA_OBJECTS: usize = 32;
const OPTIONAL_FOLDER_INDEX: &str = "idx_prompts_folder_id";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct CatalogRow {
    name: String,
    kind: String,
    table: String,
    sql: Option<String>,
}

// Fold whitespace/case outside quoted literals only. Shipped schemas use fixed
// ASCII names and empty/numeric defaults. Additional clauses/comments/objects are
// rejected rather than executed or silently repaired. New formats need explicit
// compatible schema shapes and fixtures before changing this rule.
fn canonical_sql(sql: &str) -> String {
    let mut quote = None;
    let mut canonical = String::new();
    for ch in sql.chars() {
        if let Some(end) = quote {
            canonical.push(ch);
            if ch == end {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"' | '`' | '[') {
            quote = Some(if ch == '[' { ']' } else { ch });
            canonical.push(ch);
        } else if !ch.is_ascii_whitespace() {
            canonical.push(ch.to_ascii_uppercase());
        }
    }
    canonical
}

fn unsupported() -> StorageError {
    StorageError::new("The saved library's structure is incomplete or unsupported. Your files were left unchanged. Choose a backup in library recovery")
}

fn catalog(connection: &Connection) -> Result<Vec<CatalogRow>, StorageError> {
    // Never collect an unbounded catalog or allocate its complete SQL text.
    let mut statement = connection.prepare(
        "SELECT substr(name, 1, 129), type, substr(tbl_name, 1, 129), substr(sql, 1, 65537)
         FROM sqlite_schema ORDER BY name LIMIT 33",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(CatalogRow {
            name: row.get::<_, String>(0)?.to_ascii_lowercase(),
            kind: row.get(1)?,
            table: row.get::<_, String>(2)?.to_ascii_lowercase(),
            sql: row.get(3)?,
        })
    })?;
    let mut result = Vec::new();
    for row in rows {
        let mut row = row?;
        if result.len() >= MAX_SCHEMA_OBJECTS
            || row
                .sql
                .as_ref()
                .is_some_and(|sql| sql.len() > MAX_SCHEMA_SQL_BYTES as usize)
        {
            return Err(unsupported());
        }
        row.sql = row.sql.as_deref().map(canonical_sql);
        result.push(row);
    }
    result.sort();
    Ok(result)
}

static REFERENCE: OnceLock<Result<Vec<CatalogRow>, String>> = OnceLock::new();

pub(super) fn validate(connection: &Connection) -> Result<(), StorageError> {
    let reference = REFERENCE.get_or_init(|| {
        // Trusted DDL only. Do not use ensure_schema here: its test fault hook
        // must still exercise the real on-disk migration transaction.
        (|| -> Result<Vec<CatalogRow>, StorageError> {
            let reference = Connection::open_in_memory()?;
            reference.execute_batch(SCHEMA_SQL)?;
            catalog(&reference)
        })().map_err(|error| error.to_string())
    }).as_ref().map_err(|message| StorageError::new(format!("The library structure could not be checked: {message}. Your files were left unchanged")))?;
    let actual = catalog(connection)?;
    let has_index = actual.iter().any(|row| row.name == OPTIONAL_FOLDER_INDEX);
    let expected = reference
        .iter()
        .filter(|row| has_index || row.name != OPTIONAL_FOLDER_INDEX)
        .cloned()
        .collect::<Vec<_>>();
    if actual != expected {
        return Err(unsupported());
    }
    let mut statement =
        connection.prepare("SELECT version FROM schema_migrations ORDER BY version LIMIT 3")?;
    let versions = statement
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    if versions != [1] && versions != [1, 2] {
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn validate_read_limits(connection: &Connection) -> Result<(), StorageError> {
    validate_read_limits_with_budget(connection, MAX_LIBRARY_JSON_BYTES)
}

fn validate_read_limits_with_budget(
    connection: &Connection,
    budget: u64,
) -> Result<(), StorageError> {
    let mut bytes = 0_u64;
    for (table, limit, columns) in [
        ("folders", MAX_IMPORTED_FOLDERS, "length(CAST(id AS BLOB))+length(CAST(name AS BLOB))+length(CAST(color AS BLOB))"),
        ("prompts", MAX_IMPORTED_PROMPTS, "length(CAST(id AS BLOB))+length(CAST(folder_id AS BLOB))+length(CAST(name AS BLOB))+length(CAST(text AS BLOB))+length(CAST(created_at AS BLOB))+length(CAST(updated_at AS BLOB))"),
        ("prompt_tags", MAX_IMPORTED_PROMPTS * MAX_PROMPT_TAGS, "length(CAST(prompt_id AS BLOB))+length(CAST(tag AS BLOB))"),
        ("prompt_images", MAX_IMPORTED_PROMPTS * MAX_PROMPT_IMAGES, "length(CAST(prompt_id AS BLOB))+length(CAST(filename AS BLOB))"),
        ("settings", 128, "length(CAST(key AS BLOB))+length(CAST(value AS BLOB))"),
    ] {
        // Only fixed identifiers above enter SQL. Count at most limit+1 rows;
        // SQLite computes byte lengths without returning the text into Rust.
        let (count, size): (i64, i64) = connection.query_row(
            &format!("SELECT COUNT(*), COALESCE(SUM(size),0) FROM (SELECT {columns} AS size FROM {table} LIMIT ?1)"),
            params![(limit + 1) as i64],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let count = usize::try_from(count).map_err(|_| unsupported())?;
        let size = u64::try_from(size).map_err(|_| unsupported())?;
        bytes = bytes.checked_add(size).ok_or_else(unsupported)?;
        if count > limit || bytes > budget {
            return Err(StorageError::new("This saved library exceeds the supported size limits. Your files were left unchanged. Use library recovery or contact support"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_budget_bounds_total_text_before_loading_and_preserves_original_bytes() {
        let directory = std::env::temp_dir().join(format!("read-budget-{}", uuid::Uuid::new_v4()));
        let (storage, _) = LibraryStorage::load_or_initialize(&directory).unwrap();
        let connection = LibraryStorage::open_database(&storage.database_path).unwrap();
        let before = fs::read(&storage.database_path).unwrap();
        assert!(validate_read_limits_with_budget(&connection, 1).is_err());
        validate_read_limits(&connection).unwrap();
        assert_eq!(fs::read(&storage.database_path).unwrap(), before);
        connection.execute_batch("WITH RECURSIVE x(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM x WHERE n<2001) INSERT INTO folders SELECT 'extra-'||n, 'name', '', n FROM x").unwrap();
        drop(connection);
        let before = fs::read(&storage.database_path).unwrap();
        assert!(storage.load_database().is_err());
        assert_eq!(fs::read(&storage.database_path).unwrap(), before);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn canonical_schema_preserves_literal_whitespace_and_additional_clauses() {
        assert_eq!(
            canonical_sql("create  table t (a text default '')"),
            canonical_sql("CREATE TABLE t(a TEXT DEFAULT '')")
        );
        assert_ne!(
            canonical_sql("CREATE TABLE t(a TEXT DEFAULT ' ' )"),
            canonical_sql("CREATE TABLE t(a TEXT DEFAULT '')")
        );
        assert_ne!(
            canonical_sql("CREATE TABLE t(a TEXT CHECK(length(a)<5))"),
            canonical_sql("CREATE TABLE t(a TEXT)")
        );
    }

    #[test]
    fn sqlite_limits_bound_sql_without_rejecting_legitimate_bound_prompt_text() {
        use rusqlite::limits::Limit;
        let connection = LibraryStorage::open_database(Path::new(":memory:")).unwrap();
        assert_eq!(
            connection.limit(Limit::SQLITE_LIMIT_SQL_LENGTH).unwrap(),
            MAX_SCHEMA_SQL_BYTES
        );
        assert_eq!(
            connection.limit(Limit::SQLITE_LIMIT_LENGTH).unwrap(),
            MAX_LIBRARY_JSON_BYTES as i32
        );
        assert_eq!(connection.limit(Limit::SQLITE_LIMIT_COLUMN).unwrap(), 32);
        connection
            .execute_batch("CREATE TABLE text_limit_test(value TEXT)")
            .unwrap();
        let text = "🦊".repeat(100_000);
        connection
            .execute(
                "INSERT INTO text_limit_test(value) VALUES(?1)",
                params![text],
            )
            .unwrap();
        assert!(connection
            .execute_batch(&format!(
                "SELECT 1{}",
                " ".repeat(MAX_SCHEMA_SQL_BYTES as usize)
            ))
            .is_err());
        assert_eq!(
            connection
                .query_row("SELECT value FROM text_limit_test", [], |row| row
                    .get::<_, String>(0))
                .unwrap(),
            text
        );
    }

    #[test]
    fn incomplete_future_and_executable_schemas_are_rejected_without_repairing_files() {
        for change in [
            "DROP TABLE prompt_tags",
            "CREATE TRIGGER unexpected AFTER DELETE ON folders BEGIN DELETE FROM settings; END",
            "INSERT INTO schema_migrations VALUES(99, 'future')",
        ] {
            let directory = std::env::temp_dir()
                .join(format!("library-schema-rejection-{}", uuid::Uuid::new_v4()));
            let (storage, _) = LibraryStorage::load_or_initialize(&directory).unwrap();
            fs::create_dir_all(directory.join("images")).unwrap();
            fs::write(directory.join("images/keep.png"), b"preserve image").unwrap();
            fs::write(directory.join("data.json"), b"preserve legacy source").unwrap();
            let external = Connection::open(&storage.database_path).unwrap();
            external.execute_batch(change).unwrap();
            drop(external);
            let before = fs::read(&storage.database_path).unwrap();
            assert!(
                LibraryStorage::load_or_initialize(&directory).is_err(),
                "{change}"
            );
            assert_eq!(fs::read(&storage.database_path).unwrap(), before);
            assert_eq!(
                fs::read(directory.join("images/keep.png")).unwrap(),
                b"preserve image"
            );
            assert_eq!(
                fs::read(directory.join("data.json")).unwrap(),
                b"preserve legacy source"
            );
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn recursive_views_and_changed_constraints_fail_before_library_queries() {
        for change in [
            "DROP TABLE settings; CREATE VIEW settings AS WITH RECURSIVE x(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM x) SELECT 'theme' AS key, 'dark' AS value FROM x",
            "DROP TABLE prompt_images; CREATE TABLE prompt_images(prompt_id TEXT NOT NULL, filename TEXT NOT NULL, sort_order INTEGER NOT NULL, PRIMARY KEY(prompt_id, sort_order))",
        ] {
            let connection = Connection::open_in_memory().unwrap();
            connection.execute_batch(SCHEMA_SQL).unwrap();
            connection.execute_batch(change).unwrap();
            // Call the guard directly: a removed guard must fail this test,
            // not let the infinite view hang the entire test runner.
            assert!(validate(&connection).is_err(), "{change}");
        }
    }
}
