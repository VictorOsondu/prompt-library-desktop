//! Bound reads before allocation and again while reading, since files can grow
//! after metadata is inspected. Used for imported data and recovery artifacts.
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

pub fn read_file(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err(io::Error::other(
            "The file is not a regular file within the allowed size limit",
        ));
    }
    read(file, limit)
}

fn read(reader: impl Read, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other(
            "The file grew beyond the allowed size limit",
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn accepts_exact_limit_and_stops_a_reader_that_exceeds_its_declared_size() {
        assert_eq!(read(&b"1234"[..], 4).unwrap(), b"1234");
        assert!(read(io::repeat(0), 4).is_err());
    }

    #[test]
    fn oversized_file_and_failed_reads_preserve_original_bytes() {
        let directory = std::env::temp_dir().join(format!("bounded-io-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        let file = directory.join("original");
        fs::write(&file, b"12345").unwrap();
        assert!(read_file(&file, 4).is_err());
        assert_eq!(read_file(&file, 5).unwrap(), b"12345");
        assert!(read_file(&directory.join("missing"), 5).is_err());
        assert_eq!(fs::read(file).unwrap(), b"12345");
        fs::remove_dir_all(directory).unwrap();
    }
}
