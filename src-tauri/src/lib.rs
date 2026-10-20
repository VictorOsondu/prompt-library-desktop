mod attachments;
mod starter;
mod storage;

use attachments::{valid_filename, AttachmentStore, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;
use storage::{
    LibraryHealth, LibraryStorage, PortableBackupSummary, RecoveryOutcome, MAX_IMPORTED_FOLDERS,
    MAX_IMPORTED_PROMPTS,
};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Listener, Manager, State, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

// ─── Data Models ────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prompt {
    pub id: String,
    pub name: String,
    pub text: String,
    pub tags: Vec<String>,
    pub images: Vec<String>,
    #[serde(
        alias = "createdAt",
        rename(serialize = "created_at", deserialize = "created_at")
    )]
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub prompts: Vec<Prompt>,
    #[serde(default)]
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppData {
    pub folders: Vec<Folder>,
    pub theme: String,
    #[serde(default = "default_shortcut")]
    pub shortcut: String,
    #[serde(default)]
    pub sidebar_background: String,
    #[serde(default)]
    pub main_background: String,
    #[serde(default = "default_glass_mode")]
    pub glass_mode: String,
    #[serde(default = "default_surface_opacity")]
    pub surface_opacity: f32,
    #[serde(default = "default_surface_brightness")]
    pub surface_brightness: f32,
    #[serde(default = "default_card_opacity")]
    pub card_opacity: f32,
    #[serde(default = "default_glass_blur")]
    pub glass_blur: f32,
    #[serde(default = "default_background_visibility")]
    pub background_visibility: f32,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
}

fn default_shortcut() -> String {
    "CommandOrControl+Shift+S".into()
}

fn default_glass_mode() -> String {
    "apple".into()
}

fn default_surface_opacity() -> f32 {
    0.82
}

fn default_surface_brightness() -> f32 {
    1.0
}

fn default_card_opacity() -> f32 {
    0.78
}

fn default_glass_blur() -> f32 {
    14.0
}

fn default_background_visibility() -> f32 {
    0.24
}

pub fn default_accent_color() -> String {
    "#79BFFF".into()
}

fn normalize_accent_color(value: &str) -> String {
    let trimmed = value.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{}", hex.to_uppercase())
    } else {
        default_accent_color()
    }
}

impl Default for AppData {
    fn default() -> Self {
        AppData {
            folders: vec![Folder {
                id: "default".into(),
                name: "My Prompts".into(),
                color: String::new(),
                prompts: vec![],
            }],
            theme: "dark".into(),
            shortcut: default_shortcut(),
            sidebar_background: String::new(),
            main_background: String::new(),
            glass_mode: default_glass_mode(),
            surface_opacity: default_surface_opacity(),
            surface_brightness: default_surface_brightness(),
            card_opacity: default_card_opacity(),
            glass_blur: default_glass_blur(),
            background_visibility: default_background_visibility(),
            accent_color: default_accent_color(),
        }
    }
}

fn gen_id() -> String {
    Uuid::new_v4().to_string()[..12].to_string()
}

fn now_iso() -> String {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let total_secs = d.as_secs();

    // Calculate actual date from epoch seconds
    let secs_per_day: u64 = 86400;
    let mut remaining_days = (total_secs / secs_per_day) as i64;
    let time_secs = total_secs % secs_per_day;
    let hours = time_secs / 3600;
    let minutes = (time_secs % 3600) / 60;
    let seconds = time_secs % 60;

    // Start from 1970-01-01
    let mut year: i64 = 1970;
    loop {
        let days_in_year = if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
            366
        } else {
            365
        };
        if remaining_days < days_in_year {
            break;
        }
        remaining_days -= days_in_year;
        year += 1;
    }

    let is_leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_months = [
        31,
        if is_leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month: usize = 0;
    for (i, &dim) in days_in_months.iter().enumerate() {
        if remaining_days < dim as i64 {
            month = i;
            break;
        }
        remaining_days -= dim as i64;
    }
    let day = remaining_days + 1;

    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year,
        month + 1,
        day,
        hours,
        minutes,
        seconds
    )
}

// ─── State ──────────────────────────────────────────────────────

pub struct AppState {
    pub data: Mutex<AppData>,
    mutation: Mutex<()>,
    pub storage: LibraryStorage,
    pub attachments: AttachmentStore,
    pub startup_problem: Mutex<Option<String>>,
    pending_restore: Mutex<Option<PendingRestore>>,
}

struct PendingRestore {
    token: String,
    source: PathBuf,
    digest: [u8; 32],
}

fn backup_digest(path: &std::path::Path) -> Result<[u8; 32], String> {
    const MAX_BACKUP_BYTES: u64 = 512 * 1024 * 1024;
    let file =
        fs::File::open(path).map_err(|_| "The selected backup could not be read".to_string())?;
    if file
        .metadata()
        .map_err(|_| "The selected backup could not be read".to_string())?
        .len()
        > MAX_BACKUP_BYTES
    {
        return Err("The selected backup is too large to restore safely".to_string());
    }
    let mut reader = file.take(MAX_BACKUP_BYTES + 1);
    let mut digest = Sha256::new();
    let mut bytes_read = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|_| "The selected backup could not be read".to_string())?;
        if count == 0 {
            break;
        }
        bytes_read += count as u64;
        digest.update(&buffer[..count]);
    }
    if bytes_read > MAX_BACKUP_BYTES {
        return Err("The selected backup is too large to restore safely".to_string());
    }
    Ok(digest.finalize().into())
}

impl AppState {
    fn begin_change(&self) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        self.mutation
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())
    }
    fn ensure_ready(&self) -> Result<(), String> {
        let problem = self
            .startup_problem
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        if let Some(problem) = problem.as_ref() {
            return Err(format!(
                "The library needs recovery before it can be used: {problem}"
            ));
        }
        Ok(())
    }

    fn ensure_recovery_needed(&self) -> Result<(), String> {
        let problem = self
            .startup_problem
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        if problem.is_none() {
            return Err("The library is already healthy; recovery is not needed".to_string());
        }
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        self.ensure_ready()?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        if let Err(error) = self.storage.save(&data) {
            if let Ok(persisted_data) = self.storage.reload() {
                *data = persisted_data;
            }
            return Err(error.to_string());
        }
        Ok(())
    }

    fn folders(&self) -> Result<Vec<Folder>, String> {
        self.ensure_ready()?;
        self.data
            .lock()
            .map(|data| data.folders.clone())
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())
    }

    fn discard_attachments(&self, candidates: &[String]) -> Result<usize, String> {
        let data = self
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        self.attachments
            .discard_unreferenced(candidates, &data)
            .map_err(|error| error.to_string())
    }

    fn cleanup_after_change(&self, candidates: &[String]) {
        if let Err(error) = self.discard_attachments(candidates) {
            eprintln!("Could not clean up unused attachments: {error}");
        }
    }
}

#[derive(Serialize)]
struct LibraryStatus {
    ready: bool,
    problem: Option<String>,
    automatic_backup_available: bool,
}

#[derive(Serialize)]
struct RecoveryResult {
    source: String,
    preserved_database: Option<String>,
}

#[tauri::command]
fn get_library_status(state: State<'_, AppState>) -> Result<LibraryStatus, String> {
    let problem = state
        .startup_problem
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())?
        .clone();
    let automatic_backup_available = problem.is_some()
        && state
            .storage
            .has_recoverable_automatic_backup(state.attachments.directory());
    Ok(LibraryStatus {
        ready: problem.is_none(),
        problem,
        automatic_backup_available,
    })
}

#[tauri::command]
fn get_library_health(state: State<'_, AppState>) -> Result<LibraryHealth, String> {
    state.ensure_ready()?;
    let data = state
        .data
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
    let result = state
        .storage
        .health(&data, state.attachments.directory())
        .map_err(|error| error.to_string());
    if let Err(error) = &result {
        *state
            .startup_problem
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())? =
            Some(error.clone());
    }
    result
}

fn apply_recovery(
    state: &State<'_, AppState>,
    app: &AppHandle,
    outcome: RecoveryOutcome,
) -> Result<RecoveryResult, String> {
    let mut data = outcome.data;
    if configure_shortcut(app, &data.shortcut).is_err() {
        data.shortcut = default_shortcut();
        state
            .storage
            .save(&data)
            .map_err(|error| error.to_string())?;
        configure_shortcut(app, &data.shortcut)?;
    }
    *state
        .data
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())? = data;
    *state
        .startup_problem
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())? = None;
    let _ = app.emit("folders-changed", ());
    Ok(RecoveryResult {
        source: outcome.source,
        preserved_database: outcome.preserved_database,
    })
}

#[tauri::command]
fn recover_latest_automatic_backup(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<RecoveryResult, String> {
    let _change = state.begin_change()?;
    state.ensure_recovery_needed()?;
    let outcome = state
        .storage
        .recover_latest_automatic_backup(state.attachments.directory())
        .map_err(|error| error.to_string())?;
    apply_recovery(&state, &app, outcome)
}

#[tauri::command]
fn start_fresh_library(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<RecoveryResult, String> {
    let _change = state.begin_change()?;
    state.ensure_recovery_needed()?;
    state
        .storage
        .preserve_attachments_for_recovery(state.attachments.directory())
        .map_err(|error| error.to_string())?;
    let outcome = state
        .storage
        .start_fresh_for_recovery()
        .map_err(|error| error.to_string())?;
    apply_recovery(&state, &app, outcome)
}

// ─── Starter Pack and Reset ─────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StarterResult {
    pub added: usize,
    pub folders: Vec<Folder>,
}

/// Add the optional starter prompts. Safe to call more than once: it skips
/// anything already present by name and never overwrites an edited prompt.
#[tauri::command]
fn add_starter_prompts(state: State<'_, AppState>) -> Result<StarterResult, String> {
    let _change = state.begin_change()?;
    state.ensure_ready()?;
    let added = {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        starter::merge_into(&mut data.folders, &now_iso())
    };
    state.save()?;
    Ok(StarterResult {
        added,
        folders: state.folders()?,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetResult {
    pub folders: Vec<Folder>,
    /// Where the previous library was kept, so the UI can tell the user their
    /// data was moved rather than destroyed.
    pub preserved_database: Option<String>,
}

/// Clear the library for a fresh start.
///
/// The data-safety rules forbid deleting a library outright, so the existing
/// database and attachments are preserved into the recovery folder first. This
/// is a reset the user can walk back from, not a delete.
#[tauri::command]
fn reset_library(state: State<'_, AppState>, app: AppHandle) -> Result<ResetResult, String> {
    let _change = state.begin_change()?;
    state.ensure_ready()?;
    state
        .storage
        .preserve_attachments_for_recovery(state.attachments.directory())
        .map_err(|error| error.to_string())?;
    let outcome = state
        .storage
        .start_fresh_for_recovery()
        .map_err(|error| error.to_string())?;

    let preserved_database = outcome.preserved_database.clone();
    let mut data = outcome.data;
    if configure_shortcut(&app, &data.shortcut).is_err() {
        data.shortcut = default_shortcut();
        configure_shortcut(&app, &data.shortcut)?;
    }
    *state
        .data
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())? = data;

    let _ = app.emit("folders-changed", ());
    Ok(ResetResult {
        folders: state.folders()?,
        preserved_database,
    })
}

// ─── Folder Commands ────────────────────────────────────────────

#[tauri::command]
fn get_folders(state: State<'_, AppState>) -> Result<Vec<Folder>, String> {
    state.folders()
}

#[tauri::command]
fn create_folder(state: State<'_, AppState>, name: String) -> Result<Vec<Folder>, String> {
    let _change = state.begin_change()?;
    let name = validate_text(name, "Folder name", 100)?;
    {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        if data.folders.len() >= MAX_IMPORTED_FOLDERS {
            return Err("Your library has reached its folder limit".to_string());
        }
        data.folders.push(Folder {
            id: gen_id(),
            name,
            prompts: vec![],
            color: String::new(),
        });
    }
    state.save()?;
    state.folders()
}

#[tauri::command]
fn rename_folder(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<Vec<Folder>, String> {
    let name = validate_text(name, "Folder name", 100)?;
    let _change = state.begin_change()?;
    {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let folder = data
            .folders
            .iter_mut()
            .find(|folder| folder.id == id)
            .ok_or_else(|| "That folder could not be found".to_string())?;
        folder.name = name;
    }
    state.save()?;
    state.folders()
}

#[tauri::command]
fn delete_folder(state: State<'_, AppState>, id: String) -> Result<Vec<Folder>, String> {
    let _change = state.begin_change()?;
    let removed_attachments = {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        if data.folders.len() == 1 {
            return Err("Keep at least one folder in your library".to_string());
        }
        let original_len = data.folders.len();
        let removed_attachments = data
            .folders
            .iter()
            .find(|folder| folder.id == id)
            .map(|folder| {
                folder
                    .prompts
                    .iter()
                    .flat_map(|prompt| prompt.images.iter().cloned())
                    .collect::<Vec<_>>()
            })
            .ok_or_else(|| "That folder could not be found".to_string())?;
        data.folders.retain(|folder| folder.id != id);
        if data.folders.len() == original_len {
            return Err("That folder could not be found".to_string());
        }
        removed_attachments
    };
    state.save()?;
    state.cleanup_after_change(&removed_attachments);
    state.folders()
}

// ─── Prompt Commands ────────────────────────────────────────────

#[tauri::command]
fn create_prompt(
    state: State<'_, AppState>,
    folder_id: String,
    name: String,
    text: String,
    tags: Vec<String>,
    images: Vec<String>,
) -> Result<Vec<Folder>, String> {
    let name = validate_text(name, "Prompt name", 200)?;
    let text = validate_text(text, "Prompt text", 100_000)?;
    validate_tags(&tags)?;
    validate_attachment_names(&images)?;
    let _change = state.begin_change()?;
    let timestamp = now_iso();
    {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        if data
            .folders
            .iter()
            .map(|folder| folder.prompts.len())
            .sum::<usize>()
            >= MAX_IMPORTED_PROMPTS
        {
            return Err("Your library has reached its prompt limit".to_string());
        }
        let folder = data
            .folders
            .iter_mut()
            .find(|folder| folder.id == folder_id)
            .ok_or_else(|| "Choose a folder before saving this prompt".to_string())?;
        folder.prompts.push(Prompt {
            id: gen_id(),
            name,
            text,
            tags,
            images,
            created_at: timestamp.clone(),
            updated_at: timestamp,
            favorite: false,
        });
    }
    state.save()?;
    state.folders()
}

#[tauri::command]
fn update_prompt(
    state: State<'_, AppState>,
    folder_id: String,
    prompt_id: String,
    name: String,
    text: String,
    tags: Vec<String>,
    images: Vec<String>,
) -> Result<Vec<Folder>, String> {
    let name = validate_text(name, "Prompt name", 200)?;
    let text = validate_text(text, "Prompt text", 100_000)?;
    validate_tags(&tags)?;
    validate_attachment_names(&images)?;
    let _change = state.begin_change()?;
    let previous_images = {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let folder = data
            .folders
            .iter_mut()
            .find(|folder| folder.id == folder_id)
            .ok_or_else(|| "That folder could not be found".to_string())?;
        let prompt = folder
            .prompts
            .iter_mut()
            .find(|prompt| prompt.id == prompt_id)
            .ok_or_else(|| "That prompt could not be found".to_string())?;
        let previous_images = prompt.images.clone();
        prompt.name = name;
        prompt.text = text;
        prompt.tags = tags;
        prompt.images = images;
        prompt.updated_at = now_iso();
        previous_images
    };
    state.save()?;
    state.cleanup_after_change(&previous_images);
    state.folders()
}

#[tauri::command]
fn delete_prompt(
    state: State<'_, AppState>,
    folder_id: String,
    prompt_id: String,
) -> Result<Vec<Folder>, String> {
    let _change = state.begin_change()?;
    let removed_images = {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let folder = data
            .folders
            .iter_mut()
            .find(|folder| folder.id == folder_id)
            .ok_or_else(|| "That folder could not be found".to_string())?;
        let prompt_index = folder
            .prompts
            .iter()
            .position(|prompt| prompt.id == prompt_id)
            .ok_or_else(|| "That prompt could not be found".to_string())?;
        folder.prompts.remove(prompt_index).images
    };
    state.save()?;
    state.cleanup_after_change(&removed_images);
    state.folders()
}

#[tauri::command]
fn move_prompt(
    state: State<'_, AppState>,
    from_folder_id: String,
    to_folder_id: String,
    prompt_id: String,
) -> Result<Vec<Folder>, String> {
    let _change = state.begin_change()?;
    if from_folder_id == to_folder_id {
        return state.folders();
    }

    {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let from_index = data
            .folders
            .iter()
            .position(|folder| folder.id == from_folder_id)
            .ok_or_else(|| "The original folder could not be found".to_string())?;
        let to_index = data
            .folders
            .iter()
            .position(|folder| folder.id == to_folder_id)
            .ok_or_else(|| "The destination folder could not be found".to_string())?;
        let prompt_index = data.folders[from_index]
            .prompts
            .iter()
            .position(|prompt| prompt.id == prompt_id)
            .ok_or_else(|| "That prompt could not be found".to_string())?;
        let prompt = data.folders[from_index].prompts.remove(prompt_index);
        data.folders[to_index].prompts.push(prompt);
    }
    state.save()?;
    state.folders()
}

fn validate_text(value: String, label: &str, maximum_length: usize) -> Result<String, String> {
    let value = value.trim().to_string();
    if value.is_empty() {
        return Err(format!("{label} cannot be empty"));
    }
    if value.chars().count() > maximum_length {
        return Err(format!(
            "{label} is too long; keep it under {maximum_length} characters"
        ));
    }
    Ok(value)
}

fn validate_attachment_names(images: &[String]) -> Result<(), String> {
    if images.len() > 50 {
        return Err("Keep no more than 50 images on one prompt".to_string());
    }
    if images.iter().any(|filename| !valid_filename(filename)) {
        return Err("One of the attachment names is not valid".to_string());
    }
    Ok(())
}

fn validate_tags(tags: &[String]) -> Result<(), String> {
    if tags.len() > 100 || tags.iter().any(|tag| tag.chars().count() > 500) {
        return Err("Keep no more than 100 tags of 500 characters each on one prompt".to_string());
    }
    Ok(())
}

// ─── Image Commands ─────────────────────────────────────────────

#[derive(Serialize)]
pub struct ImageResult {
    pub filename: String,
    pub data_url: String,
}

#[tauri::command]
fn save_image(state: State<'_, AppState>, data_url: String) -> Result<ImageResult, String> {
    let (header, encoded) = data_url
        .split_once(',')
        .ok_or_else(|| "The pasted image data is not valid".to_string())?;
    if !header.starts_with("data:image/") || !header.ends_with(";base64") {
        return Err("The pasted content is not a supported image".to_string());
    }
    if encoded.len() > (MAX_IMAGE_BYTES * 4 / 3) + 8 {
        return Err("Images must be smaller than 25 MB".to_string());
    }
    let bytes = BASE64
        .decode(encoded)
        .map_err(|_| "The pasted image data is not valid".to_string())?;
    image_result_from_bytes(&state.attachments, &bytes)
}

#[tauri::command]
fn get_image_path(state: State<'_, AppState>, filename: String) -> Result<String, String> {
    if !valid_filename(&filename) {
        return Err("That attachment name is not valid".to_string());
    }
    Ok(state
        .attachments
        .directory()
        .join(filename)
        .to_string_lossy()
        .to_string())
}

#[tauri::command]
fn select_images(state: State<'_, AppState>, app: AppHandle) -> Result<Vec<ImageResult>, String> {
    use tauri_plugin_dialog::DialogExt;

    let file_response = app
        .dialog()
        .file()
        .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp", "bmp"])
        .blocking_pick_files();

    let Some(files) = file_response else {
        return Ok(Vec::new());
    };
    if files.len() > 20 {
        return Err("Choose no more than 20 images at a time".to_string());
    }

    let mut selected = Vec::new();
    let mut total_bytes = 0_u64;
    for file in files {
        let path = file
            .into_path()
            .map_err(|error| format!("A selected image is not available: {error}"))?;
        let size = fs::metadata(&path)
            .map_err(|error| format!("Could not inspect '{}': {error}", path.display()))?
            .len();
        if size > MAX_IMAGE_BYTES as u64 {
            return Err(format!(
                "'{}' is larger than the 25 MB image limit",
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("A selected image")
            ));
        }
        total_bytes = total_bytes.saturating_add(size);
        if total_bytes > 50 * 1024 * 1024 {
            return Err("Choose images totalling no more than 50 MB at a time".to_string());
        }
        let bytes = fs::read(&path)
            .map_err(|error| format!("Could not read '{}': {error}", path.display()))?;
        AttachmentStore::validate(&bytes).map_err(|error| {
            format!(
                "'{}' could not be added: {error}",
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("A selected image")
            )
        })?;
        selected.push(bytes);
    }

    selected
        .iter()
        .map(|bytes| image_result_from_bytes(&state.attachments, bytes))
        .collect()
}

#[tauri::command]
fn read_clipboard_image(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Option<ImageResult>, String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;

    if let Ok(image) = app.clipboard().read_image() {
        let width = image.width();
        let height = image.height();
        let rgba_bytes = image.rgba();
        validate_clipboard_rgba(width, height, rgba_bytes.len())?;

        // Encode RGBA to PNG
        let mut png_buf = LimitedImageBytes::default();
        {
            let mut encoder = png::Encoder::new(&mut png_buf, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder
                .write_header()
                .map_err(|_| "The clipboard image could not be encoded".to_string())?;
            writer
                .write_image_data(rgba_bytes)
                .map_err(|_| "The clipboard image could not be encoded".to_string())?;
        }

        if png_buf.bytes.is_empty() {
            return Err("The clipboard image could not be encoded".to_string());
        }
        image_result_from_bytes(&state.attachments, &png_buf.bytes).map(Some)
    } else {
        Ok(None)
    }
}

fn validate_clipboard_rgba(width: u32, height: u32, byte_len: usize) -> Result<(), String> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > MAX_IMAGE_PIXELS {
        return Err("The clipboard image dimensions are too large".to_string());
    }
    let expected_len = usize::try_from(pixels)
        .ok()
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "The clipboard image dimensions are too large".to_string())?;
    if byte_len != expected_len {
        return Err("The clipboard image data is incomplete".to_string());
    }
    Ok(())
}

#[derive(Default)]
struct LimitedImageBytes {
    bytes: Vec<u8>,
}

impl std::io::Write for LimitedImageBytes {
    fn write(&mut self, chunk: &[u8]) -> std::io::Result<usize> {
        if chunk.len() > MAX_IMAGE_BYTES.saturating_sub(self.bytes.len()) {
            return Err(std::io::Error::other("Image exceeds the 25 MB limit"));
        }
        self.bytes.extend_from_slice(chunk);
        Ok(chunk.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod clipboard_tests {
    use super::{validate_clipboard_rgba, LimitedImageBytes, MAX_IMAGE_BYTES};
    use std::io::Write;

    #[test]
    fn accepts_valid_rgba_dimensions() {
        assert!(validate_clipboard_rgba(2, 3, 24).is_ok());
    }

    #[test]
    fn rejects_oversized_or_incomplete_clipboard_images_before_encoding() {
        assert!(validate_clipboard_rgba(10_000, 10_000, 400_000_000).is_err());
        assert!(validate_clipboard_rgba(2, 3, 23).is_err());
        assert!(validate_clipboard_rgba(0, 3, 0).is_err());
    }

    #[test]
    fn encoded_clipboard_image_cannot_grow_past_the_image_limit() {
        let mut buffer = LimitedImageBytes::default();
        buffer.bytes.resize(MAX_IMAGE_BYTES - 1, 0);
        assert!(buffer.write_all(&[1]).is_ok());
        assert!(buffer.write_all(&[2]).is_err());
        assert_eq!(buffer.bytes.len(), MAX_IMAGE_BYTES);
    }
}

#[cfg(test)]
mod restore_selection_tests {
    use super::backup_digest;
    use std::fs;

    #[test]
    fn changing_a_previewed_backup_changes_its_digest() {
        let path = std::env::temp_dir().join(format!(
            "prompt-library-preview-digest-{}.zip",
            uuid::Uuid::new_v4()
        ));
        fs::write(&path, b"first backup").expect("write first backup");
        let previewed = backup_digest(&path).expect("hash first backup");
        fs::write(&path, b"second backup").expect("replace backup");
        assert_ne!(
            previewed,
            backup_digest(&path).expect("hash replaced backup")
        );
        fs::remove_file(path).expect("remove test backup");
    }
}

fn image_result_from_bytes(
    attachments: &AttachmentStore,
    bytes: &[u8],
) -> Result<ImageResult, String> {
    let stored = attachments
        .store(bytes)
        .map_err(|error| error.to_string())?;
    Ok(ImageResult {
        filename: stored.filename,
        data_url: format!("data:{};base64,{}", stored.mime_type, BASE64.encode(bytes)),
    })
}

#[tauri::command]
fn discard_attachments(
    state: State<'_, AppState>,
    filenames: Vec<String>,
) -> Result<usize, String> {
    if filenames.len() > 200 {
        return Err("Too many attachments were selected for cleanup".to_string());
    }
    state.discard_attachments(&filenames)
}

// ─── Clipboard ──────────────────────────────────────────────────

#[tauri::command]
fn copy_to_clipboard(app: AppHandle, text: String) -> bool {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().write_text(text).is_ok()
}

#[tauri::command]
fn set_theme(state: State<'_, AppState>, theme: String) -> Result<String, String> {
    if theme != "dark" && theme != "light" {
        return Err("Choose either the light or dark theme".to_string());
    }
    let _change = state.begin_change()?;
    state
        .data
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())?
        .theme = theme.clone();
    state.save()?;
    Ok(theme)
}

// ─── Settings Commands ──────────────────────────────────────────

#[derive(Serialize)]
pub struct Settings {
    pub shortcut: String,
    pub theme: String,
    pub sidebar_background: String,
    pub main_background: String,
    pub glass_mode: String,
    pub surface_opacity: f32,
    pub surface_brightness: f32,
    pub card_opacity: f32,
    pub glass_blur: f32,
    pub background_visibility: f32,
    pub accent_color: String,
}

fn snapshot_settings(data: &AppData) -> Settings {
    Settings {
        shortcut: data.shortcut.clone(),
        theme: data.theme.clone(),
        sidebar_background: data.sidebar_background.clone(),
        main_background: data.main_background.clone(),
        glass_mode: data.glass_mode.clone(),
        surface_opacity: data.surface_opacity,
        surface_brightness: data.surface_brightness,
        card_opacity: data.card_opacity,
        glass_blur: data.glass_blur,
        background_visibility: data.background_visibility,
        accent_color: data.accent_color.clone(),
    }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    state.ensure_ready()?;
    let data = state
        .data
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
    Ok(snapshot_settings(&data))
}

#[tauri::command]
fn set_shortcut(
    state: State<'_, AppState>,
    app: AppHandle,
    shortcut: String,
) -> Result<(), String> {
    let _change = state.begin_change()?;
    let previous = state
        .data
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())?
        .shortcut
        .clone();
    if shortcut == previous {
        return Ok(());
    }
    if let Err(error) = configure_shortcut(&app, &shortcut) {
        if let Err(restore_error) = configure_shortcut(&app, &previous) {
            eprintln!("Could not restore the previous keyboard shortcut: {restore_error}");
        }
        return Err(error);
    }

    // Save to data
    state
        .data
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())?
        .shortcut = shortcut;
    if let Err(error) = state.save() {
        if let Err(restore_error) = configure_shortcut(&app, &previous) {
            eprintln!("Could not restore the previous keyboard shortcut: {restore_error}");
        }
        return Err(error);
    }
    Ok(())
}

fn configure_shortcut(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;

    // Parse before unregistering so an invalid replacement does not disable
    // the shortcut that is already working.
    let parsed: tauri_plugin_global_shortcut::Shortcut = shortcut
        .parse()
        .map_err(|error| format!("That shortcut is not valid: {error:?}"))?;
    let _ = app.global_shortcut().unregister_all();

    let app_handle = app.clone();
    app.global_shortcut()
        .on_shortcut(parsed, move |_app, _shortcut, event| {
            if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                let _ = app_handle.emit("open-quicksave", ());
            }
        })
        .map_err(|error| format!("The shortcut could not be registered: {error}"))
}

// ─── Backup and Restore ────────────────────────────────────────

#[tauri::command]
fn backup_library(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Option<PortableBackupSummary>, String> {
    use tauri_plugin_dialog::DialogExt;

    let filename = format!(
        "Prompt-Library-Backup-{}.promptlibrary.zip",
        LibraryStorage::backup_date_for_filename(&now_iso())
    );
    let selected = app
        .dialog()
        .file()
        .add_filter("Prompt Library backup", &["zip"])
        .set_file_name(&filename)
        .blocking_save_file();
    let Some(selected) = selected else {
        return Ok(None);
    };
    let destination = selected
        .into_path()
        .map_err(|error| format!("The selected backup location is not available: {error}"))?;
    let _change = state.begin_change()?;
    let data = state
        .data
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())?
        .clone();
    state
        .storage
        .export_portable(&destination, &data, state.attachments.directory())
        .map(Some)
        .map_err(|error| error.to_string())
}

#[derive(Serialize)]
struct RestorePreview {
    token: String,
    summary: PortableBackupSummary,
}

#[tauri::command]
fn choose_backup_for_restore(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Option<RestorePreview>, String> {
    use tauri_plugin_dialog::DialogExt;

    *state
        .pending_restore
        .lock()
        .map_err(|_| "The backup chooser is temporarily unavailable".to_string())? = None;

    let selected = app
        .dialog()
        .file()
        .add_filter("Prompt Library backup", &["zip"])
        .blocking_pick_file();
    let Some(selected) = selected else {
        return Ok(None);
    };
    let source = selected
        .into_path()
        .map_err(|error| format!("The selected backup file is not available: {error}"))?;
    let before_preview = backup_digest(&source)?;
    let summary = state
        .storage
        .preview_portable(&source)
        .map_err(|error| error.to_string())?;
    if backup_digest(&source)? != before_preview {
        return Err(
            "The selected backup changed while it was being checked. Choose it again.".to_string(),
        );
    }
    let token = uuid::Uuid::new_v4().to_string();
    *state
        .pending_restore
        .lock()
        .map_err(|_| "The backup chooser is temporarily unavailable".to_string())? =
        Some(PendingRestore {
            token: token.clone(),
            source,
            digest: before_preview,
        });
    Ok(Some(RestorePreview { token, summary }))
}

#[tauri::command]
fn restore_library(
    state: State<'_, AppState>,
    app: AppHandle,
    token: String,
    allow_incomplete: bool,
) -> Result<PortableBackupSummary, String> {
    let _change = state.begin_change()?;
    let pending = state
        .pending_restore
        .lock()
        .map_err(|_| "The backup chooser is temporarily unavailable".to_string())?
        .take()
        .ok_or_else(|| "Choose a backup again before restoring".to_string())?;
    if pending.token != token {
        return Err("Choose a backup again before restoring".to_string());
    }
    if backup_digest(&pending.source)? != pending.digest {
        return Err(
            "The selected backup changed after preview. Choose it again before restoring."
                .to_string(),
        );
    }

    let recovering_startup = state
        .startup_problem
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())?
        .is_some();
    let mut current_data = state
        .data
        .lock()
        .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
    let outcome = state
        .storage
        .restore_portable(
            &pending.source,
            &current_data,
            state.attachments.directory(),
            recovering_startup,
            allow_incomplete,
        )
        .map_err(|error| error.to_string())?;
    *current_data = outcome.data;

    if configure_shortcut(&app, &current_data.shortcut).is_err() {
        current_data.shortcut = default_shortcut();
        state
            .storage
            .save(&current_data)
            .map_err(|error| error.to_string())?;
        configure_shortcut(&app, &current_data.shortcut)?;
    }

    if recovering_startup {
        *state
            .startup_problem
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())? = None;
    }

    let _ = app.emit("folders-changed", ());
    Ok(outcome.summary)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppearanceSettingsInput {
    surface_opacity: f32,
    surface_brightness: f32,
    card_opacity: f32,
    glass_blur: f32,
    background_visibility: f32,
    accent_color: String,
    background_filename: String,
}

#[tauri::command]
fn set_appearance_settings(
    state: State<'_, AppState>,
    settings: AppearanceSettingsInput,
) -> Result<Settings, String> {
    if !settings.background_filename.is_empty() && !valid_filename(&settings.background_filename) {
        return Err("That background attachment name is not valid".to_string());
    }
    let _change = state.begin_change()?;
    let (settings, previous_backgrounds) = {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let previous_backgrounds = vec![
            data.main_background.clone(),
            data.sidebar_background.clone(),
        ];
        data.glass_mode = "apple".into();
        data.surface_opacity = settings.surface_opacity.clamp(0.08, 0.98);
        data.surface_brightness = settings.surface_brightness.clamp(0.72, 1.38);
        data.card_opacity = settings.card_opacity.clamp(0.18, 0.96);
        data.glass_blur = settings.glass_blur.clamp(6.0, 26.0);
        data.background_visibility = settings.background_visibility.clamp(0.0, 1.0);
        data.accent_color = normalize_accent_color(&settings.accent_color);
        data.main_background = settings.background_filename.clone();
        data.sidebar_background = settings.background_filename;
        (snapshot_settings(&data), previous_backgrounds)
    };
    state.save()?;
    state.cleanup_after_change(&previous_backgrounds);
    Ok(settings)
}

#[tauri::command]
fn close_quicksave(app: AppHandle) {
    // Notify the main window to refresh its data
    let _ = app.emit("folders-changed", ());
    if let Some(window) = app.get_webview_window("quicksave") {
        let _ = window.close();
    }
}

fn open_quicksave_window(app: &AppHandle) {
    // If already open, just focus it
    if let Some(window) = app.get_webview_window("quicksave") {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }

    let build_quicksave = || {
        WebviewWindowBuilder::new(app, "quicksave", WebviewUrl::App("quicksave.html".into()))
            .title("Quick Save")
            .inner_size(460.0, 520.0)
            .resizable(false)
            .decorations(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .center()
    };

    let builder = if let Some(icon) = app.default_window_icon().cloned() {
        match build_quicksave().icon(icon) {
            Ok(builder) => builder,
            Err(_) => build_quicksave(),
        }
    } else {
        build_quicksave()
    };

    let _ = builder.build();
}

// ─── Organisation Commands ──────────────────────────────────────

#[tauri::command]
fn toggle_favorite(
    state: State<'_, AppState>,
    folder_id: String,
    prompt_id: String,
) -> Result<Vec<Folder>, String> {
    let _change = state.begin_change()?;
    {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let folder = data
            .folders
            .iter_mut()
            .find(|folder| folder.id == folder_id)
            .ok_or_else(|| "That folder could not be found".to_string())?;
        let prompt = folder
            .prompts
            .iter_mut()
            .find(|prompt| prompt.id == prompt_id)
            .ok_or_else(|| "That prompt could not be found".to_string())?;
        prompt.favorite = !prompt.favorite;
    }
    state.save()?;
    state.folders()
}

#[tauri::command]
fn set_folder_color(
    state: State<'_, AppState>,
    id: String,
    color: String,
) -> Result<Vec<Folder>, String> {
    if !(color.is_empty()
        || (color.len() == 7
            && color.starts_with('#')
            && color[1..]
                .chars()
                .all(|character| character.is_ascii_hexdigit())))
    {
        return Err("Choose a valid folder colour".to_string());
    }
    let _change = state.begin_change()?;
    {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let folder = data
            .folders
            .iter_mut()
            .find(|folder| folder.id == id)
            .ok_or_else(|| "That folder could not be found".to_string())?;
        folder.color = color;
    }
    state.save()?;
    state.folders()
}

#[tauri::command]
fn reorder_folders(
    state: State<'_, AppState>,
    folder_ids: Vec<String>,
) -> Result<Vec<Folder>, String> {
    let _change = state.begin_change()?;
    {
        let mut data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let mut reordered: Vec<Folder> = Vec::new();
        for id in &folder_ids {
            if let Some(position) = data.folders.iter().position(|folder| &folder.id == id) {
                reordered.push(data.folders.remove(position));
            }
        }
        reordered.append(&mut data.folders);
        data.folders = reordered;
    }
    state.save()?;
    state.folders()
}

// ─── Window Controls ────────────────────────────────────────────

#[tauri::command]
fn window_minimize(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.minimize();
    }
}

#[tauri::command]
fn window_maximize(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_maximized().unwrap_or(false) {
            let _ = window.unmaximize();
        } else {
            let _ = window.maximize();
        }
    }
}

#[tauri::command]
fn window_close(app: AppHandle) {
    // Hide to tray instead of quitting
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

// ─── App Setup ──────────────────────────────────────────────────

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be registered first so a second launch is intercepted before any
        // state is built.
        //
        // Closing the window hides the app to the tray rather than quitting, and
        // autostart can launch it hidden at login, so relaunching from the Start
        // menu or Dock is an ordinary thing for a user to do. Without this guard
        // that starts a second process holding its own copy of the library, and
        // because saving rewrites every folder and prompt from memory, whichever
        // instance saves last silently discards the other's work.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to get app data dir");
            fs::create_dir_all(&app_data_dir)?;

            let (storage, data, startup_problem) =
                match LibraryStorage::load_or_initialize(&app_data_dir) {
                    Ok((storage, data)) => (storage, data, None),
                    Err(error) => (
                        LibraryStorage::for_directory(&app_data_dir),
                        AppData::default(),
                        Some(error.to_string()),
                    ),
                };
            let attachments = AttachmentStore::new(app_data_dir.join("images"))?;
            if startup_problem.is_none() {
                if let Err(error) = attachments.cleanup_orphaned_content_files(&data) {
                    eprintln!(
                        "Could not clean up attachments left by an interrupted edit: {error}"
                    );
                }
            }

            let shortcut_str = data.shortcut.clone();
            let library_ready = startup_problem.is_none();

            app.manage(AppState {
                data: Mutex::new(data),
                mutation: Mutex::new(()),
                storage,
                attachments,
                startup_problem: Mutex::new(startup_problem),
                pending_restore: Mutex::new(None),
            });

            if let Some(window) = app.get_webview_window("main") {
                if let Some(icon) = app.default_window_icon().cloned() {
                    let _ = window.set_icon(icon);
                }
            }

            // ─── System Tray ───
            let show_item = MenuItem::with_id(app, "show", "Show Window", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip("Prompt Library Desktop")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;

            // ─── Global Shortcut ───
            use tauri_plugin_global_shortcut::GlobalShortcutExt;
            let app_handle = app.handle().clone();
            if library_ready {
                if let Ok(shortcut) = shortcut_str.parse::<tauri_plugin_global_shortcut::Shortcut>()
                {
                    let _ = app.global_shortcut().on_shortcut(
                        shortcut,
                        move |_app, _shortcut, event| {
                            if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                                // Emit event instead of directly creating window to avoid deadlock
                                let _ = app_handle.emit("open-quicksave", ());
                            }
                        },
                    );
                }
            }

            // Listen for the quicksave event on the main thread
            let app_handle2 = app.handle().clone();
            app.listen("open-quicksave", move |_event| {
                open_quicksave_window(&app_handle2);
            });

            // Autostart is never enabled without the user's explicit choice.
            // Continue to respect the flag for installations that enabled it previously.
            let args: Vec<String> = std::env::args().collect();
            if args.iter().any(|a| a == "--autostart") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_library_status,
            get_library_health,
            recover_latest_automatic_backup,
            start_fresh_library,
            get_folders,
            create_folder,
            rename_folder,
            delete_folder,
            create_prompt,
            update_prompt,
            delete_prompt,
            move_prompt,
            toggle_favorite,
            set_folder_color,
            reorder_folders,
            save_image,
            get_image_path,
            select_images,
            read_clipboard_image,
            discard_attachments,
            copy_to_clipboard,
            set_theme,
            get_settings,
            set_shortcut,
            set_appearance_settings,
            backup_library,
            choose_backup_for_restore,
            restore_library,
            add_starter_prompts,
            reset_library,
            close_quicksave,
            window_minimize,
            window_maximize,
            window_close,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
