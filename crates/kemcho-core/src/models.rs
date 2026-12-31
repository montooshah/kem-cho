use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use flate2::read::GzDecoder;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::paths;

/// The program that runs a model.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Whisper,
    TinyAsr,
}

/// A download that is stored uncompressed: its size and hash on disk.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Unpacked {
    pub size_bytes: u64,
    pub sha256: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Model {
    pub id: &'static str,
    pub label: &'static str,
    pub engine: Engine,
    /// The file's name on this device.
    pub file: &'static str,
    /// Size and hash of the download.
    pub size_bytes: u64,
    pub sha256: &'static str,
    /// Set when the download is `file` gzipped, with `.gz` after its name.
    pub unpacked: Option<Unpacked>,
    /// Languages the model can transcribe; empty means any Whisper language.
    pub languages: &'static [&'static str],
    pub description: &'static str,
    /// Download location without the file name.
    pub source: &'static str,
    /// Fine-tunes trained without timestamp tokens decode badly with them.
    pub no_timestamps: bool,
}

const WHISPER_CPP: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
/// IIT Madras Speech Lab fine-tunes (Apache 2.0), converted to GGML by Ukta.
/// Oriserve's Hinglish fine-tune of Large v3 Turbo (Apache 2.0), converted by Marquestra.
const HINGLISH: &str =
    "https://huggingface.co/Marquestra/Whisper-Hindi2Hinglish-Apex-GGML/resolve/main";
/// Telegram's TinyASR (Apache 2.0), at the commit vendored in `vendor/tinyasr`.
const TINYASR: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models";
const INDIC_WHISPER: &str = "https://huggingface.co/ukta-app/indic-whisper-ggml/resolve/main";

/// Pinned models; every download is checked against its SHA-256.
pub const CATALOG: &[Model] = &[
    Model {
        id: "base.en",
        label: "Whisper Base (English)",
        engine: Engine::Whisper,
        file: "ggml-base.en.bin",
        size_bytes: 147_964_211,
        sha256: "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002",
        unpacked: None,
        languages: &["en"],
        description: "Recommended. Fast and accurate for English.",
        source: WHISPER_CPP,
        no_timestamps: false,
    },
    Model {
        id: "tiny.en",
        label: "Whisper Tiny (English)",
        engine: Engine::Whisper,
        file: "ggml-tiny.en.bin",
        size_bytes: 77_704_715,
        sha256: "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f",
        unpacked: None,
        languages: &["en"],
        description: "Smallest and fastest; less accurate.",
        source: WHISPER_CPP,
        no_timestamps: false,
    },
    Model {
        id: "small.en",
        label: "Whisper Small (English)",
        engine: Engine::Whisper,
        file: "ggml-small.en.bin",
        size_bytes: 487_614_201,
        sha256: "c6138d6d58ecc8322097e0f987c32f1be8bb0a18532a3f88f734d1bbf9c41e5d",
        unpacked: None,
        languages: &["en"],
        description: "More accurate English; slower on CPU.",
        source: WHISPER_CPP,
        no_timestamps: false,
    },
    Model {
        id: "small",
        label: "Whisper Small (multilingual)",
        engine: Engine::Whisper,
        file: "ggml-small.bin",
        size_bytes: 487_601_967,
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        unpacked: None,
        languages: &[],
        description: "99 languages including Gujarati and Hindi.",
        source: WHISPER_CPP,
        no_timestamps: false,
    },
    Model {
        id: "large-v3-turbo-q5_0",
        label: "Whisper Large v3 Turbo (multilingual, quantized)",
        engine: Engine::Whisper,
        file: "ggml-large-v3-turbo-q5_0.bin",
        size_bytes: 574_041_195,
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        unpacked: None,
        languages: &[],
        description: "Best multilingual quality; needs a fast machine.",
        source: WHISPER_CPP,
        no_timestamps: false,
    },
    Model {
        id: "hi-small",
        label: "Whisper Small Hindi (IIT Madras)",
        engine: Engine::Whisper,
        file: "ggml-hi-small.bin",
        size_bytes: 190_085_487,
        sha256: "6813fed7ffa6c3fa14490c1f1788d2d8b6e3b7badf59a2f75fb4c5c21cf00f3f",
        unpacked: None,
        languages: &["hi"],
        description: "Recommended for Hindi. Fine-tuned on Indian speech; Hindi only.",
        source: INDIC_WHISPER,
        no_timestamps: true,
    },
    Model {
        id: "gu-small",
        label: "Whisper Small Gujarati (IIT Madras)",
        engine: Engine::Whisper,
        file: "ggml-gu-small.bin",
        size_bytes: 190_085_487,
        sha256: "e756347b8fb573b88a5625ad98dac9075746549fdf407260d321d077a73b094a",
        unpacked: None,
        languages: &["gu"],
        description: "Recommended for Gujarati. Fine-tuned on Indian speech; Gujarati only.",
        source: INDIC_WHISPER,
        no_timestamps: true,
    },
    Model {
        id: "hinglish",
        label: "Whisper Hinglish (Oriserve Apex)",
        engine: Engine::Whisper,
        file: "ggml-apex-hinglish-q5_0.bin",
        size_bytes: 574_041_195,
        sha256: "9d877151b15cec1feb9110cfbc0a3162cf377bcc0ab1935174226f461cf60f13",
        unpacked: None,
        languages: &["hi"],
        description: "Recommended for Hindi + English. Writes Hindi in Roman letters and keeps English words in English.",
        source: HINGLISH,
        no_timestamps: false,
    },
    Model {
        id: "tinyasr-en",
        label: "TinyASR English",
        engine: Engine::TinyAsr,
        file: "en-ru-uk.tzf",
        size_bytes: 33_400_935,
        sha256: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
        unpacked: Some(Unpacked {
            size_bytes: 38_257_705,
            sha256: "78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69",
        }),
        languages: &["en", "ru", "uk"],
        description: "Small and very fast, good for phones and older computers.",
        source: TINYASR,
        no_timestamps: false,
    },
    Model {
        id: "tinyasr-hi",
        label: "TinyASR Hindi",
        engine: Engine::TinyAsr,
        file: "hi-mr-ur.tzf",
        size_bytes: 31_845_599,
        sha256: "5f537351717b1770462a9d5b5c073e02a8f861b7610afcf517f7b7127cff3840",
        unpacked: Some(Unpacked {
            size_bytes: 42_916_681,
            sha256: "8b936c34c4aa1857425c016e5e304db87419129d3509835fd539ade5ddd4a133",
        }),
        languages: &["hi", "mr", "ur"],
        description: "Small and very fast. Writes Hindi in Devanagari.",
        source: TINYASR,
        no_timestamps: false,
    },
    Model {
        id: "tinyasr-gu",
        label: "TinyASR Gujarati",
        engine: Engine::TinyAsr,
        file: "gu-bn-pa-si-or-as.tzf",
        size_bytes: 38_290_793,
        sha256: "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d",
        unpacked: Some(Unpacked {
            size_bytes: 42_788_832,
            sha256: "51e11a0bd0b8f4d5ca1f5fd30211fb9f5f06e9de6a19a7a14af079e7c96bbab1",
        }),
        languages: &["gu", "bn", "pa", "si", "or", "as"],
        description: "Small and very fast. Writes Gujarati script.",
        source: TINYASR,
        no_timestamps: false,
    },
];

/// The speech detector every TinyASR model needs, downloaded along with the first one.
const TINYASR_VAD: Model = Model {
    id: "silero-vad",
    label: "Silero VAD",
    engine: Engine::TinyAsr,
    file: "silero_vad.onnx",
    size_bytes: 1_936_861,
    sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    unpacked: Some(Unpacked {
        size_bytes: 2_204_103,
        sha256: "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31",
    }),
    languages: &[],
    description: "",
    source: TINYASR,
    no_timestamps: false,
};

pub const DEFAULT_MODEL: &str = "base.en";

pub fn find(id: &str) -> Result<&'static Model> {
    CATALOG
        .iter()
        .find(|m| m.id == id)
        .with_context(|| format!("unknown model `{id}`"))
}

impl Model {
    pub fn url(&self) -> String {
        let gz = if self.unpacked.is_some() { ".gz" } else { "" };
        format!("{}/{}{gz}", self.source, self.file)
    }

    pub fn supports(&self, language: &str) -> bool {
        self.languages.is_empty() || self.languages.contains(&language)
    }

    pub fn path(&self) -> Result<PathBuf> {
        Ok(paths::models_dir()?.join(self.file))
    }

    /// The second file this model needs, if any.
    pub(crate) fn companion(&self) -> Option<&'static Model> {
        (self.engine == Engine::TinyAsr && self.id != TINYASR_VAD.id).then_some(&TINYASR_VAD)
    }

    /// Size and hash of the file on disk.
    fn on_disk(&self) -> Unpacked {
        self.unpacked.unwrap_or(Unpacked {
            size_bytes: self.size_bytes,
            sha256: self.sha256,
        })
    }

    /// Installed means present with the catalog's size. The hash is checked on download.
    pub fn is_installed(&self) -> bool {
        self.has_file() && self.companion().is_none_or(Model::has_file)
    }

    fn has_file(&self) -> bool {
        self.path()
            .ok()
            .and_then(|p| std::fs::metadata(p).ok())
            .is_some_and(|m| m.len() == self.on_disk().size_bytes)
    }

    /// Downloads into a temporary file, verifies the SHA-256, then renames it into place.
    /// `progress(downloaded, total)` is called as bytes arrive.
    pub fn download(&self, mut progress: impl FnMut(u64, u64)) -> Result<PathBuf> {
        if let Some(companion) = self.companion()
            && !companion.has_file()
        {
            companion.fetch(&mut |_, _| {})?;
        }
        if self.has_file() {
            progress(self.size_bytes, self.size_bytes);
            return self.path();
        }
        self.fetch(&mut progress)
    }

    fn fetch(&self, progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf> {
        let response = ureq::get(&self.url())
            .call()
            .with_context(|| format!("downloading {}", self.url()))?;
        let total = response.body().content_length().unwrap_or(self.size_bytes);
        let dest = self.path()?;
        self.store(response.into_body().into_reader(), &dest, |done| {
            progress(done, total)
        })?;
        Ok(dest)
    }

    /// Writes a download to `dest`, unpacked, once its hash is right.
    fn store(&self, download: impl Read, dest: &Path, progress: impl FnMut(u64)) -> Result<()> {
        let partial = dest.with_extension("partial");
        let mut out = File::create(&partial)?;
        let mut download = Hashed {
            inner: download,
            hasher: Sha256::new(),
            done: 0,
            progress,
        };
        let unpacked = match self.unpacked {
            // One byte over the expected size is enough to notice a wrong file.
            Some(u) => io::copy(
                &mut GzDecoder::new(&mut download).take(u.size_bytes + 1),
                &mut out,
            )
            .map(|_| ()),
            None => Ok(()),
        };
        // The rest of the download: all of it when it isn't packed.
        if self.unpacked.is_some() {
            io::copy(&mut download, &mut io::sink())?;
        } else {
            io::copy(&mut download, &mut out)?;
        }
        out.sync_all()?;
        let written = out.metadata()?.len();
        drop(out);
        let digest = hex(&download.hasher.finalize());
        if digest != self.sha256 || written != self.on_disk().size_bytes {
            let _ = std::fs::remove_file(&partial);
            unpacked.with_context(|| format!("unpacking {}", self.file))?;
            bail!("{} failed its checksum (got {digest})", self.file);
        }
        std::fs::rename(&partial, dest)?;
        Ok(())
    }

    pub fn verify(&self) -> Result<bool> {
        let mut file = Hashed {
            inner: BufReader::new(File::open(self.path()?)?),
            hasher: Sha256::new(),
            done: 0,
            progress: |_| {},
        };
        io::copy(&mut file, &mut io::sink())?;
        Ok(hex(&file.hasher.finalize()) == self.on_disk().sha256)
    }

    /// Deletes the model, and its companion once no installed model needs it.
    pub fn remove(&self) -> Result<()> {
        let path = self.path()?;
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        if let Some(companion) = self.companion()
            && !CATALOG
                .iter()
                .any(|m| m.engine == self.engine && m.has_file())
        {
            companion.remove()?;
        }
        Ok(())
    }
}

/// Hashes and counts what is read through it.
struct Hashed<R, P> {
    inner: R,
    hasher: Sha256,
    done: u64,
    progress: P,
}

impl<R: Read, P: FnMut(u64)> Read for Hashed<R, P> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.hasher.update(&buf[..n]);
        self.done += n as u64;
        (self.progress)(self.done);
        Ok(n)
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn catalog_is_well_formed() {
        assert!(find(DEFAULT_MODEL).is_ok());
        for m in CATALOG {
            assert_eq!(m.sha256.len(), 64, "{}", m.id);
            match m.engine {
                Engine::Whisper => {
                    assert!(m.file.starts_with("ggml-") && m.file.ends_with(".bin"));
                    assert!(m.source.starts_with("https://huggingface.co/"));
                }
                Engine::TinyAsr => {
                    assert!(m.url().ends_with(".tzf.gz") && m.source == TINYASR);
                    assert!(!m.languages.is_empty());
                }
            }
            assert_eq!(m.languages == ["en"], m.id.contains(".en"));
        }
        for l in crate::languages::LANGUAGES {
            assert!(
                find(l.default_model).unwrap().supports(l.whisper),
                "{}",
                l.id
            );
        }
    }

    #[test]
    fn stores_packed_downloads_unpacked_and_rejects_bad_ones() {
        let dir = std::env::temp_dir().join(format!("kemcho-models-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("model.tzf");
        let content = b"weights ".repeat(1000);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&content).unwrap();
        let packed = gz.finish().unwrap();
        let leak = |bytes: &[u8]| &*Box::leak(hex(&Sha256::digest(bytes)).into_boxed_str());
        let model = Model {
            size_bytes: packed.len() as u64,
            sha256: leak(&packed),
            unpacked: Some(Unpacked {
                size_bytes: content.len() as u64,
                sha256: leak(&content),
            }),
            ..TINYASR_VAD
        };
        let mut seen = 0;
        model.store(&packed[..], &dest, |done| seen = done).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), content);
        assert_eq!(seen, packed.len() as u64);

        std::fs::remove_file(&dest).unwrap();
        assert!(
            model
                .store(&packed[..packed.len() / 2], &dest, |_| {})
                .is_err()
        );
        assert!(model.store(&b"<html>not found"[..], &dest, |_| {}).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
