use crate::AppData;
use image::{guess_format, ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt;
use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

pub const MAX_IMAGE_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_IMAGE_PIXELS: u64 = 40_000_000;

#[derive(Debug)]
pub struct AttachmentError(String);

impl AttachmentError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    fn context(message: &str, error: impl fmt::Display) -> Self {
        Self::new(format!("{message}: {error}"))
    }
}

impl fmt::Display for AttachmentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for AttachmentError {}

#[derive(Debug, Clone)]
pub struct ValidatedImage {
    pub extension: &'static str,
    pub mime_type: &'static str,
}

#[derive(Debug, Clone)]
pub struct StoredImage {
    pub filename: String,
    pub mime_type: &'static str,
}

#[derive(Debug, Clone)]
pub struct AttachmentStore {
    directory: PathBuf,
}

impl AttachmentStore {
    pub fn new(directory: PathBuf) -> Result<Self, AttachmentError> {
        fs::create_dir_all(&directory).map_err(|error| {
            AttachmentError::context("Could not create the attachment folder", error)
        })?;
        Ok(Self { directory })
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn validate(bytes: &[u8]) -> Result<ValidatedImage, AttachmentError> {
        if bytes.is_empty() {
            return Err(AttachmentError::new("The selected image is empty"));
        }
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(AttachmentError::new("Images must be smaller than 25 MB"));
        }

        let format = guess_format(bytes)
            .map_err(|_| AttachmentError::new("The selected file is not a recognized image"))?;
        let (extension, mime_type) = match format {
            ImageFormat::Png => ("png", "image/png"),
            ImageFormat::Jpeg => ("jpg", "image/jpeg"),
            ImageFormat::Gif => ("gif", "image/gif"),
            ImageFormat::WebP => ("webp", "image/webp"),
            ImageFormat::Bmp => ("bmp", "image/bmp"),
            _ => {
                return Err(AttachmentError::new(
                    "Use a PNG, JPEG, GIF, WebP, or BMP image",
                ));
            }
        };

        let dimensions = ImageReader::with_format(Cursor::new(bytes), format)
            .into_dimensions()
            .map_err(|_| AttachmentError::new("The selected image is damaged or incomplete"))?;
        let pixels = u64::from(dimensions.0).saturating_mul(u64::from(dimensions.1));
        if dimensions.0 == 0 || dimensions.1 == 0 || pixels > MAX_IMAGE_PIXELS {
            return Err(AttachmentError::new(
                "The selected image dimensions are too large",
            ));
        }

        // Decode the image once before accepting it. Magic bytes and an extension
        // alone are not enough to prove that a file is a usable image.
        image::load_from_memory_with_format(bytes, format)
            .map_err(|_| AttachmentError::new("The selected image is damaged or incomplete"))?;

        Ok(ValidatedImage {
            extension,
            mime_type,
        })
    }

    pub fn store(&self, bytes: &[u8]) -> Result<StoredImage, AttachmentError> {
        let validated = Self::validate(bytes)?;
        let digest = Sha256::digest(bytes);
        let filename = format!("{digest:x}.{}", validated.extension);
        let destination = self.directory.join(&filename);
        let existing_is_valid = if destination.exists() {
            fs::read(&destination)
                .ok()
                .is_some_and(|existing| validate_stored_image(&filename, &existing).is_ok())
        } else {
            false
        };
        if !existing_is_valid {
            let temporary = self
                .directory
                .join(format!(".attachment-{}.tmp", uuid::Uuid::new_v4()));
            let write_result = (|| -> Result<(), AttachmentError> {
                let mut file = File::create(&temporary).map_err(|error| {
                    AttachmentError::context("Could not create the attachment", error)
                })?;
                file.write_all(bytes).map_err(|error| {
                    AttachmentError::context("Could not save the attachment", error)
                })?;
                file.sync_all().map_err(|error| {
                    AttachmentError::context("Could not safely save the attachment", error)
                })?;
                drop(file);
                if destination.exists() {
                    let previous = self
                        .directory
                        .join(format!(".attachment-previous-{}.tmp", uuid::Uuid::new_v4()));
                    fs::rename(&destination, &previous).map_err(|error| {
                        AttachmentError::context("Could not protect the existing attachment", error)
                    })?;
                    if let Err(error) = fs::rename(&temporary, &destination) {
                        let _ = fs::rename(&previous, &destination);
                        return Err(AttachmentError::context(
                            "Could not finish saving the attachment",
                            error,
                        ));
                    }
                    let _ = fs::remove_file(previous);
                    Ok(())
                } else {
                    fs::rename(&temporary, &destination).map_err(|error| {
                        AttachmentError::context("Could not finish saving the attachment", error)
                    })
                }
            })();
            let _ = fs::remove_file(&temporary);
            write_result?;
        }

        Ok(StoredImage {
            filename,
            mime_type: validated.mime_type,
        })
    }

    pub fn discard_unreferenced(
        &self,
        candidates: &[String],
        data: &AppData,
    ) -> Result<usize, AttachmentError> {
        let referenced = referenced_names(data);
        let mut removed = 0;
        for filename in candidates.iter().collect::<HashSet<_>>() {
            if referenced.contains(filename.as_str()) || !valid_filename(filename) {
                continue;
            }
            let path = self.directory.join(filename);
            match fs::remove_file(&path) {
                Ok(()) => removed += 1,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(AttachmentError::context(
                        "Could not remove an unused attachment",
                        error,
                    ));
                }
            }
        }
        Ok(removed)
    }

    pub fn cleanup_orphaned_content_files(&self, data: &AppData) -> Result<usize, AttachmentError> {
        let candidates = fs::read_dir(&self.directory)
            .map_err(|error| AttachmentError::context("Could not inspect attachments", error))?
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|filename| is_content_addressed_filename(filename))
            .collect::<Vec<_>>();
        self.discard_unreferenced(&candidates, data)
    }
}

pub fn valid_filename(filename: &str) -> bool {
    !filename.is_empty()
        && filename != "."
        && filename != ".."
        && !filename.contains('/')
        && !filename.contains('\\')
        && Path::new(filename)
            .file_name()
            .and_then(|name| name.to_str())
            == Some(filename)
}

pub fn validate_stored_image(
    filename: &str,
    bytes: &[u8],
) -> Result<ValidatedImage, AttachmentError> {
    if !valid_filename(filename) {
        return Err(AttachmentError::new("The attachment name is not valid"));
    }
    let validated = AttachmentStore::validate(bytes)?;
    let extension = filename
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .ok_or_else(|| AttachmentError::new("The attachment has no file extension"))?;
    let extension_matches =
        extension == validated.extension || (extension == "jpeg" && validated.extension == "jpg");
    if !extension_matches {
        return Err(AttachmentError::new(
            "The attachment contents do not match its file extension",
        ));
    }
    if let Some(expected_digest) = content_digest(filename) {
        let actual_digest = format!("{:x}", Sha256::digest(bytes));
        if actual_digest != expected_digest {
            return Err(AttachmentError::new(
                "The attachment contents do not match its content hash",
            ));
        }
    }
    Ok(validated)
}

pub fn is_content_addressed_filename(filename: &str) -> bool {
    content_digest(filename).is_some()
}

fn content_digest(filename: &str) -> Option<&str> {
    let (digest, extension) = filename.rsplit_once('.')?;
    let is_content_addressed = digest.len() == 64
        && digest
            .chars()
            .all(|character| character.is_ascii_hexdigit())
        && matches!(extension, "png" | "jpg" | "gif" | "webp" | "bmp");
    is_content_addressed.then_some(digest)
}

fn referenced_names(data: &AppData) -> HashSet<&str> {
    let mut referenced = HashSet::new();
    for folder in &data.folders {
        for prompt in &folder.prompts {
            referenced.extend(prompt.images.iter().map(String::as_str));
        }
    }
    if !data.sidebar_background.is_empty() {
        referenced.insert(data.sidebar_background.as_str());
    }
    if !data.main_background.is_empty() {
        referenced.insert(data.main_background.as_str());
    }
    referenced
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Prompt;

    fn temporary_store(test_name: &str) -> (PathBuf, AttachmentStore) {
        let directory = std::env::temp_dir().join(format!(
            "prompt-library-attachments-{test_name}-{}",
            uuid::Uuid::new_v4()
        ));
        let store = AttachmentStore::new(directory.clone()).expect("create attachment store");
        (directory, store)
    }

    fn test_png() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(Cursor::new(&mut bytes), 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("write PNG header");
            writer
                .write_image_data(&[30, 90, 180, 255])
                .expect("write PNG pixel");
        }
        bytes
    }

    #[test]
    fn stores_valid_images_by_hash_and_deduplicates_them() {
        let (directory, store) = temporary_store("deduplicate");
        let bytes = test_png();
        let first = store.store(&bytes).expect("store first image");
        let second = store.store(&bytes).expect("store duplicate image");

        assert_eq!(first.filename, second.filename);
        assert!(first.filename.ends_with(".png"));
        assert_eq!(first.filename.len(), 68);
        assert_eq!(fs::read_dir(&directory).expect("read directory").count(), 1);

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn rejects_files_that_only_claim_to_be_images() {
        let (_directory, store) = temporary_store("reject-invalid");
        let result = store.store(b"this is not a real PNG");
        assert!(result.is_err());
        fs::remove_dir_all(store.directory()).expect("remove test directory");
    }

    #[test]
    fn repairs_a_corrupted_content_addressed_file() {
        let (directory, store) = temporary_store("repair-corrupt");
        let bytes = test_png();
        let stored = store.store(&bytes).expect("store image");
        fs::write(directory.join(&stored.filename), b"corrupted").expect("corrupt image");

        let repaired = store.store(&bytes).expect("repair image");
        assert_eq!(repaired.filename, stored.filename);
        assert_eq!(
            fs::read(directory.join(repaired.filename)).expect("read repaired image"),
            bytes
        );

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn rejects_an_image_whose_contents_do_not_match_its_extension() {
        let bytes = test_png();
        let result = validate_stored_image("legacy-image.jpg", &bytes);
        assert!(result.is_err());
    }

    #[test]
    fn cleanup_removes_orphans_but_preserves_shared_references() {
        let (directory, store) = temporary_store("cleanup");
        let referenced = store.store(&test_png()).expect("store referenced image");
        let mut different_png = test_png();
        different_png.extend_from_slice(b"different but still decodable");
        let orphan = store.store(&different_png).expect("store orphan image");
        let mut data = AppData::default();
        data.folders[0].prompts.push(Prompt {
            id: "attachment-test".into(),
            name: "Attachment Test".into(),
            text: "Keep the shared attachment.".into(),
            tags: vec![],
            images: vec![referenced.filename.clone()],
            created_at: "2026-08-24T10:00:00Z".into(),
            updated_at: "2026-08-24T10:00:00Z".into(),
            favorite: false,
        });

        let removed = store
            .discard_unreferenced(
                &[referenced.filename.clone(), orphan.filename.clone()],
                &data,
            )
            .expect("clean attachments");
        assert_eq!(removed, 1);
        assert!(directory.join(referenced.filename).exists());
        assert!(!directory.join(orphan.filename).exists());

        fs::remove_dir_all(directory).expect("remove test directory");
    }
}
