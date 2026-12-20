use rusqlite::Connection;
use std::{path::Path, time::Duration};

use super::fixture_database;

pub fn open(path: &Path) -> Connection {
    let source = fixture_database::open();
    let mut connection = Connection::open(path).unwrap();
    rusqlite::backup::Backup::new(&source, &mut connection)
        .unwrap()
        .run_to_completion(100, Duration::ZERO, None)
        .unwrap();
    lexique_storage::initialize(&connection).unwrap();
    connection
}
