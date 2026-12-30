use super::LearningError as StorageError;
use super::SpeechVoice;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeechSpec {
    pub text: String,
    pub context: String,
    pub language: String,
    pub engine: String,
    pub model: String,
    pub preprocessing: String,
    pub voice: String,
    pub speed: u8,
    pub steps: u8,
    pub encoding: String,
    pub bitrate: u32,
}

impl SpeechSpec {
    pub fn word(text: &str, voice: SpeechVoice) -> Self {
        Self {
            text: text.nfc().collect(),
            context: "word".into(),
            language: "fr".into(),
            engine: "sherpa-onnx/2.0.1+ort/1.28.2".into(),
            model: concat!(
                "supertonic-3/int8/",
                "c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db/",
                "c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff/",
                "20cd86fa5c6effedfda0e7cffe5b0569ca401c440a0c3a1d72bf39286c0db3fd/",
                "e923d60f53f95eb1ce235f1dc33ec56d9c057823c96fa6f8acf98f32b0da6152/",
                "42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09/",
                "8402ca48e5189a8950138580b0fff64db6f072f24ac07cd54ba8b2fbb9883b30/",
                "67d5209b0ee8ce6c74105ffbe12fe6a7628aea3b4ba2fcb308a4a67938a93ce8"
            )
            .into(),
            preprocessing: "nfc/y-i-grec/v1".into(),
            voice: match voice {
                SpeechVoice::Female => "female",
                SpeechVoice::Male => "male",
            }
            .into(),
            speed: 1,
            steps: 8,
            encoding: "ogg-opus/opus-1.6.1+libopusenc-0.3".into(),
            bitrate: 48000,
        }
    }
    pub fn key(&self) -> Result<String, StorageError> {
        if self.text.trim().is_empty()
            || self.text.chars().count() > 200
            || self.text.chars().any(char::is_control)
        {
            return Err(StorageError::Invalid("Invalid synthesis text".into()));
        }
        Ok(content_hash(&serde_json::to_vec(self)?))
    }
}

pub fn content_hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
