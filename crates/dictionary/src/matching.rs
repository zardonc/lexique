//! Query folding for interactive lookup, separate from canonical headword identity.

use rusqlite::Connection;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::{DictionaryError, failure};

pub(crate) const MAX_APPROXIMATE_CANDIDATES: usize = 200;

pub fn fold_query(value: &str) -> String {
    value
        .trim()
        .nfd()
        .filter(|character| !is_combining_mark(*character))
        .flat_map(char::to_lowercase)
        .map(|character| if character == '\'' { '’' } else { character })
        .collect()
}

pub(crate) fn sort_candidates(candidates: &mut [String], query: &str) {
    let lowercase = query.to_lowercase();
    candidates.sort_by(|left, right| {
        (left.to_lowercase() != lowercase)
            .cmp(&(right.to_lowercase() != lowercase))
            .then_with(|| left.cmp(right))
    });
}

pub(crate) fn candidates(
    connection: &Connection,
    sql: &str,
    query: &str,
) -> Result<Vec<String>, DictionaryError> {
    let folded = fold_query(query);
    let mut statement = connection.prepare(sql).map_err(|error| {
        failure(
            "query_failed",
            "Could not prepare dictionary headwords",
            error,
        )
    })?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| {
            failure(
                "query_failed",
                "Could not query dictionary headwords",
                error,
            )
        })?;
    let mut candidates = Vec::new();
    for row in rows {
        let key = row.map_err(|error| failure("corrupt", "Invalid dictionary headword", error))?;
        if fold_query(&key) == folded {
            candidates.push(key);
        }
        if candidates.len() > MAX_APPROXIMATE_CANDIDATES {
            return Err(failure(
                "limit",
                "Dictionary candidates exceed the limit",
                "maximum 200 headwords",
            ));
        }
    }
    sort_candidates(&mut candidates, query);
    Ok(candidates)
}
