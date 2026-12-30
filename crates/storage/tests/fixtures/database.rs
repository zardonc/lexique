use rusqlite::Connection;
use std::{
    sync::{Mutex, OnceLock},
    time::Duration,
};

pub fn open() -> Connection {
    static EMPTY: OnceLock<Mutex<Connection>> = OnceLock::new();
    let empty = EMPTY.get_or_init(|| {
        let connection = Connection::open_in_memory().unwrap();
        lexique_storage::initialize(&connection).unwrap();
        Mutex::new(connection)
    });
    let mut connection = Connection::open_in_memory().unwrap();
    rusqlite::backup::Backup::new(&empty.lock().unwrap(), &mut connection)
        .unwrap()
        .run_to_completion(100, Duration::ZERO, None)
        .unwrap();
    // Copy only the empty schema and defaults; each replica starts with independent identities.
    let transaction = connection.transaction().unwrap();
    transaction
        .execute_batch(
            "DELETE FROM sync_state;
             INSERT INTO sync_state(id) VALUES(1);
             UPDATE sync_state SET created_by_replica=replica_id;
             UPDATE sync_settings_clock SET replica_id=(SELECT replica_id FROM sync_state);",
        )
        .unwrap();
    transaction.commit().unwrap();
    lexique_storage::initialize(&connection).unwrap();
    connection
}
