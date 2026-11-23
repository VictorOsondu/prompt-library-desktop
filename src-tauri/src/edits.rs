//! Compare the user's reviewed row/scope before mutating committed memory.
use crate::{now_iso, Folder, Prompt};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PromptUpdate {
    pub expected_prompt: Prompt,
    pub name: String,
    pub text: String,
    pub tags: Vec<String>,
    pub images: Vec<String>,
}

fn prompt_index(folder: &Folder, id: &str, expected: &Prompt) -> Result<usize, String> {
    let index = folder.prompts.iter().position(|prompt| prompt.id == id)
        .ok_or("That prompt is no longer available. Your draft was kept. Copy your changes before closing it")?;
    if folder.prompts[index] != *expected {
        return Err("This prompt changed while you were working. Your draft was kept. Copy your changes, then reopen the latest prompt before saving or deleting".into());
    }
    Ok(index)
}

pub(crate) fn update_prompt(
    folder: &mut Folder,
    id: &str,
    update: PromptUpdate,
) -> Result<Vec<String>, String> {
    let index = prompt_index(folder, id, &update.expected_prompt)?;
    let prompt = &mut folder.prompts[index];
    let previous = prompt.images.clone();
    prompt.name = update.name;
    prompt.text = update.text;
    prompt.tags = update.tags;
    prompt.images = update.images;
    prompt.updated_at = now_iso();
    Ok(previous)
}

pub(crate) fn remove_prompt(
    folder: &mut Folder,
    id: &str,
    expected: &Prompt,
) -> Result<Vec<String>, String> {
    let index = prompt_index(folder, id, expected)?;
    Ok(folder.prompts.remove(index).images)
}

pub(crate) fn remove_folder(
    folders: &mut Vec<Folder>,
    id: &str,
    expected_name: &str,
    expected_ids: &[String],
) -> Result<Vec<String>, String> {
    if folders.len() == 1 {
        return Err("Keep at least one folder in your library".into());
    }
    let index = folders
        .iter()
        .position(|folder| folder.id == id)
        .ok_or("That folder could not be found")?;
    let folder = &folders[index];
    let mut actual = folder
        .prompts
        .iter()
        .map(|prompt| prompt.id.as_str())
        .collect::<Vec<_>>();
    let mut expected = expected_ids.iter().map(String::as_str).collect::<Vec<_>>();
    actual.sort_unstable();
    expected.sort_unstable();
    if folder.name != expected_name || actual != expected {
        return Err("This folder changed after you reviewed it. Nothing was deleted. Review its current prompts before deleting it".into());
    }
    Ok(folders
        .remove(index)
        .prompts
        .into_iter()
        .flat_map(|prompt| prompt.images)
        .collect())
}

pub(crate) fn rename_folder(
    folders: &mut [Folder],
    id: &str,
    expected_name: &str,
    name: String,
) -> Result<(), String> {
    let folder = folders
        .iter_mut()
        .find(|folder| folder.id == id)
        .ok_or("That folder could not be found")?;
    if folder.name != expected_name {
        return Err("This folder was renamed while you were working. Your proposed name was kept; reopen the current folder before saving".into());
    }
    folder.name = name;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder() -> Folder {
        Folder {
            id: "folder".into(),
            name: "Folder".into(),
            color: String::new(),
            prompts: vec![Prompt {
                id: "prompt".into(),
                name: "Original".into(),
                text: "Original text".into(),
                tags: vec!["original".into()],
                images: vec!["original.png".into()],
                favorite: true,
                created_at: "2026-11-09T12:00:00Z".into(),
                updated_at: "2026-11-09T12:00:00Z".into(),
            }],
        }
    }
    fn update(expected_prompt: Prompt) -> PromptUpdate {
        PromptUpdate {
            expected_prompt,
            name: "Draft name".into(),
            text: "Draft text".into(),
            tags: vec!["draft".into()],
            images: vec!["new.png".into()],
        }
    }
    #[test]
    fn stale_prompt_update_preserves_the_newer_row_and_current_update_preserves_untouched_fields() {
        let mut folder = folder();
        let expected = folder.prompts[0].clone();
        folder.prompts[0].text = "Restored or concurrently saved text".into();
        let before = folder.clone();
        assert!(update_prompt(&mut folder, "prompt", update(expected)).is_err());
        assert_eq!(folder, before);
        let expected = folder.prompts[0].clone();
        assert_eq!(
            update_prompt(&mut folder, "prompt", update(expected.clone())).unwrap(),
            ["original.png"]
        );
        assert_eq!(folder.prompts[0].text, "Draft text");
        assert_eq!(folder.prompts[0].created_at, expected.created_at);
        assert_eq!(folder.prompts[0].favorite, expected.favorite);
        assert_eq!(folder.prompts[0].id, expected.id);
    }
    #[test]
    fn stale_prompt_deletion_does_not_remove_a_changed_row() {
        let mut folder = folder();
        let old = folder.prompts[0].clone();
        folder.prompts[0].images.push("newer.png".into());
        let before = folder.clone();
        assert!(remove_prompt(&mut folder, "prompt", &old).is_err());
        assert_eq!(folder, before);
        let current = folder.prompts[0].clone();
        assert_eq!(
            remove_prompt(&mut folder, "prompt", &current).unwrap(),
            ["original.png", "newer.png"]
        );
        assert!(folder.prompts.is_empty());
    }
    #[test]
    fn folder_confirmation_cannot_delete_a_new_quick_save_or_renamed_scope() {
        let mut target = folder();
        let name = target.name.clone();
        let ids = vec![target.prompts[0].id.clone()];
        let mut added = target.prompts[0].clone();
        added.id = "quick-save".into();
        target.prompts.push(added);
        let mut other = folder();
        other.id = "other".into();
        let mut folders = vec![target, other.clone()];
        let before = folders.clone();
        assert!(remove_folder(&mut folders, "folder", &name, &ids).is_err());
        assert_eq!(folders, before);
        let ids = folders[0]
            .prompts
            .iter()
            .map(|prompt| prompt.id.clone())
            .collect::<Vec<_>>();
        assert!(remove_folder(&mut folders, "folder", "Stale name", &ids).is_err());
        assert_eq!(folders, before);
        assert_eq!(
            remove_folder(&mut folders, "folder", &name, &ids)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(folders, [other]);
    }
    #[test]
    fn folder_rename_requires_the_original_name_and_keeps_its_prompts() {
        let mut folders = vec![folder()];
        let before = folders.clone();
        assert!(rename_folder(&mut folders, "folder", "Stale", "New".into()).is_err());
        assert_eq!(folders, before);
        rename_folder(&mut folders, "folder", "Folder", "New".into()).unwrap();
        assert_eq!(folders[0].name, "New");
        assert_eq!(folders[0].prompts, before[0].prompts);
    }
}
