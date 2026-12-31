//! Real speech through a real model. Ignored by default because it downloads
//! 35 MB the first time: `cargo test -p kemcho-core -- --include-ignored`.
//! `jfk.wav` is from President Kennedy's 1961 inaugural address (public domain).

use std::path::Path;

use kemcho_core::transcribe::Options;
use kemcho_core::{Transcriber, models, wav};

#[test]
#[ignore = "downloads a speech model"]
fn transcribes_speech_with_word_times() {
    let model = models::find("tinyasr-en").unwrap();
    model.download(|_, _| {}).unwrap();
    assert!(model.is_installed() && model.verify().unwrap());
    let tiny = Transcriber::load(model).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/jfk.wav");

    let mut progress = Vec::new();
    let file = tiny
        .transcribe_wav(&path, &Options::default(), |done, _| progress.push(done))
        .unwrap();
    assert!(
        file.text.contains("what you can do for your country"),
        "{}",
        file.text
    );
    assert_eq!(file.language, "en");
    assert_eq!(file.words.len(), file.text.split_whitespace().count());
    assert!(file.words.is_sorted_by(|a, b| a.start <= b.start));
    assert!(file.words.iter().all(|w| w.start <= w.end && w.end <= 11.1));
    assert!(progress.is_sorted() && progress.last() == Some(&11.0));

    let samples = wav::read_16k_mono(&path).unwrap();
    let at_once = tiny.transcribe(&samples, &Options::default()).unwrap();
    assert_eq!(at_once.text, file.text);

    let silence = vec![0.0; 5 * kemcho_core::SAMPLE_RATE as usize];
    let nothing = tiny.transcribe(&silence, &Options::default()).unwrap();
    assert_eq!(nothing.text, "");
}
