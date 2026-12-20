use std::io::{BufRead, BufReader, Read};

use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

use sha2::{Digest, Sha256};

use crate::{ObjectDescriptor, ObjectRole, ProtocolError, ProtocolRecord};

pub const MAX_LINE_BYTES: usize = 1024 * 1024;
pub const MAX_SEGMENT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_CHECKPOINT_CHUNK_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_JSON_DEPTH: usize = 32;

pub fn object_limit(role: ObjectRole) -> usize {
    match role {
        ObjectRole::Oplog => MAX_SEGMENT_BYTES,
        ObjectRole::Snapshot => MAX_CHECKPOINT_CHUNK_BYTES,
    }
}

pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn encode_json<T: ProtocolRecord>(record: &T) -> Result<Vec<u8>, ProtocolError> {
    record.validate()?;
    let mut value = serde_json::to_value(record)?;
    value.sort_all_objects();
    let mut bytes = serde_json::to_vec(&value)?;
    if bytes.len() > MAX_LINE_BYTES {
        return Err(ProtocolError::LimitExceeded("1 MiB JSON line"));
    }
    parse_strict(&bytes)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn decode_json<T: ProtocolRecord>(input: impl Read) -> Result<T, ProtocolError> {
    decode_versioned_json(input, 1)
}

/// Current readers accept v2; `decode_json` retains the released v1 boundary.
pub fn decode_current_json<T: ProtocolRecord>(input: impl Read) -> Result<T, ProtocolError> {
    decode_versioned_json(input, 2)
}

fn decode_versioned_json<T: ProtocolRecord>(
    input: impl Read,
    version: u64,
) -> Result<T, ProtocolError> {
    let mut bytes = Vec::new();
    input
        .take((MAX_LINE_BYTES + 2) as u64)
        .read_to_end(&mut bytes)?;
    let content = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
    if content.len() > MAX_LINE_BYTES {
        return Err(ProtocolError::LimitExceeded("1 MiB JSON line"));
    }
    let value = parse_strict(content)?;
    check_supported_header(&value, version)?;
    let record: T = serde_json::from_value(value)?;
    record.validate()?;
    Ok(record)
}

fn check_supported_header(value: &Value, supported: u64) -> Result<(), ProtocolError> {
    let header = if value.get("record_type").and_then(Value::as_str) == Some("header") {
        value
            .get("payload")
            .and_then(|payload| payload.get("metadata"))
            .unwrap_or(value)
    } else {
        value
    };
    if let Some(version) = header.get("protocol_version").and_then(Value::as_u64)
        && version > supported
    {
        return Err(ProtocolError::UnsupportedVersion(version));
    }
    if let Some(encryption) = header.get("encryption").and_then(Value::as_str)
        && encryption != "none"
    {
        return Err(ProtocolError::UnsupportedEncryption(encryption.into()));
    }
    Ok(())
}

pub fn encode_jsonl<T: ProtocolRecord>(
    records: &[T],
    role: ObjectRole,
) -> Result<Vec<u8>, ProtocolError> {
    let mut bytes = Vec::new();
    for record in records {
        let line = encode_json(record)?;
        if bytes.len() + line.len() > object_limit(role) {
            return Err(ProtocolError::LimitExceeded("object size"));
        }
        bytes.extend(line);
    }
    if records.is_empty() {
        return Err(ProtocolError::Invalid("empty JSONL object".into()));
    }
    Ok(bytes)
}

pub fn decode_jsonl<T: ProtocolRecord>(
    input: impl Read,
    role: ObjectRole,
) -> Result<Vec<T>, ProtocolError> {
    decode_versioned_jsonl(input, role, 1)
}

pub fn decode_current_jsonl<T: ProtocolRecord>(
    input: impl Read,
    role: ObjectRole,
) -> Result<Vec<T>, ProtocolError> {
    decode_versioned_jsonl(input, role, 2)
}

fn decode_versioned_jsonl<T: ProtocolRecord>(
    input: impl Read,
    role: ObjectRole,
    version: u64,
) -> Result<Vec<T>, ProtocolError> {
    let limit = object_limit(role);
    let mut reader = BufReader::new(input.take((limit + 1) as u64));
    let mut total = 0;
    let mut records = Vec::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        let size = (&mut reader)
            .take((MAX_LINE_BYTES + 2) as u64)
            .read_until(b'\n', &mut line)?;
        if size == 0 {
            break;
        }
        total += size;
        if total > limit {
            return Err(ProtocolError::LimitExceeded("object size"));
        }
        if size > MAX_LINE_BYTES + 1 {
            return Err(ProtocolError::LimitExceeded("1 MiB JSONL line"));
        }
        if line.last() != Some(&b'\n') {
            return Err(ProtocolError::IncompleteBatch(
                "truncated JSONL line".into(),
            ));
        }
        if line.contains(&b'\r') || size == 1 {
            return Err(ProtocolError::Invalid(
                "JSONL requires nonempty LF-only lines".into(),
            ));
        }
        records.push(decode_versioned_json(line.as_slice(), version)?);
    }
    if records.is_empty() {
        return Err(ProtocolError::Invalid("empty JSONL object".into()));
    }
    Ok(records)
}

pub fn verify_object(object: &ObjectDescriptor, bytes: &[u8]) -> Result<(), ProtocolError> {
    object.validate()?;
    if object.bytes as usize != bytes.len() {
        return Err(ProtocolError::IncompleteBatch(
            "object byte length mismatch".into(),
        ));
    }
    if sha256(bytes) != object.sha256 {
        return Err(ProtocolError::HashMismatch);
    }
    if bytes.last() != Some(&b'\n')
        || bytes.iter().filter(|byte| **byte == b'\n').count() != object.record_count as usize
    {
        return Err(ProtocolError::IncompleteBatch(
            "object record count or trailing newline mismatch".into(),
        ));
    }
    Ok(())
}

fn parse_strict(bytes: &[u8]) -> Result<Value, ProtocolError> {
    if bytes.starts_with(b"\xef\xbb\xbf") {
        return Err(ProtocolError::Invalid("UTF-8 BOM is forbidden".into()));
    }
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = StrictValue(0)
        .deserialize(&mut deserializer)
        .map_err(|error| {
            if error.to_string().contains("JSON depth limit") {
                ProtocolError::LimitExceeded("32 JSON levels")
            } else {
                ProtocolError::Json(error)
            }
        })?;
    deserializer.end()?;
    if !value.is_object() {
        return Err(ProtocolError::Invalid(
            "protocol record must be a JSON object".into(),
        ));
    }
    Ok(value)
}

struct StrictValue(usize);

impl<'de> DeserializeSeed<'de> for StrictValue {
    type Value = Value;
    fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for StrictValue {
    type Value = Value;
    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("JSON without duplicate keys, within 32 levels")
    }
    fn visit_bool<E: serde::de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }
    fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_f64<E: serde::de::Error>(self, value: f64) -> Result<Value, E> {
        serde_json::Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom("non-finite JSON number"))
    }
    fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.into()))
    }
    fn visit_string<E: serde::de::Error>(self, value: String) -> Result<Value, E> {
        Ok(Value::String(value))
    }
    fn visit_unit<E: serde::de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_none<E: serde::de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        if self.0 >= MAX_JSON_DEPTH {
            return Err(serde::de::Error::custom("JSON depth limit"));
        }
        let mut values = Vec::new();
        while let Some(value) = sequence.next_element_seed(StrictValue(self.0 + 1))? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        if self.0 >= MAX_JSON_DEPTH {
            return Err(serde::de::Error::custom("JSON depth limit"));
        }
        let mut values = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(serde::de::Error::custom(format!(
                    "duplicate JSON field {key}"
                )));
            }
            let value = map.next_value_seed(StrictValue(self.0 + 1))?;
            values.insert(key, value);
        }
        Ok(Value::Object(values))
    }
}
