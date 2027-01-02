use lexique_dictionary::{LookupMode, core};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

fn resource() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/desktop-core-pilot/core.sqlite3")
}

fn hash(path: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}

#[test]
fn first_content_batch_reads_planned_rows_with_examples_for_every_sense() {
    let path = resource();
    let expected = hash(&path);
    let result = core::lookup(&path, "abaisser", &expected).unwrap();
    assert!(!result.entries.is_empty());
    assert!(
        result
            .entries
            .iter()
            .any(|entry| !entry.core_senses.is_empty())
    );
    for sense in result.entries.iter().flat_map(|entry| &entry.core_senses) {
        assert!((4_088..=8_609).contains(&sense.frozen_row));
        let mut boundary = sense.clone();
        boundary.frozen_row = 8_609;
        assert!(boundary.validate().is_ok());
        for row in [0, 8_610] {
            boundary.frozen_row = row;
            assert!(boundary.validate().is_err());
        }
        let content = result
            .core_content
            .iter()
            .find(|content| content.sense_id == sense.sense_id)
            .expect("Each constructed sense has content");
        assert!(!content.examples.is_empty());
        for example in &content.examples {
            assert!(!example.fr.trim().is_empty());
            assert!(
                example
                    .en
                    .as_ref()
                    .is_some_and(|text| !text.trim().is_empty())
            );
            assert!(
                example
                    .zh
                    .as_ref()
                    .is_some_and(|text| !text.trim().is_empty())
            );
        }
    }
}

#[test]
fn interactive_core_lookup_restores_the_standard_headword() {
    let path = resource();
    let expected = hash(&path);
    let result = core::lookup(&path, "ETRE", &expected).unwrap();
    assert_eq!(
        result.entries.first().map(|entry| entry.key.as_str()),
        Some("être")
    );
    assert_eq!(
        result.match_kind,
        lexique_dictionary::MatchKind::Approximate
    );
    for query in ["etre", "OK"] {
        let result = core::lookup(&path, query, &expected).unwrap();
        assert_eq!(
            result.match_kind,
            lexique_dictionary::MatchKind::Approximate,
            "{query}"
        );
        assert!(!result.entries.is_empty(), "{query}");
        assert!(
            core::lookup_with_options(&path, query, &expected, LookupMode::ExactOnly)
                .unwrap()
                .entries
                .is_empty(),
            "{query}"
        );
    }
    for query in ["aujourd’hui", "œil", "cœur", "cote"] {
        let result =
            core::lookup_with_options(&path, query, &expected, LookupMode::ExactOnly).unwrap();
        assert_eq!(result.match_kind, lexique_dictionary::MatchKind::Exact);
        assert!(!result.entries.is_empty());
    }
}

#[test]
fn expanded_core_resources_keep_verified_lookup_above_24_mib() {
    let fixture = Fixture::new();
    fixture.copy();
    let path = fixture.database();
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE resource_padding(data BLOB); \
             INSERT INTO resource_padding VALUES(zeroblob(1048576));",
        )
        .unwrap();
    assert!(fs::metadata(&path).unwrap().len() > 24 * 1024 * 1024);
    let result = core::lookup(&path, "être", &hash(&path)).unwrap();
    assert_eq!(result.entries[0].key, "être");
    assert!(!result.entries[0].core_senses.is_empty());
    assert_eq!(
        core::lookup(&path, "être", &"a".repeat(64))
            .unwrap_err()
            .code,
        "corrupt"
    );
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "lexique-core-pilot-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn database(&self) -> PathBuf {
        self.0.join("core.sqlite3")
    }
    fn copy(&self) {
        fs::copy(resource(), self.database()).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn replacing_core_content_preserves_saved_digest_notes_and_rated_progress_after_reopen() {
    use lexique_storage::{DigestEntry, RatingRequest, Reference, SaveRequest, Snapshot};
    let fixture = Fixture::new();
    fixture.copy();
    let original = core::lookup(&fixture.database(), "être", &hash(&fixture.database())).unwrap();
    let snapshot = Snapshot {
        reference: Reference {
            dictionary_id: Some("builtin-core".into()),
            dictionary: original.source.title.clone(),
            version: original.source.version.clone(),
            lookup_key: "être".into(),
            sha256: original.sha256.clone(),
            attribution: original.source.attribution.clone(),
            license: original.source.license.clone(),
            source_url: original.source.source_url.clone(),
            license_url: original.source.license_url.clone(),
        },
        digest: original
            .entries
            .into_iter()
            .flat_map(|entry| entry.core_senses)
            .map(|sense| DigestEntry {
                pronunciations: vec![sense.ipa.clone()],
                grammar: vec![sense.pos.clone()],
                translation: None,
                core: Some(sense),
            })
            .collect(),
    };
    let learning = fixture.0.join("learning.sqlite3");
    let (before_record, before_progress) = {
        let mut connection = Connection::open(&learning).unwrap();
        lexique_storage::initialize(&connection).unwrap();
        let request = SaveRequest {
            operation: "core-content-save".into(),
            headword: "être".into(),
            notes: "独立学习笔记".into(),
            example_fr: String::new(),
            example_zh: String::new(),
            example_source: None,
            example_sense: None,
            more_examples: vec![],
            category_ids: vec![],
            id: None,
            revision: None,
        };
        let saved = lexique_storage::save(&mut connection, &request, Some(snapshot))
            .unwrap()
            .record;
        let cards = lexique_storage::add_review(&mut connection, saved.id).unwrap();
        lexique_storage::rate_card(
            &mut connection,
            &RatingRequest {
                operation: "core-content-rate".into(),
                card_id: cards[0].id,
                expected_revision: 0,
                rating: lexique_core::scheduling::Rating::Good,
                now: 1_700_000_000,
                timezone: "UTC".into(),
            },
        )
        .unwrap();
        (
            serde_json::to_value(saved).unwrap(),
            serde_json::to_value(
                lexique_storage::review_progress(&connection, cards[0].id).unwrap(),
            )
            .unwrap(),
        )
    };
    {
        let resource = Connection::open(fixture.database()).unwrap();
        resource.execute("CREATE TABLE IF NOT EXISTS core_content(sense_id TEXT PRIMARY KEY,payload TEXT NOT NULL)", []).unwrap();
        resource.execute("DELETE FROM core_content", []).unwrap();
        resource
            .execute(
                "INSERT OR REPLACE INTO metadata VALUES('core_content_format','1')",
                [],
            )
            .unwrap();
        resource.execute("INSERT INTO core_content VALUES(?1,?2)", params!["etre-aux-compound-tense",
            json!({"sense_id":"etre-aux-compound-tense","level":null,"examples":[],"review_status":"checked"}).to_string()]).unwrap();
    }
    let updated = core::lookup(&fixture.database(), "être", &hash(&fixture.database())).unwrap();
    assert_eq!(updated.core_content.len(), 1);
    let connection = Connection::open(&learning).unwrap();
    lexique_storage::initialize(&connection).unwrap();
    let saved = lexique_storage::find(&connection, "être").unwrap().unwrap();
    assert_eq!(serde_json::to_value(saved).unwrap(), before_record);
    let card = lexique_storage::review_cards(&connection, before_record["id"].as_i64().unwrap())
        .unwrap()[0]
        .id;
    assert_eq!(
        serde_json::to_value(lexique_storage::review_progress(&connection, card).unwrap()).unwrap(),
        before_progress
    );
}

#[test]
fn generated_builtin_grades_use_the_admitted_source_and_keep_unsupported_values_unknown() {
    use lexique_dictionary::{
        cefr::{Level, Query, Sense},
        core_content::BuiltinGrades,
    };
    let grades = BuiltinGrades::parse(
        &fs::read_to_string(resource().with_file_name("builtin-cefr.json")).unwrap(),
    )
    .unwrap();
    for (word, identity, pos, expected) in [
        ("point", "b89-point-nom-selected", "NOM", Some(Level::A2)),
        (
            "gosse",
            "b98-872-gosse-nom-selected",
            "NOM",
            Some(Level::B2),
        ),
        ("troubler", "b142-3073-troubler-ver-selected", "VER", None),
    ] {
        let lookup = core::lookup(&resource(), word, &hash(&resource())).unwrap();
        let content = lookup
            .core_content
            .iter()
            .find(|content| content.sense_id == identity)
            .unwrap();
        assert_eq!(content.level.as_ref().map(|grade| grade.value), expected);
        if let Some(grade) = &content.level {
            assert_eq!(grade.source.title, "FLELex TT-Beacco");
            assert!(grade.source.span.starts_with("Official TSV physical row "));
        }
        assert_eq!(
            grades.lookup(&Query {
                key: word.into(),
                sense: Some(Sense {
                    sense_id: identity.into(),
                    pos: pos.into(),
                    source_headword: word.into(),
                })
            }),
            expected
        );
    }
}

#[test]
fn core_content_is_read_only_and_bound_to_the_selected_sense() {
    let fixture = Fixture::new();
    fixture.copy();
    let source = json!({
        "title": "FLELex / CEFR", "version": "2026-12-29", "attribution": "UCLouvain CENTAL",
        "source_url": "https://cental.uclouvain.be/cefrlex/flelex/", "license": "CC BY-NC-SA 4.0",
        "license_url": "https://creativecommons.org/licenses/by-nc-sa/4.0/", "span": "être / VER / A1",
        "modification": "Selected grade; user checked the Anki export against CEFR."
    });
    let content = json!({"sense_id":"etre-aux-compound-tense", "level":{"value":"A1","source":source},
        "examples":[{"fr":"Elle est arrivée ce matin.", "zh":"她今天早上到了。", "en":null,"source":source}],
        "review_status":"checked"});
    {
        let connection = Connection::open(fixture.database()).unwrap();
        connection.execute_batch("INSERT OR REPLACE INTO metadata VALUES('core_content_format','1');
            CREATE TABLE IF NOT EXISTS core_content(sense_id TEXT PRIMARY KEY,payload TEXT NOT NULL) WITHOUT ROWID;
            DELETE FROM core_content;").unwrap();
        connection
            .execute(
                "INSERT INTO core_content VALUES(?1,?2)",
                params!["etre-aux-compound-tense", content.to_string()],
            )
            .unwrap();
    }
    let result = core::lookup(&fixture.database(), "être", &hash(&fixture.database())).unwrap();
    let value = serde_json::to_value(&result).unwrap();
    assert_eq!(value["core_content"][0]["level"]["value"], "A1");
    assert_eq!(
        value["core_content"][0]["examples"][0]["fr"],
        "Elle est arrivée ce matin."
    );
    assert_eq!(value["core_content"].as_array().unwrap().len(), 1);
    assert!(value["entries"][0]["core_senses"][0].get("level").is_none());
    assert!(
        value["entries"][0]["core_senses"][0]
            .get("examples")
            .is_none()
    );
}

#[test]
fn core_content_rejects_unchecked_payloads_and_unsupported_versions() {
    for (format, status, code) in [
        ("1", "pending", "corrupt"),
        ("99", "checked", "unsupported"),
    ] {
        let fixture = Fixture::new();
        fixture.copy();
        {
            let connection = Connection::open(fixture.database()).unwrap();
            connection
                .execute(
                    "INSERT OR REPLACE INTO metadata VALUES('core_content_format',?1)",
                    [format],
                )
                .unwrap();
            connection.execute_batch("CREATE TABLE IF NOT EXISTS core_content(sense_id TEXT PRIMARY KEY,payload TEXT NOT NULL) WITHOUT ROWID;
                DELETE FROM core_content;").unwrap();
            let payload = json!({"sense_id":"etre-aux-compound-tense","level":null,"examples":[],"review_status":status});
            connection
                .execute(
                    "INSERT INTO core_content VALUES(?1,?2)",
                    params!["etre-aux-compound-tense", payload.to_string()],
                )
                .unwrap();
        }
        let error =
            core::lookup(&fixture.database(), "être", &hash(&fixture.database())).unwrap_err();
        assert_eq!(error.code, code);
    }
}

#[test]
fn reviewed_groups_keep_all_four_fields_frozen_pos_order_and_only_evidenced_query_bindings() {
    let path = resource();
    let expected = hash(&path);
    let source: Value = serde_json::from_slice(
        &fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../resources/core-source-304/source.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let admitted: Vec<_> = source["entries"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|entry| entry["senses"].as_array().unwrap())
        .map(|sense| &sense["core"])
        .collect();
    for (query, rows, frozen) in [
        ("être", vec![1, 2, 3], "être"),
        ("avoir", vec![4, 5, 4494], "avoir"),
        ("je", vec![6], "je"),
        ("de", vec![7, 5243], "de"),
        ("ne", vec![8], "ne"),
        ("pas", vec![9, 10], "pas"),
        ("le", vec![11, 12], "le"),
        ("la", vec![13, 14], "la"),
        ("tu", vec![15], "tu"),
        ("vous", vec![16], "vous"),
        ("il", vec![17], "il"),
        ("et", vec![18], "et"),
        ("un", vec![19, 20, 21], "un"),
        ("à", vec![22], "à"),
        ("l'", vec![23, 24], "l'"),
        ("qui", vec![25, 26], "qui"),
        ("aller", vec![27, 28], "aller"),
        ("les", vec![29, 30], "les"),
        ("en", vec![31, 32, 33], "en"),
        ("ça", vec![34, 35], "ça"),
        ("faire", vec![36], "faire"),
        ("tout", vec![37, 38, 39, 40, 41], "tout"),
        ("on", vec![42], "on"),
        ("que", vec![43, 44], "que"),
        ("une", vec![45, 46, 47], "une"),
        ("ce", vec![48, 49], "ce"),
        ("d'", vec![50], "d'"),
        ("pour", vec![51, 52], "pour"),
        ("des", vec![53], "des"),
        ("dire", vec![54, 55], "dire"),
        ("pouvoir", vec![56, 57], "pouvoir"),
        ("vouloir", vec![58], "vouloir"),
        ("mais", vec![59], "mais"),
        ("me", vec![60], "me"),
        ("nous", vec![61], "nous"),
        ("dans", vec![62], "dans"),
        ("savoir", vec![63, 64], "savoir"),
        ("elle", vec![65], "elle"),
        ("du", vec![66], "du"),
        ("y", vec![67, 68], "y"),
        ("bien", vec![69, 70, 71], "bien"),
        ("où", vec![72, 73], "où"),
        ("t'", vec![74], "t'"),
        ("voir", vec![75], "voir"),
        ("plus", vec![76, 77], "plus"),
        ("non", vec![78], "non"),
        ("te", vec![79], "te"),
        ("mon", vec![80], "mon"),
        ("au", vec![81], "au"),
        ("avec", vec![82, 4481], "avec"),
        ("moi", vec![83, 84], "moi"),
        ("si", vec![85, 86], "si"),
        ("quoi", vec![88, 89], "quoi"),
        ("devoir", vec![90, 91], "devoir"),
        ("s'", vec![92, 93], "s'"),
        ("oui", vec![94], "oui"),
        ("ils", vec![95], "ils"),
        ("comme", vec![96, 97], "comme"),
        ("se", vec![98], "se"),
        ("venir", vec![99], "venir"),
        ("sur", vec![100, 101], "sur"),
        ("toi", vec![102], "toi"),
        ("ici", vec![103], "ici"),
        ("rien", vec![104], "rien"),
        ("ma", vec![105], "ma"),
        ("lui", vec![106], "lui"),
        ("bon", vec![107, 108, 109, 110], "bon"),
        ("là", vec![111, 112], "là"),
        ("suivre", vec![113], "suivre"),
        ("pourquoi", vec![114, 115], "pourquoi"),
        ("parler", vec![116, 117], "parler"),
        ("prendre", vec![118], "prendre"),
        ("cette", vec![119], "cette"),
        ("votre", vec![120], "votre"),
        ("quand", vec![121], "quand"),
        ("son", vec![122, 123], "son"),
        ("alors", vec![124], "alors"),
        ("ton", vec![125, 126], "ton"),
        ("chose", vec![127], "chose"),
        ("par", vec![128, 129], "par"),
        ("croire", vec![130], "croire"),
        ("aimer", vec![131], "aimer"),
        ("falloir", vec![132], "falloir"),
        ("comment", vec![133, 134, 135, 4939], "comment"),
        ("très", vec![136], "très"),
        ("ou", vec![137], "ou"),
        ("passer", vec![138], "passer"),
        ("penser", vec![139], "penser"),
        ("aussi", vec![140, 4445], "aussi"),
        ("jamais", vec![141], "jamais"),
        ("même", vec![142, 143, 144], "même"),
        ("attendre", vec![145], "attendre"),
        ("petit", vec![146, 147, 148], "petit"),
        ("trouver", vec![149], "trouver"),
        ("laisser", vec![150], "laisser"),
        ("merci", vec![151, 152], "merci"),
        ("quel", vec![243], "quel"),
        ("leur", vec![260, 261], "leur"),
        ("dont", vec![306], "dont"),
        ("oeil", vec![328], "oeil"),
        ("ok", vec![356, 357], "ok"),
        ("côté", vec![418], "côté"),
        ("aujourd'hui", vec![360, 4442], "aujourd'hui"),
        ("fort", vec![422, 423, 424], "fort"),
        ("coeur", vec![483], "coeur"),
        ("côte", vec![1911], "côte"),
        ("cote", vec![5144], "cote"),
        ("cœur", vec![483], "coeur"),
        ("œil", vec![328], "oeil"),
        ("OK", vec![356, 357], "ok"),
        ("aujourd’hui", vec![360, 4442], "aujourd'hui"),
        ("l’", vec![23, 24], "l'"),
        ("d’", vec![50], "d'"),
        ("t’", vec![74], "t'"),
        ("s’", vec![92, 93], "s'"),
        ("e\u{0302}tre", vec![1, 2, 3], "être"),
    ] {
        let lookup = core::lookup(&path, query, &expected).unwrap();
        assert_eq!(lookup.dictionary_id.as_deref(), Some("builtin-core"));
        assert_eq!(lookup.source.version, "core-source-304-v1");
        assert_eq!(
            lookup
                .entries
                .iter()
                .map(|entry| entry.ordinal)
                .collect::<Vec<_>>(),
            rows
        );
        for entry in lookup.entries {
            assert_eq!(entry.key, frozen);
            assert!(entry.html.is_none());
            for sense in entry.core_senses {
                sense.validate().unwrap();
                let selected = admitted
                    .iter()
                    .find(|original| original["sense_id"] == sense.sense_id)
                    .unwrap();
                assert_eq!(serde_json::to_value(sense).unwrap(), **selected);
            }
        }
    }
    for query in ["côtés", "coeurs", "aujourdhui", "l", "d"] {
        assert!(
            core::lookup_with_options(&path, query, &expected, LookupMode::ExactOnly)
                .unwrap()
                .entries
                .is_empty(),
            "{query}"
        );
    }
    let connection = Connection::open(&path).unwrap();
    let version: String = connection
        .query_row(
            "SELECT value FROM metadata WHERE key='format_version'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, "2");
}

#[test]
fn complete_core_fields_at_the_character_budget_are_retained_and_oversized_content_fails() {
    let fixture = Fixture::new();
    fixture.copy();
    let path = fixture.database();
    let mut connection = Connection::open(&path).unwrap();
    connection
        .execute_batch("DELETE FROM senses WHERE headword <> 'être'; VACUUM;")
        .unwrap();
    let mut payload: Value = serde_json::from_str(
        &connection
            .query_row::<String, _, _>(
                "SELECT payload FROM senses WHERE frozen_row=1 AND sense_index=1",
                [],
                |row| row.get(0),
            )
            .unwrap(),
    )
    .unwrap();
    for (field, character) in [
        ("definition_fr", "é"),
        ("meaning_en", "e"),
        ("meaning_zh", "字"),
        ("usage", "u"),
    ] {
        payload[field] = json!(character.repeat(20_000));
    }
    payload["field_sources"]["definition_fr"]["span"] = json!("s".repeat(20_000));
    connection
        .execute(
            "UPDATE senses SET payload=?1 WHERE frozen_row=1 AND sense_index=1",
            [payload.to_string()],
        )
        .unwrap();
    let lookup = core::lookup(&path, "être", &hash(&path)).unwrap();
    assert_eq!(lookup.entries.len(), 3);
    assert_eq!(
        serde_json::to_value(&lookup.entries[0].core_senses[0]).unwrap(),
        payload
    );
    payload["definition_fr"] = json!("é".repeat(20_001));
    connection
        .execute(
            "UPDATE senses SET payload=?1 WHERE frozen_row=1 AND sense_index=1",
            [payload.to_string()],
        )
        .unwrap();
    let error = core::lookup(&path, "être", &hash(&path)).unwrap_err();
    assert_eq!(error.code, "corrupt");
    assert!(error.message.contains("French definition"));
    assert!(error.message.contains("20000"));
    payload["definition_fr"] = json!("é".repeat(20_000));
    let transaction = connection.transaction().unwrap();
    for index in 1..=40 {
        payload["sense_id"] = json!(format!("byte-budget-{index}"));
        transaction
            .execute(
                "INSERT OR REPLACE INTO senses VALUES(1,?1,'être',?2)",
                params![index, payload.to_string()],
            )
            .unwrap();
    }
    transaction.commit().unwrap();
    assert!(fs::metadata(&path).unwrap().len() < core::MAX_RESOURCE_BYTES);
    let retained = fs::read(&path).unwrap();
    let error = core::lookup(&path, "être", &hash(&path)).unwrap_err();
    assert_eq!(error.code, "limit");
    assert!(error.message.contains("4 MiB"));
    assert_eq!(fs::read(&path).unwrap(), retained);
}

#[test]
fn missing_corrupt_future_and_oversized_core_resources_have_explicit_errors() {
    let fixture = Fixture::new();
    let path = fixture.database();
    assert_eq!(
        core::lookup(&path, "être", &"a".repeat(64))
            .unwrap_err()
            .code,
        "missing"
    );
    fs::write(&path, b"invalid sqlite").unwrap();
    assert_eq!(
        core::lookup(&path, "être", &hash(&path)).unwrap_err().code,
        "corrupt"
    );
    fixture.copy();
    let original = hash(&path);
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE metadata SET value='3' WHERE key='format_version'",
            [],
        )
        .unwrap();
    assert_eq!(
        core::lookup(&path, "être", &original).unwrap_err().code,
        "corrupt"
    );
    assert_eq!(
        core::lookup(&path, "être", &hash(&path)).unwrap_err().code,
        "unsupported"
    );
    fixture.copy();
    let mut connection = Connection::open(&path).unwrap();
    let mut payload: Value = serde_json::from_str(
        &connection
            .query_row::<String, _, _>(
                "SELECT payload FROM senses WHERE frozen_row=1 AND sense_index=1",
                [],
                |row| row.get(0),
            )
            .unwrap(),
    )
    .unwrap();
    let transaction = connection.transaction().unwrap();
    transaction
        .execute(
            "DELETE FROM senses WHERE frozen_row != 1 OR sense_index != 1",
            [],
        )
        .unwrap();
    for index in 2..=201 {
        payload["sense_id"] = json!(format!("limit-sense-{index}"));
        transaction
            .execute(
                "INSERT INTO senses VALUES(1,?1,'être',?2)",
                params![index, payload.to_string()],
            )
            .unwrap();
    }
    transaction.commit().unwrap();
    drop(connection);
    let expected = hash(&path);
    assert_eq!(
        core::lookup(&path, "être", &expected).unwrap_err().code,
        "limit"
    );
    for query in [String::new(), "x".repeat(513), "être\n".into()] {
        assert_eq!(
            core::lookup(&path, &query, &expected).unwrap_err().code,
            "invalid_query"
        );
    }
}
