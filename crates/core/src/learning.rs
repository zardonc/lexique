//! Host-independent review admission. Usage always belongs to its recorded learning day.
use crate::scheduling::{Card, Phase, learning_day_for, validate_learning_day};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSettings {
    pub retention_percent: u8,
    pub new_limit: u32,
    pub review_limit: u32,
    #[serde(default)]
    pub new_cards_ignore_review_limit: bool,
}

impl ReviewSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !(70..=99).contains(&self.retention_percent)
            || self.new_limit > 1_000_000
            || self.review_limit > 1_000_000
        {
            return Err("Invalid review settings".into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    pub learning_day: String,
    pub reviewed_at: i64,
    pub new_cards: u32,
    pub review_cards: u32,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UsageRequest {
    pub day: String,
    pub now: i64,
    pub settings: ReviewSettings,
    pub usage: Vec<Usage>,
    #[serde(default)]
    pub ratings: Vec<RatingUsage>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct DailyUsage {
    pub new_cards: u32,
    pub review_cards: u32,
    pub remaining_new: usize,
    pub remaining_review: usize,
}

pub fn remaining_limits(settings: &ReviewSettings, new: u32, review: u32) -> (usize, usize) {
    let remaining_review = settings.review_limit.saturating_sub(review);
    (
        settings.new_limit.saturating_sub(new) as usize,
        if settings.new_cards_ignore_review_limit {
            remaining_review
        } else {
            remaining_review.saturating_sub(new)
        } as usize,
    )
}

pub fn daily_usage(
    day: &str,
    now: i64,
    settings: &ReviewSettings,
    usage: &[Usage],
) -> Result<DailyUsage, String> {
    validate_learning_day(day)?;
    learning_day_for(now, "UTC")?;
    settings.validate()?;
    let (mut new, mut review) = (0_u32, 0_u32);
    for item in usage {
        validate_learning_day(&item.learning_day)?;
        learning_day_for(item.reviewed_at, "UTC")?;
        if item.learning_day == day && item.reviewed_at <= now {
            new = new.saturating_add(item.new_cards);
            review = review.saturating_add(item.review_cards);
        }
    }
    let (remaining_new, remaining_review) = remaining_limits(settings, new, review);
    Ok(DailyUsage {
        new_cards: new,
        review_cards: review,
        remaining_new,
        remaining_review,
    })
}

pub fn usage_json(input: &str) -> String {
    let result = serde_json::from_str::<UsageRequest>(input)
        .map_err(|e| e.to_string())
        .and_then(|r| effective_usage(&r.day, r.now, &r.settings, &r.ratings, &r.usage));
    serde_json::to_string(&result).expect("usage is finite")
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RatingUsage {
    pub learning_day: String,
    pub reviewed_at: i64,
    pub quota: String,
    pub before_state: Card,
    pub timezone: String,
    pub active: bool,
    pub undone: bool,
}
pub fn effective_usage(
    day: &str,
    now: i64,
    settings: &ReviewSettings,
    ratings: &[RatingUsage],
    retained: &[Usage],
) -> Result<DailyUsage, String> {
    let mut usage = Vec::new();
    for rating in ratings {
        crate::scheduling::validate_card(&rating.before_state)?;
        validate_learning_day(&rating.learning_day)?;
        if learning_day_for(rating.reviewed_at, &rating.timezone)? != rating.learning_day {
            return Err("Invalid original rating learning day".into());
        }
        if rating.active && !rating.undone {
            let (new_cards, review_cards) = rating_usage(
                &rating.quota,
                &rating.before_state,
                &rating.timezone,
                &rating.learning_day,
            )?;
            usage.push(Usage {
                learning_day: rating.learning_day.clone(),
                reviewed_at: rating.reviewed_at,
                new_cards,
                review_cards,
            });
        }
    }
    usage.extend(retained.iter().map(|u| Usage {
        learning_day: u.learning_day.clone(),
        reviewed_at: u.reviewed_at,
        new_cards: u.new_cards,
        review_cards: u.review_cards,
    }));
    daily_usage(day, now, settings, &usage)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QueueClass {
    New,
    Intraday,
    Interday,
    Review,
}

pub fn queue_class(card: &Card, day: &str, timezone: &str) -> Result<QueueClass, String> {
    match card.phase {
        Phase::New => Ok(QueueClass::New),
        Phase::Review => Ok(QueueClass::Review),
        _ => {
            let last = card
                .last_review_at
                .ok_or("Learning card has no review time")?;
            Ok(if learning_day_for(last, timezone)? == day {
                QueueClass::Intraday
            } else {
                QueueClass::Interday
            })
        }
    }
}

pub fn rating_usage(
    quota: &str,
    before: &Card,
    timezone: &str,
    day: &str,
) -> Result<(u32, u32), String> {
    if quota == "new" {
        return Ok((1, 0));
    }
    if !matches!(quota, "review" | "none") {
        return Err("Invalid rating quota".into());
    }
    Ok((
        0,
        u32::from(matches!(
            queue_class(before, day, timezone)?,
            QueueClass::Interday | QueueClass::Review
        )),
    ))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReviewScope {
    All {},
    Vocabulary {
        category_ids: Vec<i64>,
        include_uncategorized: bool,
    },
    NeedsSelection {},
}
impl Default for ReviewScope {
    fn default() -> Self {
        Self::All {}
    }
}
impl ReviewScope {
    pub fn validate(&self) -> Result<(), String> {
        if let Self::Vocabulary {
            category_ids,
            include_uncategorized,
        } = self
        {
            let mut unique = std::collections::HashSet::new();
            if category_ids
                .iter()
                .any(|id| *id <= 0 || *id > 9_007_199_254_740_991 || !unique.insert(id))
            {
                return Err("Invalid or duplicate category identity".into());
            }
            if category_ids.is_empty() && !include_uncategorized {
                return Err("Review scope has no selected condition".into());
            }
        }
        Ok(())
    }
    pub fn contains(&self, kind: &str, categories: &[i64]) -> bool {
        match self {
            Self::All {} => true,
            Self::NeedsSelection {} => false,
            Self::Vocabulary {
                category_ids,
                include_uncategorized,
            } => {
                matches!(kind, "recognition" | "listening")
                    && ((*include_uncategorized && categories.is_empty())
                        || categories.iter().any(|id| category_ids.contains(id)))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueCard {
    pub id: i64,
    pub vocabulary_id: i64,
    pub kind: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RatingRequest {
    pub operation: String,
    pub card_id: i64,
    pub expected_revision: i64,
    pub rating: crate::scheduling::Rating,
    pub now: i64,
    pub timezone: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Selection {
    pub order: Vec<i64>,
    pub quota_blocked: bool,
}

pub(crate) fn review_card_order(
    id: i64,
    card: &Card,
    timezone: &str,
) -> Result<(String, u64, i64), String> {
    let due = card.due_at.ok_or("Review card has no due time")?;
    let day = learning_day_for(due, timezone)?;
    let mut hash = 14695981039346656037_u64;
    for byte in day.bytes().chain(id.to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(1099511628211);
    }
    Ok((day, hash, id))
}

pub fn select_candidates<'a>(
    candidates: impl IntoIterator<Item = (i64, &'a Card)>,
    day: &str,
    timezone: &str,
    settings: &ReviewSettings,
    remaining_new: usize,
    remaining_review: usize,
) -> Result<Selection, String> {
    let (mut new, mut old, mut interday, mut intraday) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (id, card) in candidates {
        match queue_class(card, day, timezone)? {
            QueueClass::New => new.push(id),
            QueueClass::Intraday => intraday.push(id),
            QueueClass::Interday => interday.push(id),
            QueueClass::Review => {
                old.push(review_card_order(id, card, timezone)?);
            }
        }
    }
    new.sort_unstable();
    old.sort_unstable();
    interday.sort_unstable();
    intraday.sort_unstable();
    let counts = admitted_counts(
        [new.len(), old.len(), interday.len(), intraday.len()],
        settings,
        remaining_new,
        remaining_review,
    );
    let quota_blocked =
        counts.iter().sum::<usize>() < new.len() + old.len() + interday.len() + intraday.len();
    let old: Vec<_> = old.into_iter().map(|(_, _, id)| id).collect();
    let groups = [new, old, interday, intraday];
    let order = selection_positions(counts, 0, usize::MAX)
        .into_iter()
        .map(|(group, index)| groups[group][index])
        .collect();
    Ok(Selection {
        order,
        quota_blocked,
    })
}

pub(crate) fn admitted_counts(
    counts: [usize; 4],
    settings: &ReviewSettings,
    new: usize,
    review: usize,
) -> [usize; 4] {
    let interday = counts[2].min(review);
    let old = counts[1].min(review.saturating_sub(interday));
    let new = counts[0].min(if settings.new_cards_ignore_review_limit {
        new
    } else {
        new.min(review.saturating_sub(interday + old))
    });
    [new, old, interday, counts[3]]
}

pub(crate) fn selection_positions(
    counts: [usize; 4],
    offset: usize,
    limit: usize,
) -> Vec<(usize, usize)> {
    let (mut ni, mut oi, mut position) = (0, 0, 0);
    let mut result = Vec::new();
    while ni < counts[0] || oi < counts[1] {
        let item = if ni < counts[0]
            && (oi == counts[1]
                || (2 * ni + 1) as u128 * counts[1] as u128
                    <= (2 * oi + 1) as u128 * counts[0] as u128)
        {
            let item = (0, ni);
            ni += 1;
            item
        } else {
            let item = (1, oi);
            oi += 1;
            item
        };
        if position >= offset {
            result.push(item);
            if result.len() == limit {
                return result;
            }
        }
        position += 1;
    }
    for (group, count) in counts.iter().enumerate().skip(2) {
        for index in 0..*count {
            if position >= offset {
                result.push((group, index));
                if result.len() == limit {
                    return result;
                }
            }
            position += 1;
        }
    }
    result
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub id: i64,
    pub vocabulary_id: i64,
    pub kind: String,
    pub category_ids: Vec<i64>,
    pub paused: bool,
    pub locked: bool,
    pub card: Card,
}
pub fn candidate_included(
    scope: &ReviewScope,
    kind: &str,
    categories: &[i64],
    paused: bool,
    locked: bool,
) -> bool {
    !paused && !locked && scope.contains(kind, categories)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueRequest {
    pub now: i64,
    pub timezone: String,
    pub scope: ReviewScope,
    pub settings: ReviewSettings,
    pub usage: Vec<Usage>,
    pub candidates: Vec<Candidate>,
    #[serde(default)]
    pub ratings: Vec<RatingUsage>,
}
pub fn queue(request: QueueRequest) -> Result<Selection, String> {
    request.scope.validate()?;
    let day = learning_day_for(request.now, &request.timezone)?;
    let usage = effective_usage(
        &day,
        request.now,
        &request.settings,
        &request.ratings,
        &request.usage,
    )?;
    let mut ids = std::collections::HashSet::new();
    for candidate in &request.candidates {
        if candidate.id <= 0
            || candidate.vocabulary_id <= 0
            || !ids.insert(candidate.id)
            || !matches!(
                candidate.kind.as_str(),
                "recognition" | "listening" | "grammar"
            )
        {
            return Err("Invalid or duplicate candidate identity".into());
        }
        crate::scheduling::validate_card(&candidate.card)?;
    }
    select_candidates(
        request
            .candidates
            .iter()
            .filter(|c| {
                c.card.due_at.is_none_or(|due| due <= request.now)
                    && candidate_included(
                        &request.scope,
                        &c.kind,
                        &c.category_ids,
                        c.paused,
                        c.locked,
                    )
            })
            .map(|c| (c.id, &c.card)),
        &day,
        &request.timezone,
        &request.settings,
        usage.remaining_new,
        usage.remaining_review,
    )
}
pub fn queue_json(input: &str) -> String {
    let result = serde_json::from_str::<QueueRequest>(input)
        .map_err(|e| e.to_string())
        .and_then(queue);
    serde_json::to_string(&result).expect("queue is finite")
}

pub struct Eligibility<'a> {
    pub in_scope: bool,
    pub paused: bool,
    pub locked: bool,
    pub card: &'a Card,
    pub now: i64,
    pub timezone: &'a str,
    pub latest: Option<i64>,
    pub settings: &'a ReviewSettings,
    pub used_new: u32,
    pub used_review: u32,
}
pub fn eligibility(input: Eligibility<'_>) -> Result<(Option<String>, Option<i64>), String> {
    if !input.in_scope {
        return Ok((Some("scope".into()), None));
    }
    if input.locked {
        return Ok((Some("sync_conflict".into()), None));
    }
    if input.paused {
        return Ok((Some("paused".into()), None));
    }
    let day = learning_day_for(input.now, input.timezone)?;
    let timing = time_eligibility(input.card, input.now, input.latest);
    if timing.0.is_some() {
        return Ok(timing);
    }
    let (new, review) = remaining_limits(input.settings, input.used_new, input.used_review);
    let blocked = match queue_class(input.card, &day, input.timezone)? {
        QueueClass::New => {
            new == 0 || (!input.settings.new_cards_ignore_review_limit && review == 0)
        }
        QueueClass::Interday | QueueClass::Review => review == 0,
        QueueClass::Intraday => false,
    };
    Ok(if blocked {
        (
            Some("quota".into()),
            Some(crate::scheduling::next_learning_day_at(
                input.now,
                input.timezone,
            )?),
        )
    } else {
        (None, None)
    })
}

pub fn time_eligibility(
    card: &Card,
    now: i64,
    latest: Option<i64>,
) -> (Option<String>, Option<i64>) {
    if latest.is_some_and(|time| now < time) {
        (Some("clock".into()), latest)
    } else if card.due_at.is_some_and(|time| now < time) {
        (Some("due".into()), card.due_at)
    } else {
        (None, None)
    }
}
