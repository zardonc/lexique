use crate::vocabulary::{DatabasePath, open};
use tauri::{Manager, State};

pub(crate) fn lookup_resource(
    directory: &std::path::Path,
    key: &str,
) -> Result<lexique_dictionary::conjugation::Lookup, lexique_dictionary::DictionaryError> {
    lexique_dictionary::conjugation::lookup(
        &directory.join("conjugation/conjugation.sqlite3"),
        key,
        env!("LEXIQUE_CONJUGATION_SHA256"),
    )
}

#[tauri::command]
pub async fn conjugation_lookup(
    app: tauri::AppHandle,
    key: String,
) -> Result<lexique_dictionary::conjugation::Lookup, lexique_dictionary::DictionaryError> {
    let directory =
        app.path()
            .resource_dir()
            .map_err(|error| lexique_dictionary::DictionaryError {
                code: "query_failed",
                message: format!("Could not resolve conjugation resources: {error}"),
            })?;
    tauri::async_runtime::spawn_blocking(move || lookup_resource(&directory, &key))
        .await
        .map_err(|error| lexique_dictionary::DictionaryError {
            code: "query_failed",
            message: format!("Conjugation query task failed: {error}"),
        })?
}

#[cfg(test)]
mod tests {
    use super::lookup_resource;
    use lexique_dictionary::MatchKind;
    use std::path::PathBuf;

    #[test]
    fn desktop_resource_lookup_preserves_exact_and_approximate_response_kinds() {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/conjugation-backend-test");
        std::fs::create_dir_all(directory.join("conjugation")).unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/desktop-conjugation-v6-stats/conjugation.sqlite3");
        std::fs::copy(source, directory.join("conjugation/conjugation.sqlite3")).unwrap();
        for (key, expected) in [
            ("j'ai", MatchKind::Exact),
            ("etait", MatchKind::Approximate),
            ("Être", MatchKind::Approximate),
        ] {
            let result = lookup_resource(&directory, key).unwrap();
            assert_eq!(result.query, key);
            assert_eq!(result.match_kind, expected);
            assert!(!result.tables.is_empty());
            assert_eq!(
                serde_json::to_value(result).unwrap()["match_kind"],
                if expected == MatchKind::Exact {
                    "exact"
                } else {
                    "approximate"
                }
            );
        }
        assert_eq!(
            lookup_resource(&directory, "a\n").unwrap_err().code,
            "invalid_query"
        );
        assert_eq!(
            lookup_resource(&directory.join("missing"), "être")
                .unwrap_err()
                .code,
            "missing"
        );
    }
}

#[tauri::command]
pub async fn conjugation_preferences(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    preferences: Option<lexique_storage::ConjugationPreferences>,
) -> Result<lexique_storage::ConjugationPreferences, String> {
    let admission = preferences
        .as_ref()
        .map(|_| maintenance.admit())
        .transpose()?;
    let reader = preferences
        .is_none()
        .then(|| maintenance.admit_reader())
        .transpose()?;
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _admission = admission;
        let _reader = reader;
        let connection = open(&path)?;
        if let Some(preferences) = preferences {
            lexique_storage::set_conjugation_preferences(&connection, &preferences)
                .map_err(|error| error.to_string())?;
        }
        lexique_storage::conjugation_preferences(&connection).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("Conjugation preference task failed: {error}"))?
}

#[tauri::command]
pub async fn conjugation_block_order(
    path: State<'_, DatabasePath>,
    maintenance: State<'_, crate::maintenance::MaintenanceCoordinator>,
    order: Option<lexique_storage::ConjugationBlockOrder>,
) -> Result<lexique_storage::ConjugationBlockOrder, String> {
    let admission = order.as_ref().map(|_| maintenance.admit()).transpose()?;
    let reader = order
        .is_none()
        .then(|| maintenance.admit_reader())
        .transpose()?;
    let path = DatabasePath(path.0.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _admission = admission;
        let _reader = reader;
        let connection = open(&path)?;
        if let Some(order) = order {
            lexique_storage::set_conjugation_block_order(&connection, &order)
                .map_err(|error| error.to_string())?;
        }
        lexique_storage::conjugation_block_order(&connection).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("Conjugation block order task failed: {error}"))?
}
