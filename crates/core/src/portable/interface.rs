use serde::{Deserialize, Serialize};
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceLocale {
    #[default]
    Zh,
    En,
    Fr,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceTheme {
    EInk,
    #[default]
    NeoInk,
    GrayEink,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InterfacePreferences {
    pub locale: InterfaceLocale,
    pub theme: InterfaceTheme,
}
