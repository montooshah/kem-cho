//! Telegram's TinyASR: small models in pure Rust, fast enough for phones.

use std::borrow::Borrow;
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use tinyasr::{DEFAULT_BEAM, Models, Transcription};

use crate::models::Model;
use crate::transcribe::{Options, Word};

/// How strongly vocabulary is preferred. In tests with 8 medicine names, 3 never
/// wrote a listed name that wasn't said; 5 did so in 9 of 48 clips.
const VOCABULARY_SCORE: f32 = 3.0;

pub struct Tiny(Models);

impl Tiny {
    pub fn load(model: &Model, path: &Path) -> Result<Self> {
        let detector = model.companion().context("not a TinyASR model")?.file;
        let mut models = Models::load_file(path, path.with_file_name(detector))
            .map_err(|e| anyhow!("loading {}: {e}", path.display()))?;
        models.set_threads(threads());
        Ok(Self(models))
    }

    /// Transcribes audio handed over in pieces of any length.
    /// `progress` gets the seconds of audio finished so far.
    pub fn transcribe<S: Borrow<[f32]>>(
        &self,
        audio: impl Iterator<Item = Result<S>>,
        language: &str,
        opts: &Options,
        mut progress: impl FnMut(f32),
    ) -> Result<(String, Vec<Word>)> {
        let mut job =
            Transcription::new(&self.0, language, DEFAULT_BEAM).map_err(|e| anyhow!("{e}"))?;
        let vocabulary = opts.vocabulary.join(", ");
        if !vocabulary.trim().is_empty() {
            job.set_context(&[(&vocabulary, 1.0)], VOCABULARY_SCORE);
        }
        let mut text = String::new();
        let mut words = Vec::new();
        let mut take = |job: &mut Transcription| {
            for word in job.by_ref().flatten() {
                if !text.is_empty() && !word.join {
                    text.push(' ');
                }
                text.push_str(&word.text);
                words.push(Word {
                    text: word.text,
                    start: hundredths(word.start),
                    end: hundredths(word.end),
                });
            }
        };
        for piece in audio {
            job.push(piece?.borrow());
            take(&mut job);
            progress(job.position());
        }
        job.finish();
        take(&mut job);
        Ok((text, words))
    }
}

fn hundredths(seconds: f32) -> f64 {
    (f64::from(seconds) * 100.0).round() / 100.0
}

/// More threads than fast cores slow TinyASR down, and phones have only a few fast ones.
fn threads() -> usize {
    let most = if cfg!(any(target_os = "android", target_os = "ios")) {
        2
    } else {
        4
    };
    std::thread::available_parallelism().map_or(1, |n| n.get().min(most))
}
