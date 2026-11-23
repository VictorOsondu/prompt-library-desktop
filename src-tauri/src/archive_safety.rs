//! Bound central-directory work before the ZIP decoder allocates metadata.
//! zip's name-indexed archive hides duplicate central-directory entries, so
//! counting its exposed entries alone cannot enforce our archive contract.
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}
fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
}

pub fn preflight(
    reader: &mut (impl Read + Seek),
    max_entries: usize,
    max_bytes: u64,
) -> Result<(), String> {
    check(reader, max_entries, max_bytes).map_err(|reason| {
        format!("This backup could not be opened safely: {reason}. Your library was not changed")
    })
}

fn check(
    reader: &mut (impl Read + Seek),
    max_entries: usize,
    max_bytes: u64,
) -> Result<(), String> {
    let io = |_| "the archive is incomplete or unreadable".to_string();
    let length = reader.seek(SeekFrom::End(0)).map_err(io)?;
    if length > max_bytes {
        return Err("the file exceeds the backup size limit".into());
    }
    let tail_length = length.min(22 + u16::MAX as u64) as usize;
    if tail_length < 22 {
        return Err("the archive has no valid directory".into());
    }
    reader
        .seek(SeekFrom::End(-(tail_length as i64)))
        .map_err(io)?;
    let mut tail = vec![0_u8; tail_length];
    reader.read_exact(&mut tail).map_err(io)?;
    let end_index = (0..=tail_length - 22)
        .rev()
        .find(|&index| {
            tail[index..index + 4] == *b"PK\x05\x06"
                && index + 22 + u16_at(&tail, index + 20) as usize == tail_length
        })
        .ok_or("the archive has no valid directory")?;
    let end = &tail[end_index..];
    let end_position = length - tail_length as u64 + end_index as u64;
    if u16_at(end, 4) != 0 || u16_at(end, 6) != 0 {
        return Err("multi-part archives are not supported".into());
    }
    let mut count = u16_at(end, 10) as u64;
    let mut size = u32_at(end, 12) as u64;
    let mut start = u32_at(end, 16) as u64;
    let mut directory_end = end_position;
    if count == u16::MAX as u64 || size == u32::MAX as u64 || start == u32::MAX as u64 {
        let locator_position = end_position
            .checked_sub(20)
            .ok_or("the ZIP64 directory is incomplete")?;
        reader.seek(SeekFrom::Start(locator_position)).map_err(io)?;
        let mut locator = [0_u8; 20];
        reader.read_exact(&mut locator).map_err(io)?;
        if locator[..4] != *b"PK\x06\x07" || u32_at(&locator, 4) != 0 || u32_at(&locator, 16) != 1 {
            return Err("the ZIP64 directory is invalid or multi-part".into());
        }
        directory_end = u64_at(&locator, 8);
        if directory_end
            .checked_add(56)
            .is_none_or(|end| end > locator_position)
        {
            return Err("the ZIP64 directory is out of bounds".into());
        }
        reader.seek(SeekFrom::Start(directory_end)).map_err(io)?;
        let mut zip64 = [0_u8; 56];
        reader.read_exact(&mut zip64).map_err(io)?;
        if zip64[..4] != *b"PK\x06\x06"
            || u64_at(&zip64, 4) < 44
            || directory_end
                .checked_add(12)
                .and_then(|offset| offset.checked_add(u64_at(&zip64, 4)))
                != Some(locator_position)
            || u32_at(&zip64, 16) != 0
            || u32_at(&zip64, 20) != 0
            || u64_at(&zip64, 24) != u64_at(&zip64, 32)
        {
            return Err("the ZIP64 directory is inconsistent".into());
        }
        count = u64_at(&zip64, 32);
        size = u64_at(&zip64, 40);
        start = u64_at(&zip64, 48);
    } else if u16_at(end, 8) as u64 != count {
        return Err("the directory entry counts disagree".into());
    }
    if count == 0 || count > max_entries as u64 {
        return Err("the archive contains an unsafe number of files".into());
    }
    if start.checked_add(size) != Some(directory_end) || count > size / 46 {
        return Err("the directory size or position is inconsistent".into());
    }
    reader.seek(SeekFrom::Start(start)).map_err(io)?;
    let mut names = HashSet::new();
    for _ in 0..count {
        let position = reader.stream_position().map_err(io)?;
        if position
            .checked_add(46)
            .is_none_or(|end| end > directory_end)
        {
            return Err("a directory entry is out of bounds".into());
        }
        let mut entry = [0_u8; 46];
        reader.read_exact(&mut entry).map_err(io)?;
        if entry[..4] != *b"PK\x01\x02" {
            return Err("a directory entry is invalid".into());
        }
        let name_length = u16_at(&entry, 28) as usize;
        let remaining = u16_at(&entry, 30) as u64 + u16_at(&entry, 32) as u64;
        if position + 46 + name_length as u64 + remaining > directory_end {
            return Err("a directory entry exceeds the archive boundary".into());
        }
        let mut name = vec![0_u8; name_length];
        reader.read_exact(&mut name).map_err(io)?;
        if !names.insert(name) {
            return Err("the archive contains duplicate file entries".into());
        }
        reader
            .seek(SeekFrom::Current(remaining as i64))
            .map_err(io)?;
    }
    if reader.stream_position().map_err(io)? != directory_end {
        return Err("the directory contains unaccounted entries".into());
    }
    reader.seek(SeekFrom::Start(0)).map_err(io)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn archive() -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for name in ["library.json", "librarx.json"] {
            writer
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"{}").unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn accepts_writer_output_and_enforces_entry_and_file_size_boundaries() {
        let bytes = archive();
        preflight(&mut Cursor::new(&bytes), 2, bytes.len() as u64).unwrap();
        assert!(preflight(&mut Cursor::new(&bytes), 1, bytes.len() as u64).is_err());
        assert!(preflight(&mut Cursor::new(&bytes), 2, bytes.len() as u64 - 1).is_err());
        for end in [0, 4, 21, bytes.len() - 1] {
            assert!(preflight(&mut Cursor::new(&bytes[..end]), 2, 10000).is_err());
        }
    }

    #[test]
    fn rejects_duplicates_that_the_zip_decoder_hides() {
        let mut bytes = archive();
        for index in 0..=bytes.len() - 12 {
            if &bytes[index..index + 12] == b"librarx.json" {
                bytes[index + 6] = b'y';
            }
        }
        // The high-level decoder exposes one entry, silently hiding the other.
        assert_eq!(zip::ZipArchive::new(Cursor::new(&bytes)).unwrap().len(), 1);
        let error = preflight(&mut Cursor::new(&bytes), 10, 10000).unwrap_err();
        assert!(error.contains("duplicate"), "{error}");
    }

    #[test]
    fn rejects_overreported_and_underreported_directory_counts() {
        for count in [1_u16, 3, u16::MAX - 1] {
            let mut bytes = archive();
            let end = bytes.len() - 22;
            bytes[end + 8..end + 10].copy_from_slice(&count.to_le_bytes());
            bytes[end + 10..end + 12].copy_from_slice(&count.to_le_bytes());
            assert!(preflight(&mut Cursor::new(bytes), 100001, 10000).is_err());
        }
    }

    #[test]
    fn accepts_zip64_directory_and_rejects_oversized_zip64_count_before_decoding() {
        let original = archive();
        let end = original.len() - 22;
        let directory_size = u32_at(&original, end + 12) as u64;
        let directory_start = u32_at(&original, end + 16) as u64;
        for count in [2_u64, 100002] {
            let mut bytes = original[..end].to_vec();
            bytes.extend_from_slice(b"PK\x06\x06");
            bytes.extend_from_slice(&44_u64.to_le_bytes());
            bytes.extend_from_slice(&45_u16.to_le_bytes());
            bytes.extend_from_slice(&45_u16.to_le_bytes());
            bytes.extend_from_slice(&[0; 8]);
            bytes.extend_from_slice(&count.to_le_bytes());
            bytes.extend_from_slice(&count.to_le_bytes());
            bytes.extend_from_slice(&directory_size.to_le_bytes());
            bytes.extend_from_slice(&directory_start.to_le_bytes());
            bytes.extend_from_slice(b"PK\x06\x07");
            bytes.extend_from_slice(&0_u32.to_le_bytes());
            bytes.extend_from_slice(&(end as u64).to_le_bytes());
            bytes.extend_from_slice(&1_u32.to_le_bytes());
            let mut footer = original[end..].to_vec();
            footer[8..12].fill(255);
            bytes.extend_from_slice(&footer);
            if count == 2 {
                preflight(&mut Cursor::new(&bytes), 100001, 10000).unwrap();
                assert_eq!(zip::ZipArchive::new(Cursor::new(bytes)).unwrap().len(), 2);
            } else {
                assert!(preflight(&mut Cursor::new(&bytes), 100001, 10000)
                    .unwrap_err()
                    .contains("unsafe number"));
            }
        }
    }
}
