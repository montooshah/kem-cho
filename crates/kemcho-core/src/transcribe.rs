use std::path::Path;
use std::time::Instant;

use anyhow::Result;
use serde::Serialize;

use crate::models::{Engine, Model};
use crate::tiny::Tiny;
#[cfg(feature = "whisper")]
use crate::whisper::Whisper;
use crate::{languages, wav};

pub struct Options<'a> {
    /// A dictation language such as `hi-en`, or a code such as `gu` (Whisper also takes `auto`).
    pub language: &'a str,
    /// Names and terms the model should prefer.
    pub vocabulary: &'a [String],
    /// For Whisper; TinyASR picks its threads when it loads.
    pub threads: Option<i32>,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Self {
            language: "en",
            vocabulary: &[],
            threads: None,
        }
    }
}

/// A word and when it was said, in seconds from the start of the audio.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Transcript {
    pub text: String,
    /// Word times, from TinyASR only; empty with Whisper.
    pub words: Vec<Word>,
    /// The language the model was told to expect.
    pub language: String,
    pub elapsed_ms: u64,
}

enum Loaded {
    #[cfg(feature = "whisper")]
    Whisper(Whisper),
    TinyAsr(Box<Tiny>),
}

/// A loaded speech model. Loading takes a moment, so keep one around.
pub struct Transcriber {
    loaded: Loaded,
    pub model: &'static Model,
}

impl Transcriber {
    pub fn load(model: &'static Model) -> Result<Self> {
        Self::load_file(model, &model.path()?)
    }

    /// Loads `model`'s settings with weights from another file, for evaluation.
    /// TinyASR expects its speech detector next to that file.
    pub fn load_file(model: &'static Model, path: &Path) -> Result<Self> {
        let loaded = match model.engine {
            #[cfg(feature = "whisper")]
            Engine::Whisper => Loaded::Whisper(Whisper::load(model, path)?),
            #[cfg(not(feature = "whisper"))]
            Engine::Whisper => anyhow::bail!("{} needs a build with Whisper", model.label),
            Engine::TinyAsr => Loaded::TinyAsr(Box::new(Tiny::load(model, path)?)),
        };
        Ok(Self { loaded, model })
    }

    /// Transcribes 16 kHz mono audio.
    pub fn transcribe(&self, samples: &[f32], opts: &Options) -> Result<Transcript> {
        let started = Instant::now();
        let language = self.language(opts);
        let (text, words) = match &self.loaded {
            #[cfg(feature = "whisper")]
            Loaded::Whisper(w) => (w.transcribe(samples, language, opts)?, Vec::new()),
            Loaded::TinyAsr(t) => {
                t.transcribe(std::iter::once(Ok(samples)), language, opts, |_| {})?
            }
        };
        Ok(Transcript {
            text,
            words,
            language: language.into(),
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }

    /// Transcribes a WAV file of any length. TinyASR reads it a second at a
    /// time, so memory use stays level; Whisper needs the whole file at once.
    /// `progress(done, total)` is in seconds of audio.
    pub fn transcribe_wav(
        &self,
        path: &Path,
        opts: &Options,
        mut progress: impl FnMut(f32, f32),
    ) -> Result<Transcript> {
        let started = Instant::now();
        let reader = wav::Seconds::open(path)?;
        let total = reader.duration();
        let mut transcript = match &self.loaded {
            #[cfg(feature = "whisper")]
            Loaded::Whisper(_) => self.transcribe(&wav::read_16k_mono(path)?, opts)?,
            Loaded::TinyAsr(t) => {
                let language = self.language(opts);
                let (text, words) = t.transcribe(reader, language, opts, |done| {
                    progress(done.min(total), total)
                })?;
                Transcript {
                    text,
                    words,
                    language: language.into(),
                    elapsed_ms: 0,
                }
            }
        };
        progress(total, total);
        transcript.elapsed_ms = started.elapsed().as_millis() as u64;
        Ok(transcript)
    }

    /// The model's code for the wanted language, or its first language when it lacks that one.
    fn language<'a>(&self, opts: &Options<'a>) -> &'a str {
        let wanted = languages::find(opts.language).map_or(opts.language, |l| l.whisper);
        if self.model.supports(wanted) {
            wanted
        } else {
            self.model.languages[0]
        }
    }
}
