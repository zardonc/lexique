use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct GrammarExchangeIdentity {
    pub record_id: i64,
    pub exchange_id: String,
}
