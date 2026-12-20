//! Bounded host plans. The host batches facts and sorts opaque keys; Rust owns admission and ordering.
use crate::{learning::*, scheduling::*};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    Context {
        now: i64,
        timezone: String,
    },
    Clock {
        ms: i64,
        counter: i64,
        now: i64,
    },
    Eligibility {
        candidate: Candidate,
        scope: ReviewScope,
        now: i64,
        timezone: String,
        latest: Option<i64>,
        settings: ReviewSettings,
        used_new: u32,
        used_review: u32,
        deferred: bool,
    },
    Candidates {
        candidates: Vec<Candidate>,
        scope: ReviewScope,
        now: i64,
        timezone: String,
        latest: Option<i64>,
        deferred_ids: Vec<i64>,
    },
    Window {
        counts: [usize; 4],
        settings: ReviewSettings,
        used_new: u32,
        used_review: u32,
        offset: usize,
        limit: usize,
        now: i64,
        timezone: String,
        scope: ReviewScope,
        blocked: Vec<Blocked>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Blocked {
    reason: String,
    count: usize,
    available_at: Option<i64>,
}

pub(crate) fn execute(request: Request) -> Result<Value, String> {
    match request {
        Request::Context { now, timezone } => {
            Ok(json!({ "learning_day": learning_day_for(now, &timezone)?,
            "next_day_at": next_learning_day_at(now, &timezone)? }))
        }
        Request::Clock { ms, counter, now } => {
            if ms < 0 || counter < 0 || now < 0 {
                return Err("Invalid scheduling clock".into());
            }
            let (ms, counter) = lexique_sync::merge::next_scheduling_clock(ms, counter, now)?;
            Ok(json!({ "hlc_ms": ms.to_string(), "hlc_counter": counter.to_string() }))
        }
        Request::Eligibility {
            candidate,
            scope,
            now,
            timezone,
            latest,
            settings,
            used_new,
            used_review,
            deferred,
        } => {
            scope.validate()?;
            settings.validate()?;
            validate_candidate(&candidate)?;
            let day = learning_day_for(now, &timezone)?;
            let (mut reason, mut available_at) = eligibility(Eligibility {
                in_scope: scope.contains(&candidate.kind, &candidate.category_ids),
                paused: candidate.paused,
                locked: candidate.locked,
                card: &candidate.card,
                now,
                timezone: &timezone,
                latest,
                settings: &settings,
                used_new,
                used_review,
            })?;
            if reason.is_none() && deferred {
                reason = Some("deferred".into());
                available_at = None;
            }
            let quota = if candidate.card.phase == Phase::New {
                "new"
            } else {
                "review"
            };
            let (new_cards, review_cards) = rating_usage(quota, &candidate.card, &timezone, &day)?;
            Ok(
                json!({ "reason": reason, "available_at": available_at, "learning_day": day,
                "quota": quota, "new_cards": new_cards, "review_cards": review_cards }),
            )
        }
        Request::Candidates {
            candidates,
            scope,
            now,
            timezone,
            latest,
            deferred_ids,
        } => {
            scope.validate()?;
            let day = learning_day_for(now, &timezone)?;
            let mut ids = std::collections::HashSet::new();
            let mut output = Vec::new();
            for candidate in candidates {
                validate_candidate(&candidate)?;
                if !ids.insert(candidate.id) {
                    return Err("Duplicate candidate identity".into());
                }
                let (reason, available_at) =
                    if !scope.contains(&candidate.kind, &candidate.category_ids) {
                        (Some("scope".into()), None)
                    } else if candidate.locked {
                        (Some("sync_conflict".into()), None)
                    } else if candidate.paused {
                        (Some("paused".into()), None)
                    } else if deferred_ids.contains(&candidate.id) {
                        (Some("deferred".into()), None)
                    } else {
                        time_eligibility(&candidate.card, now, latest)
                    };
                let rank = if reason.is_none() {
                    let class = queue_class(&candidate.card, &day, &timezone)?;
                    let group = match class {
                        QueueClass::New => 0,
                        QueueClass::Review => 1,
                        QueueClass::Interday => 2,
                        QueueClass::Intraday => 3,
                    };
                    let key = if class == QueueClass::Review {
                        let due = learning_day_for(candidate.card.due_at.unwrap(), &timezone)?;
                        let mut hash = 14695981039346656037_u64;
                        for byte in due.bytes().chain(candidate.id.to_le_bytes()) {
                            hash = (hash ^ u64::from(byte)).wrapping_mul(1099511628211);
                        }
                        format!("{due}:{hash:020}:{:016}", candidate.id)
                    } else {
                        format!("{:016}", candidate.id)
                    };
                    Some(json!({ "group": group, "key": key }))
                } else {
                    None
                };
                output.push(json!({ "id": candidate.id, "rank": rank, "reason": reason, "available_at": available_at }));
            }
            Ok(json!(output))
        }
        Request::Window {
            counts,
            settings,
            used_new,
            used_review,
            offset,
            limit,
            now,
            timezone,
            scope,
            blocked,
        } => {
            settings.validate()?;
            scope.validate()?;
            learning_day_for(now, &timezone)?;
            if limit == 0
                || limit > 4
                || counts.iter().any(|count| *count > 1_000_000)
                || offset > 4_000_000
            {
                return Err("Invalid queue window bounds".into());
            }
            let (new, review) = remaining_limits(&settings, used_new, used_review);
            let admitted = admitted_counts(counts, &settings, new, review);
            let total = admitted.iter().sum::<usize>();
            let quota = total < counts.iter().sum::<usize>();
            let blocked_at = |reason: &str| {
                blocked
                    .iter()
                    .find(|row| row.reason == reason && row.count > 0)
            };
            let reason = if total > 0 {
                None
            } else if matches!(scope, ReviewScope::NeedsSelection {}) {
                Some("needs_selection")
            } else if quota {
                Some("quota")
            } else if blocked_at("clock").is_some() {
                Some("clock")
            } else if blocked_at("due").is_some() {
                Some("due")
            } else if blocked_at("paused").is_some() {
                Some("paused")
            } else if blocked_at("deferred").is_some() || blocked_at("sync_conflict").is_some() {
                Some("deferred")
            } else if blocked_at("scope").is_some() {
                Some("empty_scope")
            } else {
                None
            };
            let available_at = if reason == Some("quota") {
                Some(next_learning_day_at(now, &timezone)?)
            } else {
                reason.and_then(blocked_at).and_then(|row| row.available_at)
            };
            Ok(
                json!({ "positions": selection_positions(admitted, offset, limit), "admitted_count": total,
                "quota_blocked": quota, "reason": reason, "available_at": available_at }),
            )
        }
    }
}

fn validate_candidate(candidate: &Candidate) -> Result<(), String> {
    if candidate.id <= 0
        || candidate.vocabulary_id <= 0
        || !matches!(
            candidate.kind.as_str(),
            "recognition" | "listening" | "grammar"
        )
    {
        return Err("Invalid candidate identity".into());
    }
    validate_card(&candidate.card)
}
