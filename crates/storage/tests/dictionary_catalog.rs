use lexique_storage::{initialize, read_dictionary_catalog};
use rusqlite::Connection;
use serde_json::json;

#[test]
fn retiring_old_builtins_preserves_custom_order_and_identity() {
    let connection = Connection::open_in_memory().unwrap();
    initialize(&connection).unwrap();
    let fresh = read_dictionary_catalog(&connection).unwrap();
    assert_eq!(
        fresh
            .entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        ["builtin-core"]
    );
    let mut old = vec![json!({"id": "builtin-fra-eng", "title": "English", "content_hash": null})];
    old.extend((1..=15).rev().map(|id| {
        json!({"id": format!("mdx-{id}"),
        "title": format!("User {id}"), "content_hash": "b".repeat(64)})
    }));
    old.push(json!({"id": "builtin", "title": "Chinese", "content_hash": null}));
    connection
        .execute(
            "INSERT INTO app_metadata(key,value) VALUES('dictionary-settings',?1)",
            [json!({"next_id": 16, "entries": old}).to_string()],
        )
        .unwrap();
    let upgraded = read_dictionary_catalog(&connection).unwrap();
    assert_eq!(upgraded.next_id, 16);
    assert_eq!(upgraded.entries.len(), 16);
    assert_eq!(
        serde_json::to_value(&upgraded.entries[..15]).unwrap(),
        json!(&old[1..16])
    );
    assert_eq!(upgraded.entries[15].id, "builtin-core");
    let retained: String = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key='dictionary-settings'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&retained).unwrap()["entries"],
        json!(old)
    );
}
