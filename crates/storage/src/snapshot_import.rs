use rusqlite::{Connection, TransactionBehavior, params};
use unicode_normalization::UnicodeNormalization;

use crate::*;

/// Installs a validated portable snapshot in an initialized, empty destination database.
pub fn import_learning_snapshot(
    connection: &mut Connection,
    snapshot: &LearningSnapshot,
    captured_at: i64,
) -> Result<(), StorageError> {
    validate_learning_snapshot(snapshot, captured_at)?;
    let schema: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if schema != lexique_core::DATABASE_SCHEMA_VERSION {
        return Err(StorageError::Invalid(
            "Snapshot import requires an initialized destination database".into(),
        ));
    }
    let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if tx.prepare(LEARNING_ROWS)?.exists([
        crate::recent_lookups::METADATA_KEY,
        crate::OCR_METADATA_KEY,
        crate::ai_providers::METADATA_KEY,
    ])? {
        return Err(StorageError::Invalid(
            "Snapshot import requires an empty destination database".into(),
        ));
    }
    insert_records(&tx, snapshot)?;
    // Legacy snapshots keep the identities assigned by the insert trigger.
    for identity in &snapshot.grammar_exchange_identities {
        tx.execute(
            "UPDATE grammar_exchange_identities SET exchange_id = ?1 WHERE record_id = ?2",
            params![identity.exchange_id, identity.record_id],
        )?;
    }
    insert_speech_demands(&tx, snapshot)?;
    insert_review(&tx, snapshot)?;
    insert_grammar_cards(&tx, snapshot)?;
    insert_batches(&tx, snapshot)?;
    insert_audio_versions(&tx, snapshot, captured_at)?;
    insert_audio_links(&tx, snapshot)?;
    insert_audio_history(&tx, snapshot)?;
    insert_preferences(&tx, &snapshot.preferences)?;
    if let Some(identities) = snapshot.identities {
        preserve_learning_identities(&tx, identities)?;
    }
    write_dictionary_catalog(&tx, &snapshot.dictionary_catalog)?;
    if tx.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(StorageError::Invalid(
            "Imported snapshot failed its foreign-key check".into(),
        ));
    }
    let integrity: String = tx.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Err(StorageError::Invalid(format!(
            "Imported snapshot failed its integrity check: {integrity}"
        )));
    }
    for record in &snapshot.records {
        get(&tx, record.id)?;
        review_cards(&tx, record.id)?;
    }
    for record in &snapshot.grammar_records {
        get_grammar(&tx, record.id)?;
    }
    let record_ids: Vec<_> = snapshot.records.iter().map(|record| record.id).collect();
    let card_ids: Vec<_> = snapshot.cards.iter().map(|card| card.id).collect();
    review_progress_batch(&tx, &card_ids)?;
    selected_audio_batch(&tx, &record_ids)?;
    word_audio_assets(&tx, &record_ids, captured_at)?;
    for source in &snapshot.speech_sources {
        speech_asset(&tx, &source.semantic_key, captured_at)?;
    }
    for batch in &snapshot.batches {
        batch_status(&tx, &batch.operation)?;
    }
    review_settings(&tx)?;
    review_scope(&tx)?;
    speech_preferences(&tx)?;
    interface_preferences(&tx)?;
    conjugation_preferences(&tx)?;
    conjugation_block_order(&tx)?;
    sort_preference(&tx)?;
    grammar_sort_preference(&tx)?;
    read_dictionary_catalog(&tx)?;
    if let Some(learning) = &snapshot.sync_learning {
        crate::snapshot_sync::install(&tx, learning)?;
    }
    crate::sync::restored_replica(&tx)?;
    if snapshot.sync_learning.is_some() {
        let records = crate::sync_checkpoint::capture_sync_checkpoint(
            &tx,
            "00000000000000000000000000000000",
        )?;
        crate::sync_engine::seed_baselines(&tx, &records)?;
    }
    tx.commit()?;
    Ok(())
}

fn insert_records(
    connection: &Connection,
    snapshot: &LearningSnapshot,
) -> Result<(), StorageError> {
    for category in &snapshot.categories {
        connection.execute(
            "INSERT INTO learning_categories(id, name, name_key) VALUES (?1, ?2, ?3)",
            params![
                category.id,
                category.name,
                crate::categories::category_name_key(&category.name)
            ],
        )?;
    }
    let mut statement = connection.prepare(
        "INSERT INTO vocabulary(id,headword,snapshot,notes,example_fr,example_zh,example_source,
         example_sense,more_examples,revision,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
    )?;
    for record in &snapshot.records {
        statement.execute(params![
            record.id,
            record.headword.nfc().collect::<String>(),
            serde_json::to_string(&crate::vocabulary::StoredSnapshot {
                reference: record.reference.clone(),
                digest: record.digest.clone(),
                import_source: record.import_source.clone(),
            })?,
            record.notes,
            record.example_fr,
            record.example_zh,
            record
                .example_source
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?,
            record.example_sense,
            serde_json::to_string(&record.more_examples)?,
            record.revision,
            record.created_at,
            record.updated_at,
        ])?;
        crate::categories::save_record_categories(connection, record.id, &record.category_ids)?;
    }
    for record in &snapshot.grammar_records {
        connection.execute("INSERT INTO vocabulary(id, headword, notes, snapshot, record_kind, revision, created_at, updated_at) VALUES (?1, ?2, ?3, NULL, 'grammar', ?4, ?5, ?6)", params![record.id, record.title, record.body, record.revision, record.created_at, record.updated_at])?;
        crate::categories::save_record_categories(connection, record.id, &record.category_ids)?;
    }
    let mut statement = connection.prepare(
        "INSERT INTO save_operations(operation,request,outcome,record_id) VALUES(?1,?2,?3,?4)",
    )?;
    for saved in &snapshot.save_operations {
        statement.execute(params![
            saved.operation,
            serde_json::to_string(&saved.request)?,
            saved.outcome,
            saved.record_id,
        ])?;
    }
    for saved in &snapshot.grammar_save_operations {
        statement.execute(params![
            saved.operation,
            serde_json::to_string(&saved.request)?,
            saved.outcome,
            saved.record_id
        ])?;
    }
    let mut statement =
        connection.prepare("INSERT INTO deleted_grammar_operations(operation) VALUES (?1)")?;
    for operation in &snapshot.deleted_grammar_operations {
        statement.execute([operation])?;
    }
    Ok(())
}

fn insert_grammar_cards(
    connection: &Connection,
    snapshot: &LearningSnapshot,
) -> Result<(), StorageError> {
    for record in &snapshot.grammar_records {
        if let Some(card) = &record.card {
            connection.execute(
                "INSERT INTO grammar_cards(card_id, question, answer) VALUES (?1, ?2, ?3)",
                params![card.id, card.question, card.answer],
            )?;
        }
    }
    for usage in &snapshot.retained_review_usage {
        connection.execute("INSERT INTO retained_review_usage(learning_day, reviewed_at, new_cards, review_cards) VALUES (?1, ?2, ?3, ?4)", params![usage.learning_day, usage.reviewed_at, usage.new_cards, usage.review_cards])?;
    }
    Ok(())
}

fn insert_preferences(
    connection: &Connection,
    preferences: &SnapshotPreferences,
) -> Result<(), StorageError> {
    connection.execute(
        "UPDATE review_settings SET retention_percent=?1,new_limit=?2,review_limit=?3 WHERE id=1",
        params![
            preferences.review.retention_percent,
            preferences.review.new_limit,
            preferences.review.review_limit,
        ],
    )?;
    connection.execute(
        "INSERT INTO app_metadata(key,value) VALUES('new-cards-ignore-review-limit',?1)",
        [preferences.review.new_cards_ignore_review_limit.to_string()],
    )?;
    connection.execute(
        "INSERT INTO app_metadata(key,value) VALUES('review-auto-enroll',?1)",
        [preferences.auto_enroll.to_string()],
    )?;
    connection.execute(
        "INSERT INTO app_metadata(key,value) VALUES('review-scope',?1)",
        [serde_json::to_string(&preferences.review_scope)?],
    )?;
    set_speech_preferences(connection, &preferences.speech)?;
    set_interface_preferences(connection, &preferences.interface)?;
    connection.execute(
        "INSERT INTO app_metadata(key,value) VALUES('conjugation-preferences',?1)",
        [serde_json::to_string(&serde_json::json!({
            "mode": preferences.conjugation.mode
        }))?],
    )?;
    set_conjugation_block_order(connection, &preferences.conjugation.block_order)?;
    set_sort_preference(connection, &preferences.vocabulary_sort)?;
    set_grammar_sort_preference(connection, &preferences.grammar_sort)?;
    if preferences.undo_blocked {
        connection.execute(
            "INSERT INTO app_metadata(key, value) VALUES ('review-undo-blocked', 'true')",
            [],
        )?;
    }
    Ok(())
}

fn insert_review(connection: &Connection, snapshot: &LearningSnapshot) -> Result<(), StorageError> {
    let mut statement =
        connection.prepare("INSERT INTO review_cards(id,vocabulary_id,kind) VALUES(?1,?2,?3)")?;
    for card in &snapshot.cards {
        statement.execute(params![card.id, card.vocabulary_id, card.kind])?;
    }
    let mut statement = connection
        .prepare("INSERT INTO review_progress(card_id,revision,state) VALUES(?1,?2,?3)")?;
    for progress in &snapshot.progress {
        statement.execute(params![
            progress.card_id,
            progress.revision,
            serde_json::to_string(&progress.card)?,
        ])?;
    }
    let mut statement = connection.prepare(
        "INSERT INTO review_ratings(operation,card_id,request,before_state,result,reviewed_at,
         learning_day,quota,queue_before,undo_operation,undo_queue_rebuilt)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
    )?;
    // The validated sequence is submission order, including ratings with equal timestamps.
    for rating in &snapshot.ratings {
        statement.execute(params![
            rating.operation,
            rating.card_id,
            serde_json::to_string(&rating.request)?,
            serde_json::to_string(&rating.before_state)?,
            serde_json::to_string(&serde_json::to_value(&rating.result)?)?,
            rating.reviewed_at,
            rating.learning_day,
            rating.quota,
            rating
                .queue_before
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?,
            rating.undo_operation,
            rating.undo_queue_rebuilt,
        ])?;
    }
    if let Some(context) = &snapshot.queue.context {
        connection.execute(
            "INSERT INTO review_queue_state(id,learning_day,timezone) VALUES(1,?1,?2)",
            params![context.learning_day, context.timezone],
        )?;
    }
    let mut statement =
        connection.prepare("INSERT INTO review_queue_entries(card_id,position) VALUES(?1,?2)")?;
    for entry in &snapshot.queue.entries {
        statement.execute(params![entry.card_id, entry.position])?;
    }
    let mut statement =
        connection.prepare("INSERT INTO review_paused(vocabulary_id) VALUES(?1)")?;
    for id in &snapshot.paused_vocabulary_ids {
        statement.execute([id])?;
    }
    Ok(())
}

fn insert_speech_demands(
    connection: &Connection,
    snapshot: &LearningSnapshot,
) -> Result<(), StorageError> {
    let mut statement = connection.prepare(
        "INSERT INTO speech_assets(semantic_key,spec,context,retain) VALUES(?1,?2,?3,?4)",
    )?;
    for source in &snapshot.speech_sources {
        statement.execute(params![
            source.semantic_key,
            serde_json::to_string(&source.spec)?,
            source.context,
            source.retain,
        ])?;
    }
    let mut statement = connection
        .prepare("INSERT INTO speech_owners(semantic_key,vocabulary_id) VALUES(?1,?2)")?;
    for owner in &snapshot.speech_owners {
        statement.execute(params![owner.semantic_key, owner.vocabulary_id])?;
    }
    let mut statement = connection.prepare(
        "INSERT INTO speech_tasks(id,semantic_key,priority,state,attempts,wake_at,deadline_at,
         cancel_requested,refresh_requested,successor_requested,interactive_requested,
         execution_generation,demand_class,requested_at,error)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
    )?;
    for task in &snapshot.speech_tasks {
        statement.execute(params![
            task.id,
            task.semantic_key,
            task.priority,
            task.state,
            task.attempts,
            task.wake_at,
            task.deadline_at,
            task.cancel_requested,
            task.refresh_requested,
            task.successor_requested,
            task.interactive_requested,
            task.execution_generation,
            task.demand_class,
            task.requested_at,
            task.error,
        ])?;
    }
    Ok(())
}

fn insert_batches(
    connection: &Connection,
    snapshot: &LearningSnapshot,
) -> Result<(), StorageError> {
    let mut batch_statement = connection.prepare(
        "INSERT INTO review_batches(operation,request,voice,created_at,cancelled) VALUES(?1,?2,?3,?4,?5)",
    )?;
    let mut item_statement = connection.prepare(
        "INSERT INTO review_batch_items(operation,ordinal,vocabulary_id,semantic_key,created_cards,error)
         VALUES(?1,?2,?3,?4,?5,?6)",
    )?;
    for batch in &snapshot.batches {
        batch_statement.execute(params![
            batch.operation,
            serde_json::to_string(&batch.requested_vocabulary_ids)?,
            serde_json::to_string(&batch.voice)?,
            batch.created_at,
            batch.cancelled,
        ])?;
        for item in &batch.items {
            item_statement.execute(params![
                batch.operation,
                item.ordinal,
                item.vocabulary_id,
                item.semantic_key,
                item.created_cards,
                item.error,
            ])?;
        }
    }
    Ok(())
}

fn insert_audio_versions(
    connection: &Connection,
    snapshot: &LearningSnapshot,
    captured_at: i64,
) -> Result<(), StorageError> {
    let mut statement = connection.prepare(
        "INSERT INTO speech_versions(locator,semantic_key,content_hash,byte_length,generated_at,
         created_at,vocabulary_id,expected_revision,generation,sealed,execution_generation,
         physical_locator,context,verification,gc_state,expires_at,orphan_until,last_used)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?1,?12,'verified',?13,?14,?15,?16)",
    )?;
    for version in &snapshot.audio_versions {
        statement.execute(params![
            version.locator,
            version.semantic_key,
            version.content_hash,
            version.byte_length,
            version.generated_at,
            version.created_at,
            version.origin_vocabulary_id,
            version.expected_revision,
            version.generation,
            version.sealed,
            version.execution_generation,
            version.context,
            version.gc_state,
            version.expires_at,
            version.orphan_until,
            captured_at,
        ])?;
    }
    Ok(())
}

fn insert_audio_links(
    connection: &Connection,
    snapshot: &LearningSnapshot,
) -> Result<(), StorageError> {
    let mut statement = connection.prepare(
        "INSERT INTO word_audio_selections(vocabulary_id,current_version,previous_version,
         previous_until,revision,desired_generation,desired_key,current_generation)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
    )?;
    for selection in &snapshot.audio_selections {
        statement.execute(params![
            selection.vocabulary_id,
            selection.current_version,
            selection.previous_version,
            selection.previous_until,
            selection.revision,
            selection.desired_generation,
            selection.desired_key,
            selection.current_generation,
        ])?;
    }
    // Selection triggers require verified content; restore its original state before commit.
    let mut statement =
        connection.prepare("UPDATE speech_versions SET verification=?1 WHERE locator=?2")?;
    for version in &snapshot.audio_versions {
        statement.execute(params![version.verification, version.locator])?;
    }
    let mut statement = connection.prepare(
        "UPDATE speech_assets SET current_version=?1,pending_version=?2,
         content_hash=(SELECT content_hash FROM speech_versions WHERE locator=?1),
         generated_at=(SELECT generated_at FROM speech_versions WHERE locator=?1),
         expires_at=(SELECT expires_at FROM speech_versions WHERE locator=?1),
         pending_hash=(SELECT content_hash FROM speech_versions WHERE locator=?2),
         pending_generated_at=(SELECT generated_at FROM speech_versions WHERE locator=?2),
         pending_execution=(SELECT execution_generation FROM speech_versions WHERE locator=?2)
         WHERE semantic_key=?3",
    )?;
    for source in &snapshot.speech_sources {
        statement.execute(params![
            source.current_version,
            source.pending_version,
            source.semantic_key,
        ])?;
    }
    Ok(())
}

fn insert_audio_history(
    connection: &Connection,
    snapshot: &LearningSnapshot,
) -> Result<(), StorageError> {
    let mut statement = connection
        .prepare("INSERT INTO word_audio_imports(vocabulary_id,state,error) VALUES(?1,?2,?3)")?;
    for import in &snapshot.audio_imports {
        statement.execute(params![import.vocabulary_id, import.state, import.error])?;
    }
    let mut statement = connection
        .prepare("INSERT INTO legacy_speech(vocabulary_id,content_hash) VALUES(?1,?2)")?;
    for legacy in &snapshot.legacy_audio {
        statement.execute(params![legacy.vocabulary_id, legacy.content_hash])?;
    }
    let mut statement = connection.prepare(
        "INSERT INTO word_audio_operations(operation,vocabulary_id,semantic_key,generation,refresh)
         VALUES(?1,?2,?3,?4,?5)",
    )?;
    for operation in &snapshot.audio_operations {
        statement.execute(params![
            operation.operation,
            operation.vocabulary_id,
            operation.semantic_key,
            operation.generation,
            operation.refresh,
        ])?;
    }
    let mut statement = connection.prepare(
        "INSERT INTO word_audio_publications(locator,vocabulary_id,expected_revision,generation,
         execution_generation,error) VALUES(?1,?2,?3,?4,?5,?6)",
    )?;
    for publication in &snapshot.audio_publications {
        statement.execute(params![
            publication.locator,
            publication.vocabulary_id,
            publication.expected_revision,
            publication.generation,
            publication.execution_generation,
            publication.error,
        ])?;
    }
    let mut statement = connection.prepare(
        "INSERT INTO word_audio_repairs(vocabulary_id,failure_identity,semantic_key,generation,error)
         VALUES(?1,?2,?3,?4,?5)",
    )?;
    for repair in &snapshot.audio_repairs {
        statement.execute(params![
            repair.vocabulary_id,
            repair.failure_identity,
            repair.semantic_key,
            repair.generation,
            repair.error,
        ])?;
    }
    Ok(())
}
