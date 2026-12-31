//! Bounded, duplicate-preserving MDX reads; HTML is returned for isolated display.

use mdictlib::{ChecksumPolicy, KeyOrdinal, Limits, MatchBasis, MdxFile, OpenOptions};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs::File, io::Read, path::Path, sync::OnceLock};
use unicode_normalization::UnicodeNormalization;

use crate::{DictionaryError, Entry, Lookup, LookupMode, Source, failure, validate_query};

const MIB: usize = 1024 * 1024;
pub const MAX_FILE_BYTES: usize = 128 * MIB;
pub const MAX_RESPONSE_BYTES: usize = 4 * MIB;
const MAX_FOLDED_INDEX_BYTES: usize = 64 * MIB;
const MAX_PARSER_BYTES: usize = 256 * MIB - MAX_FOLDED_INDEX_BYTES;

pub struct Dictionary {
    file: MdxFile,
    id: String,
    title: String,
    sha256: String,
    folded_keys: OnceLock<Result<Vec<(String, KeyOrdinal)>, DictionaryError>>,
}

fn io_error(error: std::io::Error) -> DictionaryError {
    failure(
        match error.kind() {
            std::io::ErrorKind::NotFound => "missing",
            std::io::ErrorKind::UnexpectedEof | std::io::ErrorKind::InvalidData => "corrupt",
            _ => "query_failed",
        },
        "Could not read MDX",
        error,
    )
}

fn parser_error(error: mdictlib::Error) -> DictionaryError {
    let code = match &error {
        mdictlib::Error::Unsupported(_) | mdictlib::Error::MissingPasscode => "unsupported",
        mdictlib::Error::LimitExceeded { .. } | mdictlib::Error::AllocationFailed { .. } => "limit",
        mdictlib::Error::Io(error) => match error.kind() {
            std::io::ErrorKind::NotFound => "missing",
            std::io::ErrorKind::UnexpectedEof | std::io::ErrorKind::InvalidData => "corrupt",
            _ => "query_failed",
        },
        _ => "corrupt",
    };
    failure(code, "MDX read failed", error)
}

fn hash(path: &Path) -> Result<String, DictionaryError> {
    let mut file = File::open(path).map_err(io_error)?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(io_error)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

impl Dictionary {
    pub fn content_hash(&self) -> &str {
        &self.sha256
    }

    pub fn open(path: &Path, id: &str, title: &str) -> Result<Self, DictionaryError> {
        let length = std::fs::metadata(path).map_err(io_error)?.len();
        if length == 0 || length > MAX_FILE_BYTES as u64 {
            return Err(failure("limit", "MDX size", "non-empty, at most 128 MiB"));
        }
        let mut header = [0_u8; 4];
        File::open(path)
            .map_err(io_error)?
            .read_exact(&mut header)
            .map_err(io_error)?;
        let header_bytes = u32::from_be_bytes(header) as u64;
        if header_bytes == 0 || header_bytes + 8 > length {
            return Err(failure(
                "corrupt",
                "MDX header",
                "header extends beyond the file",
            ));
        }
        let options = OpenOptions::new()
            .with_checksum_policy(ChecksumPolicy::Verify)
            .with_limits(
                Limits::new()
                    .with_header_xml_bytes(MIB)
                    .with_compressed_block_bytes(16 * MIB)
                    .with_decompressed_block_bytes(16 * MIB)
                    .with_materialized_record_bytes(8 * MIB)
                    .with_locator_entries(1_000_000)
                    .with_working_memory_bytes(MAX_PARSER_BYTES),
            );
        let file = MdxFile::open_with_options(path, &options).map_err(parser_error)?;
        let encoding = file.header().encoding_label().unwrap_or("UTF-8");
        if !["UTF-8", "UTF-16", "UTF-16LE"]
            .iter()
            .any(|value| encoding.eq_ignore_ascii_case(value))
        {
            return Err(failure("unsupported", "MDX encoding", encoding));
        }
        if file.len() > 1_000_000 {
            return Err(failure("limit", "MDX entries", "maximum 1,000,000"));
        }
        let sha256 = hash(path)?;
        Ok(Self {
            file,
            id: id.into(),
            title: title.into(),
            sha256,
            folded_keys: OnceLock::new(),
        })
    }

    pub fn lookup(&self, key: &str) -> Result<Lookup, DictionaryError> {
        self.lookup_with_options(key, LookupMode::ExactThenApproximate)
    }

    fn folded_keys(&self) -> Result<&[(String, KeyOrdinal)], DictionaryError> {
        self.folded_keys
            .get_or_init(|| {
                let mut keys = Vec::with_capacity(self.file.len() as usize);
                let mut bytes = keys.capacity() * std::mem::size_of::<(String, KeyOrdinal)>();
                for key in self.file.keys() {
                    let key = key.map_err(parser_error)?;
                    let folded = crate::matching::fold_query(key.key());
                    bytes += folded.capacity();
                    if bytes > MAX_FOLDED_INDEX_BYTES {
                        return Err(failure("limit", "MDX folded keys", "maximum 64 MiB"));
                    }
                    keys.push((folded, key.ordinal()));
                }
                keys.sort_unstable();
                Ok(keys)
            })
            .as_deref()
            .map_err(|error| failure(error.code, "MDX folded keys", &error.message))
    }

    fn folded_matches(&self, key: &str) -> Result<&[(String, KeyOrdinal)], DictionaryError> {
        let folded = crate::matching::fold_query(key);
        let index = self.folded_keys()?;
        let start = index.partition_point(|(value, _)| value < &folded);
        let end = index.partition_point(|(value, _)| value <= &folded);
        Ok(&index[start..end])
    }

    fn approximate_candidates(&self, key: &str) -> Result<Vec<String>, DictionaryError> {
        let mut candidates = BTreeSet::new();
        for (_, ordinal) in self.folded_matches(key)? {
            let candidate = self
                .file
                .key_at(*ordinal)
                .map_err(parser_error)?
                .ok_or_else(|| failure("corrupt", "MDX key", "indexed ordinal is absent"))?;
            validate_query(candidate.key())
                .map_err(|error| failure("corrupt", "MDX key", error.message))?;
            candidates.insert(candidate.key().to_owned());
            if candidates.len() > crate::matching::MAX_APPROXIMATE_CANDIDATES {
                return Err(failure("limit", "MDX candidates", "maximum 200 headwords"));
            }
        }
        let mut candidates: Vec<_> = candidates.into_iter().collect();
        crate::matching::sort_candidates(&mut candidates, key);
        Ok(candidates)
    }

    pub fn lookup_with_options(
        &self,
        key: &str,
        mode: LookupMode,
    ) -> Result<Lookup, DictionaryError> {
        validate_query(key)?;
        let normalized: String = key.trim().nfc().collect();
        let mut ordinals: Vec<_> = self
            .file
            .locate(&normalized)
            .map_err(parser_error)?
            .filter(|matches| matches.basis() == MatchBasis::RawExact)
            .map(|matches| matches.iter().collect())
            .unwrap_or_default();
        if ordinals.is_empty() {
            for (_, ordinal) in self.folded_matches(&normalized)? {
                let candidate = self
                    .file
                    .key_at(*ordinal)
                    .map_err(parser_error)?
                    .ok_or_else(|| failure("corrupt", "MDX key", "indexed ordinal is absent"))?;
                if candidate.key().nfc().eq(normalized.chars()) {
                    validate_query(candidate.key())
                        .map_err(|error| failure("corrupt", "MDX key", error.message))?;
                    ordinals.push(*ordinal);
                    if ordinals.len() > 200 {
                        return Err(failure(
                            "limit",
                            "MDX response",
                            "maximum 200 matching records",
                        ));
                    }
                }
            }
        }
        let mut approximate_candidates = Vec::new();
        if ordinals.is_empty() && mode == LookupMode::ExactThenApproximate {
            approximate_candidates = self.approximate_candidates(&normalized)?;
            if let Some(candidate) = approximate_candidates.first() {
                ordinals = self
                    .file
                    .locate(candidate)
                    .map_err(parser_error)?
                    .map(|matches| matches.iter().collect())
                    .unwrap_or_default();
            }
        }
        let mut entries = Vec::new();
        let mut bytes: usize = approximate_candidates.iter().map(String::len).sum();
        if !ordinals.is_empty() {
            if ordinals.len() > 200 {
                return Err(failure(
                    "limit",
                    "MDX response",
                    "maximum 200 matching records",
                ));
            }
            for ordinal in ordinals {
                let entry = self
                    .file
                    .entry_at(ordinal)
                    .map_err(parser_error)?
                    .ok_or_else(|| failure("corrupt", "MDX entry", "matched ordinal is absent"))?;
                bytes += entry.text().len() + entry.key().len();
                if bytes > MAX_RESPONSE_BYTES {
                    return Err(failure("limit", "MDX response", "maximum 4 MiB"));
                }
                entries.push(Entry {
                    ordinal: (ordinal.get() + 1) as u32,
                    key: entry.key().into(),
                    pronunciations: Vec::new(),
                    grammar: Vec::new(),
                    senses: Vec::new(),
                    core_senses: Vec::new(),
                    html: Some(entry.text().into()),
                });
            }
        }
        Ok(Lookup {
            match_kind: crate::MatchKind::for_candidates(&approximate_candidates),
            approximate_candidates,
            dictionary_id: Some(self.id.clone()),
            sha256: self.sha256.clone(),
            source: Source {
                title: self.title.clone(),
                version: self.sha256.clone(),
                attribution: None,
                license: None,
                source_url: None,
                license_url: None,
            },
            entries,
            core_content: Vec::new(),
            warnings: Vec::new(),
        })
    }
}
