//! Explicitly allowlisted diagnostics. Never serialize AppData, settings, OS
//! errors, attachment names, paths, clipboard contents or shortcut key strings.
use crate::{
    operations::{RuntimeStatus, ShortcutState},
    AppData,
};
use serde::Serialize;
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct SupportReport {
    format: &'static str,
    format_version: u8,
    app_version: &'static str,
    platform: &'static str,
    architecture: &'static str,
    library_ready: bool,
    folder_count: Option<usize>,
    prompt_count: Option<usize>,
    referenced_image_count: Option<usize>,
    automatic_backup_warning: bool,
    attachment_cleanup_warning: bool,
    shortcut_state: ShortcutState,
}

impl SupportReport {
    pub fn create(data: Option<&AppData>, runtime: &RuntimeStatus, backup_warning: bool) -> Self {
        let counts = data.map(|data| {
            let mut names = HashSet::new();
            let mut prompts = 0;
            for folder in &data.folders {
                prompts += folder.prompts.len();
                for prompt in &folder.prompts {
                    names.extend(prompt.images.iter().map(String::as_str));
                }
            }
            for name in [&data.main_background, &data.sidebar_background] {
                if !name.is_empty() {
                    names.insert(name.as_str());
                }
            }
            (data.folders.len(), prompts, names.len())
        });
        Self {
            format: "prompt-library-support",
            format_version: 1,
            app_version: env!("CARGO_PKG_VERSION"),
            platform: std::env::consts::OS,
            architecture: std::env::consts::ARCH,
            library_ready: data.is_some(),
            folder_count: counts.map(|value| value.0),
            prompt_count: counts.map(|value| value.1),
            referenced_image_count: counts.map(|value| value.2),
            automatic_backup_warning: backup_warning,
            attachment_cleanup_warning: runtime.attachment_cleanup_warning,
            shortcut_state: runtime.shortcut_state,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct SupportPreview {
    pub token: String,
    pub report: SupportReport,
}

pub fn write_report(
    destination: &Path,
    report: &SupportReport,
    library_root: &Path,
) -> Result<(), String> {
    let parent = destination
        .parent()
        .ok_or("Choose a folder for the support report")?;
    let parent =
        fs::canonicalize(parent).map_err(|_| "Choose an existing folder for the support report")?;
    let protected = fs::canonicalize(library_root)
        .map_err(|_| "The library folder could not be checked. Your report was not saved")?;
    if parent.starts_with(protected) {
        return Err("Choose a location outside the app's library folder, such as Documents".into());
    }
    match fs::symlink_metadata(destination) {
        Ok(metadata) if !metadata.file_type().is_file() => {
            return Err(
                "Choose a regular file name for the support report, rather than a folder or link"
                    .into(),
            )
        }
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err("The report location could not be checked".into())
        }
        _ => {}
    }
    let temporary = parent.join(format!(
        ".prompt-library-report-{}.tmp",
        uuid::Uuid::new_v4()
    ));
    let previous = parent.join(format!(
        ".prompt-library-report-previous-{}.tmp",
        uuid::Uuid::new_v4()
    ));
    let contents =
        serde_json::to_vec_pretty(report).map_err(|_| "The report could not be prepared")?;
    let written = (|| -> std::io::Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(&contents)?;
        file.sync_all()?;
        #[cfg(test)]
        crate::fault_injection::checkpoint("support.prepared")?;
        Ok(())
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
        return Err("The support report could not be saved. Any previous file was left unchanged. Choose another location or check free space".into());
    }
    let existed = destination.exists();
    if existed && fs::rename(destination, &previous).is_err() {
        let _ = fs::remove_file(&temporary);
        return Err(
            "The previous file could not be replaced. It was left unchanged. Choose another name"
                .into(),
        );
    }
    #[cfg(test)]
    let publish_ready = crate::fault_injection::checkpoint("support.install");
    #[cfg(not(test))]
    let publish_ready: std::io::Result<()> = Ok(());
    let installed = publish_ready.and_then(|()| fs::rename(&temporary, destination));
    if installed.is_err() {
        let _ = fs::remove_file(&temporary);
        if existed && fs::rename(&previous, destination).is_err() {
            return Err(format!("The report could not be saved. Your previous file is preserved at '{}'; keep it for recovery", previous.display()));
        }
        return Err("The report could not be saved. Any previous file was put back. Choose another location".into());
    }
    #[cfg(unix)]
    fs::File::open(&parent).and_then(|file| file.sync_all()).map_err(|_| "The report was written but the folder could not be synced. Keep the previous copy and try another location")?;
    if existed {
        let _ = fs::remove_file(previous);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fault_injection::{self, Action},
        Prompt,
    };

    fn report() -> SupportReport {
        SupportReport::create(Some(&AppData::default()), &RuntimeStatus::default(), false)
    }
    fn directory() -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("support-report-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(path.join("library")).unwrap();
        path
    }

    #[test]
    fn diagnostics_exclude_private_library_fields_and_shortcut_values() {
        let mut data = AppData::default();
        data.folders[0].id = "CANARY_ID".into();
        data.folders[0].name = "CANARY_FOLDER".into();
        data.folders[0].prompts.push(Prompt {
            id: "CANARY_PROMPT_ID".into(),
            name: "CANARY_NAME".into(),
            text: "CANARY_TEXT".into(),
            tags: vec!["CANARY_TAG".into()],
            images: vec!["CANARY_FILENAME.png".into()],
            created_at: "CANARY_DATE".into(),
            updated_at: "CANARY_UPDATED".into(),
            favorite: true,
        });
        data.main_background = "CANARY_BACKGROUND.png".into();
        data.shortcut = "CANARY_KEY".into();
        data.quickcopy_shortcut = "CANARY_SAVED_QUICKCOPY_KEY".into();
        let runtime = RuntimeStatus {
            active_shortcut: Some("CANARY_ACTIVE_KEY".into()),
            quickcopy_shortcut: Some("CANARY_QUICKCOPY_KEY".into()),
            ..RuntimeStatus::default()
        };
        let encoded =
            serde_json::to_string(&SupportReport::create(Some(&data), &runtime, true)).unwrap();
        assert!(!encoded.contains("CANARY"));
        let value: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(value["prompt_count"], 1);
        assert_eq!(value["referenced_image_count"], 2);
        assert_eq!(value["automatic_backup_warning"], true);
        assert_eq!(
            value.as_object().unwrap().len(),
            12,
            "allowlist expansion needs privacy review"
        );
    }
    #[test]
    fn recovery_report_never_claims_placeholder_data_is_an_empty_library() {
        let value = serde_json::to_value(SupportReport::create(
            None,
            &RuntimeStatus::default(),
            false,
        ))
        .unwrap();
        assert_eq!(value["library_ready"], false);
        for key in ["folder_count", "prompt_count", "referenced_image_count"] {
            assert!(value[key].is_null());
        }
    }
    #[test]
    fn report_round_trip_and_failed_writes_preserve_previous_files() {
        let directory = directory();
        let output = directory.join("report.json");
        let expected = report();
        write_report(&output, &expected, &directory.join("library")).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(&output).unwrap()).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
        for point in ["support.prepared", "support.install"] {
            fs::write(&output, b"previous user file").unwrap();
            assert!(
                fault_injection::scoped(&[point], Action::Error, || write_report(
                    &output,
                    &report(),
                    &directory.join("library")
                ))
                .is_err()
            );
            assert_eq!(fs::read(&output).unwrap(), b"previous user file");
            assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
        }
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn report_cannot_overwrite_library_data_or_directories() {
        let directory = directory();
        let library = directory.join("library");
        fs::write(library.join("library.sqlite3"), b"original library").unwrap();
        assert!(write_report(&library.join("library.sqlite3"), &report(), &library).is_err());
        assert!(write_report(&library, &report(), &library).is_err());
        assert_eq!(
            fs::read(library.join("library.sqlite3")).unwrap(),
            b"original library"
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&library, directory.join("alias")).unwrap();
            assert!(write_report(
                &directory.join("alias/library.sqlite3"),
                &report(),
                &library
            )
            .is_err());
            std::os::unix::fs::symlink(
                library.join("library.sqlite3"),
                directory.join("link.json"),
            )
            .unwrap();
            assert!(write_report(&directory.join("link.json"), &report(), &library).is_err());
        }
        assert_eq!(
            fs::read(library.join("library.sqlite3")).unwrap(),
            b"original library"
        );
        fs::remove_dir_all(directory).unwrap();
    }
}
