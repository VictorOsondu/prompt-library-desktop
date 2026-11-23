use crate::AppData;
use image::{guess_format, AnimationDecoder, ImageDecoder, ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const MAX_IMAGE_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_IMAGE_PIXELS: u64 = 40_000_000;
pub const MAX_ANIMATION_FRAMES: usize = 200;
pub const MAX_ANIMATION_PIXELS: u64 = 80_000_000;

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
}

fn digest_hex(digest: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(64);
    for byte in digest {
        encoded.push(char::from(HEX[usize::from(byte >> 4)]));
        encoded.push(char::from(HEX[usize::from(byte & 15)]));
    }
    encoded
}

const MAX_CACHED_IMAGE_VALIDATIONS: usize = 2048;
#[derive(Default)]
struct ValidationCache {
    values: HashMap<[u8; 32], ValidatedImage>,
    order: VecDeque<[u8; 32]>,
}
impl ValidationCache {
    fn remember(&mut self, digest: [u8; 32], image: ValidatedImage) {
        if self.values.contains_key(&digest) {
            return;
        }
        if self.values.len() >= MAX_CACHED_IMAGE_VALIDATIONS {
            if let Some(oldest) = self.order.pop_front() {
                self.values.remove(&oldest);
            }
        }
        self.values.insert(digest, image);
        self.order.push_back(digest);
    }
}
static VALIDATIONS: OnceLock<Mutex<ValidationCache>> = OnceLock::new();

#[cfg(test)]
pub(crate) fn clear_validation_cache_for_test() {
    if let Some(cache) = VALIDATIONS.get() {
        if let Ok(mut cache) = cache.lock() {
            *cache = ValidationCache::default();
        }
    }
}

#[derive(Debug, Clone)]
pub struct AttachmentStore {
    directory: PathBuf,
}

impl AttachmentStore {
    pub fn for_directory(directory: PathBuf) -> Self {
        Self { directory }
    }

    fn check_directory(&self) -> Result<(), AttachmentError> {
        let metadata = fs::symlink_metadata(&self.directory).map_err(|error| {
            AttachmentError::context(
                "The image folder could not be checked. Your files were not changed",
                error,
            )
        })?;
        if !metadata.file_type().is_dir() {
            return Err(AttachmentError::new(
                "The image folder is a link or is not a folder. Your files were not changed",
            ));
        }
        Ok(())
    }

    pub fn new(directory: PathBuf) -> Result<Self, AttachmentError> {
        let store = Self::for_directory(directory);
        match fs::symlink_metadata(&store.directory) {
            Ok(_) => store.check_directory()?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir_all(&store.directory).map_err(|error| {
                    AttachmentError::context("Could not create the attachment folder", error)
                })?;
                store.check_directory()?;
            }
            Err(error) => {
                return Err(AttachmentError::context(
                    "Could not check the attachment folder",
                    error,
                ))
            }
        }
        Ok(store)
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn validate(bytes: &[u8]) -> Result<ValidatedImage, AttachmentError> {
        Self::validate_with_digest(bytes).map(|(image, _)| image)
    }

    fn validate_with_digest(bytes: &[u8]) -> Result<(ValidatedImage, [u8; 32]), AttachmentError> {
        // Rehash actual bytes on every call. No cache entry is keyed by a path,
        // filename, claimed MIME type, length or modification time.
        if bytes.is_empty() {
            return Err(AttachmentError::new("The selected image is empty"));
        }
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(AttachmentError::new("Images must be smaller than 25 MB"));
        }
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        let cache = VALIDATIONS.get_or_init(|| Mutex::new(ValidationCache::default()));
        let cached = cache
            .lock()
            .ok()
            .and_then(|cache| cache.values.get(&digest).cloned());
        if let Some(image) = cached {
            return Ok((image, digest));
        }
        let image = Self::decode(bytes)?;
        if let Ok(mut cache) = cache.lock() {
            cache.remember(digest, image.clone());
        }
        Ok((image, digest))
    }

    fn decode(bytes: &[u8]) -> Result<ValidatedImage, AttachmentError> {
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

        // Static decoding validates only the default/first image. Decode every
        // animation frame sequentially, dropping each buffer before the next.
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(dimensions.0);
        limits.max_image_height = Some(dimensions.1);
        match format {
            ImageFormat::Gif => {
                let mut decoder = image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
                    .map_err(|_| damaged_image())?;
                decoder.set_limits(limits).map_err(|_| damaged_image())?;
                validate_frames(
                    decoder.into_frames(),
                    MAX_ANIMATION_FRAMES,
                    MAX_ANIMATION_PIXELS,
                )?;
            }
            ImageFormat::Png => {
                let mut decoder = image::codecs::png::PngDecoder::new(Cursor::new(bytes))
                    .map_err(|_| damaged_image())?;
                if decoder.is_apng().map_err(|_| damaged_image())? {
                    decoder.set_limits(limits).map_err(|_| damaged_image())?;
                    validate_frames(
                        decoder.apng().map_err(|_| damaged_image())?.into_frames(),
                        MAX_ANIMATION_FRAMES,
                        MAX_ANIMATION_PIXELS,
                    )?;
                }
            }
            ImageFormat::WebP => {
                let mut decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes))
                    .map_err(|_| damaged_image())?;
                if decoder.has_animation() {
                    decoder.set_limits(limits).map_err(|_| damaged_image())?;
                    validate_frames(
                        decoder.into_frames(),
                        MAX_ANIMATION_FRAMES,
                        MAX_ANIMATION_PIXELS,
                    )?;
                }
            }
            _ => {}
        }

        Ok(ValidatedImage {
            extension,
            mime_type,
        })
    }

    pub fn store(&self, bytes: &[u8]) -> Result<StoredImage, AttachmentError> {
        self.check_directory()?;
        let (validated, digest) = Self::validate_with_digest(bytes)?;
        let filename = format!("{}.{}", digest_hex(&digest), validated.extension);
        let destination = self.directory.join(&filename);
        if fs::symlink_metadata(&destination).is_ok_and(|metadata| metadata.file_type().is_dir()) {
            return Err(AttachmentError::new(
                "An image name is occupied by a folder. Your files were not changed",
            ));
        }
        let existing_is_valid = if fs::symlink_metadata(&destination)
            .is_ok_and(|metadata| metadata.file_type().is_file())
        {
            crate::bounded_io::read_file(&destination, MAX_IMAGE_BYTES as u64)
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
                if fs::symlink_metadata(&destination).is_ok() {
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

        Ok(StoredImage { filename })
    }

    pub fn discard_unreferenced(
        &self,
        candidates: &[String],
        data: &AppData,
    ) -> Result<usize, AttachmentError> {
        self.check_directory()?;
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
        self.cleanup_with_limit(data, 100_000)
    }

    fn cleanup_with_limit(&self, data: &AppData, limit: usize) -> Result<usize, AttachmentError> {
        self.check_directory()?;
        let mut candidates = Vec::new();
        for (scanned, entry) in fs::read_dir(&self.directory)
            .map_err(|error| AttachmentError::context("Could not inspect attachments", error))?
            .enumerate()
        {
            let entry = entry.map_err(|error| {
                AttachmentError::context(
                    "Could not check every image. No images were removed",
                    error,
                )
            })?;
            if scanned >= limit {
                return Err(AttachmentError::new(
                    "There are too many image files to check safely. No images were removed",
                ));
            }
            if let Some(name) = entry
                .file_name()
                .to_str()
                .filter(|name| is_content_addressed_filename(name))
            {
                candidates.push(name.to_owned());
            }
        }
        self.discard_unreferenced(&candidates, data)
    }
}

fn damaged_image() -> AttachmentError {
    AttachmentError::new("The selected image is damaged, incomplete, or cannot be decoded safely")
}

fn validate_frames(
    frames: impl Iterator<Item = image::ImageResult<image::Frame>>,
    maximum_frames: usize,
    maximum_pixels: u64,
) -> Result<(), AttachmentError> {
    let mut count = 0_usize;
    let mut pixels = 0_u64;
    for frame in frames {
        count += 1;
        if count > maximum_frames {
            return Err(AttachmentError::new("Animated images must have no more than 200 frames. Choose a shorter animation or a still image"));
        }
        let frame = frame.map_err(|_| damaged_image())?;
        pixels = pixels
            .saturating_add(u64::from(frame.buffer().width()) * u64::from(frame.buffer().height()));
        if pixels > maximum_pixels {
            return Err(AttachmentError::new("This animation is too large to decode safely. Choose a smaller animation or a still image"));
        }
    }
    if count == 0 {
        return Err(damaged_image());
    }
    Ok(())
}

pub fn valid_filename(filename: &str) -> bool {
    // Apply Windows rules on both platforms so a backup made on macOS cannot
    // create device paths, drive-relative paths, or alternate data streams on Windows.
    let stem = filename
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        });
    !filename.is_empty()
        && filename != "."
        && filename != ".."
        && !reserved
        && !filename.ends_with(['.', ' '])
        && !filename.chars().any(|character| {
            character.is_control()
                || matches!(
                    character,
                    '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*'
                )
        })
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
    let (validated, digest) = AttachmentStore::validate_with_digest(bytes)?;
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
        let actual_digest = digest_hex(&digest);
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

    #[test]
    fn accelerated_sha256_matches_independent_vectors_at_block_and_file_boundaries() {
        // Expected values generated independently with Python hashlib/SHA-256.
        for (length, expected) in [
            (
                0,
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                1,
                "6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d",
            ),
            (
                55,
                "463eb28e72f82e0a96c0a4cc53690c571281131f672aa229e0d45ae59b598b59",
            ),
            (
                56,
                "da2ae4d6b36748f2a318f23e7ab1dfdf45acdc9d049bd80e59de82a60895f562",
            ),
            (
                63,
                "29af2686fd53374a36b0846694cc342177e428d1647515f078784d69cdb9e488",
            ),
            (
                64,
                "fdeab9acf3710362bd2658cdc9a29e8f9c757fcf9811603a8c447cd1d9151108",
            ),
            (
                65,
                "4bfd2c8b6f1eec7a2afeb48b934ee4b2694182027e6d0fc075074f2fabb31781",
            ),
            (
                127,
                "92ca0fa6651ee2f97b884b7246a562fa71250fedefe5ebf270d31c546bfea976",
            ),
            (
                128,
                "471fb943aa23c511f6f72f8d1652d9c880cfa392ad80503120547703e56a2be5",
            ),
            (
                1024,
                "2bce1ba628720664be4b9fdd77aae0678e5f0f3f02fc6ff641ec879094f6a404",
            ),
            (
                26214400,
                "a1df3c56c879f59b19bb679784bb1227add4042f41afddcf6979c14f4886b7a6",
            ),
        ] {
            let bytes = (0..length)
                .map(|index| (index % 251) as u8)
                .collect::<Vec<_>>();
            let digest: [u8; 32] = Sha256::digest(&bytes).into();
            assert_eq!(digest_hex(&digest), expected, "length {length}");
        }
    }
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
    fn decoded_image_cache_is_bounded_and_duplicate_hits_do_not_grow_it() {
        let mut cache = ValidationCache::default();
        for index in 0..MAX_CACHED_IMAGE_VALIDATIONS + 1 {
            let mut key = [0_u8; 32];
            key[..8].copy_from_slice(&(index as u64).to_le_bytes());
            cache.remember(
                key,
                ValidatedImage {
                    extension: "png",
                    mime_type: "image/png",
                },
            );
            cache.remember(
                key,
                ValidatedImage {
                    extension: "png",
                    mime_type: "image/png",
                },
            );
        }
        assert_eq!(cache.values.len(), MAX_CACHED_IMAGE_VALIDATIONS);
        assert_eq!(cache.order.len(), MAX_CACHED_IMAGE_VALIDATIONS);
        assert!(!cache.values.contains_key(&[0; 32]));
    }

    #[test]
    fn cached_valid_bytes_still_require_correct_extension_hash_and_unchanged_content() {
        let first = test_png();
        let mut encoded = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(2, 1)
            .write_to(&mut encoded, ImageFormat::Png)
            .unwrap();
        let second = encoded.into_inner();
        let (directory, store) = temporary_store("cached-validation");
        let stored = store.store(&first).unwrap();
        let other = store.store(&second).unwrap();
        assert!(validate_stored_image(&stored.filename, &first).is_ok());
        assert!(validate_stored_image(&other.filename, &second).is_ok());
        assert!(validate_stored_image(&stored.filename, &second).is_err());
        assert!(validate_stored_image("wrong.jpg", &first).is_err());
        let mut damaged = first.clone();
        damaged.truncate(damaged.len() / 2);
        assert!(validate_stored_image(&stored.filename, &damaged).is_err());
        assert_eq!(fs::read(directory.join(&stored.filename)).unwrap(), first);
        assert_eq!(fs::read(directory.join(&other.filename)).unwrap(), second);
        fs::remove_dir_all(directory).unwrap();
    }

    fn animated_gif(count: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
        for _ in 0..count {
            encoder
                .encode_frame(image::Frame::new(image::RgbaImage::from_pixel(
                    1,
                    1,
                    image::Rgba([10, 20, 30, 255]),
                )))
                .unwrap();
        }
        drop(encoder);
        bytes
    }

    fn animated_png(count: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(Cursor::new(&mut bytes), 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_animated(count, 0).unwrap();
        let mut writer = encoder.write_header().unwrap();
        for _ in 0..count {
            writer.write_image_data(&[10, 20, 30, 255]).unwrap();
        }
        writer.finish().unwrap();
        bytes
    }

    fn animated_webp(count: usize) -> Vec<u8> {
        fn chunk(bytes: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
            bytes.extend_from_slice(kind);
            bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
            bytes.extend_from_slice(data);
            if !data.len().is_multiple_of(2) {
                bytes.push(0);
            }
        }
        let mut still = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut still)
            .encode(&[10, 20, 30, 255], 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        assert_eq!(&still[12..16], b"VP8L");
        let mut bytes = b"RIFF\0\0\0\0WEBP".to_vec();
        chunk(&mut bytes, b"VP8X", &[2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        chunk(&mut bytes, b"ANIM", &[0; 6]);
        let mut frame = vec![0; 16];
        frame[12] = 10;
        frame.extend_from_slice(&still[12..]);
        for _ in 0..count {
            chunk(&mut bytes, b"ANMF", &frame);
        }
        let size = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        bytes
    }

    #[test]
    fn accepts_complete_animations_and_rejects_frames_over_the_limit_in_all_supported_formats() {
        for (label, exact, excess) in [
            (
                "GIF",
                animated_gif(MAX_ANIMATION_FRAMES),
                animated_gif(MAX_ANIMATION_FRAMES + 1),
            ),
            (
                "APNG",
                animated_png(MAX_ANIMATION_FRAMES as u32),
                animated_png(MAX_ANIMATION_FRAMES as u32 + 1),
            ),
            (
                "WebP",
                animated_webp(MAX_ANIMATION_FRAMES),
                animated_webp(MAX_ANIMATION_FRAMES + 1),
            ),
        ] {
            AttachmentStore::validate(&exact).unwrap_or_else(|error| panic!("{label}: {error}"));
            let error = AttachmentStore::validate(&excess).unwrap_err();
            assert!(error.to_string().contains("200 frames"), "{label}: {error}");
        }
    }

    #[test]
    fn rejects_corrupt_later_frames_without_touching_existing_attachments() {
        let (directory, store) = temporary_store("later-frame");
        let good = store.store(&test_png()).unwrap();
        let mut gif = animated_gif(2);
        let separators: Vec<usize> = gif
            .iter()
            .enumerate()
            .filter_map(|(index, byte)| (*byte == 0x2c).then_some(index))
            .collect();
        assert_eq!(separators.len(), 2);
        let descriptor = separators[1];
        let palette = if gif[descriptor + 9] & 0x80 != 0 {
            3 * (1 << ((gif[descriptor + 9] & 7) + 1))
        } else {
            0
        };
        gif[descriptor + 10 + palette] = 255; // Invalid LZW code size in second frame.
        assert!(
            image::load_from_memory_with_format(&gif, ImageFormat::Gif).is_ok(),
            "first frame alone looks valid"
        );
        let mut apng = animated_png(2);
        let later = apng.windows(4).position(|bytes| bytes == b"fdAT").unwrap();
        apng[later + 8] ^= 1; // Corrupt second-frame data/CRC.
        let mut webp = animated_webp(2);
        let frame_starts: Vec<usize> = webp
            .windows(4)
            .enumerate()
            .filter_map(|(index, bytes)| (bytes == b"ANMF").then_some(index))
            .collect();
        webp[frame_starts[1] + 8 + 16 + 8] = 0; // Invalid VP8L header in second frame.
        for bytes in [gif, apng, webp] {
            assert!(store.store(&bytes).is_err());
        }
        assert_eq!(fs::read(directory.join(good.filename)).unwrap(), test_png());
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn animation_pixel_budget_is_cumulative_and_empty_animations_are_rejected() {
        let frames = || (0..2).map(|_| Ok(image::Frame::new(image::RgbaImage::new(2, 2))));
        assert!(validate_frames(frames(), 2, 8).is_ok());
        assert!(validate_frames(frames(), 2, 7).is_err());
        assert!(validate_frames(std::iter::empty(), 2, 8).is_err());
    }

    #[test]
    fn rejects_windows_device_stream_and_drive_paths_on_every_platform() {
        for name in [
            "C:photo.png",
            "photo.png:stream",
            "CON.png",
            "nul",
            "COM1.jpg",
            "LPT9.bmp",
            "COM¹.png",
            "photo.png.",
            "photo.png ",
            "bad\0.png",
            "a/b.png",
            "a\\b.png",
        ] {
            assert!(!valid_filename(name), "accepted {name:?}");
        }
        for name in [
            "holiday photo.png",
            "my-holiday-photo.png",
            "猫.jpg",
            "computer.png",
        ] {
            assert!(valid_filename(name), "rejected {name:?}");
        }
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

    #[test]
    fn incomplete_cleanup_scan_preserves_every_attachment() {
        let (directory, store) = temporary_store("bounded-cleanup");
        let stored = store.store(&test_png()).unwrap();
        fs::write(directory.join("unknown.txt"), b"keep").unwrap();
        assert!(store.cleanup_with_limit(&AppData::default(), 1).is_err());
        assert_eq!(
            fs::read(directory.join(stored.filename)).unwrap(),
            test_png()
        );
        assert_eq!(fs::read(directory.join("unknown.txt")).unwrap(), b"keep");
        assert_eq!(store.cleanup_with_limit(&AppData::default(), 2).unwrap(), 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn linked_or_replaced_image_directory_never_changes_foreign_files() {
        use std::os::unix::fs::symlink;
        let (directory, store) = temporary_store("linked-directory");
        let stored = store.store(&test_png()).unwrap();
        let foreign = directory.with_extension("foreign");
        fs::rename(&directory, &foreign).unwrap();
        symlink(&foreign, &directory).unwrap();
        assert!(AttachmentStore::new(directory.clone()).is_err());
        assert!(store.store(&test_png()).is_err());
        assert!(store
            .discard_unreferenced(std::slice::from_ref(&stored.filename), &AppData::default())
            .is_err());
        assert!(store
            .cleanup_orphaned_content_files(&AppData::default())
            .is_err());
        assert_eq!(fs::read(foreign.join(stored.filename)).unwrap(), test_png());
        fs::remove_file(&directory).unwrap();
        fs::write(&directory, b"blocked path").unwrap();
        assert!(AttachmentStore::new(directory.clone()).is_err());
        assert_eq!(fs::read(&directory).unwrap(), b"blocked path");
        fs::remove_file(directory).unwrap();
        fs::remove_dir_all(foreign).unwrap();
    }
}
