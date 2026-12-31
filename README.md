# Kem Cho

Private voice dictation and a voice assistant. Hold <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Space</kbd>
(<kbd>⌘</kbd>+<kbd>Shift</kbd>+<kbd>Space</kbd> on a Mac), speak, and let go:
Kem Cho transcribes what you said on your computer and pastes it
at the cursor. Hold <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>K</kbd> instead to ask
a question: a local language model answers and Kem Cho reads the reply aloud.
Audio never leaves your machine.

*Kem cho* means “how are you?” in Gujarati.

Website: [kem-cho.onrender.com](https://kem-cho.onrender.com) ·
Download: [latest release](https://github.com/montooshah/kem-cho/releases/latest)

## Features

- Hold-to-talk or tap-to-toggle global shortcut, from the tray.
- Local transcription with [whisper.cpp](https://github.com/ggerganov/whisper.cpp)
  (via `whisper-rs`) or [TinyASR](https://github.com/dkaraush/tinyasr), whose
  30–40 MB models for English, Hindi and Gujarati suit phones and older
  computers. Models download once and are checked against pinned SHA-256 hashes.
- Silence is dropped before transcription, and Whisper's non-speech markers
  (`[BLANK_AUDIO]`, `(music)`) are never pasted.
- Clean-up: filler-word removal, word replacements, vocabulary hints, and the
  voice commands “new line” and “new paragraph”.
- Paste at the cursor, keeping whatever was on your clipboard.
- Searchable history, kept for 7 days by default.
- Voice agent: questions go to a model running in [Ollama](https://ollama.com)
  on your computer, and the reply is spoken sentence by sentence as it streams,
  with a [Piper](https://github.com/rhasspy/piper) neural voice (Linux and
  Windows; the system voice on macOS). Press the shortcut again to stop it.
- “Kem cho” commands, on the dictation shortcut: start with “Kem cho, …” to
  ask a question out loud, “Kem cho, write …” to have the text written and
  pasted, or select text and say “Kem cho, make this formal” to rewrite it in
  place. Turn them off on the Agent page.
- Android and iOS apps: tap Start, speak, and tap Stop. The phone transcribes
  on the device and copies the text. The agent connects to Ollama on your
  computer over Wi-Fi, and replies are shown but not spoken yet. Shortcuts,
  pasting into other apps and selection rewrites are desktop only.
- A browser version ([try it](https://kem-cho.onrender.com/try.html), source in
  [`site/try.html`](site/try.html)) that runs Whisper in the tab with
  transformers.js.

## Layout

| Path | What |
| --- | --- |
| `crates/kemcho-core` | Audio capture, resampling, VAD, Whisper and TinyASR, models, clean-up, settings, history, Ollama agent (`agent`), speech output (`tts`) |
| `crates/kemcho-cli` | `kemcho` command-line tool |
| `vendor/tinyasr` | Copy of the TinyASR library ([why](vendor/README.md)) |
| `app/` | Tauri 2 app for desktop and phones (React front end, Rust in `app/src-tauri`, Android project in `app/src-tauri/gen/android`) |
| `site/` | Landing page and browser demo, deployed to [Render](https://kem-cho.onrender.com) (`render.yaml`) |

## Develop

Linux needs `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
libasound2-dev libxdo-dev clang cmake`. macOS needs Xcode command-line tools;
Windows needs the MSVC build tools, LLVM and CMake.

```sh
cd app && npm install
npm run tauri dev          # desktop app
cargo test --workspace     # core tests
cargo run -p kemcho-cli -- transcribe speech.wav
cargo run -p kemcho-cli -- transcribe speech.wav --model tinyasr-en --json   # word times
cargo run -p kemcho-cli -- record --seconds 5
cargo run -p kemcho-cli -- ask "What is the capital of Gujarat?"
cargo run -p kemcho-cli -- chat --seconds 5   # speak a question, hear the answer
```

Other programs can use `kemcho-core` alone. Without its default features it has
TinyASR only, and needs no CMake, sound library or whisper.cpp:

```toml
kemcho-core = { git = "https://github.com/montooshah/kem-cho", default-features = false }
```

`Transcriber::transcribe_wav` handles recordings of any length, and nothing
reaches the network after `Model::download`.

Android needs JDK 17, the Android SDK with NDK 27, the Rust
`aarch64-linux-android` target, and `NDK_HOME` plus
`BINDGEN_EXTRA_CLANG_ARGS=--sysroot=$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot`
set. iOS needs a Mac with Xcode.

```sh
npm run tauri android build -- --apk --target aarch64
npm run tauri ios init && npm run tauri ios build -- --target aarch64-sim
```

The agent needs Ollama running with a model pulled, e.g.
`ollama pull llama3.2:3b` (the app's Agent page can download it too).

Set `KEMCHO_DATA_DIR` to keep settings, history and models somewhere other
than the platform data folder.

## Release

Push a `v*` tag. The Release workflow builds macOS (Apple silicon and Intel),
Windows and Linux installers, an Android APK (arm64) and an iOS simulator app
(Apple silicon Macs), and attaches them to a draft GitHub Release.

The APK is signed with the `ANDROID_KEYSTORE` (base64 of a keystore whose key
alias is `kemcho`) and `ANDROID_KEY_PASSWORD` repository secrets. Without them
it gets a one-off key, so each release must be uninstalled before installing
the next. iPhone builds need an Apple Developer account and aren't built yet.

## Roadmap

1. **Dictation** in English, Hindi, Hindi + English, Gujarati and Gujarati + English.
2. **Voice agent**: talk to a local LLM and hear the reply spoken.
3. **Dictation and agent together**: “Kem cho, …” commands.
4. Better Gujarati and code-mixed accuracy, and more languages.

## Credits

Inspired by [Hex](https://github.com/anomalyco/hex) (MIT). Speech recognition
by OpenAI Whisper and whisper.cpp, and by Telegram's TinyASR (Apache 2.0);
voices by Piper; language models via Ollama. MIT licensed.
