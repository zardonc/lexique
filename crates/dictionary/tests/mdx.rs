use lexique_dictionary::{LookupMode, mdx::Dictionary};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/mdict-probe/tests/fixtures")
        .join(name)
}

fn written_dictionary(name: &str, entries: &[(&str, &str)]) -> Dictionary {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/issue-251/fixtures")
        .join(std::process::id().to_string());
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join(name);
    let mut builder = mdictlib::MdxBuilder::new();
    for (key, body) in entries {
        builder.add_entry(key, body).unwrap();
    }
    builder
        .finish(std::fs::File::create(&path).unwrap())
        .unwrap();
    Dictionary::open(&path, "mdx-1", name).unwrap()
}

#[test]
fn mdx_canonically_equivalent_source_keys_are_exact_in_interactive_and_strict_lookup() {
    let decomposed = "e\u{301}cole";
    let dictionary = written_dictionary(
        "canonical-source-key.mdx",
        &[(decomposed, "<p>first</p>"), (decomposed, "<p>second</p>")],
    );
    for query in ["école", decomposed, " école "] {
        for mode in [LookupMode::ExactThenApproximate, LookupMode::ExactOnly] {
            let result = dictionary.lookup_with_options(query, mode).unwrap();
            assert_eq!(result.match_kind, lexique_dictionary::MatchKind::Exact);
            assert!(result.approximate_candidates.is_empty());
            assert_eq!(result.entries.len(), 2);
            assert!(result.entries.iter().all(|entry| entry.key == decomposed));
            assert_eq!(result.entries[0].html.as_deref(), Some("<p>first</p>"));
            assert_eq!(result.entries[1].html.as_deref(), Some("<p>second</p>"));
            assert_ne!(result.entries[0].ordinal, result.entries[1].ordinal);
        }
    }
    for query in ["ecole", "ÉCOLE"] {
        let strict = dictionary
            .lookup_with_options(query, LookupMode::ExactOnly)
            .unwrap();
        assert!(strict.entries.is_empty());
        assert_eq!(
            dictionary.lookup(query).unwrap().match_kind,
            lexique_dictionary::MatchKind::Approximate
        );
    }
}

#[test]
fn mdx_approximation_reports_a_control_character_in_a_source_key_as_corrupt() {
    for (name, key, query) in [
        ("minimal-control-key.mdx", "\ta", "a"),
        ("control-key.mdx", "\técole", "ecole"),
    ] {
        let dictionary = written_dictionary(name, &[(key, "")]);
        assert!(dictionary.lookup("missing").unwrap().entries.is_empty());
        assert!(
            dictionary
                .lookup_with_options(query, LookupMode::ExactOnly)
                .unwrap()
                .entries
                .is_empty()
        );
        let error = dictionary.lookup(query).unwrap_err();
        assert_eq!(error.code, "corrupt");
        assert!(error.message.starts_with("MDX key: "));
        assert!(
            error
                .message
                .contains("1–512 UTF-8 bytes without control characters")
        );
    }
}

#[test]
fn mdx_approximation_enforces_the_source_key_byte_limit_without_blame_on_the_query() {
    let key = "é".repeat(256);
    let dictionary = written_dictionary("512-byte-key.mdx", &[(key.as_str(), "")]);
    let result = dictionary.lookup(&"e".repeat(256)).unwrap();
    assert_eq!(
        result.approximate_candidates.as_slice(),
        std::slice::from_ref(&key)
    );
    assert_eq!(result.entries[0].key, key);

    let key = key + "e";
    let dictionary = written_dictionary("513-byte-key.mdx", &[(key.as_str(), "")]);
    let error = dictionary.lookup(&"e".repeat(257)).unwrap_err();
    assert_eq!(error.code, "corrupt");
    assert!(error.message.starts_with("MDX key: "));
    assert!(
        error
            .message
            .contains("1–512 UTF-8 bytes without control characters")
    );
}

#[test]
fn mdx_lookup_keeps_invalid_user_queries_distinct_from_corrupt_source_keys() {
    let dictionary = written_dictionary("valid-key.mdx", &[("a", "")]);
    assert_eq!(dictionary.lookup("a").unwrap().entries[0].key, "a");
    for query in [" ".to_owned(), "a\t".to_owned(), "a".repeat(513)] {
        for mode in [LookupMode::ExactOnly, LookupMode::ExactThenApproximate] {
            let error = dictionary.lookup_with_options(&query, mode).unwrap_err();
            assert_eq!(error.code, "invalid_query");
            assert!(error.message.starts_with("Invalid query: "));
        }
    }
}

#[test]
fn mdx_approximation_returns_all_sorted_candidates_and_the_first_headwords_full_entries() {
    let dictionary = written_dictionary(
        "candidates.mdx",
        &[
            ("pêche", "<p>peach</p>"),
            ("péché", "<p>sin</p>"),
            ("péché", "<p>fault</p>"),
            ("Paris", "<p>city</p>"),
            ("aujourd’hui", "<p>today</p>"),
            ("œil", "<p>eye</p>"),
        ],
    );
    for _ in 0..2 {
        let result = dictionary.lookup("peche").unwrap();
        assert_eq!(result.approximate_candidates, ["péché", "pêche"]);
        assert_eq!(result.entries.len(), 2);
        assert!(result.entries.iter().all(|entry| entry.key == "péché"));
        assert_eq!(result.entries[0].html.as_deref(), Some("<p>sin</p>"));
        assert_eq!(result.entries[1].html.as_deref(), Some("<p>fault</p>"));
        assert_ne!(result.entries[0].ordinal, result.entries[1].ordinal);
    }
    assert_eq!(
        dictionary.lookup("paris").unwrap().approximate_candidates,
        ["Paris"]
    );
    let apostrophe = dictionary.lookup("aujourd'hui").unwrap();
    assert_eq!(
        apostrophe.match_kind,
        lexique_dictionary::MatchKind::Approximate
    );
    assert_eq!(apostrophe.entries[0].key, "aujourd’hui");
    assert!(
        dictionary
            .lookup_with_options("aujourd'hui", LookupMode::ExactOnly)
            .unwrap()
            .entries
            .is_empty()
    );
    assert!(dictionary.lookup("oeil").unwrap().entries.is_empty());
}

#[test]
fn mdx_candidate_limit_accepts_200_and_rejects_201_distinct_headwords() {
    let keys: Vec<String> = (1..=201)
        .map(|mask| {
            "abcdefghi"
                .chars()
                .enumerate()
                .map(|(index, value)| {
                    if mask & (1 << index) != 0 {
                        value.to_ascii_uppercase()
                    } else {
                        value
                    }
                })
                .collect()
        })
        .collect();
    let entries: Vec<_> = keys
        .iter()
        .map(|key| (key.as_str(), "<p>case variant</p>"))
        .collect();
    let dictionary = written_dictionary("200-candidates.mdx", &entries[..200]);
    let result = dictionary.lookup("abcdefghi").unwrap();
    assert_eq!(
        result.match_kind,
        lexique_dictionary::MatchKind::Approximate
    );
    assert_eq!(result.approximate_candidates.len(), 200);
    assert_eq!(result.entries.len(), 1);
    let dictionary = written_dictionary("201-candidates.mdx", &entries);
    assert_eq!(dictionary.lookup("abcdefghi").unwrap_err().code, "limit");
}

#[test]
fn mdx_interactive_lookup_falls_back_to_the_original_accented_headword() {
    let dictionary = Dictionary::open(&fixture("v2-utf8-none.mdx"), "mdx-1", "first.mdx").unwrap();
    let result = dictionary.lookup(" ETRE ").unwrap();
    assert_eq!(
        result.match_kind,
        lexique_dictionary::MatchKind::Approximate
    );
    assert_eq!(result.approximate_candidates, ["être"]);
    assert_eq!(result.entries[0].key, "être");
    assert!(
        result.entries[0]
            .html
            .as_deref()
            .unwrap()
            .starts_with("<p>state</p>")
    );
}

#[test]
fn mdx_strict_lookup_rejects_header_case_normalization() {
    let dictionary = Dictionary::open(&fixture("v2-utf8-none.mdx"), "mdx-1", "first.mdx").unwrap();
    let result = dictionary
        .lookup_with_options("DOUBLE", LookupMode::ExactOnly)
        .unwrap();
    assert!(result.entries.is_empty());
    assert!(result.approximate_candidates.is_empty());
    let result = dictionary.lookup("DOUBLE").unwrap();
    assert_eq!(
        result.match_kind,
        lexique_dictionary::MatchKind::Approximate
    );
    assert_eq!(result.entries.len(), 2);
    assert_eq!(result.approximate_candidates, ["double"]);
    for key in ["cote", "côte", "côté", "aujourd'hui", "aujourd’hui"] {
        let exact = dictionary.lookup(key).unwrap();
        assert_eq!(exact.match_kind, lexique_dictionary::MatchKind::Exact);
        assert!(exact.entries.iter().all(|entry| entry.key == key));
        assert!(exact.approximate_candidates.is_empty());
    }
    let candidates = dictionary.lookup("COTE").unwrap();
    assert_eq!(candidates.approximate_candidates, ["cote", "côte", "côté"]);
    assert_eq!(candidates.entries[0].key, "cote");
}

#[test]
fn mdx_approximation_reads_keys_without_decoding_an_unmatched_corrupt_body() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/issue-251/key-only")
        .join(std::process::id().to_string());
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("corrupt-body.mdx");
    let mut bytes = std::fs::read(fixture("v2-utf8-none.mdx")).unwrap();
    let position = bytes
        .windows(b"@@@LINK=".len())
        .position(|value| value == b"@@@LINK=")
        .unwrap();
    bytes[position] = b'!';
    std::fs::write(&path, bytes).unwrap();
    let dictionary = Dictionary::open(&path, "mdx-1", "corrupt-body.mdx").unwrap();
    for query in ["ETRE", "etre", "ÊTRE"] {
        let result = dictionary.lookup(query).unwrap();
        assert_eq!(
            result.match_kind,
            lexique_dictionary::MatchKind::Approximate
        );
        assert_eq!(result.entries[0].key, "être");
    }
    assert!(dictionary.lookup("absent").unwrap().entries.is_empty());
    assert_eq!(dictionary.lookup("redirect").unwrap_err().code, "corrupt");
}

#[test]
fn mdx_lookup_keeps_duplicate_bodies_and_their_source() {
    let dictionary = Dictionary::open(&fixture("v2-utf8-none.mdx"), "mdx-1", "first.mdx").unwrap();
    let result = dictionary.lookup("double").unwrap();
    assert_eq!(result.dictionary_id.as_deref(), Some("mdx-1"));
    assert_eq!(result.source.title, "first.mdx");
    assert!(result.source.license.is_none());
    assert_eq!(
        result.sha256,
        "a09421f5f4b008eb9ab2ed9e4b988405b28ae0dbaea8232e95a7762e6b9c9aee"
    );
    assert_eq!(result.entries.len(), 2);
    assert_ne!(result.entries[0].ordinal, result.entries[1].ordinal);
    assert_eq!(
        result.entries[0].html.as_deref(),
        Some("<p>first sense</p>")
    );
    assert_eq!(
        result.entries[1].html.as_deref(),
        Some("<p>second sense</p>")
    );
    assert!(dictionary.lookup("missing").unwrap().entries.is_empty());
    assert_eq!(dictionary.lookup("\n").unwrap_err().code, "invalid_query");
}

#[test]
fn mdx_open_reports_unsupported_and_oversized_sources() {
    assert_eq!(
        Dictionary::open(&fixture("unsupported-v3-header.mdx"), "mdx-1", "v3.mdx")
            .err()
            .unwrap()
            .code,
        "unsupported"
    );
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/issue-9/parser-limits")
        .join(format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("oversized.mdx");
    std::fs::File::create(&path)
        .unwrap()
        .set_len(lexique_dictionary::mdx::MAX_FILE_BYTES as u64 + 1)
        .unwrap();
    assert_eq!(
        Dictionary::open(&path, "mdx-1", "oversized.mdx")
            .err()
            .unwrap()
            .code,
        "limit"
    );
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn mdx_response_limits_reject_excess_records_and_body_bytes() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/e2e/fixtures/mdx");
    for (file, key) in [
        ("response-count.mdx", "many"),
        ("response-count.mdx", "MANY"),
        ("response-bytes.mdx", "huge"),
        ("response-bytes.mdx", "HUGE"),
    ] {
        let dictionary = Dictionary::open(&root.join(file), "mdx-1", file).unwrap();
        assert_eq!(dictionary.lookup(key).unwrap_err().code, "limit");
    }
}
