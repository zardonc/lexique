use super::{LearningError, LearningSnapshot, snapshot_validation};
use std::collections::HashSet;

const LIMIT: usize = 64 * 1024 * 1024;

/// Reads the desktop Stored archive without extracting or retaining audio bytes.
pub fn read_web_backup(bytes: &[u8], captured_at: i64) -> Result<LearningSnapshot, LearningError> {
    if bytes.len() > LIMIT {
        return Err(LearningError::Invalid("Backup exceeds 64 MiB".into()));
    }
    let json = if bytes.starts_with(b"PK") {
        archive_snapshot(bytes)?
    } else {
        bytes.to_vec()
    };
    let mut value = snapshot_validation::unique_json(json.as_slice())?;
    for field in ["audio_versions", "legacy_audio"] {
        if let Some(rows) = value
            .get_mut(field)
            .and_then(serde_json::Value::as_array_mut)
        {
            for row in rows {
                if row["payload_status"] == "included" {
                    row["payload_status"] = "source_missing".into();
                    row["exclusion_reason"] = serde_json::Value::Null;
                    if field == "audio_versions" {
                        row["verification"] = "missing".into();
                    }
                }
            }
        }
    }
    snapshot_validation::read_learning_snapshot(serde_json::to_vec(&value)?.as_slice(), captured_at)
}

fn archive_snapshot(bytes: &[u8]) -> Result<Vec<u8>, LearningError> {
    let invalid = || LearningError::Invalid("Invalid or unsupported Stored backup ZIP".into());
    let u16_at = |offset: usize| {
        bytes
            .get(offset..offset + 2)
            .map(|s| u16::from_le_bytes(s.try_into().unwrap()) as usize)
            .ok_or_else(invalid)
    };
    let u32_at = |offset: usize| {
        bytes
            .get(offset..offset + 4)
            .map(|s| u32::from_le_bytes(s.try_into().unwrap()) as usize)
            .ok_or_else(invalid)
    };
    // ZIP APPNOTE sections 4.3.7, 4.3.12 and 4.3.16; only the desktop Stored format.
    let end = (bytes.len().saturating_sub(65_557)..bytes.len().saturating_sub(21))
        .rev()
        .find(|&i| {
            bytes.get(i..i + 4) == Some(b"PK\x05\x06".as_slice())
                && u16_at(i + 20).is_ok_and(|n| i + 22 + n == bytes.len())
        })
        .ok_or_else(invalid)?;
    if u16_at(end + 4)? != 0 || u16_at(end + 6)? != 0 || u16_at(end + 8)? != u16_at(end + 10)? {
        return Err(invalid());
    }
    let count = u16_at(end + 10)?;
    let size = u32_at(end + 12)?;
    let mut offset = u32_at(end + 16)?;
    if offset.checked_add(size) != Some(end) {
        return Err(invalid());
    }
    let mut names = HashSet::new();
    let mut ranges = Vec::new();
    let mut snapshot = None;
    let mut manifest = None;
    for _ in 0..count {
        if offset > bytes.len().saturating_sub(46)
            || bytes.get(offset..offset + 4) != Some(b"PK\x01\x02".as_slice())
        {
            return Err(invalid());
        }
        let flags = u16_at(offset + 8)?;
        let method = u16_at(offset + 10)?;
        let crc = u32_at(offset + 16)?;
        let name_length = u16_at(offset + 28)?;
        let extra = u16_at(offset + 30)?;
        let comment = u16_at(offset + 32)?;
        let local = u32_at(offset + 42)?;
        if local > bytes.len().saturating_sub(30) {
            return Err(invalid());
        }
        let raw = bytes
            .get(offset + 46..offset + 46 + name_length)
            .ok_or_else(invalid)?;
        let extra_bytes = bytes
            .get(offset + 46 + name_length..offset + 46 + name_length + extra)
            .ok_or_else(invalid)?;
        let (compressed, uncompressed) =
            local_sizes(u32_at(offset + 20)?, u32_at(offset + 24)?, extra_bytes)?;
        let length = usize::try_from(compressed).map_err(|_| invalid())?;
        let name = std::str::from_utf8(raw).map_err(|_| invalid())?;
        let audio = name
            .strip_prefix("audio/")
            .and_then(|s| s.strip_suffix(".ogg"));
        let known = matches!(
            name,
            "snapshot.json" | "learning-snapshot.json" | "manifest.json"
        ) || audio.is_some_and(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        });
        let unix_mode = u32_at(offset + 38)? >> 16 & 0o170000;
        if !known
            || !names.insert(name)
            || flags & !0x800 != 0
            || method != 0
            || compressed != uncompressed
            || length > LIMIT
            || u16_at(offset + 34)? != 0
            || !matches!(unix_mode, 0 | 0o100000)
            || bytes.get(local..local + 4) != Some(b"PK\x03\x04".as_slice())
            || u16_at(local + 6)? != flags
            || u16_at(local + 8)? != method
            || u16_at(local + 26)? != name_length
            || bytes.get(local + 30..local + 30 + name_length) != Some(raw)
        {
            return Err(invalid());
        }
        if flags & 8 == 0 {
            let extra_start = local + 30 + name_length;
            let extra_bytes = bytes
                .get(extra_start..extra_start + u16_at(local + 28)?)
                .ok_or_else(invalid)?;
            let sizes = local_sizes(u32_at(local + 18)?, u32_at(local + 22)?, extra_bytes)?;
            if u32_at(local + 14)? != crc || sizes != (length as u64, length as u64) {
                return Err(invalid());
            }
        }
        let data = local + 30 + name_length + u16_at(local + 28)?;
        let finish = data.checked_add(length).ok_or_else(invalid)?;
        if finish > u32_at(end + 16)? {
            return Err(invalid());
        }
        ranges.push((local, finish));
        let contents = bytes.get(data..finish).ok_or_else(invalid)?;
        if audio.is_none() {
            if crc32(contents) as usize != crc {
                return Err(invalid());
            }
            if name == "manifest.json" {
                if length > 64 * 1024 {
                    return Err(invalid());
                }
                manifest = Some(snapshot_validation::unique_json(contents)?);
            } else if snapshot.replace(contents.to_vec()).is_some() {
                return Err(LearningError::Invalid(
                    "Ambiguous backup snapshot entry".into(),
                ));
            }
        }
        offset = offset
            .checked_add(46 + name_length + extra + comment)
            .ok_or_else(invalid)?;
    }
    if offset != end {
        return Err(invalid());
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err(invalid());
    }
    let manifest =
        manifest.ok_or_else(|| LearningError::Invalid("Backup manifest is missing".into()))?;
    if manifest["kind"] != "lexique-backup"
        || manifest["format_version"] != 1
        || !manifest["snapshot_version"]
            .as_u64()
            .is_some_and(|v| (1..=6).contains(&v))
    {
        return Err(LearningError::Invalid("Unsupported backup manifest".into()));
    }
    let bytes =
        snapshot.ok_or_else(|| LearningError::Invalid("Backup snapshot is missing".into()))?;
    if manifest["snapshot_version"]
        != snapshot_validation::unique_json(bytes.as_slice())?["snapshot_version"]
    {
        return Err(invalid());
    }
    Ok(bytes)
}

fn local_sizes(
    compressed: usize,
    uncompressed: usize,
    extra: &[u8],
) -> Result<(u64, u64), LearningError> {
    if compressed != u32::MAX as usize && uncompressed != u32::MAX as usize {
        return Ok((compressed as u64, uncompressed as u64));
    }
    let invalid = || LearningError::Invalid("Invalid backup ZIP64 local sizes".into());
    let mut offset = 0;
    while let Some(header) = extra.get(offset..offset + 4) {
        let kind = u16::from_le_bytes(header[..2].try_into().unwrap());
        let size = u16::from_le_bytes(header[2..].try_into().unwrap()) as usize;
        let data = extra
            .get(offset + 4..offset + 4 + size)
            .ok_or_else(invalid)?;
        if kind == 1 {
            let mut cursor = 0;
            let mut read = || {
                let bytes = data.get(cursor..cursor + 8).ok_or_else(invalid)?;
                cursor += 8;
                Ok::<_, LearningError>(u64::from_le_bytes(bytes.try_into().unwrap()))
            };
            let uncompressed = if uncompressed == u32::MAX as usize {
                read()?
            } else {
                uncompressed as u64
            };
            let compressed = if compressed == u32::MAX as usize {
                read()?
            } else {
                compressed as u64
            };
            return Ok((compressed, uncompressed));
        }
        offset += 4 + size;
    }
    Err(invalid())
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320u32 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
pub fn web_backup_json(input: &[u8]) -> Vec<u8> {
    let result = input
        .get(..8)
        .ok_or_else(|| LearningError::Invalid("Backup time header is missing".into()))
        .and_then(|header| {
            read_web_backup(&input[8..], i64::from_le_bytes(header.try_into().unwrap()))
        });
    serde_json::to_vec(&result.map_err(|error| error.to_string())).expect("snapshot is finite")
}
