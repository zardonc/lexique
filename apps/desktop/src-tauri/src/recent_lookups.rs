use crate::vocabulary::{DatabasePath, open};
use tauri::State;

#[tauri::command]
pub async fn dictionary_recent_lookups(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    headword: Option<String>,
) -> Result<Vec<String>, String> {
    recent_lookups(&path, &maintenance, headword).await
}

async fn recent_lookups(
    path: &DatabasePath,
    maintenance: &crate::maintenance::MaintenanceCoordinator,
    headword: Option<String>,
) -> Result<Vec<String>, String> {
    let admission = headword.as_ref().map(|_| maintenance.admit()).transpose()?;
    let reader = headword
        .is_none()
        .then(|| maintenance.admit_reader())
        .transpose()?;
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _admission = admission;
        let _reader = reader;
        let mut db = open(&path)?;
        match headword {
            Some(headword) => lexique_storage::record_dictionary_lookup(&mut db, &headword),
            None => lexique_storage::dictionary_recent_lookups(&db),
        }
        .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("Recent lookup task failed: {error}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn backend_history_reopens_sqlite_and_preserves_it_after_rejected_writes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/issue-250/backend");
        std::fs::create_dir_all(&root).unwrap();
        let path = DatabasePath(root.join(format!("history-{}.sqlite3", std::process::id())));
        assert!(!path.0.exists());
        lexique_storage::initialize(&rusqlite::Connection::open(&path.0).unwrap()).unwrap();
        let maintenance = crate::maintenance::MaintenanceCoordinator::default();
        assert!(
            recent_lookups(&path, &maintenance, None)
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            recent_lookups(&path, &maintenance, Some("e\u{301}cole".into()))
                .await
                .unwrap(),
            ["école"]
        );
        assert!(
            recent_lookups(&path, &maintenance, Some("bad\nword".into()))
                .await
                .is_err()
        );
        assert_eq!(
            recent_lookups(&path, &maintenance, None).await.unwrap(),
            ["école"]
        );
        let guard = maintenance
            .begin(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert!(
            recent_lookups(&path, &maintenance, Some("être".into()))
                .await
                .unwrap_err()
                .contains("maintenance_busy")
        );
        drop(guard);
        assert_eq!(
            recent_lookups(&path, &maintenance, None).await.unwrap(),
            ["école"]
        );
        std::fs::remove_file(path.0).unwrap();
    }

    #[tokio::test]
    async fn backend_reports_missing_database_and_corrupt_history() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/issue-250/backend");
        std::fs::create_dir_all(&root).unwrap();
        let path = DatabasePath(root.join(format!("corrupt-{}.sqlite3", std::process::id())));
        assert!(!path.0.exists());
        let maintenance = crate::maintenance::MaintenanceCoordinator::default();
        assert!(
            recent_lookups(&path, &maintenance, None)
                .await
                .unwrap_err()
                .contains("Could not open learning database")
        );
        let db = rusqlite::Connection::open(&path.0).unwrap();
        lexique_storage::initialize(&db).unwrap();
        db.execute(
            "INSERT INTO app_metadata VALUES('dictionary-recent-lookups','broken')",
            [],
        )
        .unwrap();
        drop(db);
        assert!(
            recent_lookups(&path, &maintenance, None)
                .await
                .unwrap_err()
                .contains("Invalid saved recent lookups")
        );
        assert!(
            recent_lookups(&path, &maintenance, Some("être".into()))
                .await
                .is_err()
        );
        std::fs::remove_file(path.0).unwrap();
    }
}
