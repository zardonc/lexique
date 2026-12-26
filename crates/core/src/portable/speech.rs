use super::LearningError as StorageError;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SpeechVoice {
    #[default]
    #[serde(alias = "siwis")]
    Female,
    #[serde(alias = "tom")]
    Male,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SpeechSpeed {
    Normal,
    Slow,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(try_from = "SavedSpeechPreferences")]
pub struct SpeechPreferences {
    pub voice: SpeechVoice,
    pub wpm: u16,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum SavedSpeechPreferences {
    Wpm {
        voice: SpeechVoice,
        wpm: u16,
    },
    Legacy {
        voice: SpeechVoice,
        speed: SpeechSpeed,
    },
}

impl Default for SpeechPreferences {
    fn default() -> Self {
        Self {
            voice: SpeechVoice::Female,
            wpm: 180,
        }
    }
}

impl SpeechPreferences {
    pub fn validate(&self) -> Result<(), StorageError> {
        if !(80..=240).contains(&self.wpm) || !self.wpm.is_multiple_of(20) {
            return Err(StorageError::Invalid(
                "Speech WPM must be 80–240 in steps of 20".into(),
            ));
        }
        Ok(())
    }
}

impl TryFrom<SavedSpeechPreferences> for SpeechPreferences {
    type Error = StorageError;

    fn try_from(saved: SavedSpeechPreferences) -> Result<Self, Self::Error> {
        let preferences = match saved {
            SavedSpeechPreferences::Wpm { voice, wpm } => Self { voice, wpm },
            SavedSpeechPreferences::Legacy { voice, speed } => Self {
                voice,
                wpm: match speed {
                    SpeechSpeed::Normal => 180,
                    SpeechSpeed::Slow => 100,
                },
            },
        };
        preferences.validate()?;
        Ok(preferences)
    }
}
