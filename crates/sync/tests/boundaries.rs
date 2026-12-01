use std::io::{self, Read};

use lexique_sync::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
struct Probe {
    payload: serde_json::Value,
}
impl ProtocolRecord for Probe {
    fn validate(&self) -> Result<(), ProtocolError> {
        Ok(())
    }
}

#[test]
fn parser_rejects_duplicate_keys_depth_and_noncanonical_jsonl() {
    for input in [
        br#"{"payload":{"seq":"1","seq":"2"}}"#.as_slice(),
        br#"{"payload":{"seq":"1","s\u0065q":"2"}}"#.as_slice(),
    ] {
        assert!(decode_json::<Probe>(input).is_err());
    }
    let at_limit = format!("{{\"payload\":{}0{}}}", "[".repeat(31), "]".repeat(31));
    decode_json::<Probe>(at_limit.as_bytes()).unwrap();
    let too_deep = format!("{{\"payload\":{}0{}}}", "[".repeat(32), "]".repeat(32));
    assert!(matches!(
        decode_json::<Probe>(too_deep.as_bytes()),
        Err(ProtocolError::LimitExceeded(_))
    ));
    for input in [
        b"{\"payload\":0}".as_slice(),
        b"{\"payload\":0}\r\n",
        b"\n",
        b"{\"payload\":0}\n{\"payload\":",
        b"\xef\xbb\xbf{\"payload\":0}\n",
        b"{\"payload\":\xff}\n",
    ] {
        assert!(
            decode_jsonl::<Probe>(input, ObjectRole::Oplog).is_err(),
            "{input:?}"
        );
    }
}

struct RepeatingInput {
    remaining: usize,
    read: usize,
}
impl Read for RepeatingInput {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let count = bytes.len().min(self.remaining);
        bytes[..count].fill(b' ');
        self.remaining -= count;
        self.read += count;
        Ok(count)
    }
}

#[test]
fn streaming_limits_stop_before_consuming_unbounded_input() {
    let mut input = RepeatingInput {
        remaining: MAX_LINE_BYTES * 4,
        read: 0,
    };
    assert!(matches!(
        decode_json::<Probe>(&mut input),
        Err(ProtocolError::LimitExceeded(_))
    ));
    assert!(input.read <= MAX_LINE_BYTES + 2);
    let mut input = RepeatingInput {
        remaining: MAX_LINE_BYTES * 4,
        read: 0,
    };
    assert!(matches!(
        decode_jsonl::<Probe>(&mut input, ObjectRole::Oplog),
        Err(ProtocolError::LimitExceeded(_))
    ));
    assert!(input.read <= MAX_LINE_BYTES + 8192);
    let line = format!("{{\"payload\":\"{}\"}}\n", "x".repeat(MAX_LINE_BYTES - 32));
    for role in [ObjectRole::Oplog, ObjectRole::Snapshot] {
        let input = line.repeat(object_limit(role) / line.len() + 1);
        assert!(matches!(
            decode_jsonl::<Probe>(input.as_bytes(), role),
            Err(ProtocolError::LimitExceeded(_))
        ));
    }
}

#[test]
fn unsupported_dataset_versions_and_encryption_are_blocking_errors() {
    let input = std::str::from_utf8(include_bytes!("fixtures/dataset.json")).unwrap();
    assert!(matches!(
        decode_json::<DatasetMetadata>(
            input
                .replace("\"protocol_version\":1", "\"protocol_version\":2")
                .as_bytes()
        ),
        Err(ProtocolError::UnsupportedVersion(2))
    ));
    assert!(matches!(
        decode_json::<DatasetMetadata>(input.replace("\"none\"", "\"aes-gcm\"").as_bytes()),
        Err(ProtocolError::UnsupportedEncryption(_))
    ));
    for counter in ["1", "-1", "\"01\"", "\"18446744073709551616\""] {
        assert!(serde_json::from_str::<Counter>(counter).is_err());
    }
}

#[test]
fn future_versions_block_even_when_their_payload_schema_is_unknown() {
    let input = br#"{"protocol_version":2,"payload":{"future_field":true}}"#;
    assert!(matches!(
        decode_json::<OplogRecord>(input.as_slice()),
        Err(ProtocolError::UnsupportedVersion(2))
    ));
}

#[test]
fn floats_never_silently_turn_into_null_or_infinity() {
    let operations: Vec<Operation> =
        serde_json::from_slice(include_bytes!("fixtures/operations.json")).unwrap();
    let Operation::CardRate(rate) = &operations[12] else {
        panic!("rate fixture");
    };
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut rate = rate.clone();
        rate.result.model.parameters[0] = FiniteF32(value);
        assert!(serde_json::to_vec(&rate).is_err());
    }
    for value in ["NaN", "Infinity", "-Infinity", "1e39", "null"] {
        let input = serde_json::to_string(&operations[12])
            .unwrap()
            .replace("1.1234567", value);
        assert!(
            serde_json::from_str::<Operation>(&input).is_err(),
            "{value}"
        );
    }
}

#[test]
fn descriptors_reject_path_escape_and_detect_incomplete_or_changed_objects() {
    for path in [
        "../oplogs/x",
        "/oplogs/x",
        "C:/oplogs/x",
        "\\\\server\\x",
        "oplogs/../x",
        "oplogs//x",
        "oplogs/./x",
        "oplogs\\x",
        "oplogs/%2e%2e/x",
    ] {
        assert!(validate_relative_path(path).is_err(), "{path}");
    }
    validate_relative_path("oplogs/11111111111111111111111111111111/1-2-abc.jsonl").unwrap();
    let bytes = b"{\"payload\":0}\n";
    let object = ObjectDescriptor {
        role: ObjectRole::Snapshot,
        path: "snapshots/a.jsonl".into(),
        sha256: sha256(bytes),
        bytes: bytes.len() as u32,
        record_count: 1,
        start_seq: None,
        end_seq: None,
    };
    verify_object(&object, bytes).unwrap();
    assert!(matches!(
        verify_object(&object, &bytes[..bytes.len() - 1]),
        Err(ProtocolError::IncompleteBatch(_))
    ));
    let changed = b"{\"payload\":1}\n";
    assert!(matches!(
        verify_object(&object, changed),
        Err(ProtocolError::HashMismatch)
    ));
    let mut count = object.clone();
    count.record_count = 2;
    assert!(matches!(
        verify_object(&count, bytes),
        Err(ProtocolError::IncompleteBatch(_))
    ));
}

#[test]
fn snapshot_and_oplog_apply_the_same_card_and_setting_boundaries() {
    let mut records: Vec<SnapshotRecord> =
        serde_json::from_slice(include_bytes!("fixtures/checkpoint.json")).unwrap();
    let SnapshotRecord::Card(card) = &mut records[5] else {
        panic!("card fixture");
    };
    card.record.card_kind = CardKind::Listening;
    assert!(encode_json(&records[5]).is_err());
    let SnapshotRecord::Settings(setting) = &mut records[12] else {
        panic!("setting fixture");
    };
    setting.setting = SchedulingSetting::RetentionPercent(1);
    assert!(encode_json(&records[12]).is_err());
}

#[test]
fn reader_errors_remain_visible_with_their_source() {
    struct BrokenInput;
    impl Read for BrokenInput {
        fn read(&mut self, _bytes: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(
                io::ErrorKind::ConnectionReset,
                "interrupted remote read",
            ))
        }
    }
    let error = decode_jsonl::<Probe>(BrokenInput, ObjectRole::Oplog).unwrap_err();
    assert!(
        matches!(error, ProtocolError::Io(ref cause) if cause.kind() == io::ErrorKind::ConnectionReset)
    );
    assert!(std::error::Error::source(&error).is_some());
}
