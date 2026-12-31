//! Kem Cho's engine: microphone capture, local transcription,
//! transcript clean-up, settings and history. Nothing here talks to the
//! network except the explicit model download.
//!
//! Without the default `whisper` and `sound` features it builds with TinyASR
//! alone: no C++ compiler, no sound library, no microphone.

pub mod agent;
#[cfg(feature = "sound")]
pub mod audio;
pub mod history;
pub mod intent;
pub mod languages;
pub mod models;
pub mod paths;
pub mod postprocess;
pub mod resample;
pub mod settings;
mod tiny;
pub mod transcribe;
#[cfg(feature = "sound")]
pub mod tts;
pub mod vad;
pub mod wav;
#[cfg(feature = "whisper")]
mod whisper;

pub use transcribe::Transcriber;

/// The input rate of every speech model.
pub const SAMPLE_RATE: u32 = 16_000;
