mod archive_safety;
mod attachments;
mod backup_selection;
mod bounded_io;
mod edits;
#[cfg(test)]
mod fault_injection;
mod image_previews;
mod operations;
mod portable;
mod quickcopy;
mod starter;
mod storage;
mod support;

use attachments::{valid_filename, AttachmentStore, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS};
use backup_selection::BackupSelection;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use operations::{RuntimeStatus, ShortcutRegistrar, ShortcutState};
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Mutex;
use storage::recovery_inventory::{CopyKind, RecoveryInventory, RemovalReview, RetainedCopy};
use storage::{
    LibraryHealth, LibraryStorage, PortableBackupSummary, RecoveryOutcome, MAX_IMPORTED_FOLDERS,
    MAX_IMPORTED_PROMPTS,
};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Listener, Manager, WebviewUrl, WebviewWindowBuilder};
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
    /// Empty means the user turned the quick copy shortcut off.
    #[serde(default = "default_quickcopy_shortcut")]
    pub quickcopy_shortcut: String,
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

// Cmd+Option+Space opens Finder search on macOS, and Ctrl+Shift+Space selects
// the whole sheet in Excel, so each platform gets a combination nothing uses.
fn default_quickcopy_shortcut() -> String {
    if cfg!(target_os = "macos") {
        "Command+Shift+Space".into()
    } else {
        "Control+Alt+Space".into()
    }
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
            quickcopy_shortcut: default_quickcopy_shortcut(),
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
    runtime_status: Mutex<RuntimeStatus>,
    support_preview: Mutex<Option<support::SupportPreview>>,
    retained_copies: Mutex<Vec<RetainedCopy>>,
    retained_removal: Mutex<Option<(String, RemovalReview)>>,
}

/// Where webviews keep their profile in portable mode; `None` leaves the
/// platform default in place.
struct WebviewDataDirectory(Option<std::path::PathBuf>);

struct PendingRestore {
    token: String,
    selection: BackupSelection,
}

impl AppState {
    fn begin_change(&self) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        self.mutation
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())
    }
    fn cancel_restore_selection(&self, token: &str) -> Result<(), String> {
        let mut pending = self
            .pending_restore
            .lock()
            .map_err(|_| "The backup chooser is temporarily unavailable".to_string())?;
        if pending
            .as_ref()
            .is_some_and(|selection| selection.token == token)
        {
            *pending = None;
        }
        Ok(())
    }

    fn begin_library_change(&self) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        let change = self.begin_change()?;
        self.ensure_ready()?;
        Ok(change)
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

    fn replacement_error(&self, error: storage::StorageError) -> String {
        let message = error.to_string();
        // A failed rollback can leave a valid-looking replacement database next
        // to the old images and a pending journal. Never allow later commands to
        // overwrite that state from the old in-memory library.
        if let Err(problem) = self.storage.reload() {
            if let Ok(mut startup_problem) = self.startup_problem.lock() {
                *startup_problem = Some(format!("A library change could not be completed safely: {problem}. Your preserved files have not been discarded"));
            }
        }
        message
    }

    fn save(&self) -> Result<(), String> {
        self.ensure_ready()?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        if let Err(error) = self.storage.save(&data) {
            match self.storage.reload() {
                Ok(persisted_data) => *data = persisted_data,
                Err(reload_error) => {
                    *self.startup_problem.lock()
                        .map_err(|_| "The prompt library is temporarily unavailable".to_string())? =
                        Some(format!("The last save failed and the saved library could not be reloaded: {reload_error}"));
                }
            }
            return Err(error.to_string());
        }
        Ok(())
    }

    // Readers that expose library contents join the same coordinator as writes.
    // A worker may be between editing memory and committing/reloading SQLite.
    fn committed_folders(&self) -> Result<Vec<Folder>, String> {
        let _change = self.begin_change()?;
        self.folders()
    }

    fn committed_settings(&self) -> Result<Settings, String> {
        let _change = self.begin_change()?;
        self.ensure_ready()?;
        let data = self
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable")?;
        Ok(snapshot_settings(&data))
    }

    fn folders(&self) -> Result<Vec<Folder>, String> {
        self.ensure_ready()?;
        self.data
            .lock()
            .map(|data| data.folders.clone())
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())
    }

    fn discard_attachments(&self, candidates: &[String]) -> Result<usize, String> {
        self.ensure_ready()?;
        let data = self
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let result = self
            .attachments
            .discard_unreferenced(candidates, &data)
            .map_err(|error| error.to_string());
        if result.is_err() {
            if let Ok(mut status) = self.runtime_status.lock() {
                status.attachment_cleanup_warning = true;
            }
        }
        result
    }

    fn retry_attachment_cleanup(&self) -> Result<usize, String> {
        let _change = self.begin_library_change()?;
        let data = self
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
        let result = self
            .attachments
            .cleanup_orphaned_content_files(&data)
            .map_err(|error| error.to_string());
        self.runtime_status
            .lock()
            .map_err(|_| "App status is temporarily unavailable".to_string())?
            .attachment_cleanup_warning = result.is_err();
        result
    }

    fn cleanup_after_change(&self, candidates: &[String]) {
        if let Err(error) = self.discard_attachments(candidates) {
            if let Ok(mut status) = self.runtime_status.lock() {
                status.attachment_cleanup_warning = true;
            }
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
async fn get_library_status(app: AppHandle) -> Result<LibraryStatus, String> {
    library_worker(app, move |state| {
        let _change = state.begin_change()?;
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
    })
    .await
}

#[tauri::command]
async fn get_library_health(app: AppHandle) -> Result<LibraryHealth, String> {
    library_worker(app, move |state| {
        let _change = state.begin_change()?;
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
    })
    .await
}

fn apply_recovery(
    state: &AppState,
    app: &AppHandle,
    outcome: RecoveryOutcome,
) -> Result<RecoveryResult, String> {
    let data = outcome.data;
    configure_shortcuts_after_restore(app, &data);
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
async fn recover_latest_automatic_backup(app: AppHandle) -> Result<RecoveryResult, String> {
    library_worker(app.clone(), move |state| {
        let _change = state.begin_change()?;
        state.ensure_recovery_needed()?;
        let outcome = state
            .storage
            .recover_latest_automatic_backup(state.attachments.directory())
            .map_err(|error| state.replacement_error(error))?;
        apply_recovery(state, &app, outcome)
    })
    .await
}

#[tauri::command]
async fn start_fresh_library(app: AppHandle) -> Result<RecoveryResult, String> {
    library_worker(app.clone(), move |state| {
        let _change = state.begin_change()?;
        state.ensure_recovery_needed()?;
        state
            .storage
            .protect_automatic_backups_for_recovery()
            .map_err(|error| state.replacement_error(error))?;
        state
            .storage
            .preserve_attachments_for_recovery(state.attachments.directory())
            .map_err(|error| state.replacement_error(error))?;
        let outcome = state
            .storage
            .start_fresh_for_recovery()
            .map_err(|error| state.replacement_error(error))?;
        apply_recovery(state, &app, outcome)
    })
    .await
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
async fn add_starter_prompts(app: AppHandle) -> Result<StarterResult, String> {
    library_worker(app, move |state| {
        let _change = state.begin_library_change()?;
        state.ensure_ready()?;
        let added = {
            let mut data = state
                .data
                .lock()
                .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
            starter::merge_with_limits(&mut data, &now_iso())?
        };
        state.save()?;
        Ok(StarterResult {
            added,
            folders: state.folders()?,
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetResult {
    pub folders: Vec<Folder>,
    /// Where the previous library was kept, so the UI can tell the user their
    /// data was moved rather than destroyed.
    pub preserved_database: Option<String>,
    pub safety_backup: String,
}

/// Clear the library for a fresh start.
///
/// The data-safety rules forbid deleting a library outright, so the existing
/// database and attachments are preserved into the recovery folder first. This
/// is a reset the user can walk back from, not a delete.
#[tauri::command]
async fn reset_library(app: AppHandle) -> Result<ResetResult, String> {
    library_worker(app.clone(), move |state| {
        let _change = state.begin_library_change()?;
        state.ensure_ready()?;
        let safety_backup = {
            let data = state
                .data
                .lock()
                .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
            state
                .storage
                .backup_before_clear(&data, state.attachments.directory())
                .map_err(|error| state.replacement_error(error))?
        };
        state
            .storage
            .preserve_attachments_for_recovery(state.attachments.directory())
            .map_err(|error| state.replacement_error(error))?;
        let outcome = state
            .storage
            .start_fresh_after_backup()
            .map_err(|error| state.replacement_error(error))?;

        let preserved_database = outcome.preserved_database.clone();
        let data = outcome.data;
        configure_shortcuts_after_restore(&app, &data);
        *state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())? = data;

        let _ = app.emit("folders-changed", ());
        Ok(ResetResult {
            folders: state.folders()?,
            preserved_database,
            safety_backup: safety_backup.to_string_lossy().to_string(),
        })
    })
    .await
}

// ─── Folder Commands ────────────────────────────────────────────

#[tauri::command]
async fn get_folders(app: AppHandle) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| state.committed_folders()).await
}

#[tauri::command]
async fn create_folder(app: AppHandle, name: String) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        let _change = state.begin_library_change()?;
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
    })
    .await
}

#[tauri::command]
async fn rename_folder(
    app: AppHandle,
    id: String,
    name: String,
    expected_name: String,
) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        let name = validate_text(name, "Folder name", 100)?;
        let _change = state.begin_library_change()?;
        {
            let mut data = state
                .data
                .lock()
                .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
            edits::rename_folder(&mut data.folders, &id, &expected_name, name)?;
        }
        state.save()?;
        state.folders()
    })
    .await
}

#[tauri::command]
async fn delete_folder(
    app: AppHandle,
    id: String,
    expected_name: String,
    expected_prompt_ids: Vec<String>,
) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        let _change = state.begin_library_change()?;
        let removed_attachments = {
            let mut data = state
                .data
                .lock()
                .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
            edits::remove_folder(&mut data.folders, &id, &expected_name, &expected_prompt_ids)?
        };
        state.save()?;
        state.cleanup_after_change(&removed_attachments);
        state.folders()
    })
    .await
}

// ─── Prompt Commands ────────────────────────────────────────────

#[tauri::command]
async fn create_prompt(
    app: AppHandle,
    folder_id: String,
    name: String,
    text: String,
    tags: Vec<String>,
    images: Vec<String>,
) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        let name = validate_text(name, "Prompt name", 200)?;
        let text = validate_text(text, "Prompt text", 100_000)?;
        validate_tags(&tags)?;
        validate_attachment_names(&images)?;
        let _change = state.begin_library_change()?;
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
    })
    .await
}

#[tauri::command]
async fn update_prompt(
    app: AppHandle,
    folder_id: String,
    prompt_id: String,
    mut changes: edits::PromptUpdate,
) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        changes.name = validate_text(changes.name, "Prompt name", 200)?;
        changes.text = validate_text(changes.text, "Prompt text", 100_000)?;
        validate_tags(&changes.tags)?;
        validate_attachment_names(&changes.images)?;
        let _change = state.begin_library_change()?;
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
            edits::update_prompt(folder, &prompt_id, changes)?
        };
        state.save()?;
        state.cleanup_after_change(&previous_images);
        state.folders()
    })
    .await
}

#[tauri::command]
async fn delete_prompt(
    app: AppHandle,
    folder_id: String,
    prompt_id: String,
    expected_prompt: Prompt,
) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        let _change = state.begin_library_change()?;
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
            edits::remove_prompt(folder, &prompt_id, &expected_prompt)?
        };
        state.save()?;
        state.cleanup_after_change(&removed_images);
        state.folders()
    })
    .await
}

#[tauri::command]
async fn move_prompt(
    app: AppHandle,
    from_folder_id: String,
    to_folder_id: String,
    prompt_id: String,
) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        let _change = state.begin_library_change()?;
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
    })
    .await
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
}

#[tauri::command]
async fn save_image(app: AppHandle, data_url: String) -> Result<ImageResult, String> {
    library_worker(app, move |state| {
        let _change = state.begin_library_change()?;
        let bytes = image_previews::data_url_bytes(&data_url)?;
        image_result_from_bytes(&state.attachments, &bytes)
    })
    .await
}

#[tauri::command]
async fn get_image_path(app: AppHandle, filename: String) -> Result<String, String> {
    library_worker(app, move |state| {
        state.ensure_ready()?;
        if filename.starts_with("data:") {
            let bytes = image_previews::data_url_bytes(&filename)?;
            let image = AttachmentStore::validate(&bytes).map_err(|error| error.to_string())?;
            return Ok(format!(
                "data:{};base64,{}",
                image.mime_type,
                BASE64.encode(bytes)
            ));
        }
        image_previews::stored_bytes(&state.attachments, &filename)?;
        Ok(state
            .attachments
            .directory()
            .join(filename)
            .to_string_lossy()
            .to_string())
    })
    .await
}

#[tauri::command]
async fn get_image_preview(app: AppHandle, filename: String) -> Result<String, String> {
    library_worker(app, move |state| {
        state.ensure_ready()?;
        image_previews::preview(&state.attachments, &filename)
    })
    .await
}

#[tauri::command]
async fn select_images(app: AppHandle) -> Result<Vec<ImageResult>, String> {
    library_worker(app.clone(), move |state| {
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
            let bytes = bounded_io::read_file(&path, MAX_IMAGE_BYTES as u64)
                .map_err(|error| format!("Could not read '{}': {error}", path.display()))?;
            total_bytes = total_bytes.saturating_add(bytes.len() as u64);
            if total_bytes > 50 * 1024 * 1024 {
                return Err("Choose images totalling no more than 50 MB at a time".to_string());
            }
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

        let _change = state.begin_library_change()?;
        selected
            .iter()
            .map(|bytes| image_result_from_bytes(&state.attachments, bytes))
            .collect()
    })
    .await
}

#[tauri::command]
async fn read_clipboard_image(app: AppHandle) -> Result<Option<ImageResult>, String> {
    library_worker(app.clone(), move |state| {
        use tauri_plugin_clipboard_manager::ClipboardExt;
        let _change = state.begin_library_change()?;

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
    })
    .await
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
mod mutation_safety_tests {
    use super::*;

    fn state(directory: &std::path::Path) -> AppState {
        let (storage, data) = LibraryStorage::load_or_initialize(directory).unwrap();
        AppState {
            storage,
            data: Mutex::new(data),
            mutation: Mutex::new(()),
            attachments: AttachmentStore::new(directory.join("images")).unwrap(),
            startup_problem: Mutex::new(None),
            pending_restore: Mutex::new(None),
            runtime_status: Mutex::new(RuntimeStatus::default()),
            support_preview: Mutex::new(None),
            retained_copies: Mutex::new(Vec::new()),
            retained_removal: Mutex::new(None),
        }
    }

    #[test]
    fn recovery_blocks_changes_and_attachment_cleanup() {
        let directory = std::env::temp_dir().join(format!("mutation-{}", Uuid::new_v4()));
        let state = state(&directory);
        fs::write(directory.join("images/keep.png"), b"preserved bytes").unwrap();
        *state.startup_problem.lock().unwrap() = Some("Damaged database".into());
        assert!(state.begin_library_change().is_err());
        assert!(state.discard_attachments(&["keep.png".into()]).is_err());
        assert_eq!(
            fs::read(directory.join("images/keep.png")).unwrap(),
            b"preserved bytes"
        );
        assert!(
            state.begin_change().is_ok(),
            "recovery must remain available"
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cancellation_releases_only_the_matching_restore_selection() {
        let directory = std::env::temp_dir().join(format!("mutation-{}", Uuid::new_v4()));
        let state = state(&directory);
        let source = directory.join("chosen.zip");
        fs::write(&source, b"selection fixture").unwrap();
        let selection = BackupSelection::capture(&source, &directory).unwrap();
        let snapshot = selection.path().to_path_buf();
        *state.pending_restore.lock().unwrap() = Some(PendingRestore {
            token: "current".into(),
            selection,
        });
        state.cancel_restore_selection("stale-token").unwrap();
        assert!(snapshot.exists());
        assert!(state.pending_restore.lock().unwrap().is_some());
        state.cancel_restore_selection("current").unwrap();
        assert!(!snapshot.exists());
        assert!(state.pending_restore.lock().unwrap().is_none());
        assert_eq!(fs::read(source).unwrap(), b"selection fixture");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn retained_removal_requires_the_review_token_and_cannot_remove_an_arbitrary_path() {
        let directory = std::env::temp_dir().join(format!("mutation-{}", Uuid::new_v4()));
        let state = state(&directory);
        state
            .storage
            .backup_before_clear(&state.data.lock().unwrap(), state.attachments.directory())
            .unwrap();
        let original = directory.join("recovery/library-preserved-token.sqlite3");
        fs::copy(directory.join("library.sqlite3"), &original).unwrap();
        let inventory = state.storage.recovery_inventory().unwrap();
        let entry = inventory
            .entries
            .into_iter()
            .find(|entry| entry.kind == CopyKind::Database)
            .unwrap();
        let id = entry.id.clone();
        *state.retained_copies.lock().unwrap() = vec![entry];
        assert!(retained_entry(&state, "../../library.sqlite3").is_err());
        let entry = retained_entry(&state, &id).unwrap();
        let review = state.storage.review_retained_removal(&entry).unwrap();
        *state.retained_removal.lock().unwrap() = Some(("reviewed".into(), review));
        assert!(state.remove_reviewed_copy("stale-token").is_err());
        assert!(original.exists());
        assert!(state.retained_removal.lock().unwrap().is_some());
        state.remove_reviewed_copy("reviewed").unwrap();
        assert!(!original.exists());
        assert!(state.remove_reviewed_copy("reviewed").is_err());
        assert!(directory.join("library.sqlite3").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn library_work_runs_off_the_calling_thread() {
        let caller = std::thread::current().id();
        let worker = tauri::async_runtime::block_on(blocking_library_work(|| {
            Ok(std::thread::current().id())
        }))
        .unwrap();
        assert_ne!(caller, worker);
    }

    #[test]
    fn committed_readers_wait_for_failed_mutation_to_reload_previous_data() {
        use std::sync::{mpsc, Arc};
        use std::time::Duration;
        let directory = std::env::temp_dir().join(format!("mutation-{}", Uuid::new_v4()));
        let state = Arc::new(state(&directory));
        let original = state.folders().unwrap();
        let change = state.begin_library_change().unwrap();
        state.data.lock().unwrap().folders.push(original[0].clone());
        let reader = Arc::clone(&state);
        let (started_tx, started_rx) = mpsc::channel();
        let (read_tx, read_rx) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            read_tx.send(reader.committed_folders()).unwrap();
        });
        started_rx.recv().unwrap();
        assert!(read_rx.recv_timeout(Duration::from_millis(50)).is_err());
        assert!(state.save().is_err());
        drop(change);
        assert_eq!(
            read_rx
                .recv_timeout(Duration::from_secs(2))
                .unwrap()
                .unwrap(),
            original
        );
        thread.join().unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_transaction_reloads_committed_state_and_keeps_library_usable() {
        let directory = std::env::temp_dir().join(format!("mutation-{}", Uuid::new_v4()));
        let state = state(&directory);
        let original = state.folders().unwrap();
        // A duplicate structural key fails inside the real SQLite transaction,
        // after DELETE statements, proving rollback and reload preserve the library.
        state.data.lock().unwrap().folders.push(original[0].clone());
        assert!(state.save().is_err());
        assert_eq!(state.folders().unwrap(), original);
        assert_eq!(state.storage.reload().unwrap().folders, original);
        assert!(state.begin_library_change().is_ok());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_restore_rollback_blocks_commands_until_restart_recovery() {
        let directory = std::env::temp_dir().join(format!("mutation-{}", Uuid::new_v4()));
        let state = state(&directory);
        let current = state.data.lock().unwrap().clone();
        let mut incoming = current.clone();
        incoming.folders[0].name = "Incoming library".into();
        let source = directory.join("incoming.zip");
        state
            .storage
            .export_portable(&source, &incoming, state.attachments.directory())
            .unwrap();
        let error = crate::fault_injection::scoped(
            &["restore.new-images", "restore.rollback"],
            crate::fault_injection::Action::Error,
            || {
                state.storage.restore_portable(
                    &source,
                    &current,
                    state.attachments.directory(),
                    false,
                    false,
                )
            },
        )
        .err()
        .expect("injected rollback failure");
        state.replacement_error(error);
        assert!(state.begin_library_change().is_err());
        assert!(state.folders().is_err());
        assert_eq!(state.data.lock().unwrap().folders, current.folders);
        let (_, recovered) = LibraryStorage::load_or_initialize(&directory).unwrap();
        assert_eq!(recovered.folders, current.folders);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn rejected_backup_keeps_healthy_library_usable() {
        let directory = std::env::temp_dir().join(format!("mutation-{}", Uuid::new_v4()));
        let state = state(&directory);
        let current = state.data.lock().unwrap().clone();
        let source = directory.join("invalid.zip");
        fs::write(&source, b"not a backup").unwrap();
        let error = state
            .storage
            .restore_portable(
                &source,
                &current,
                state.attachments.directory(),
                false,
                false,
            )
            .err()
            .unwrap();
        state.replacement_error(error);
        assert!(state.begin_library_change().is_ok());
        assert_eq!(state.folders().unwrap(), current.folders);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cleanup_retry_clears_warning_only_after_a_complete_scan_and_blocks_during_recovery() {
        let directory = std::env::temp_dir().join(format!("mutation-{}", Uuid::new_v4()));
        let state = state(&directory);
        let filename = format!("{}.png", "a".repeat(64));
        let image = directory.join("images").join(&filename);
        fs::create_dir(&image).unwrap();
        assert!(state.retry_attachment_cleanup().is_err());
        assert!(
            state
                .runtime_status
                .lock()
                .unwrap()
                .attachment_cleanup_warning
        );
        assert!(image.is_dir());
        fs::remove_dir(&image).unwrap();
        fs::write(&image, b"unreferenced interrupted file").unwrap();
        *state.startup_problem.lock().unwrap() = Some("recovery needed".into());
        assert!(state.retry_attachment_cleanup().is_err());
        assert!(image.exists());
        *state.startup_problem.lock().unwrap() = None;
        assert_eq!(state.retry_attachment_cleanup().unwrap(), 1);
        assert!(
            !state
                .runtime_status
                .lock()
                .unwrap()
                .attachment_cleanup_warning
        );
        assert!(!image.exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_save_and_reload_require_recovery_and_preserve_damaged_bytes() {
        let directory = std::env::temp_dir().join(format!("mutation-{}", Uuid::new_v4()));
        let state = state(&directory);
        fs::write(directory.join("library.sqlite3"), b"damaged database").unwrap();
        state.data.lock().unwrap().folders[0].name = "Unsaved change".into();
        assert!(state.save().is_err());
        assert!(state.begin_library_change().is_err());
        assert_eq!(
            fs::read(directory.join("library.sqlite3")).unwrap(),
            b"damaged database"
        );
        fs::remove_dir_all(directory).unwrap();
    }
}

#[cfg(test)]
mod restore_selection_tests {
    use crate::backup_selection::backup_digest;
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
    })
}

#[tauri::command]
async fn discard_attachments(app: AppHandle, filenames: Vec<String>) -> Result<usize, String> {
    library_worker(app, move |state| {
        if filenames.len() > 200 {
            return Err("Too many attachments were selected for cleanup".to_string());
        }
        let _change = state.begin_library_change()?;
        state.discard_attachments(&filenames)
    })
    .await
}

// ─── Clipboard ──────────────────────────────────────────────────

#[tauri::command]
async fn copy_to_clipboard(app: AppHandle, text: String) -> bool {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    library_worker(app.clone(), move |_| {
        Ok(app.clipboard().write_text(text).is_ok())
    })
    .await
    .unwrap_or(false)
}

#[tauri::command]
async fn set_theme(app: AppHandle, theme: String) -> Result<String, String> {
    library_worker(app, move |state| {
        if theme != "dark" && theme != "light" {
            return Err("Choose either the light or dark theme".to_string());
        }
        let _change = state.begin_library_change()?;
        state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?
            .theme = theme.clone();
        state.save()?;
        Ok(theme)
    })
    .await
}

#[derive(Serialize)]
struct RuntimeInfo {
    app_version: &'static str,
    platform: &'static str,
    architecture: &'static str,
    library_ready: bool,
    automatic_backup_warning: bool,
    #[serde(flatten)]
    status: RuntimeStatus,
}

#[tauri::command]
async fn get_runtime_status(app: AppHandle) -> Result<RuntimeInfo, String> {
    library_worker(app, move |state| {
        let library_ready = state
            .startup_problem
            .lock()
            .map_err(|_| "Library status is temporarily unavailable")?
            .is_none();
        let status = state
            .runtime_status
            .lock()
            .map_err(|_| "App status is temporarily unavailable")?
            .clone();
        Ok(RuntimeInfo {
            app_version: env!("CARGO_PKG_VERSION"),
            platform: std::env::consts::OS,
            architecture: std::env::consts::ARCH,
            library_ready,
            automatic_backup_warning: state.storage.has_backup_warning(),
            status,
        })
    })
    .await
}

#[tauri::command]
async fn retry_attachment_cleanup(app: AppHandle) -> Result<usize, String> {
    library_worker(app, move |state| state.retry_attachment_cleanup()).await
}

#[tauri::command]
async fn prepare_support_report(app: AppHandle) -> Result<support::SupportPreview, String> {
    library_worker(app, move |state| {
        let _change = state.begin_change()?;
        let ready = state.ensure_ready().is_ok();
        let data = state
            .data
            .lock()
            .map_err(|_| "The library summary is temporarily unavailable")?;
        let status = state
            .runtime_status
            .lock()
            .map_err(|_| "App status is temporarily unavailable")?
            .clone();
        let preview = support::SupportPreview {
            token: Uuid::new_v4().to_string(),
            report: support::SupportReport::create(
                if ready { Some(&data) } else { None },
                &status,
                state.storage.has_backup_warning(),
            ),
        };
        *state
            .support_preview
            .lock()
            .map_err(|_| "The support report is temporarily unavailable")? = Some(preview.clone());
        Ok(preview)
    })
    .await
}

#[tauri::command]
async fn cancel_support_report(app: AppHandle, token: String) -> Result<(), String> {
    library_worker(app, move |state| {
        let mut pending = state
            .support_preview
            .lock()
            .map_err(|_| "The support report is temporarily unavailable")?;
        if pending
            .as_ref()
            .is_some_and(|preview| preview.token == token)
        {
            *pending = None;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
async fn save_support_report(app: AppHandle, token: String) -> Result<bool, String> {
    library_worker(app.clone(), move |state| {
        use tauri_plugin_dialog::DialogExt;
        let report = state
            .support_preview
            .lock()
            .map_err(|_| "The support report is temporarily unavailable")?
            .as_ref()
            .filter(|preview| preview.token == token)
            .map(|preview| preview.report.clone())
            .ok_or("Review a support report before saving it")?;
        let selected = app
            .dialog()
            .file()
            .add_filter("Support report", &["json"])
            .set_file_name("Prompt-Library-Support.json")
            .blocking_save_file();
        let Some(selected) = selected else {
            return Ok(false);
        };
        let destination = selected
            .into_path()
            .map_err(|_| "The selected report location is unavailable")?;
        let library_root = state
            .attachments
            .directory()
            .parent()
            .ok_or("The library folder could not be located")?;
        support::write_report(&destination, &report, library_root)?;
        Ok(true)
    })
    .await
}

// File validation runs on a worker so the webview can announce progress.
async fn library_worker<T: Send + 'static>(
    app: AppHandle,
    operation: impl FnOnce(&AppState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    blocking_library_work(move || operation(&app.state::<AppState>())).await
}

async fn blocking_library_work<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(operation).await.map_err(|_| "The operation stopped unexpectedly. Restart the app before retrying, then check your library and retained copies.".to_string())?
}

fn retained_entry(state: &AppState, id: &str) -> Result<RetainedCopy, String> {
    state
        .retained_copies
        .lock()
        .map_err(|_| "Retained copies are temporarily unavailable")?
        .iter()
        .find(|entry| entry.id == id)
        .cloned()
        .ok_or_else(|| "Refresh the retained-copy list and choose a copy again".into())
}

#[tauri::command]
async fn list_retained_copies(app: AppHandle) -> Result<RecoveryInventory, String> {
    library_worker(app, |state| {
        let _change = state.begin_change()?;
        // A failed refresh must never leave an old actionable list behind.
        state
            .retained_copies
            .lock()
            .map_err(|_| "Retained copies are temporarily unavailable")?
            .clear();
        *state
            .retained_removal
            .lock()
            .map_err(|_| "Retained copies are temporarily unavailable")? = None;
        let inventory = state
            .storage
            .recovery_inventory()
            .map_err(|error| error.to_string())?;
        *state
            .retained_copies
            .lock()
            .map_err(|_| "Retained copies are temporarily unavailable")? =
            inventory.entries.clone();
        Ok(inventory)
    })
    .await
}

#[tauri::command]
async fn preview_retained_copy(
    app: AppHandle,
    id: String,
    image_source_id: Option<String>,
) -> Result<RestorePreview, String> {
    library_worker(app, move |state| {
        let _change = state.begin_change()?;
        *state
            .pending_restore
            .lock()
            .map_err(|_| "The backup chooser is temporarily unavailable")? = None;
        let entry = retained_entry(state, &id)?;
        let use_live = image_source_id.as_deref() == Some("live");
        let images = image_source_id
            .as_ref()
            .filter(|_| !use_live)
            .map(|id| retained_entry(state, id))
            .transpose()?;
        if images
            .as_ref()
            .is_some_and(|entry| entry.kind != CopyKind::Images)
        {
            return Err("Choose a preserved image folder".into());
        }
        let (selection, summary) = state
            .storage
            .prepare_retained_restore(&entry, images.as_ref(), use_live)
            .map_err(|error| error.to_string())?;
        let token = Uuid::new_v4().to_string();
        *state
            .pending_restore
            .lock()
            .map_err(|_| "The backup chooser is temporarily unavailable")? = Some(PendingRestore {
            token: token.clone(),
            selection,
        });
        Ok(RestorePreview { token, summary })
    })
    .await
}

#[tauri::command]
async fn keep_current_recovery_copy(app: AppHandle) -> Result<(), String> {
    library_worker(app, |state| {
        let _change = state.begin_library_change()?;
        let data = state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable")?;
        state
            .storage
            .keep_recovery_copy(&data, state.attachments.directory())
            .map_err(|error| error.to_string())?;
        Ok(())
    })
    .await
}

#[derive(Serialize)]
struct RetainedRemovalPreview {
    token: String,
    name: String,
    size_bytes: u64,
}

#[tauri::command]
async fn review_retained_removal(
    app: AppHandle,
    id: String,
) -> Result<RetainedRemovalPreview, String> {
    library_worker(app, move |state| {
        let _change = state.begin_change()?;
        *state
            .retained_removal
            .lock()
            .map_err(|_| "The removal preview is temporarily unavailable")? = None;
        let entry = retained_entry(state, &id)?;
        let review = state
            .storage
            .review_retained_removal(&entry)
            .map_err(|error| error.to_string())?;
        let token = Uuid::new_v4().to_string();
        let preview = RetainedRemovalPreview {
            token: token.clone(),
            name: entry.name,
            size_bytes: entry.size_bytes,
        };
        *state
            .retained_removal
            .lock()
            .map_err(|_| "The removal preview is temporarily unavailable")? = Some((token, review));
        Ok(preview)
    })
    .await
}

#[tauri::command]
async fn cancel_retained_removal(app: AppHandle, token: String) -> Result<(), String> {
    library_worker(app, move |state| {
        let mut pending = state
            .retained_removal
            .lock()
            .map_err(|_| "The removal preview is temporarily unavailable")?;
        if pending
            .as_ref()
            .is_some_and(|(expected, _)| *expected == token)
        {
            *pending = None;
        }
        Ok(())
    })
    .await
}

impl AppState {
    fn remove_reviewed_copy(&self, token: &str) -> Result<u64, String> {
        let _change = self.begin_change()?;
        let review = {
            let mut pending = self
                .retained_removal
                .lock()
                .map_err(|_| "The removal preview is temporarily unavailable")?;
            if pending
                .as_ref()
                .is_none_or(|(expected, _)| expected != token)
            {
                return Err("Review this removal again before continuing".into());
            }
            pending.take().unwrap().1
        };
        self.storage
            .remove_retained_copy(review)
            .map_err(|error| error.to_string())
    }
}

#[tauri::command]
async fn remove_retained_copy(app: AppHandle, token: String) -> Result<u64, String> {
    library_worker(app, move |state| state.remove_reviewed_copy(&token)).await
}

// ─── Settings Commands ──────────────────────────────────────────

#[derive(Serialize)]
pub struct Settings {
    pub shortcut: String,
    pub quickcopy_shortcut: String,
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
        quickcopy_shortcut: data.quickcopy_shortcut.clone(),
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
async fn get_settings(app: AppHandle) -> Result<Settings, String> {
    library_worker(app, |state| state.committed_settings()).await
}

#[tauri::command]
async fn set_shortcut(app: AppHandle, shortcut: String) -> Result<(), String> {
    library_worker(app.clone(), move |state| {
        let _change = state.begin_library_change()?;
        let (previous, saved_quickcopy) = {
            let data = state
                .data
                .lock()
                .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
            (data.shortcut.clone(), data.quickcopy_shortcut.clone())
        };
        let active_quickcopy = app
            .state::<AppState>()
            .runtime_status
            .lock()
            .map_err(|_| "Shortcut status is temporarily unavailable")?
            .quickcopy_shortcut
            .clone();
        if [Some(saved_quickcopy.as_str()), active_quickcopy.as_deref()]
            .into_iter()
            .flatten()
            .any(|other| same_parsed_shortcut(&shortcut, other))
        {
            return Err("Quick copy already uses that shortcut. Choose a different one.".into());
        }
        if let Err(error) = configure_shortcut(&app, &shortcut) {
            app.state::<AppState>()
                .runtime_status
                .lock()
                .map_err(|_| "Shortcut status is temporarily unavailable")?
                .reconcile_preference(&previous);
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
            app.state::<AppState>()
                .runtime_status
                .lock()
                .map_err(|_| "Shortcut status is temporarily unavailable")?
                .reconcile_preference(&previous);
            return Err(error);
        }
        Ok(())
    })
    .await
}

// A shortcut conflict must never turn an already committed restore/reset into
// an apparent failure or leave the recovery screen blocking a healthy library.
// Retain the saved preference; the conflict may disappear on the next launch.
fn configure_shortcut_after_restore(app: &AppHandle, shortcut: &str) {
    if let Err(error) = configure_shortcut(app, shortcut) {
        eprintln!("Could not activate the restored shortcut: {error}");
        if let Err(error) = configure_shortcut(app, &default_shortcut()) {
            eprintln!("Could not activate the default shortcut: {error}");
        }
    }
    if let Ok(mut status) = app.state::<AppState>().runtime_status.lock() {
        status.reconcile_preference(shortcut);
    }
}

struct NativeShortcutRegistrar<'a>(&'a AppHandle, &'static str);
impl ShortcutRegistrar for NativeShortcutRegistrar<'_> {
    fn register(&mut self, shortcut: &str) -> Result<(), String> {
        use tauri_plugin_global_shortcut::GlobalShortcutExt;
        let parsed: tauri_plugin_global_shortcut::Shortcut = shortcut
            .parse()
            .map_err(|error| format!("That shortcut is not valid: {error:?}"))?;
        let handle = self.0.clone();
        let event_name = self.1;
        self.0
            .global_shortcut()
            .on_shortcut(parsed, move |_app, _shortcut, event| {
                if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                    let _ = handle.emit(event_name, ());
                }
            })
            .map_err(|error| format!("The shortcut could not be registered: {error}"))
    }
    fn unregister(&mut self, shortcut: &str) -> Result<(), String> {
        use tauri_plugin_global_shortcut::GlobalShortcutExt;
        self.0
            .global_shortcut()
            .unregister(shortcut)
            .map_err(|error| format!("The previous shortcut could not be released: {error}"))
    }
}

fn configure_shortcut(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let parsed: tauri_plugin_global_shortcut::Shortcut = shortcut
        .parse()
        .map_err(|error| format!("That shortcut is not valid: {error:?}"))?;
    let state = app.state::<AppState>();
    let mut status = state
        .runtime_status
        .lock()
        .map_err(|_| "Shortcut status is temporarily unavailable")?;
    if status.shortcut_state == ShortcutState::NeedsAttention {
        return Err(
            "Restart the app before changing the shortcut again. Your library is safe".into(),
        );
    }
    let previous = status
        .active_shortcut
        .clone()
        .filter(|key| app.global_shortcut().is_registered(key.as_str()));
    if previous
        .as_ref()
        .and_then(|key| key.parse::<tauri_plugin_global_shortcut::Shortcut>().ok())
        .is_some_and(|old| old == parsed)
    {
        status.activated(shortcut);
        return Ok(());
    }
    if previous.is_none() {
        status.active_shortcut = None;
        status.shortcut_state = ShortcutState::Unavailable;
    }
    match operations::replace_registration(
        &mut NativeShortcutRegistrar(app, "open-quicksave"),
        previous.as_deref(),
        shortcut,
    ) {
        Ok(()) => {
            status.activated(shortcut);
            Ok(())
        }
        Err(error) => {
            if error.needs_restart {
                status.shortcut_state = ShortcutState::NeedsAttention;
            }
            Err(error.message)
        }
    }
}

fn same_parsed_shortcut(a: &str, b: &str) -> bool {
    operations::same_shortcut::<tauri_plugin_global_shortcut::Shortcut>(a, b)
}

#[tauri::command]
async fn set_quickcopy_shortcut(app: AppHandle, shortcut: String) -> Result<(), String> {
    let shortcut = shortcut.trim().to_string();
    library_worker(app.clone(), move |state| {
        let _change = state.begin_library_change()?;
        let (previous, quicksave) = {
            let data = state
                .data
                .lock()
                .map_err(|_| "The prompt library is temporarily unavailable".to_string())?;
            (data.quickcopy_shortcut.clone(), data.shortcut.clone())
        };
        if let Err(error) = configure_quickcopy_shortcut(&app, &shortcut, &quicksave) {
            app.state::<AppState>()
                .runtime_status
                .lock()
                .map_err(|_| "Shortcut status is temporarily unavailable")?
                .reconcile_quickcopy(&previous);
            return Err(error);
        }

        state
            .data
            .lock()
            .map_err(|_| "The prompt library is temporarily unavailable".to_string())?
            .quickcopy_shortcut = shortcut;
        if let Err(error) = state.save() {
            if let Err(restore_error) = configure_quickcopy_shortcut(&app, &previous, &quicksave) {
                eprintln!("Could not restore the previous quick copy shortcut: {restore_error}");
            }
            app.state::<AppState>()
                .runtime_status
                .lock()
                .map_err(|_| "Shortcut status is temporarily unavailable")?
                .reconcile_quickcopy(&previous);
            return Err(error);
        }
        Ok(())
    })
    .await
}

/// Restore and reset replace both preferences at once. Quick copy is released
/// first so a library that swaps the two shortcuts lets quick save win, then
/// quick copy is applied against the quick save shortcut actually chosen.
fn configure_shortcuts_after_restore(app: &AppHandle, data: &AppData) {
    release_quickcopy_before_restore(app);
    configure_shortcut_after_restore(app, &data.shortcut);
    configure_quickcopy_after_restore(app, &data.quickcopy_shortcut, &data.shortcut);
}

fn release_quickcopy_before_restore(app: &AppHandle) {
    if let Err(error) = configure_quickcopy_shortcut(app, "", "") {
        eprintln!("Could not release the quick copy shortcut: {error}");
    }
}

// Like quick save, a conflict must not fail a committed restore. Unlike quick
// save there is no fallback: the default could take keys the user moved away
// from, so quick copy stays off until the user picks a shortcut that works.
fn configure_quickcopy_after_restore(app: &AppHandle, shortcut: &str, quicksave: &str) {
    if let Err(error) = configure_quickcopy_shortcut(app, shortcut, quicksave) {
        eprintln!("Could not activate the restored quick copy shortcut: {error}");
        if let Err(error) = configure_quickcopy_shortcut(app, "", quicksave) {
            eprintln!("Could not turn the quick copy shortcut off: {error}");
        }
    }
    if let Ok(mut status) = app.state::<AppState>().runtime_status.lock() {
        status.reconcile_quickcopy(shortcut);
    }
}

fn configure_quickcopy_shortcut(
    app: &AppHandle,
    shortcut: &str,
    saved_quicksave: &str,
) -> Result<(), String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let turning_off = shortcut.trim().is_empty();
    let parsed = if turning_off {
        None
    } else {
        Some(
            shortcut
                .parse::<tauri_plugin_global_shortcut::Shortcut>()
                .map_err(|error| format!("That shortcut is not valid: {error:?}"))?,
        )
    };
    let state = app.state::<AppState>();
    let mut status = state
        .runtime_status
        .lock()
        .map_err(|_| "Shortcut status is temporarily unavailable")?;
    if status.quickcopy_state == ShortcutState::NeedsAttention {
        return Err(
            "Restart the app before changing the quick copy shortcut again. Your library is safe"
                .into(),
        );
    }
    if !turning_off
        && [Some(saved_quicksave), status.active_shortcut.as_deref()]
            .into_iter()
            .flatten()
            .any(|quicksave| same_parsed_shortcut(shortcut, quicksave))
    {
        return Err("Quick save already uses that shortcut. Choose a different one.".into());
    }
    let previous = status
        .quickcopy_shortcut
        .clone()
        .filter(|key| app.global_shortcut().is_registered(key.as_str()));
    if let Some(parsed) = parsed {
        if previous
            .as_ref()
            .and_then(|key| key.parse::<tauri_plugin_global_shortcut::Shortcut>().ok())
            .is_some_and(|old| old == parsed)
        {
            status.quickcopy_activated(shortcut);
            return Ok(());
        }
    }
    if previous.is_none() {
        status.quickcopy_shortcut = None;
        status.quickcopy_state = ShortcutState::Unavailable;
    }
    match operations::set_quickcopy_registration(
        &mut NativeShortcutRegistrar(app, "open-quickcopy"),
        previous.as_deref(),
        shortcut,
    ) {
        Ok(()) if turning_off => {
            status.quickcopy_shortcut = None;
            status.quickcopy_state = ShortcutState::Unavailable;
            Ok(())
        }
        Ok(()) => {
            status.quickcopy_activated(shortcut);
            Ok(())
        }
        Err(error) => {
            if error.needs_restart {
                status.quickcopy_state = ShortcutState::NeedsAttention;
            }
            Err(error.message)
        }
    }
}

// ─── Backup and Restore ────────────────────────────────────────

#[tauri::command]
async fn backup_library(app: AppHandle) -> Result<Option<PortableBackupSummary>, String> {
    library_worker(app.clone(), move |state| {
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
        let _change = state.begin_library_change()?;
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
    })
    .await
}

#[derive(Serialize)]
struct RestorePreview {
    token: String,
    summary: PortableBackupSummary,
}

#[tauri::command]
async fn choose_backup_for_restore(app: AppHandle) -> Result<Option<RestorePreview>, String> {
    library_worker(app.clone(), move |state| {
        use tauri_plugin_dialog::DialogExt;

        *state
            .pending_restore
            .lock()
            .map_err(|_| "The backup chooser is temporarily unavailable".to_string())? = None;

        let selected = app
            .dialog()
            .file()
            .add_filter("Prompt Library backup", &["zip"])
            .set_directory(
                state
                    .attachments
                    .directory()
                    .parent()
                    .unwrap()
                    .join("recovery"),
            )
            .blocking_pick_file();
        let Some(selected) = selected else {
            return Ok(None);
        };
        let source = selected
            .into_path()
            .map_err(|error| format!("The selected backup file is not available: {error}"))?;
        let selection = BackupSelection::capture(
            &source,
            state
                .attachments
                .directory()
                .parent()
                .ok_or("The local backup folder could not be located")?,
        )?;
        let mut summary = state
            .storage
            .preview_portable(selection.path())
            .map_err(|error| error.to_string())?;
        summary.path = source.to_string_lossy().to_string();
        let token = uuid::Uuid::new_v4().to_string();
        *state
            .pending_restore
            .lock()
            .map_err(|_| "The backup chooser is temporarily unavailable".to_string())? =
            Some(PendingRestore {
                token: token.clone(),
                selection,
            });
        Ok(Some(RestorePreview { token, summary }))
    })
    .await
}

#[tauri::command]
async fn cancel_backup_restore(app: AppHandle, token: String) -> Result<(), String> {
    library_worker(app, move |state| state.cancel_restore_selection(&token)).await
}

#[tauri::command]
async fn restore_library(
    app: AppHandle,
    token: String,
    allow_incomplete: bool,
) -> Result<PortableBackupSummary, String> {
    library_worker(app.clone(), move |state| {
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
        pending.selection.verify()?;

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
                pending.selection.path(),
                &current_data,
                state.attachments.directory(),
                recovering_startup,
                allow_incomplete,
            )
            .map_err(|error| state.replacement_error(error))?;
        *current_data = outcome.data;

        configure_shortcuts_after_restore(&app, &current_data);

        if recovering_startup {
            *state
                .startup_problem
                .lock()
                .map_err(|_| "The prompt library is temporarily unavailable".to_string())? = None;
        }

        let _ = app.emit("folders-changed", ());
        let mut summary = outcome.summary;
        summary.path = pending.selection.source().to_string_lossy().to_string();
        Ok(summary)
    })
    .await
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
async fn set_appearance_settings(
    app: AppHandle,
    settings: AppearanceSettingsInput,
) -> Result<Settings, String> {
    library_worker(app, move |state| {
        if !settings.background_filename.is_empty()
            && !valid_filename(&settings.background_filename)
        {
            return Err("That background attachment name is not valid".to_string());
        }
        let _change = state.begin_library_change()?;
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
    })
    .await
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

    let webview_data_directory = app
        .try_state::<WebviewDataDirectory>()
        .and_then(|directory| directory.0.clone());
    let build_quicksave = || {
        let builder =
            WebviewWindowBuilder::new(app, "quicksave", WebviewUrl::App("quicksave.html".into()))
                .title("Quick Save")
                .inner_size(460.0, 520.0)
                .resizable(false)
                .decorations(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .center();
        match &webview_data_directory {
            Some(directory) => builder.data_directory(directory.clone()),
            None => builder,
        }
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

const QUICKCOPY_SIZE: (f64, f64) = (420.0, 480.0);

/// Set when the quick copy window gains focus after being shown. A blur only
/// hides the window once this is set, so a focus change that lands while the
/// window is still opening (the tray click itself, or the previous app losing
/// focus) cannot hide it before the user has seen it.
struct QuickCopyFocused(std::sync::atomic::AtomicBool);

/// Windows reports a double click as up, double click, up. The time of the
/// last double click lets the trailing up be ignored, so opening the main
/// window does not also reopen quick copy on top of it.
struct TrayDoubleClick(Mutex<Option<std::time::Instant>>);

/// When quick copy last hid itself on blur. Clicking the tray icon blurs the
/// window before the click arrives, so a click straight after that hide is
/// the user closing it, not asking to reopen it.
struct QuickCopyBlurHidden(Mutex<Option<std::time::Instant>>);

const TOGGLE_WINDOW: std::time::Duration = std::time::Duration::from_millis(300);

/// A tray click closes an open quick copy window and opens a closed one.
fn toggle_quickcopy_from_tray(app: &AppHandle, icon: quickcopy::Area) {
    if let Some(window) = app.get_webview_window("quickcopy") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            return;
        }
    }
    let just_hidden = app
        .try_state::<QuickCopyBlurHidden>()
        .and_then(|state| state.0.lock().ok().and_then(|mut last| last.take()))
        .is_some_and(|hidden| hidden.elapsed() < TOGGLE_WINDOW);
    if !just_hidden {
        open_quickcopy_window(app, Some(icon));
    }
}

fn follows_tray_double_click(app: &AppHandle) -> bool {
    app.try_state::<TrayDoubleClick>()
        .and_then(|state| state.0.lock().ok().and_then(|mut last| last.take()))
        .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(500))
}

#[tauri::command]
fn close_quickcopy(app: AppHandle) {
    if let Some(window) = app.get_webview_window("quickcopy") {
        let _ = window.hide();
    }
}

#[tauri::command]
fn open_main_window(app: AppHandle) {
    show_main_window(&app);
    if let Some(window) = app.get_webview_window("quickcopy") {
        let _ = window.hide();
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn reset_quickcopy_focus(app: &AppHandle) {
    if let Some(focused) = app.try_state::<QuickCopyFocused>() {
        focused.0.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

fn monitor_work_area(monitor: &tauri::Monitor) -> quickcopy::Area {
    let area = monitor.work_area();
    quickcopy::Area {
        x: area.position.x,
        y: area.position.y,
        width: i32::try_from(area.size.width).unwrap_or(i32::MAX),
        height: i32::try_from(area.size.height).unwrap_or(i32::MAX),
    }
}

/// Place the window beside the tray icon when there is one, otherwise in the
/// upper third of the monitor under the cursor.
fn position_quickcopy(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    icon: Option<quickcopy::Area>,
) {
    let point = match icon {
        Some(icon) => Some((
            f64::from(icon.x) + f64::from(icon.width) / 2.0,
            f64::from(icon.y) + f64::from(icon.height) / 2.0,
        )),
        None => app
            .cursor_position()
            .ok()
            .map(|cursor| (cursor.x, cursor.y)),
    };
    let monitor = point
        .and_then(|(x, y)| app.monitor_from_point(x, y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };
    let scale = monitor.scale_factor();
    let size = (
        (QUICKCOPY_SIZE.0 * scale).round() as i32,
        (QUICKCOPY_SIZE.1 * scale).round() as i32,
    );
    let gap = (8.0 * scale).round() as i32;
    let area = monitor_work_area(&monitor);
    let (x, y) = match icon {
        Some(icon) => quickcopy::anchor(icon, size, area, gap),
        None => quickcopy::centred(size, area),
    };
    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
}

fn open_quickcopy_window(app: &AppHandle, icon: Option<quickcopy::Area>) {
    if let Some(window) = app.get_webview_window("quickcopy") {
        position_quickcopy(app, &window, icon);
        reset_quickcopy_focus(app);
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit_to("quickcopy", "quickcopy-opened", ());
        return;
    }

    let webview_data_directory = app
        .try_state::<WebviewDataDirectory>()
        .and_then(|directory| directory.0.clone());
    let build_quickcopy = || {
        let builder =
            WebviewWindowBuilder::new(app, "quickcopy", WebviewUrl::App("quickcopy.html".into()))
                .title("Quick Copy")
                .inner_size(QUICKCOPY_SIZE.0, QUICKCOPY_SIZE.1)
                .resizable(false)
                .decorations(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .visible(false);
        match &webview_data_directory {
            Some(directory) => builder.data_directory(directory.clone()),
            None => builder,
        }
    };

    let builder = if let Some(icon) = app.default_window_icon().cloned() {
        match build_quickcopy().icon(icon) {
            Ok(builder) => builder,
            Err(_) => build_quickcopy(),
        }
    } else {
        build_quickcopy()
    };

    let Ok(window) = builder.build() else {
        return;
    };
    let handle = app.clone();
    let hide_target = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Focused(focused) = event {
            let Some(state) = handle.try_state::<QuickCopyFocused>() else {
                return;
            };
            if *focused {
                state.0.store(true, std::sync::atomic::Ordering::SeqCst);
            } else if state.0.swap(false, std::sync::atomic::Ordering::SeqCst) {
                // Hide rather than close so the next open is instant.
                let _ = hide_target.hide();
                if let Some(hidden) = handle.try_state::<QuickCopyBlurHidden>() {
                    if let Ok(mut last) = hidden.0.lock() {
                        *last = Some(std::time::Instant::now());
                    }
                }
            }
        }
    });
    position_quickcopy(app, &window, icon);
    reset_quickcopy_focus(app);
    let _ = window.show();
    let _ = window.set_focus();
}

fn tray_icon_area(
    app: &AppHandle,
    rect: &tauri::Rect,
    position: &tauri::PhysicalPosition<f64>,
) -> quickcopy::Area {
    // The tray reports a physical rect on macOS and Windows; the scale only
    // matters if a platform ever hands back logical units.
    let scale = app
        .monitor_from_point(position.x, position.y)
        .ok()
        .flatten()
        .map(|monitor| monitor.scale_factor())
        .unwrap_or(1.0);
    let origin = rect.position.to_physical::<i32>(scale);
    let size = rect.size.to_physical::<i32>(scale);
    quickcopy::Area {
        x: origin.x,
        y: origin.y,
        width: size.width,
        height: size.height,
    }
}

// ─── Organisation Commands ──────────────────────────────────────

#[tauri::command]
async fn toggle_favorite(
    app: AppHandle,
    folder_id: String,
    prompt_id: String,
) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        let _change = state.begin_library_change()?;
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
    })
    .await
}

#[tauri::command]
async fn set_folder_color(
    app: AppHandle,
    id: String,
    color: String,
) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        if !(color.is_empty()
            || (color.len() == 7
                && color.starts_with('#')
                && color[1..]
                    .chars()
                    .all(|character| character.is_ascii_hexdigit())))
        {
            return Err("Choose a valid folder colour".to_string());
        }
        let _change = state.begin_library_change()?;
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
    })
    .await
}

#[tauri::command]
async fn reorder_folders(app: AppHandle, folder_ids: Vec<String>) -> Result<Vec<Folder>, String> {
    library_worker(app, move |state| {
        let _change = state.begin_library_change()?;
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
    })
    .await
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
    // Portable mode is decided before any window exists. Only the Windows
    // release ships the marker.
    let portable_dir = if cfg!(windows) {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().and_then(portable::data_dir))
    } else {
        None
    };
    let portable_ready = portable_dir.as_deref().map(portable::prepare);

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
        .setup(move |app| {
            if let (Some(dir), Some(Err(error))) = (&portable_dir, &portable_ready) {
                // Never fall back to the per-user folder here: that would
                // quietly start a second library and hide this one.
                use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                eprintln!("Portable data folder is not writable: {error}");
                let handle = app.handle().clone();
                app.dialog()
                    .message(portable::unwritable_message(dir))
                    .title("Prompt Library Desktop")
                    .kind(MessageDialogKind::Error)
                    .show(move |_| handle.exit(1));
                return Ok(());
            }
            let app_data_dir = match &portable_dir {
                Some(dir) => dir.clone(),
                None => app
                    .path()
                    .app_data_dir()
                    .expect("Failed to get app data dir"),
            };
            fs::create_dir_all(&app_data_dir)?;
            if let Err(error) = BackupSelection::cleanup_abandoned(&app_data_dir) {
                eprintln!("Could not clean up a temporary backup selection: {error}");
            }

            let (storage, data, mut startup_problem) =
                match LibraryStorage::load_or_initialize(&app_data_dir) {
                    Ok((storage, data)) => (storage, data, None),
                    Err(error) => (
                        LibraryStorage::for_directory(&app_data_dir),
                        AppData::default(),
                        Some(error.to_string()),
                    ),
                };
            let image_directory = app_data_dir.join("images");
            if portable_dir.is_some() {
                app.asset_protocol_scope()
                    .allow_directory(&image_directory, true)?;
            }
            let attachments = match AttachmentStore::new(image_directory.clone()) {
                Ok(store) => store,
                Err(error) => {
                    startup_problem.get_or_insert_with(|| format!("Your library files were kept, but the image folder could not be opened: {error}. Use library recovery or contact support"));
                    AttachmentStore::for_directory(image_directory)
                }
            };
            let mut runtime_status = RuntimeStatus::default();
            if startup_problem.is_none() {
                if let Err(error) = attachments.cleanup_orphaned_content_files(&data) {
                    runtime_status.attachment_cleanup_warning = true;
                    eprintln!(
                        "Could not clean up attachments left by an interrupted edit: {error}"
                    );
                }
            }

            let shortcut_str = data.shortcut.clone();
            let quickcopy_str = data.quickcopy_shortcut.clone();
            let library_ready = startup_problem.is_none();

            app.manage(AppState {
                data: Mutex::new(data),
                mutation: Mutex::new(()),
                storage,
                attachments,
                startup_problem: Mutex::new(startup_problem),
                pending_restore: Mutex::new(None),
                runtime_status: Mutex::new(runtime_status),
                support_preview: Mutex::new(None),
                retained_copies: Mutex::new(Vec::new()),
                retained_removal: Mutex::new(None),
            });

            // The main window is declared with `"create": false` so that it is
            // built here, after the library state exists, and so that portable
            // mode can keep the webview profile beside the library instead of
            // in the per-user folder.
            let webview_data_directory = portable_dir.as_ref().map(|dir| dir.join("webview"));
            app.manage(WebviewDataDirectory(webview_data_directory.clone()));
            app.manage(QuickCopyFocused(std::sync::atomic::AtomicBool::new(false)));
            app.manage(TrayDoubleClick(Mutex::new(None)));
            app.manage(QuickCopyBlurHidden(Mutex::new(None)));
            let main_window_config = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == "main")
                .cloned()
                .ok_or("The main window is missing from the application configuration")?;
            let main_window = WebviewWindowBuilder::from_config(app.handle(), &main_window_config)?;
            let main_window = match webview_data_directory {
                Some(directory) => main_window.data_directory(directory),
                None => main_window,
            };
            let window = main_window.build()?;
            if let Some(icon) = app.default_window_icon().cloned() {
                let _ = window.set_icon(icon);
            }

            // ─── System Tray ───
            let show_item =
                MenuItem::with_id(app, "show", "Open Prompt Library", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            // Left click opens quick copy; the menu stays on right click.
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip("Prompt Library Desktop")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        rect,
                        position,
                        ..
                    } => {
                        let app = tray.app_handle();
                        if follows_tray_double_click(app) {
                            return;
                        }
                        let icon = tray_icon_area(app, &rect, &position);
                        toggle_quickcopy_from_tray(app, icon);
                    }
                    // Windows only: keeps the old double-click habit working.
                    TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        let app = tray.app_handle();
                        if let Some(state) = app.try_state::<TrayDoubleClick>() {
                            if let Ok(mut last) = state.0.lock() {
                                *last = Some(std::time::Instant::now());
                            }
                        }
                        show_main_window(app);
                        if let Some(window) = app.get_webview_window("quickcopy") {
                            let _ = window.hide();
                        }
                    }
                    _ => {}
                })
                .build(app)?;

            // Activate preferences consistently and expose fallback/unavailable state.
            if library_ready {
                configure_shortcut_after_restore(app.handle(), &shortcut_str);
                configure_quickcopy_after_restore(app.handle(), &quickcopy_str, &shortcut_str);
            }

            // Listen for the quicksave event on the main thread
            let app_handle2 = app.handle().clone();
            app.listen("open-quicksave", move |_event| {
                open_quicksave_window(&app_handle2);
            });
            let app_handle3 = app.handle().clone();
            app.listen("open-quickcopy", move |_event| {
                open_quickcopy_window(&app_handle3, None);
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
            get_runtime_status,
            list_retained_copies,
            keep_current_recovery_copy,
            preview_retained_copy,
            review_retained_removal,
            cancel_retained_removal,
            remove_retained_copy,
            prepare_support_report,
            cancel_support_report,
            save_support_report,
            retry_attachment_cleanup,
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
            get_image_preview,
            select_images,
            read_clipboard_image,
            discard_attachments,
            copy_to_clipboard,
            set_theme,
            get_settings,
            set_shortcut,
            set_quickcopy_shortcut,
            set_appearance_settings,
            backup_library,
            choose_backup_for_restore,
            cancel_backup_restore,
            restore_library,
            add_starter_prompts,
            reset_library,
            close_quicksave,
            close_quickcopy,
            open_main_window,
            window_minimize,
            window_maximize,
            window_close,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
