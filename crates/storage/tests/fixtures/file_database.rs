use rusqlite::Connection;
use std::{path::Path, time::Duration};

#[path = "database.rs"]
mod database;

pub fn open(path: &Path) -> Connection {
    let source = database::open();
    let mut connection = Connection::open(path).unwrap();
    rusqlite::backup::Backup::new(&source, &mut connection)
        .unwrap()
        .run_to_completion(100, Duration::ZERO, None)
        .unwrap();
    lexique_storage::initialize(&connection).unwrap();
    connection
}
