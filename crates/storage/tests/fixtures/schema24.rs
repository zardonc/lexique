pub fn open_at(root: &std::path::Path) -> rusqlite::Connection {
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    let mut files = std::fs::read_dir(root)
        .unwrap()
        .map(|file| file.unwrap().path())
        .filter(|path| {
            path.file_name().unwrap().to_str().unwrap()[..4]
                .parse::<u32>()
                .unwrap()
                <= 24
        })
        .collect::<Vec<_>>();
    files.sort();
    let transaction = db.transaction().unwrap();
    for file in files {
        transaction
            .execute_batch(&std::fs::read_to_string(file).unwrap())
            .unwrap();
    }
    transaction.commit().unwrap();
    db
}
