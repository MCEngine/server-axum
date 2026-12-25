//! A read-only inspector for the zip central directory.
//!
//! It never decompresses anything, and must not start: every fact the upload checks
//! need is in the central directory, and extracting to learn a size is how a zip bomb
//! wins.

const EOCD_SIGNATURE: u32 = 0x0605_4b50;
const EOCD_MIN_SIZE: usize = 22;
const EOCD_MAX_COMMENT: usize = 0xffff;
const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const CENTRAL_HEADER_SIZE: usize = 46;
/// What the zip64 format writes in place of a number that is in another record. Two
/// readers may disagree about such a file, and no jar this small needs it.
const ZIP64_COUNT: u16 = 0xffff;
const ZIP64_SIZE: u32 = 0xffff_ffff;
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;

/// Unix mode bits, in the high half of the external attributes, marking a symlink.
const S_IFLNK: u32 = 0xa000;
const S_IFMT: u32 = 0xf000;

#[derive(Debug, PartialEq, Eq)]
pub struct ZipEntry {
    pub name: String,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub is_directory: bool,
    pub is_symlink: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ZipDirectory {
    pub entries: Vec<ZipEntry>,
    pub total_uncompressed_size: u64,
}

/// Why a file is no zip archive. A client error, never a defect.
#[derive(Debug, PartialEq, Eq)]
pub struct ZipFormatError(pub String);

/// Whether the bytes start with the local file header signature.
pub fn has_zip_magic(bytes: &[u8]) -> bool {
    u32_at(bytes, 0) == Some(LOCAL_SIGNATURE)
}

pub fn read_central_directory(bytes: &[u8]) -> Result<ZipDirectory, ZipFormatError> {
    let past_end = || ZipFormatError("The central directory extends past the end of the file.".into());
    let eocd = find_end_of_central_directory(bytes)?;
    let count = u16_at(bytes, eocd + 10).ok_or_else(past_end)?;
    let size = u32_at(bytes, eocd + 12).ok_or_else(past_end)? as usize;
    let offset = u32_at(bytes, eocd + 16).ok_or_else(past_end)? as usize;
    if offset.checked_add(size).is_none_or(|end| end > bytes.len()) {
        return Err(past_end());
    }

    // Java looks for the directory right before its end record, whatever the offset says.
    // Where the two differ, the checks would read another directory than the server does.
    if offset + size != eocd || count == ZIP64_COUNT || [size, offset].contains(&(ZIP64_SIZE as usize)) {
        return Err(ZipFormatError("The central directory is not right before its end record.".into()));
    }

    let mut cursor = offset;
    let mut entries = Vec::new();
    for index in 0..count {
        let (entry, next) = read_entry(bytes, cursor, index)?;
        entries.push(entry);
        cursor = next;
    }
    if cursor != eocd {
        return Err(ZipFormatError("The central directory holds more than its entries.".into()));
    }
    let total_uncompressed_size = entries.iter().map(|entry| entry.uncompressed_size).sum();
    Ok(ZipDirectory { entries, total_uncompressed_size })
}

/// Reads the entry at `start` and says where the next one begins.
fn read_entry(bytes: &[u8], start: usize, index: u16) -> Result<(ZipEntry, usize), ZipFormatError> {
    let mid_entry = || ZipFormatError("The central directory ends mid-entry.".into());
    let header = bytes.get(start..start + CENTRAL_HEADER_SIZE).ok_or_else(mid_entry)?;
    if u32_at(header, 0) != Some(CENTRAL_SIGNATURE) {
        return Err(ZipFormatError(format!("Central directory entry {index} has no signature.")));
    }
    let long = |at| u32_at(header, at).ok_or_else(mid_entry);
    let short = |at| u16_at(header, at).map(usize::from).ok_or_else(mid_entry);

    if [long(20)?, long(24)?].contains(&ZIP64_SIZE) {
        return Err(ZipFormatError(format!("Entry {index} is in the zip64 format.")));
    }

    let name_start = start + CENTRAL_HEADER_SIZE;
    let name_end = name_start + short(28)?;
    let name = bytes
        .get(name_start..name_end)
        .ok_or_else(|| ZipFormatError(format!("Entry {index} declares a name past the end of the file.")))?;
    // Lossy, so an invalid sequence cannot smuggle a separator past the checks.
    let name = String::from_utf8_lossy(name).into_owned();
    let entry = ZipEntry {
        is_directory: name.ends_with('/'),
        is_symlink: (long(38)? >> 16) & S_IFMT == S_IFLNK,
        compressed_size: long(20)?.into(),
        uncompressed_size: long(24)?.into(),
        name,
    };
    Ok((entry, name_end + short(30)? + short(32)?))
}

/// The record is last, but a comment of up to 64 KiB may follow it, so it is searched
/// for backwards. Its comment has to end with the file, so a second record inside the
/// comment is not taken for the real one.
fn find_end_of_central_directory(bytes: &[u8]) -> Result<usize, ZipFormatError> {
    let latest = bytes
        .len()
        .checked_sub(EOCD_MIN_SIZE)
        .ok_or_else(|| ZipFormatError("The file is too short to be a zip archive.".into()))?;
    (latest.saturating_sub(EOCD_MAX_COMMENT)..=latest)
        .rev()
        .find(|&at| {
            let comment = u16_at(bytes, at + 20).map(usize::from);
            u32_at(bytes, at) == Some(EOCD_SIGNATURE) && comment == Some(bytes.len() - at - EOCD_MIN_SIZE)
        })
        .ok_or_else(|| ZipFormatError("No end-of-central-directory record was found.".into()))
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    bytes.get(at..at + 2)?.try_into().ok().map(u16::from_le_bytes)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at + 4)?.try_into().ok().map(u32::from_le_bytes)
}

/// Whether an entry name would leave the directory it is extracted into.
///
/// This server never extracts a jar. The check is here because whoever downloads it
/// might.
pub fn is_unsafe_entry_name(name: &str) -> bool {
    // Backslashes separate on Windows and the format does not normalize them.
    let normalized = name.replace('\\', "/");
    let mut chars = normalized.chars();
    let has_drive = chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.next() == Some(':');
    normalized.is_empty()
        || normalized.starts_with('/')
        || has_drive
        || normalized.split('/').any(|part| part == "..")
        // A NUL ends a path in some C interfaces, so the name reads as two paths.
        || normalized.contains('\0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_what_is_no_archive() {
        assert!(!has_zip_magic(b"PK"));
        assert!(!has_zip_magic(b"not a zip at all"));
        assert!(read_central_directory(b"").is_err());
        assert!(read_central_directory(b"PK\x03\x04 and then nothing at all").is_err());
    }

    #[test]
    fn refuses_a_directory_past_the_end() {
        let mut eocd = [0u8; EOCD_MIN_SIZE];
        eocd[..4].copy_from_slice(&EOCD_SIGNATURE.to_le_bytes());
        eocd[10] = 1;
        assert_eq!(read_central_directory(&eocd).unwrap_err().0, "The central directory ends mid-entry.");
        eocd[12] = 0xff;
        assert!(read_central_directory(&eocd).unwrap_err().0.contains("past the end"));
    }

    /// An archive with these entry names, and nothing in them.
    fn archive(names: &[&str]) -> Vec<u8> {
        let mut bytes = LOCAL_SIGNATURE.to_le_bytes().to_vec();
        let offset = bytes.len();
        for name in names {
            let mut header = [0; CENTRAL_HEADER_SIZE];
            header[..4].copy_from_slice(&CENTRAL_SIGNATURE.to_le_bytes());
            header[28] = name.len() as u8;
            bytes.extend(header);
            bytes.extend(name.as_bytes());
        }
        let size = bytes.len() - offset;
        let mut eocd = [0; EOCD_MIN_SIZE];
        eocd[..4].copy_from_slice(&EOCD_SIGNATURE.to_le_bytes());
        eocd[10] = names.len() as u8;
        eocd[12] = size as u8;
        eocd[16] = offset as u8;
        bytes.extend(eocd);
        bytes
    }

    #[test]
    fn reads_only_the_directory_java_reads() {
        assert_eq!(read_central_directory(&archive(&["a", "b"])).unwrap().entries.len(), 2);
        // A comment that ends with the file is fine.
        let mut commented = archive(&["a"]);
        let comment_length = commented.len() - 2;
        commented[comment_length] = 2;
        commented.extend(b"hi");
        assert!(read_central_directory(&commented).is_ok());
        commented.push(b'!');
        assert!(read_central_directory(&commented).is_err());

        // The offset names a harmless directory, and the real one is before the end record.
        let (good, bad) = (archive(&["a"]), archive(&["../b"]));
        let mut both = good[..good.len() - EOCD_MIN_SIZE].to_vec();
        both.extend(&bad[4..bad.len() - EOCD_MIN_SIZE]);
        both.extend(&good[good.len() - EOCD_MIN_SIZE..]);
        assert!(read_central_directory(&both).unwrap_err().0.contains("not right before"));
        // One entry is not counted.
        let mut hidden = archive(&["a", "../b"]);
        let count = hidden.len() - EOCD_MIN_SIZE + 10;
        hidden[count] = 1;
        assert!(read_central_directory(&hidden).unwrap_err().0.contains("more than its entries"));
    }

    #[test]
    fn spots_a_name_that_escapes() {
        for name in ["../escape", "a/../../escape", "/absolute", "C:/windows", "..\\windows", "nul\0/../etc", ""] {
            assert!(is_unsafe_entry_name(name), "{name}");
        }
        for name in ["plugin.yml", "com/example/Main.class", "META-INF/MANIFEST.MF", "a..b/c"] {
            assert!(!is_unsafe_entry_name(name), "{name}");
        }
    }
}
