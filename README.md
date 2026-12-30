# Diktor

**English** · [Русский](README.ru.md)

Dictation into any text field on a Mac. Press a key and speak: the text appears where your cursor is. Speech is
recognized on your computer by the [tinyasr](https://github.com/dkaraush/tinyasr) model. The internet is only used to
download additional languages.

![Dictating into a note, a chat and a French message with Diktor](docs/demo.gif)

[Watch with sound](docs/demo.mp4). The windows are drawn for the demo; the indicator, the text and its timing come from the
app's own code.

## Install

macOS 13 or later on Apple Silicon. One command in Terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/chikiday/diktor/main/install.sh | sh
```

Then allow two permissions in the window that opens:

- **Microphone**, to hear you;
- **Accessibility**, to type into other apps and notice the hotkey.

The [script](install.sh) downloads the latest release, checks it and puts Diktor into Applications. Run it again to update.
The app is not notarized by Apple, so if you download the archive with a browser instead, macOS will block it.

To uninstall, keeping your settings and history:

```bash
curl -fsSL https://raw.githubusercontent.com/chikiday/diktor/main/install.sh | sh -s -- --uninstall
```

## Features

- Text is typed right away, sentence by sentence, or all at the end.
- 81 languages and script variants. English, Russian and Ukrainian are built in, the rest are added in settings: each is
  downloaded once and takes about 40 MB. Each recording is recognized in one language.
- An indicator with a live waveform: flat, compact, wide, or a line across the screen.
- Custom hotkey, microphone choice, sounds when recording starts and ends.
- A dictionary for terms the model gets wrong.
- Searchable history. Only text is stored, and only on your computer.
- Interface in English and Russian.

![The Indicator page: four indicator styles with a live waveform](docs/overlay-en.png)

![The History page](docs/history-en.png)

## Building from source

This also works on Intel Macs in theory, but nobody has tried it yet. You need:

- macOS 13 or later (tested on macOS 14, Apple Silicon);
- Xcode Command Line Tools: `xcode-select --install`;
- [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22.12 or later, and [pnpm](https://pnpm.io).

```bash
pnpm install
pnpm app:build
```

The model for English, Russian and Ukrainian is already in the repository. The app is created at
`target/release/bundle/macos/Diktor.app`: move it to Applications and open it.

### Keeping permissions between builds

By default the app gets a one-off signature, and macOS asks for Accessibility again after every rebuild. A permanent
code signing certificate fixes this, and a self-signed one is enough: Keychain Access → Certificate Assistant → Create
a Certificate…, type Code Signing. Put its name into `.signing.env` in the project root (ignored by git):

```bash
APPLE_SIGNING_IDENTITY="Certificate name"
```

The certificate's name and other fields are visible to anyone you give the built app to.

## Usage

The default hotkey is **right ⌥**. A short tap starts and stops recording; if you hold the key, it records until you let
go. Esc cancels the recording and erases what it typed.

Dictation stays with the app where you said the first word. If you switch to another app, recording continues, the
indicator shows where the text will go, and the text is inserted when you return, even if you have already stopped
recording. It waits for 10 minutes after the recording ends; after that you can take it from the history or with “Copy last
text” in the menu. To type wherever the cursor is instead, turn off “Wait until I return to the app” in the settings.

If you click or press a key while dictating, the text already typed is no longer corrected, and new text is added at the
cursor. A recording with no new words stops after 3 minutes.

Settings, history and downloaded languages are stored in `~/Library/Application Support/app.diktor.desktop`.

## Limitations

- **Windows is not supported yet.** The code is split so it can be added: text insertion, key monitoring and indicator
  behavior are missing, and the APIs needed are listed in [`platform/other.rs`](src-tauri/src/platform/other.rs).
- Accuracy depends on the language: the ones where the model makes more mistakes, by its authors' measurements, are
  marked in the list.
- Dictionary replacements do not work in languages without spaces between words: Chinese, Japanese, Thai.
- The model sometimes garbles English terms inside Russian speech. That is what the dictionary is for.

## Development

```bash
pnpm app
```

| Where | What |
|---|---|
| `crates/core` | Recognition, dictionary, text edits, history, settings. Independent of the OS and the UI |
| `src-tauri` | Microphone, sounds, hotkey, indicator, menu |
| `src-tauri/src/platform` | Everything OS-specific |
| `ui` | Settings pages and the indicator |
| `vendor/tinyasr` | Unmodified tinyasr sources, commit `c2e03f2` |

`pnpm app:release` builds the archive for a GitHub release into `target/dist`, `pnpm demo` renders the demo video, and
`pnpm licenses` updates the license list inside the app.

Tests: `cargo test` and `pnpm test` (the latter checks that every UI string is translated). Code comments are in
Russian.

## Libraries

| Library | Used for | License |
|---|---|---|
| [tinyasr](https://github.com/dkaraush/tinyasr) | speech recognition and models | Apache-2.0 |
| [Silero VAD](https://github.com/snakers4/silero-vad) | finds speech in the recording | MIT |
| [Tauri](https://github.com/tauri-apps/tauri) | windows, menu and app bundling | MIT / Apache-2.0 |
| [Tauri plugins](https://github.com/tauri-apps/plugins-workspace) | autostart, clipboard, global shortcuts, single instance | MIT / Apache-2.0 |
| [cpal](https://github.com/RustAudio/cpal) | microphone and sounds | Apache-2.0 |
| [objc2](https://github.com/madsmtm/objc2) | macOS system APIs | MIT; some bindings Zlib / Apache-2.0 / MIT |
| [ureq](https://github.com/algesten/ureq) | downloading languages | MIT / Apache-2.0 |
| [flate2](https://github.com/rust-lang/flate2-rs), [sha2](https://github.com/RustCrypto/hashes) | unpacking and verifying models | MIT / Apache-2.0 |
| [Serde](https://github.com/serde-rs/serde) | settings and history as JSON | MIT / Apache-2.0 |
| [unicode-segmentation](https://github.com/unicode-rs/unicode-segmentation) | character-accurate text edits | MIT / Apache-2.0 |
| [Svelte](https://github.com/sveltejs/svelte) | user interface | MIT |
| [Vite](https://github.com/vitejs/vite) | UI build | MIT |

Full list with versions: [`Cargo.lock`](Cargo.lock) and [`pnpm-lock.yaml`](pnpm-lock.yaml).

## License

[MIT](LICENSE). The tinyasr sources and model are under Apache-2.0 and Silero VAD is under MIT, see
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
