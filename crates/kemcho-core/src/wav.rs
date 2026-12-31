use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::{SAMPLE_RATE, resample};

type Reader = hound::WavReader<BufReader<File>>;

fn open(path: &Path) -> Result<Reader> {
    let reader =
        hound::WavReader::open(path).with_context(|| format!("opening {}", path.display()))?;
    if reader.spec().channels == 0 || reader.spec().sample_rate == 0 {
        bail!("{} has no channels or sample rate", path.display());
    }
    Ok(reader)
}

/// Reads up to `frames` more frames as 16 kHz mono f32; fewer at the end.
fn read(reader: &mut Reader, frames: usize) -> Result<Vec<f32>> {
    let spec = reader.spec();
    let count = frames.saturating_mul(spec.channels as usize);
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .take(count)
            .collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = (1i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .take(count)
                .map(|s| s.map(|s| s as f32 / scale))
                .collect::<Result<_, _>>()?
        }
    };
    let mono = resample::to_mono(&interleaved, spec.channels as usize);
    Ok(resample::resample(&mono, spec.sample_rate, SAMPLE_RATE))
}

/// Reads a WAV file as 16 kHz mono f32.
pub fn read_16k_mono(path: &Path) -> Result<Vec<f32>> {
    read(&mut open(path)?, usize::MAX)
}

/// A WAV file as 16 kHz mono f32, one second at a time. Whole seconds keep
/// resampled pieces aligned with the original.
pub struct Seconds(Reader);

impl Seconds {
    pub fn open(path: &Path) -> Result<Self> {
        open(path).map(Self)
    }

    /// Length of the file in seconds.
    pub fn duration(&self) -> f32 {
        self.0.duration() as f32 / self.0.spec().sample_rate as f32
    }
}

impl Iterator for Seconds {
    type Item = Result<Vec<f32>>;

    fn next(&mut self) -> Option<Self::Item> {
        let second = self.0.spec().sample_rate as usize;
        match read(&mut self.0, second) {
            Ok(samples) if samples.is_empty() => None,
            result => Some(result),
        }
    }
}

pub fn write_16k_mono(path: &Path, samples: &[f32]) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for s in samples {
        writer.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)?;
    }
    writer.finalize()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_by_the_second_matches_reading_it_all() {
        let path = std::env::temp_dir().join(format!("kemcho-wav-{}.wav", std::process::id()));
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        for i in 0..44_100 * 5 / 2 {
            let s = ((i as f32 * 0.05).sin() * 9_000.0) as i16;
            writer.write_sample(s).unwrap();
            writer.write_sample(s).unwrap();
        }
        writer.finalize().unwrap();

        let whole = read_16k_mono(&path).unwrap();
        let seconds = Seconds::open(&path).unwrap();
        assert_eq!(seconds.duration(), 2.5);
        let pieces: Vec<Vec<f32>> = seconds.collect::<Result<_>>().unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(pieces.len(), 3);
        let joined = pieces.concat();
        assert_eq!(joined.len(), whole.len());
        assert!(joined.iter().zip(&whole).all(|(a, b)| (a - b).abs() < 0.02));
    }
}
