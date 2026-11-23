//! Explicit, release-profile measurements against disposable synthetic libraries.
//! No timing assertion is part of normal CI: compare recorded distributions on
//! the same machine, and keep native launch/IPC acceptance separate.
use super::*;
use std::time::Instant;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "prompt-library-performance-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(root.join("images")).unwrap();
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn library(folder_count: usize, prompt_count: usize, text_bytes: usize) -> AppData {
    let mut data = AppData {
        folders: (0..folder_count)
            .map(|index| Folder {
                id: format!("folder-{index}"),
                name: format!("Folder {index}"),
                color: String::new(),
                prompts: Vec::new(),
            })
            .collect(),
        ..AppData::default()
    };
    for index in 0..prompt_count {
        data.folders[index % folder_count].prompts.push(Prompt {
            id: format!("prompt-{index}"),
            name: format!("Prompt {index}"),
            text: "Reusable instructions. ".repeat(text_bytes.div_ceil(23)),
            tags: vec!["work".into(), format!("tag-{}", index % 20)],
            images: Vec::new(),
            created_at: "2026-11-09T12:00:00Z".into(),
            updated_at: "2026-11-09T12:00:00Z".into(),
            favorite: false,
        });
    }
    data
}

fn elapsed(operation: impl FnOnce()) -> f64 {
    let start = Instant::now();
    operation();
    start.elapsed().as_secs_f64() * 1000.0
}
fn distribution(samples: &[f64]) -> serde_json::Value {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    serde_json::json!({ "samples_ms": samples, "median_ms": sorted[sorted.len()/2], "p95_ms": sorted[(sorted.len()*95).div_ceil(100).saturating_sub(1)], "sample_count": samples.len() })
}
fn bytes_in(directory: &Path) -> u64 {
    fs::read_dir(directory)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                bytes_in(&entry.path())
            } else {
                entry.metadata().unwrap().len()
            }
        })
        .sum()
}
fn warm_text_case(
    label: &str,
    folders: usize,
    prompts: usize,
    text_bytes: usize,
) -> serde_json::Value {
    let fixture = Fixture::new();
    let (storage, _) = LibraryStorage::load_or_initialize(&fixture.0).unwrap();
    let mut data = library(folders, prompts, text_bytes);
    let initial_save_ms = elapsed(|| storage.save(&data).unwrap());
    let mut sql = Vec::new();
    let mut save = Vec::new();
    let mut reload = Vec::new();
    for index in 0..5 {
        data.folders[0].prompts[0].name = format!("Edited {index}");
        sql.push(elapsed(|| {
            LibraryStorage::save_database_at(&storage.database_path, &data).unwrap()
        }));
        save.push(elapsed(|| storage.save(&data).unwrap()));
        reload.push(elapsed(|| {
            assert_eq!(storage.reload().unwrap().folders, data.folders);
        }));
    }
    serde_json::json!({ "name":label, "folders":folders, "prompts":prompts, "library_json_bytes":serde_json::to_vec(&data).unwrap().len(), "initial_save_ms":initial_save_ms, "database_write":distribution(&sql), "save_including_snapshot":distribution(&save), "warm_load_and_equality_check":distribution(&reload), "retained_fixture_bytes":bytes_in(&fixture.0) })
}

fn foreign_key_comparison() -> serde_json::Value {
    let fixture = Fixture::new();
    let (storage, _) = LibraryStorage::load_or_initialize(&fixture.0).unwrap();
    // Controlled access-path probe: 10 ordinary prompts per folder. This is
    // separate from the capacity acceptance fixtures above.
    let data = library(2000, 20_000, 200);
    LibraryStorage::save_database_at(&storage.database_path, &data).unwrap();
    let mut connection = LibraryStorage::open_database(&storage.database_path).unwrap();
    let mut results = Vec::new();
    for indexed in [false, true] {
        connection.execute_batch("DROP INDEX IF EXISTS idx_prompts_folder_id; DROP INDEX IF EXISTS perf_prompts_folder_id").unwrap();
        if indexed {
            connection
                .execute_batch("CREATE INDEX perf_prompts_folder_id ON prompts(folder_id)")
                .unwrap();
        }
        let plan = connection
            .prepare("EXPLAIN QUERY PLAN SELECT id FROM prompts WHERE folder_id = 'folder-1000'")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(3))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let mut samples = Vec::new();
        for _ in 0..5 {
            let transaction = connection.transaction().unwrap();
            samples.push(elapsed(|| {
                transaction.execute("DELETE FROM folders", []).unwrap();
            }));
            transaction.rollback().unwrap();
        }
        assert_eq!(
            connection
                .query_row("SELECT COUNT(*) FROM prompts", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            20_000
        );
        results.push(serde_json::json!({"indexed":indexed, "query_plan":plan, "cascade_delete_rollback":distribution(&samples)}));
    }
    serde_json::json!({"name":"foreign_key_access_path", "folders":2000, "prompts":20_000, "results":results})
}

fn image_case(target_megabytes: usize) -> serde_json::Value {
    let fixture = Fixture::new();
    let (storage, _) = LibraryStorage::load_or_initialize(&fixture.0).unwrap();
    let mut data = library(20, 1000, 5000);
    let store = crate::attachments::AttachmentStore::new(fixture.0.join("images")).unwrap();
    let mut image_bytes = 0_usize;
    let mut index = 0_u8;
    while image_bytes < target_megabytes * 1024 * 1024 {
        // ~20 MB valid BMPs, decoded sequentially. Unique pixels prevent dedup.
        let image = image::RgbImage::from_pixel(2048, 3277, image::Rgb([index, 70, 140]));
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image)
            .write_to(&mut encoded, image::ImageFormat::Bmp)
            .unwrap();
        let bytes = encoded.into_inner();
        let stored = store.store(&bytes).unwrap();
        data.folders[0].prompts[index as usize]
            .images
            .push(stored.filename);
        image_bytes += bytes.len();
        index += 1;
    }
    crate::attachments::clear_validation_cache_for_test();
    let initial_save_ms = elapsed(|| storage.save(&data).unwrap());
    let preview_generation = data.folders[0]
        .prompts
        .iter()
        .flat_map(|prompt| &prompt.images)
        .map(|name| {
            elapsed(|| {
                assert!(crate::image_previews::preview(&store, name).unwrap().len() < 512 * 1024);
            })
        })
        .collect::<Vec<_>>();
    let mut save = Vec::new();
    for index in 0..3 {
        data.folders[0].prompts[0].name = format!("Image edit {index}");
        save.push(elapsed(|| storage.save(&data).unwrap()));
    }
    let exported = fixture.0.join("portable.promptlibrary.zip");
    let export_ms = elapsed(|| {
        assert_eq!(
            storage
                .export_portable(&exported, &data, store.directory())
                .unwrap()
                .missing_attachment_count,
            0
        );
    });
    let preview_ms = elapsed(|| {
        assert_eq!(
            storage
                .preview_portable(&exported)
                .unwrap()
                .missing_attachment_count,
            0
        );
    });
    serde_json::json!({"name":"typical_with_images", "folders":20,"prompts":1000,"image_count":index,"image_bytes":image_bytes,"initial_save_ms":initial_save_ms,"single_image_preview_generation":distribution(&preview_generation),"save_including_snapshot":distribution(&save),"export_ms":export_ms,"preview_ms":preview_ms,"retained_fixture_bytes":bytes_in(&fixture.0)})
}

#[test]
#[ignore = "release-profile performance probe; run explicitly with --ignored --nocapture"]
fn measure_storage_workloads() {
    if cfg!(debug_assertions) {
        panic!("Run this ignored probe with cargo test --release");
    }
    let mode = std::env::var("PROMPT_LIBRARY_BENCH_IMAGES_MB").unwrap_or_else(|_| "0".into());
    let images = mode.parse::<usize>().unwrap();
    assert!(matches!(images, 0 | 200 | 450));
    let cases = if images == 0 {
        vec![
            warm_text_case("typical_text", 20, 1000, 5000),
            warm_text_case("maximum_prompts", 20, 20_000, 200),
            warm_text_case("maximum_folders", 2000, 2000, 200),
            foreign_key_comparison(),
        ]
    } else {
        vec![image_case(images)]
    };
    println!(
        "PERFORMANCE_JSON {}",
        serde_json::json!({"schema_version":1,"profile":"release","architecture":std::env::consts::ARCH,"image_mode_mb":images,"cases":cases,"limitations":"Warm filesystem cache; storage calls only. No native startup/IPC, renderer, memory, or clean-machine claim. Small samples are preliminary measurements."})
    );
}
