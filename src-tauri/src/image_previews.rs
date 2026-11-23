//! Disposable, bounded previews: no extra files or original-image URLs in grids.
use crate::attachments::{valid_filename, validate_stored_image, AttachmentStore, MAX_IMAGE_BYTES};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use std::fs;
use std::io::Cursor;
use std::sync::Mutex;

pub const PREVIEW_EDGE: u32 = 256;
// A malicious renderer cannot start many simultaneous full-resolution decodes.
static PREVIEW_DECODER: Mutex<()> = Mutex::new(());

pub fn data_url_bytes(source: &str) -> Result<Vec<u8>, String> {
    let (header, encoded) = source.split_once(',').ok_or("This image is not valid")?;
    if !header.starts_with("data:image/") || !header.ends_with(";base64") {
        return Err("This image is not supported".into());
    }
    if encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return Err("Images must be smaller than 25 MB".into());
    }
    let bytes = BASE64
        .decode(encoded)
        .map_err(|_| "This image is not valid")?;
    AttachmentStore::validate(&bytes).map_err(|error| error.to_string())?;
    Ok(bytes)
}

pub fn stored_bytes(store: &AttachmentStore, filename: &str) -> Result<Vec<u8>, String> {
    if !valid_filename(filename) {
        return Err("That attachment name is not valid".into());
    }
    let path = store.directory().join(filename);
    // Do not follow substituted directories or attachment links.
    for path in [store.directory(), path.as_path()] {
        let metadata = fs::symlink_metadata(path).map_err(|_| "This image is not available")?;
        if metadata.file_type().is_symlink() {
            return Err("This image location is not safe to open".into());
        }
    }
    let bytes = crate::bounded_io::read_file(&path, MAX_IMAGE_BYTES as u64)
        .map_err(|_| "This image could not be read")?;
    validate_stored_image(filename, &bytes).map_err(|error| error.to_string())?;
    Ok(bytes)
}

pub fn preview(store: &AttachmentStore, source: &str) -> Result<String, String> {
    let _decoder = PREVIEW_DECODER
        .lock()
        .map_err(|_| "Image previews are temporarily unavailable")?;
    let bytes = if source.starts_with("data:") {
        data_url_bytes(source)?
    } else {
        stored_bytes(store, source)?
    };
    encode_preview(&bytes)
}

fn encode_preview(bytes: &[u8]) -> Result<String, String> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "This image is not valid")?
        .into_decoder()
        .map_err(|_| "This image could not be previewed")?;
    let orientation = decoder
        .orientation()
        .map_err(|_| "This image orientation could not be read")?;
    let mut original =
        DynamicImage::from_decoder(decoder).map_err(|_| "This image could not be previewed")?;
    original.apply_orientation(orientation);
    let small = original.thumbnail(PREVIEW_EDGE, PREVIEW_EDGE).to_rgba8();
    drop(original);
    let mut encoded = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(small)
        .write_to(&mut encoded, ImageFormat::Png)
        .map_err(|_| "This image could not be previewed")?;
    Ok(format!(
        "data:image/png;base64,{}",
        BASE64.encode(encoded.into_inner())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (std::path::PathBuf, AttachmentStore, Vec<u8>, String) {
        let directory =
            std::env::temp_dir().join(format!("image-preview-{}", uuid::Uuid::new_v4()));
        let store = AttachmentStore::new(directory.clone()).unwrap();
        let mut encoded = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(1200, 600)
            .write_to(&mut encoded, ImageFormat::Png)
            .unwrap();
        let bytes = encoded.into_inner();
        let filename = store.store(&bytes).unwrap().filename;
        (directory, store, bytes, filename)
    }
    #[test]
    fn stored_and_legacy_previews_are_static_bounded_and_preserve_originals() {
        let (directory, store, bytes, filename) = fixture();
        let legacy = format!("data:image/png;base64,{}", BASE64.encode(&bytes));
        for source in [&filename, &legacy] {
            let preview = preview(&store, source).unwrap();
            let png = data_url_bytes(&preview).unwrap();
            assert!(png.len() <= 512 * 1024);
            let image = image::load_from_memory(&png).unwrap();
            assert_eq!((image.width(), image.height()), (256, 128));
        }
        assert_eq!(fs::read(directory.join(filename)).unwrap(), bytes);
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn failures_preserve_originals_and_never_return_unverified_content() {
        let (directory, store, bytes, filename) = fixture();
        for bad in [
            "../outside.png",
            "missing.png",
            "data:image/svg+xml;base64,PHN2Zy8+",
            "data:image/png;base64,broken",
        ] {
            assert!(preview(&store, bad).is_err());
            assert_eq!(fs::read(directory.join(&filename)).unwrap(), bytes);
        }
        fs::write(directory.join(&filename), b"damaged").unwrap();
        assert!(preview(&store, &filename).is_err());
        assert_eq!(fs::read(directory.join(&filename)).unwrap(), b"damaged");
        fs::remove_dir_all(directory).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn attachment_symlink_is_rejected_without_touching_its_target() {
        let (directory, store, bytes, filename) = fixture();
        std::os::unix::fs::symlink(directory.join(&filename), directory.join("linked.png"))
            .unwrap();
        assert!(preview(&store, "linked.png").is_err());
        assert_eq!(fs::read(directory.join(filename)).unwrap(), bytes);
        fs::remove_dir_all(directory).unwrap();
    }
}
