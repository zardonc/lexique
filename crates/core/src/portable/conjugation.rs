use serde::{Deserialize, Serialize};
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConjugationMode {
    Verbal,
    Main,
    #[default]
    Ending,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConjugationPreferences {
    pub mode: ConjugationMode,
}

const DEFAULT_BLOCK_ORDER: [&str; 23] = [
    "P", "PC", "I", "F", "C", "S", "PQP", "J", "PA", "FA", "CP", "SP", "T", "SQP", "Y", "YP", "W",
    "WP", "G", "K", "KP", "GP", "GPP",
];

#[derive(Debug, Deserialize, Serialize)]
#[serde(try_from = "Vec<String>")]
pub struct ConjugationBlockOrder(Vec<String>);

impl Default for ConjugationBlockOrder {
    fn default() -> Self {
        Self(
            DEFAULT_BLOCK_ORDER
                .iter()
                .map(|code| (*code).into())
                .collect(),
        )
    }
}

impl TryFrom<Vec<String>> for ConjugationBlockOrder {
    type Error = String;

    fn try_from(order: Vec<String>) -> Result<Self, Self::Error> {
        if order.len() != DEFAULT_BLOCK_ORDER.len()
            || DEFAULT_BLOCK_ORDER
                .iter()
                .any(|code| order.iter().filter(|value| value.as_str() == *code).count() != 1)
        {
            return Err("Block order must contain all 23 tense blocks exactly once".into());
        }
        Ok(Self(order))
    }
}
