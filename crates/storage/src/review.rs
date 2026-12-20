pub use lexique_core::scheduling::Rating;
use lexique_core::scheduling::{Card, Model, Phase, ScheduleRequest, Scheduled, schedule};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::StorageError;

pub(crate) fn card_in_scope(connection: &Connection, card_id: i64) -> Result<bool, StorageError> {
    let scope = crate::review_scope(connection)?;
    if scope == (crate::ReviewScope::All {}) {
        return Ok(true);
    }
    if scope == (crate::ReviewScope::NeedsSelection {}) {
        return Ok(false);
    }
    let (kind, word): (String, i64) = connection.query_row(
        "SELECT kind,vocabulary_id FROM review_cards WHERE id=?1",
        [card_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let categories = scope_categories(connection, word)?;
    Ok(scope.contains(&kind, &categories))
}

pub fn auto_enroll(connection: &Connection) -> Result<bool, StorageError> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'review-auto-enroll'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match value.as_deref() {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        _ => Err(StorageError::Invalid(
            "Invalid auto-enrollment preference".into(),
        )),
    }
}

pub fn set_auto_enroll(connection: &Connection, enabled: bool) -> Result<(), StorageError> {
    let tx = crate::sync::begin_write(connection)?;
    if auto_enroll(&tx)? == enabled {
        return Ok(());
    }
    tx.execute("INSERT INTO app_metadata (key, value) VALUES ('review-auto-enroll', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", [enabled.to_string()])?;
    crate::sync::scheduling_change(
        &tx,
        lexique_sync::SchedulingSetting::ReviewAutoEnroll(enabled),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn review_paused(connection: &Connection, vocabulary_id: i64) -> Result<bool, StorageError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM review_paused WHERE vocabulary_id = ?1)",
        [vocabulary_id],
        |row| row.get(0),
    )?)
}

pub use lexique_core::learning::ReviewSettings;

pub fn review_settings(connection: &Connection) -> Result<ReviewSettings, StorageError> {
    let ignore: Option<String> = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'new-cards-ignore-review-limit'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let new_cards_ignore_review_limit = match ignore.as_deref() {
        None | Some("false") => false,
        Some("true") => true,
        _ => {
            return Err(StorageError::Invalid(
                "Invalid new card limit preference".into(),
            ));
        }
    };
    Ok(connection.query_row(
        "SELECT retention_percent, new_limit, review_limit FROM review_settings WHERE id = 1",
        [],
        |row| {
            Ok(ReviewSettings {
                retention_percent: row.get(0)?,
                new_limit: row.get(1)?,
                review_limit: row.get(2)?,
                new_cards_ignore_review_limit,
            })
        },
    )?)
}

pub fn set_review_settings(
    connection: &Connection,
    settings: &ReviewSettings,
) -> Result<(), StorageError> {
    if !(70..=99).contains(&settings.retention_percent)
        || settings.new_limit > 1_000_000
        || settings.review_limit > 1_000_000
    {
        return Err(StorageError::Invalid("Invalid review settings".into()));
    }
    let tx = crate::sync::begin_write(connection)?;
    let before = review_settings(&tx)?;
    tx.execute("UPDATE review_settings SET retention_percent = ?1, new_limit = ?2, review_limit = ?3 WHERE id = 1", params![settings.retention_percent, settings.new_limit, settings.review_limit])?;
    tx.execute("INSERT INTO app_metadata (key, value) VALUES ('new-cards-ignore-review-limit', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", [settings.new_cards_ignore_review_limit.to_string()])?;
    use lexique_sync::SchedulingSetting;
    for (changed, setting) in [
        (
            before.retention_percent != settings.retention_percent,
            SchedulingSetting::RetentionPercent(settings.retention_percent),
        ),
        (
            before.new_limit != settings.new_limit,
            SchedulingSetting::NewLimit(settings.new_limit),
        ),
        (
            before.review_limit != settings.review_limit,
            SchedulingSetting::ReviewLimit(settings.review_limit),
        ),
        (
            before.new_cards_ignore_review_limit != settings.new_cards_ignore_review_limit,
            SchedulingSetting::NewCardsIgnoreReviewLimit(settings.new_cards_ignore_review_limit),
        ),
    ] {
        if changed {
            crate::sync::scheduling_change(&tx, setting)?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn daily_usage(connection: &Connection, day: &str, now: i64) -> Result<(u32, u32), StorageError> {
    let mut statement = connection.prepare("SELECT learning_day, reviewed_at, quota, before_state, request FROM review_ratings WHERE undo_operation IS NULL AND learning_day = ?1 AND reviewed_at <= ?2")?;
    let rows = statement.query_map(params![day, now], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;
    let mut ratings = Vec::new();
    for row in rows {
        let (learning_day, reviewed_at, quota, before, request) = row?;
        let request: RatingRequest = serde_json::from_str(&request)?;
        ratings.push(lexique_core::learning::RatingUsage {
            learning_day,
            reviewed_at,
            quota,
            before_state: serde_json::from_str(&before)?,
            timezone: request.timezone,
            active: true,
            undone: false,
        });
    }
    let mut statement = connection.prepare("SELECT learning_day,reviewed_at,new_cards,review_cards FROM retained_review_usage WHERE learning_day=?1 AND reviewed_at<=?2")?;
    let mut usage = Vec::new();
    for row in statement.query_map(params![day, now], |row| {
        Ok(lexique_core::learning::Usage {
            learning_day: row.get(0)?,
            reviewed_at: row.get(1)?,
            new_cards: row.get(2)?,
            review_cards: row.get(3)?,
        })
    })? {
        usage.push(row?);
    }
    let totals = lexique_core::learning::effective_usage(
        day,
        now,
        &review_settings(connection)?,
        &ratings,
        &usage,
    )
    .map_err(StorageError::Invalid)?;
    Ok((totals.new_cards, totals.review_cards))
}

pub(crate) fn rating_usage(
    quota: &str,
    before: &str,
    request: &str,
    day: &str,
) -> Result<(u32, u32), StorageError> {
    let card: Card = serde_json::from_str(before)?;
    let request: RatingRequest = serde_json::from_str(request)?;
    lexique_core::learning::rating_usage(quota, &card, &request.timezone, day)
        .map_err(StorageError::Invalid)
}

fn latest_review_time(connection: &Connection) -> Result<Option<i64>, StorageError> {
    Ok(connection.query_row("SELECT MAX(reviewed_at) FROM (SELECT reviewed_at FROM review_ratings WHERE undo_operation IS NULL UNION ALL SELECT reviewed_at FROM retained_review_usage)", [], |row| row.get(0))?)
}

fn remaining_limits(settings: &ReviewSettings, used_new: u32, used_review: u32) -> (usize, usize) {
    lexique_core::learning::remaining_limits(settings, used_new, used_review)
}

pub use lexique_core::learning::RatingRequest;

#[derive(Clone, Serialize)]
pub struct ReviewProgress {
    pub revision: i64,
    pub card: Card,
}

#[derive(Serialize)]
pub struct ReviewAvailability {
    pub progress: ReviewProgress,
    pub reason: Option<String>,
    pub available_at: Option<i64>,
}

pub use lexique_core::learning::QueueCard;

pub struct QueueAudioMetadata {
    pub ready: std::collections::HashSet<i64>,
    pub pending_count: usize,
    pub missing_words: Vec<i64>,
    pub next_due: Option<i64>,
}

pub fn review_learning_day(now: i64, timezone: &str) -> Result<String, StorageError> {
    lexique_core::scheduling::learning_day_for(now, timezone).map_err(StorageError::Invalid)
}

/// Readiness is only a candidate filter. File verification belongs to the platform window.
pub fn queue_audio_metadata(
    connection: &Connection,
    now: i64,
    skipped: &std::collections::HashSet<i64>,
) -> Result<QueueAudioMetadata, StorageError> {
    let mut metadata = QueueAudioMetadata {
        ready: std::collections::HashSet::new(),
        pending_count: 0,
        missing_words: Vec::new(),
        next_due: None,
    };
    let scope = crate::review_scope(connection)?;
    let mut query=connection.prepare(&format!("SELECT c.id,c.vocabulary_id,json_extract(p.state,'$.due_at'),COALESCE(v.sealed=1 AND v.gc_state='live' AND v.verification IN ('unverified','verified'),0),EXISTS(SELECT 1 FROM review_paused q WHERE q.vocabulary_id=c.vocabulary_id),EXISTS(SELECT 1 FROM sync_locked_cards l WHERE l.card_id=c.id) FROM review_cards c LEFT JOIN review_progress p ON p.card_id=c.id LEFT JOIN word_audio_selections s USING(vocabulary_id) LEFT JOIN speech_versions v ON v.locator=s.current_version WHERE c.kind='listening' ORDER BY c.id"))?;
    for row in query.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, Option<i64>>(2)?,
            r.get::<_, bool>(3)?,
            r.get::<_, bool>(4)?,
            r.get::<_, bool>(5)?,
        ))
    })? {
        let (card, word, due, ready, paused, locked) = row?;
        if skipped.contains(&card)
            || !candidate_allowed(
                connection,
                &scope,
                &QueueCard {
                    id: card,
                    vocabulary_id: word,
                    kind: "listening".into(),
                },
                paused,
                locked,
            )?
        {
            continue;
        }
        if let Some(due) = due.filter(|due| *due > now) {
            metadata.next_due = Some(metadata.next_due.map_or(due, |old| old.min(due)));
        }
        if ready {
            metadata.ready.insert(word);
        } else if due.is_none_or(|due| due <= now) {
            metadata.pending_count += 1;
            if metadata.missing_words.len() < 100 {
                metadata.missing_words.push(word);
            }
        }
    }
    Ok(metadata)
}

#[derive(Serialize)]
pub struct ReviewQueue {
    pub cards: Vec<QueueCard>,
    pub reason: Option<String>,
    pub available_at: Option<i64>,
}

pub fn review_card_inventory(connection: &Connection) -> Result<Vec<QueueCard>, StorageError> {
    let scope = crate::review_scope(connection)?;
    let mut statement=connection.prepare("SELECT c.id,c.vocabulary_id,c.kind,EXISTS(SELECT 1 FROM review_paused q WHERE q.vocabulary_id=c.vocabulary_id),EXISTS(SELECT 1 FROM sync_locked_cards l WHERE l.card_id=c.id) FROM review_cards c ORDER BY c.id")?;
    let rows = statement.query_map([], |row| {
        Ok((
            QueueCard {
                id: row.get(0)?,
                vocabulary_id: row.get(1)?,
                kind: row.get(2)?,
            },
            row.get::<_, bool>(3)?,
            row.get::<_, bool>(4)?,
        ))
    })?;
    let mut result = Vec::new();
    for row in rows {
        let (card, paused, locked) = row?;
        if candidate_allowed(connection, &scope, &card, paused, locked)? {
            result.push(card);
        }
    }
    Ok(result)
}

pub fn review_queue(
    connection: &mut Connection,
    now: i64,
    timezone: &str,
) -> Result<ReviewQueue, StorageError> {
    review_queue_filtered(connection, now, timezone, |_| Ok(true))
}

pub fn review_queue_filtered(
    connection: &mut Connection,
    now: i64,
    timezone: &str,
    mut available: impl FnMut(&QueueCard) -> Result<bool, StorageError>,
) -> Result<ReviewQueue, StorageError> {
    let mut cache = crate::QueueCache::default();
    for _ in 0..3 {
        match read_queue_from_cache(connection, now, timezone, &mut cache, true, |card, _| {
            available(card)
        }) {
            Err(StorageError::QueueChanged) => continue,
            result => return result,
        }
    }
    Err(StorageError::QueueChanged)
}

pub fn review_queue_cached(
    connection: &mut Connection,
    now: i64,
    timezone: &str,
    skipped: &std::collections::HashSet<i64>,
    cache: &mut crate::QueueCache,
) -> Result<(ReviewQueue, QueueAudioMetadata, crate::QueueCacheMetrics), StorageError> {
    for _ in 0..3 {
        match read_queue_from_cache(connection, now, timezone, cache, true, |card, ready| {
            Ok(!skipped.contains(&card.id) && (card.kind != "listening" || ready))
        }) {
            Err(StorageError::QueueChanged) => continue,
            Ok(queue) => {
                return Ok((
                    queue,
                    cache.audio_metadata(now, skipped),
                    cache.metrics.clone(),
                ));
            }
            Err(error) => return Err(error),
        }
    }
    Err(StorageError::QueueChanged)
}

/// Plans today's actual quota-admitted demand without changing persisted queue positions.
pub fn review_audio_candidates(
    connection: &mut Connection,
    now: i64,
    timezone: &str,
    skipped: &std::collections::HashSet<i64>,
    cache: &mut crate::QueueCache,
) -> Result<ReviewQueue, StorageError> {
    for _ in 0..3 {
        match read_queue_from_cache(connection, now, timezone, cache, false, |card, _| {
            Ok(!skipped.contains(&card.id))
        }) {
            Err(StorageError::QueueChanged) => continue,
            result => return result,
        }
    }
    Err(StorageError::QueueChanged)
}

/// Keeps admission, demand planning and the caller's remaining reads in one snapshot.
/// No filesystem work may run while this transaction is held.
pub struct ReviewQueueSnapshot<'a> {
    pub transaction: rusqlite::Transaction<'a>,
    pub queue: ReviewQueue,
    pub audio: QueueAudioMetadata,
    pub demand_candidates: Vec<QueueCard>,
    pub metrics: crate::QueueCacheMetrics,
}

pub fn review_queue_snapshot<'a>(
    connection: &'a Connection,
    now: i64,
    timezone: &str,
    skipped: &std::collections::HashSet<i64>,
    cache: &mut crate::QueueCache,
) -> Result<ReviewQueueSnapshot<'a>, StorageError> {
    for behavior in [
        TransactionBehavior::Deferred,
        TransactionBehavior::Immediate,
    ] {
        let tx = rusqlite::Transaction::new_unchecked(connection, behavior)?;
        let result = (|| {
            let queue = read_queue_from_cache(&tx, now, timezone, cache, true, |card, ready| {
                Ok(!skipped.contains(&card.id) && (card.kind != "listening" || ready))
            })?;
            let metrics = cache.metrics.clone();
            let audio = cache.audio_metadata(now, skipped);
            let demand_candidates = if audio.pending_count > 0 {
                read_queue_from_cache(&tx, now, timezone, cache, false, |card, _| {
                    Ok(!skipped.contains(&card.id))
                })?
                .cards
            } else {
                Vec::new()
            };
            Ok((queue, audio, demand_candidates, metrics))
        })();
        match result {
            Ok((queue, audio, demand_candidates, metrics)) => {
                return Ok(ReviewQueueSnapshot {
                    transaction: tx,
                    queue,
                    audio,
                    demand_candidates,
                    metrics,
                });
            }
            Err(StorageError::Database(rusqlite::Error::SqliteFailure(error, _)))
                if matches!(behavior, TransactionBehavior::Deferred)
                    && error.code == rusqlite::ErrorCode::DatabaseBusy =>
            {
                // A concurrent commit prevented the position write upgrade. Reserve
                // the writer before rereading rather than chasing changing revisions.
                cache.invalidate();
            }
            Err(error) => {
                cache.invalidate();
                return Err(error);
            }
        }
    }
    unreachable!("the immediate attempt returns its result")
}

fn read_queue_from_cache(
    connection: &Connection,
    now: i64,
    timezone: &str,
    cache: &mut crate::QueueCache,
    persist: bool,
    mut available: impl FnMut(&QueueCard, bool) -> Result<bool, StorageError>,
) -> Result<ReviewQueue, StorageError> {
    let day =
        lexique_core::scheduling::learning_day_for(now, timezone).map_err(StorageError::Invalid)?;
    let owned = connection.is_autocommit();
    let tx = if owned {
        Some(rusqlite::Transaction::new_unchecked(
            connection,
            TransactionBehavior::Deferred,
        )?)
    } else {
        None
    };
    let snapshot = tx.as_deref().unwrap_or(connection);
    let previous: Option<(String, String)> = snapshot
        .query_row(
            "SELECT learning_day, timezone FROM review_queue_state WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let reset = previous
        .as_ref()
        .is_none_or(|(previous_day, _)| previous_day != &day);
    cache.metrics = cache.refresh(snapshot, &day, timezone)?;
    let source_revision = cache.revision;
    let all: Vec<_> = cache.cards.values().cloned().collect();
    let empty_reason = match cache.scope() {
        crate::ReviewScope::NeedsSelection {} => Some("needs_selection".into()),
        crate::ReviewScope::Vocabulary { .. } if all.is_empty() => {
            let mut query = snapshot.prepare("SELECT id FROM review_cards")?;
            let mut enrolled = false;
            for id in query.query_map([], |r| r.get::<_, i64>(0))? {
                if card_in_scope(snapshot, id?)? {
                    enrolled = true;
                    break;
                }
            }
            Some(if enrolled { "paused" } else { "empty_scope" }.into())
        }
        _ => None,
    };
    let settings = review_settings(snapshot)?;
    let (used_new, used_review) = daily_usage(snapshot, &day, now)?;
    let latest = latest_review_time(snapshot)?;
    let (remaining_new, remaining_review) = remaining_limits(&settings, used_new, used_review);
    let existing: Vec<_> = cache
        .positions
        .iter()
        .map(|(card, position)| (*card, *position))
        .collect();
    let version: i64 = snapshot.pragma_query_value(None, "data_version", |row| row.get(0))?;
    if let Some(tx) = tx {
        tx.commit()?;
    }
    // The callback can perform slow filesystem checks. Never retain a database
    // snapshot (or a day-reset write reservation) across those checks.
    let mut pending = Vec::new();
    let mut reason = empty_reason;
    let mut available_at: Option<i64> = None;
    for (card, progress) in all {
        if !available(&card, cache.ready.contains(&card.vocabulary_id))? {
            continue;
        }
        let state = &progress.card;
        let (blocked, at) = lexique_core::learning::time_eligibility(state, now, latest);
        if let Some(blocked) = blocked {
            if reason.is_none()
                || blocked == "clock"
                || (reason.as_deref() != Some("clock") && at < available_at)
            {
                reason = Some(blocked);
                available_at = at;
            }
        } else {
            pending.push((card, progress.card));
        }
    }
    let selected = lexique_core::learning::select_candidates(
        pending.iter().map(|(card, state)| (card.id, state)),
        &day,
        timezone,
        &settings,
        remaining_new,
        remaining_review,
    )
    .map_err(StorageError::Invalid)?;
    if selected.quota_blocked {
        let next_day = lexique_core::scheduling::next_learning_day_at(now, timezone)
            .map_err(StorageError::Invalid)?;
        if reason.is_none() || (reason.as_deref() != Some("clock") && Some(next_day) < available_at)
        {
            reason = Some("quota".into());
            available_at = Some(next_day);
        }
    }
    let order = selected.order;
    let admitted: std::collections::HashSet<i64> = order.iter().copied().collect();
    let existing = if reset { Vec::new() } else { existing };
    let mut positions: std::collections::HashMap<i64, i64> = existing.iter().copied().collect();
    let mut occupied: std::collections::BTreeMap<i64, i64> = existing
        .into_iter()
        .map(|(id, position)| (position, id))
        .collect();
    let needs_write = reset || order.iter().any(|id| !positions.contains_key(id));
    let connection: &Connection = connection;
    let tx = if needs_write && persist && owned {
        Some(rusqlite::Transaction::new_unchecked(
            connection,
            TransactionBehavior::Immediate,
        )?)
    } else {
        None
    };
    let current_version: i64 = connection_version(tx.as_deref().unwrap_or(connection))?;
    if (owned && current_version != version)
        || crate::queue_revision(tx.as_deref().unwrap_or(connection))? != source_revision
    {
        return Err(StorageError::QueueChanged);
    }
    let writer = persist.then(|| tx.as_deref().unwrap_or(connection));
    if reset && persist {
        let tx = writer.expect("day reset requires a writer");
        tx.execute("DELETE FROM review_queue_entries", [])?;
        tx.execute("INSERT INTO review_queue_state VALUES (1, ?1, ?2) ON CONFLICT(id) DO UPDATE SET learning_day = excluded.learning_day, timezone = excluded.timezone", params![day, timezone])?;
    }
    if needs_write
        && occupied
            .last_key_value()
            .is_some_and(|(&position, _)| position.checked_add(1_000_000).is_none())
    {
        renumber_positions(writer, &mut positions, &mut occupied)?;
    }
    if positions.is_empty() {
        for (index, &card_id) in order.iter().enumerate() {
            let position = i64::try_from(index)
                .ok()
                .and_then(|n| n.checked_add(1))
                .and_then(|n| n.checked_mul(1_000_000))
                .ok_or_else(|| StorageError::Invalid("Review queue position overflow".into()))?;
            if let Some(tx) = writer {
                tx.execute(
                    "INSERT INTO review_queue_entries(card_id, position) VALUES (?1, ?2)",
                    params![card_id, position],
                )?;
            }
            positions.insert(card_id, position);
            occupied.insert(position, card_id);
        }
    }
    let mut next: Option<i64> = None;
    for card_id in order.into_iter().rev() {
        if positions.contains_key(&card_id) {
            next = Some(card_id);
            continue;
        }
        let tx = writer;
        if let Some(next_id) = next {
            let right = positions[&next_id];
            let left = occupied
                .range(..right)
                .next_back()
                .map(|(&value, _)| value)
                .unwrap_or(0);
            if right - left <= 1 {
                renumber_positions(tx, &mut positions, &mut occupied)?;
            }
        }
        let position = if let Some(next_id) = next {
            let right = positions[&next_id];
            let left = occupied
                .range(..right)
                .next_back()
                .map(|(&value, _)| value)
                .unwrap_or(0);
            left + (right - left) / 2
        } else {
            occupied
                .last_key_value()
                .map_or(Some(1_000_000), |(&position, _)| {
                    position.checked_add(1_000_000)
                })
                .ok_or_else(|| StorageError::Invalid("Review queue position overflow".into()))?
        };
        if let Some(tx) = tx {
            tx.execute(
                "INSERT INTO review_queue_entries(card_id, position) VALUES (?1, ?2)",
                params![card_id, position],
            )?;
        }
        occupied.insert(position, card_id);
        positions.insert(card_id, position);
        next = Some(card_id);
    }
    let mut ordered = Vec::new();
    for (card, state) in pending {
        if !admitted.contains(&card.id) {
            continue;
        }
        let Some(&position) = positions.get(&card.id) else {
            continue;
        };
        let minute = matches!(
            state.phase,
            Phase::LearningFirst | Phase::LearningLast | Phase::Relearning
        );
        ordered.push((!minute, position, card));
    }
    ordered.sort_by_key(|(not_minute, position, _)| (*not_minute, *position));
    let cards = ordered.into_iter().map(|(_, _, card)| card).collect();
    let committed_revision = crate::queue_revision(tx.as_deref().unwrap_or(connection))?;
    if let Some(tx) = tx {
        tx.commit()?;
    }
    if persist {
        cache.positions = positions;
        cache.revision = committed_revision;
    }
    Ok(ReviewQueue {
        cards,
        reason,
        available_at,
    })
}

fn connection_version(connection: &Connection) -> Result<i64, StorageError> {
    Ok(connection.pragma_query_value(None, "data_version", |row| row.get(0))?)
}

fn renumber_positions(
    tx: Option<&Connection>,
    positions: &mut std::collections::HashMap<i64, i64>,
    occupied: &mut std::collections::BTreeMap<i64, i64>,
) -> Result<(), StorageError> {
    let ids: Vec<i64> = occupied.values().copied().collect();
    // Move every old positive position out of the destination range first;
    // SQLite enforces the UNIQUE constraint after each individual update.
    if let Some(tx) = tx {
        tx.execute("UPDATE review_queue_entries SET position = -position", [])?;
    }
    occupied.clear();
    for (index, id) in ids.into_iter().enumerate() {
        let position = i64::try_from(index)
            .ok()
            .and_then(|n| n.checked_add(1))
            .and_then(|n| n.checked_mul(1_000_000))
            .ok_or_else(|| StorageError::Invalid("Review queue position overflow".into()))?;
        if let Some(tx) = tx {
            tx.execute(
                "UPDATE review_queue_entries SET position = ?1 WHERE card_id = ?2",
                params![position, id],
            )?;
        }
        positions.insert(id, position);
        occupied.insert(position, id);
    }
    Ok(())
}

pub fn review_availability(
    connection: &Connection,
    card_id: i64,
    now: i64,
    timezone: &str,
) -> Result<ReviewAvailability, StorageError> {
    review_presentation_availability(connection, card_id, now, timezone, None)
}

pub fn review_presentation_availability(
    connection: &Connection,
    card_id: i64,
    now: i64,
    timezone: &str,
    presentation_revision: Option<i64>,
) -> Result<ReviewAvailability, StorageError> {
    let progress = review_progress(connection, card_id)?;
    // Only the platform's current queue presentation carries a completion revision.
    let (reason, available_at) = eligibility(
        connection,
        card_id,
        &progress.card,
        now,
        timezone,
        presentation_revision == Some(progress.revision),
    )?;
    Ok(ReviewAvailability {
        progress,
        reason,
        available_at,
    })
}

fn eligibility(
    connection: &Connection,
    card_id: i64,
    card: &Card,
    now: i64,
    timezone: &str,
    finish_presentation: bool,
) -> Result<(Option<String>, Option<i64>), StorageError> {
    let in_scope = finish_presentation || card_in_scope(connection, card_id)?;
    let paused=connection.query_row("SELECT EXISTS(SELECT 1 FROM review_cards c JOIN review_paused p ON p.vocabulary_id=c.vocabulary_id WHERE c.id=?1)",[card_id],|row|row.get(0))?;
    let locked = connection
        .prepare("SELECT 1 FROM sync_locked_cards WHERE card_id=?1")?
        .exists([card_id])?;
    let day = review_learning_day(now, timezone)?;
    let (used_new, used_review) = daily_usage(connection, &day, now)?;
    lexique_core::learning::eligibility(lexique_core::learning::Eligibility {
        in_scope,
        paused,
        locked,
        card,
        now,
        timezone,
        latest: latest_review_time(connection)?,
        settings: &review_settings(connection)?,
        used_new,
        used_review,
    })
    .map_err(StorageError::Invalid)
}

pub fn review_progress(
    connection: &Connection,
    card_id: i64,
) -> Result<ReviewProgress, StorageError> {
    let row: Option<(i64, Option<i64>, Option<String>)> = connection.prepare_cached(
        "SELECT c.id, p.revision, p.state FROM review_cards c LEFT JOIN review_progress p ON p.card_id = c.id WHERE c.id = ?1")?.query_row(
        [card_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional()?;
    match row {
        Some((_, revision, state)) => decode_review_progress(revision, state),
        None => Err(StorageError::Invalid("Review card not found".into())),
    }
}

pub fn review_progress_batch(
    connection: &Connection,
    card_ids: &[i64],
) -> Result<Vec<ReviewProgress>, StorageError> {
    let mut progress = Vec::with_capacity(card_ids.len());
    for chunk in card_ids.chunks(100) {
        let placeholders = vec!["?"; chunk.len()].join(",");
        let mut query = connection.prepare(&format!(
            "SELECT c.id,p.revision,p.state FROM review_cards c LEFT JOIN review_progress p ON p.card_id=c.id WHERE c.id IN ({placeholders})"
        ))?;
        let rows = query
            .query_map(rusqlite::params_from_iter(chunk.iter()), |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    (
                        row.get::<_, Option<i64>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ),
                ))
            })?
            .collect::<Result<std::collections::HashMap<_, _>, _>>()?;
        for id in chunk {
            let (revision, state) = rows
                .get(id)
                .ok_or_else(|| StorageError::Invalid("Review card not found".into()))?;
            progress.push(decode_review_progress(*revision, state.clone())?);
        }
    }
    Ok(progress)
}

pub(crate) fn decode_review_progress(
    revision: Option<i64>,
    state: Option<String>,
) -> Result<ReviewProgress, StorageError> {
    match (revision, state) {
        (Some(revision), Some(state)) => Ok(ReviewProgress {
            revision,
            card: serde_json::from_str(&state)?,
        }),
        (None, None) => Ok(ReviewProgress {
            revision: 0,
            card: Card {
                phase: Phase::New,
                memory: None,
                last_review_at: None,
                due_at: None,
            },
        }),
        _ => Err(StorageError::Invalid("Invalid review progress".into())),
    }
}

pub fn rate_card(
    connection: &mut Connection,
    request: &RatingRequest,
) -> Result<serde_json::Value, StorageError> {
    rate_presented_card(connection, request, None)
}

pub fn rate_presented_card(
    connection: &mut Connection,
    request: &RatingRequest,
    presentation_revision: Option<i64>,
) -> Result<serde_json::Value, StorageError> {
    if request.operation.is_empty()
        || request.operation.len() > 128
        || request.card_id <= 0
        || request.expected_revision < 0
    {
        return Err(StorageError::Invalid("Invalid rating request".into()));
    }
    let encoded = serde_json::to_string(request)?;
    let tx = crate::sync::begin_write(connection)?;
    let previous: Option<(String, String, Option<String>)> = tx
        .query_row(
            "SELECT request, result, undo_operation FROM review_ratings WHERE operation = ?1",
            [&request.operation],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    if let Some((original, result, undone)) = previous {
        let original: RatingRequest = serde_json::from_str(&original)?;
        if original.card_id != request.card_id
            || original.expected_revision != request.expected_revision
            || original.rating != request.rating
            || original.timezone != request.timezone
        {
            return Err(StorageError::Invalid(
                "Rating operation already used for another request".into(),
            ));
        }
        if undone.is_some() {
            return Err(StorageError::RatingConflict);
        }
        return Ok(serde_json::from_str(&result)?);
    }
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM review_cards WHERE id = ?1)",
        [request.card_id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(StorageError::Invalid("Review card not found".into()));
    }
    let progress: Option<(i64, String)> = tx
        .query_row(
            "SELECT revision, state FROM review_progress WHERE card_id = ?1",
            [request.card_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let (revision, card) = match progress {
        Some((revision, state)) => (revision, serde_json::from_str::<Card>(&state)?),
        None => (
            0,
            Card {
                phase: Phase::New,
                memory: None,
                last_review_at: None,
                due_at: None,
            },
        ),
    };
    if revision != request.expected_revision {
        return Err(StorageError::RatingConflict);
    }
    let day = lexique_core::scheduling::learning_day_for(request.now, &request.timezone)
        .map_err(StorageError::Invalid)?;
    let quota = if card.phase == Phase::New {
        "new"
    } else {
        "review"
    };
    let latest = latest_review_time(&tx)?;
    if let (Some(reason), _) = eligibility(
        &tx,
        request.card_id,
        &card,
        request.now,
        &request.timezone,
        presentation_revision == Some(revision),
    )? {
        return Err(StorageError::RatingUnavailable(reason));
    }
    let before = serde_json::to_string(&card)?;
    let scheduled: Scheduled = schedule(ScheduleRequest {
        card,
        rating: request.rating,
        now: request.now,
        timezone: request.timezone.clone(),
        timezone_database: lexique_core::scheduling::timezone_database(),
        latest_review_at: latest,
        retention_percent: review_settings(&tx)?.retention_percent,
        model: Model::default(),
    })
    .map_err(StorageError::Invalid)?;
    let state = serde_json::to_string(&scheduled.card)?;
    let result = serde_json::to_string(&serde_json::to_value(&scheduled)?)?;
    tx.execute("INSERT INTO review_progress (card_id, revision, state) VALUES (?1, ?2, ?3) ON CONFLICT(card_id) DO UPDATE SET revision = excluded.revision, state = excluded.state", params![request.card_id, revision + 1, state])?;
    let position: Option<i64> = tx
        .query_row(
            "SELECT position FROM review_queue_entries WHERE card_id = ?1",
            [request.card_id],
            |row| row.get(0),
        )
        .optional()?;
    let mut statement = tx.prepare("SELECT card_id FROM review_queue_entries ORDER BY position")?;
    let ordered_cards = statement
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(statement);
    let queue_before = serde_json::json!({ "card_id": request.card_id, "position": position, "ordered_cards": ordered_cards, "learning_day": day, "timezone": request.timezone }).to_string();
    tx.execute(
        "DELETE FROM review_queue_entries WHERE card_id = ?1",
        [request.card_id],
    )?;
    tx.execute("INSERT INTO review_ratings (operation, card_id, request, before_state, result, reviewed_at, learning_day, quota, queue_before) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)", params![request.operation, request.card_id, encoded, before, result, request.now, day, quota, queue_before])?;
    tx.execute(
        "DELETE FROM app_metadata WHERE key = 'review-undo-blocked'",
        [],
    )?;
    crate::sync_history::rate(&tx, &request.operation)?;
    tx.commit()?;
    Ok(serde_json::from_str(&result)?)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct QueueSnapshot {
    card_id: i64,
    position: Option<i64>,
    ordered_cards: Option<Vec<i64>>,
    learning_day: String,
    timezone: String,
}

pub fn undo_target(connection: &Connection) -> Result<Option<String>, StorageError> {
    if review_undo_blocked(connection)? {
        return Ok(None);
    }
    let row: Option<(String, Option<String>)> = connection
        .query_row(
            "SELECT operation, undo_operation FROM review_ratings ORDER BY rowid DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(row.and_then(|(operation, undone)| undone.is_none().then_some(operation)))
}

pub fn undo_rating(
    connection: &mut Connection,
    operation: &str,
    rating_operation: &str,
) -> Result<bool, StorageError> {
    if operation.is_empty()
        || operation.len() > 128
        || rating_operation.is_empty()
        || rating_operation.len() > 128
    {
        return Err(StorageError::Invalid("Invalid undo request".into()));
    }
    let tx = crate::sync::begin_write(connection)?;
    let retry: Option<(String, bool)> = tx
        .query_row(
            "SELECT operation, undo_queue_rebuilt FROM review_ratings WHERE undo_operation = ?1",
            [operation],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((original, rebuilt)) = retry {
        return if original == rating_operation {
            Ok(rebuilt)
        } else {
            Err(StorageError::Invalid("Undo operation already used".into()))
        };
    }
    if review_undo_blocked(&tx)? {
        return Err(StorageError::Invalid(
            "Rating is no longer available for undo".into(),
        ));
    }
    type UndoRatingRow = (String, i64, String, String, Option<String>, Option<String>);
    let latest: Option<UndoRatingRow> = tx.query_row(
        "SELECT operation, card_id, request, before_state, queue_before, undo_operation FROM review_ratings ORDER BY rowid DESC LIMIT 1", [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?))
    ).optional()?;
    let (rating, card_id, request, before, queue, undone) =
        latest.ok_or_else(|| StorageError::Invalid("No rating to undo".into()))?;
    if rating != rating_operation || undone.is_some() {
        return Err(StorageError::Invalid(
            "Rating is no longer available for undo".into(),
        ));
    }
    let request: RatingRequest = serde_json::from_str(&request)?;
    let progress = review_progress(&tx, card_id)?;
    if progress.revision != request.expected_revision + 1 {
        return Err(StorageError::RatingConflict);
    }
    let previous: Card = serde_json::from_str(&before)?;
    lexique_core::scheduling::validate_card(&previous).map_err(StorageError::Invalid)?;
    tx.execute(
        "UPDATE review_progress SET state = ?1, revision = revision + 1 WHERE card_id = ?2",
        params![before, card_id],
    )?;
    if let Some(queue) = queue {
        let snapshot: QueueSnapshot = serde_json::from_str(&queue)?;
        if snapshot.card_id != card_id
            || snapshot.timezone.is_empty()
            || snapshot.learning_day.is_empty()
        {
            return Err(StorageError::Invalid("Invalid queue snapshot".into()));
        }
        let state: Option<(String, String)> = tx
            .query_row(
                "SELECT learning_day, timezone FROM review_queue_state WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if snapshot.position.is_some() && snapshot.ordered_cards.is_none() {
            if state
                .as_ref()
                .is_some_and(|(day, _)| snapshot.learning_day == *day)
            {
                tx.execute("DELETE FROM review_queue_entries", [])?;
            }
            tx.execute("UPDATE review_ratings SET undo_operation = ?1, undo_queue_rebuilt = 1 WHERE operation = ?2", params![operation, rating_operation])?;
            let at = tx.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
            crate::sync_history::undo(&tx, operation, rating_operation, card_id, at)?;
            tx.commit()?;
            return Ok(true);
        }
        if state
            .as_ref()
            .is_some_and(|(day, _)| snapshot.learning_day == *day)
            && snapshot.position.is_some()
        {
            let Some(ids) = snapshot.ordered_cards else {
                return Err(StorageError::Invalid(
                    "Legacy queue snapshot cannot be restored safely".into(),
                ));
            };
            if ids.iter().any(|id| *id <= 0) {
                return Err(StorageError::Invalid("Invalid queue snapshot".into()));
            }
            let mut current =
                tx.prepare("SELECT card_id FROM review_queue_entries ORDER BY position")?;
            let mut order = current
                .query_map([], |row| row.get::<_, i64>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            drop(current);
            order.retain(|id| *id != card_id);
            let index = ids
                .iter()
                .position(|id| *id == card_id)
                .ok_or_else(|| StorageError::Invalid("Card missing from queue snapshot".into()))?;
            let insert = ids[index + 1..]
                .iter()
                .find_map(|id| order.iter().position(|current| current == id))
                .unwrap_or(order.len());
            order.insert(insert, card_id);
            tx.execute("DELETE FROM review_queue_entries", [])?;
            for (index, id) in order.into_iter().enumerate() {
                tx.execute(
                    "INSERT INTO review_queue_entries(card_id, position) VALUES (?1, ?2)",
                    params![id, (index as i64 + 1) * 1_000_000],
                )?;
            }
        }
    }
    tx.execute(
        "UPDATE review_ratings SET undo_operation = ?1 WHERE operation = ?2",
        params![operation, rating_operation],
    )?;
    let at = tx.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
    crate::sync_history::undo(&tx, operation, rating_operation, card_id, at)?;
    tx.commit()?;
    Ok(false)
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ReviewCard {
    pub id: i64,
    pub kind: String,
}

pub fn review_cards(
    connection: &Connection,
    vocabulary_id: i64,
) -> Result<Vec<ReviewCard>, StorageError> {
    let mut statement = connection
        .prepare_cached("SELECT id, kind FROM review_cards WHERE vocabulary_id = ?1 ORDER BY id")?;
    let rows = statement.query_map([vocabulary_id], |row| {
        Ok(ReviewCard {
            id: row.get(0)?,
            kind: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub(crate) fn review_due_times(
    connection: &Connection,
) -> Result<std::collections::HashMap<i64, Option<i64>>, StorageError> {
    let mut statement = connection.prepare("SELECT c.vocabulary_id, p.state FROM review_cards c LEFT JOIN review_progress p ON p.card_id = c.id")?;
    let cards = statement.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?))
    })?;
    let mut due = std::collections::HashMap::new();
    for card in cards {
        let (id, state) = card?;
        let state = state
            .map(|value| serde_json::from_str::<Card>(&value))
            .transpose()?;
        let entry = due.entry(id).or_insert(None::<i64>);
        if let Some(time) = state.and_then(|card| card.due_at) {
            *entry = Some(entry.map_or(time, |old| old.min(time)));
        }
    }
    Ok(due)
}

pub fn add_review(
    connection: &mut Connection,
    vocabulary_id: i64,
) -> Result<Vec<ReviewCard>, StorageError> {
    let transaction = crate::sync::begin_write(connection)?;
    ensure_review_cards(&transaction, vocabulary_id)?;
    let cards = review_cards(&transaction, vocabulary_id)?;
    transaction.commit()?;
    Ok(cards)
}

pub(crate) fn ensure_review_cards(
    transaction: &rusqlite::Transaction<'_>,
    vocabulary_id: i64,
) -> Result<(), StorageError> {
    if !transaction
        .prepare_cached(
            "SELECT EXISTS(SELECT 1 FROM vocabulary WHERE id = ?1 AND record_kind = 'vocabulary')",
        )?
        .query_row([vocabulary_id], |row| row.get::<_, bool>(0))?
    {
        return Err(StorageError::Invalid("Vocabulary record not found".into()));
    }
    for kind in ["recognition", "listening"] {
        let created=transaction.prepare_cached(
            "INSERT INTO review_cards (vocabulary_id, kind) VALUES (?1, ?2) ON CONFLICT (vocabulary_id, kind) DO NOTHING")?.execute(
            params![vocabulary_id, kind],
        )?;
        if created > 0 {
            let id = transaction.last_insert_rowid();
            crate::sync::card_ensure(transaction, id)?;
        }
    }
    Ok(())
}

pub fn set_review_paused(
    connection: &mut Connection,
    vocabulary_id: i64,
    paused: bool,
) -> Result<(), StorageError> {
    let tx = crate::sync::begin_write(connection)?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM review_cards WHERE vocabulary_id = ?1)",
        [vocabulary_id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(StorageError::Invalid("Review cards not found".into()));
    }
    let before = review_paused(&tx, vocabulary_id)?;
    if paused {
        tx.execute(
            "INSERT INTO review_paused (vocabulary_id) VALUES (?1) ON CONFLICT DO NOTHING",
            [vocabulary_id],
        )?;
    } else {
        tx.execute(
            "DELETE FROM review_paused WHERE vocabulary_id = ?1",
            [vocabulary_id],
        )?;
    }
    if before != paused {
        crate::sync::record_pause(&tx, vocabulary_id, paused)?;
    }
    tx.commit()?;
    Ok(())
}

pub(crate) fn review_undo_blocked(connection: &Connection) -> Result<bool, StorageError> {
    let value = connection
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'review-undo-blocked'",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    match value.as_deref() {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        _ => Err(StorageError::Invalid("Invalid review undo state".into())),
    }
}

pub(crate) fn delete_grammar_learning(tx: &Connection, id: i64) -> Result<(), StorageError> {
    let latest_record = tx.query_row("SELECT c.vocabulary_id FROM review_ratings r JOIN review_cards c ON c.id = r.card_id ORDER BY r.rowid DESC LIMIT 1", [], |row| row.get::<_, i64>(0)).optional()?;
    if latest_record == Some(id) {
        tx.execute("INSERT INTO app_metadata(key, value) VALUES ('review-undo-blocked', 'true') ON CONFLICT(key) DO UPDATE SET value = 'true'", [])?;
    }
    let cards = review_cards(tx, id)?
        .into_iter()
        .map(|card| card.id)
        .collect::<std::collections::HashSet<_>>();
    let ratings = tx.prepare("SELECT quota, before_state, request, learning_day, reviewed_at FROM review_ratings WHERE undo_operation IS NULL AND card_id IN (SELECT id FROM review_cards WHERE vocabulary_id = ?1)")?
        .query_map([id], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?, row.get::<_, i64>(4)?)))?.collect::<Result<Vec<_>, _>>()?;
    for (quota, before, request, day, at) in ratings {
        let (new, review) = rating_usage(&quota, &before, &request, &day)?;
        tx.execute("INSERT INTO retained_review_usage(learning_day, reviewed_at, new_cards, review_cards) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(learning_day, reviewed_at) DO UPDATE SET new_cards = new_cards + excluded.new_cards, review_cards = review_cards + excluded.review_cards", params![day, at, new, review])?;
    }
    let snapshots = tx.prepare("SELECT operation, queue_before FROM review_ratings WHERE queue_before IS NOT NULL AND card_id NOT IN (SELECT id FROM review_cards WHERE vocabulary_id = ?1)")?
        .query_map([id], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    for (operation, value) in snapshots {
        let mut queue: QueueSnapshot = serde_json::from_str(&value)?;
        if let Some(order) = &mut queue.ordered_cards {
            order.retain(|card| !cards.contains(card));
            tx.execute(
                "UPDATE review_ratings SET queue_before = ?1 WHERE operation = ?2",
                params![serde_json::to_string(&queue)?, operation],
            )?;
        }
    }
    for sql in [
        "DELETE FROM review_ratings WHERE card_id IN (SELECT id FROM review_cards WHERE vocabulary_id = ?1)",
        "DELETE FROM review_progress WHERE card_id IN (SELECT id FROM review_cards WHERE vocabulary_id = ?1)",
        "DELETE FROM review_queue_entries WHERE card_id IN (SELECT id FROM review_cards WHERE vocabulary_id = ?1)",
        "DELETE FROM review_cards WHERE vocabulary_id = ?1",
        "DELETE FROM review_paused WHERE vocabulary_id = ?1",
    ] {
        tx.execute(sql, [id])?;
    }
    Ok(())
}

pub(crate) fn scope_categories(
    connection: &Connection,
    word: i64,
) -> Result<Vec<i64>, StorageError> {
    Ok(connection
        .prepare(
            "SELECT category_id FROM record_categories WHERE record_id=?1 ORDER BY category_id",
        )?
        .query_map([word], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?)
}

pub(crate) fn candidate_allowed(
    connection: &Connection,
    scope: &crate::ReviewScope,
    card: &QueueCard,
    paused: bool,
    locked: bool,
) -> Result<bool, StorageError> {
    let categories = if scope == &(crate::ReviewScope::All {}) {
        Vec::new()
    } else {
        scope_categories(connection, card.vocabulary_id)?
    };
    Ok(lexique_core::learning::candidate_included(
        scope,
        &card.kind,
        &categories,
        paused,
        locked,
    ))
}
