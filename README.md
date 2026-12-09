<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/dictifex-logo-dark.svg">
    <img src="assets/brand/dictifex-logo-light.svg" alt="Dictifex" height="96">
  </picture>
</p>

<h1 align="center">Dictifex</h1>

<p align="center">
  <b>Record your voice, remove the noise and leave the volume ready to publish.</b><br>
  A light, open source Windows app for voice-overs, podcasts and videos.
</p>

<p align="center">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0A121A?style=flat-square">
  <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-stable-0A121A?style=flat-square">
  <img alt="MIT license" src="https://img.shields.io/badge/license-MIT-00E5A8?style=flat-square">
</p>

You do not need to know audio editing: record, choose how much noise to remove and how loud you want it, and export a WAV.

## What it does

- **Records** from the microphone you choose, with a level meter and control of the input volume. Every take saves itself, uncompressed.
- **Cleans:** removes background noise and room echo, and gives the voice some character.
- **Levels** to what each destination asks for (voice-over, video or broadcast), without clipping.
- **Compares** the original with the result at the same volume.
- **Exports** a clean WAV. The original is never changed.
- **Fits in half a screen**, to keep beside you while you record something else.
- **Cleans the voice of Luminifex takes**, without opening the window.
- **Works offline:** nothing leaves your computer.
- In **English and Spanish**, with a light or dark theme, and fully usable from the keyboard.

## Install

With [Fexarium](https://github.com/israelazt/fexarium), the family's installer:

```
fexarium install dictifex
```

Or by hand: download the zip of the [latest release](https://github.com/israelazt/dictifex/releases/latest), unpack it anywhere and open `dictifexw.exe` (`dictifex.exe` is the console one, and the only one in 0.2.0). Nothing else needs installing. The `.sha256` next to the zip checks the download.

## How to use it

The window has three modes, **Record**, **Edit** and **Settings**, and on the right the **Takes** panel, shown and hidden with its button in the header.

**Record.** Choose the microphone, watch the meter while you speak (green: good; orange: close to the limit; red: too loud) and set the input volume with the slider. **Check level** asks you to speak for a few seconds before you start. Press **Record**. Each recording is a new take that saves itself as an uncompressed WAV; while recording, **Discard** throws it away.

**Takes.** Each row says how long the take is and what state it is in. Hover over it to rename or delete it; deleting asks first, and what is deleted goes to a bin.

**Edit.** Open a take from the panel. You see its waveform and four cards; every change applies at once and is saved with the take:

- **Remove noise** (Off, Soft, Medium, Strong). It learns the background noise from the first silence of the take, so stay quiet for a second at the start. The card says how far the noise dropped below the voice.
- **Remove echo** (Off, Soft, Medium, Strong). Lowers the room echo that follows each sentence. Stronger can sound muffled.
- **Voice character** (Natural, Warm, Radio). Natural leaves the voice as recorded; Warm adds low end and removes sparkle; Radio makes it close and dense.
- **Volume** (Voice-over −16 LUFS, Video −14 LUFS, Broadcast −23 LUFS). Brings the voice to that level without peaking over −1 dB.

**Listen** (Original or Clean) plays the take as recorded or already cleaned, at the same volume so the comparison is fair. **Export** saves the clean WAV wherever you choose.

**Settings.** The theme (automatic, dark or light) and the language (automatic, English or Spanish); on automatic both follow Windows. The app's log opens from there too.

### Half a screen

When the window is nearly as tall as it is wide, or taller (taking half a monitor, for example), Record stays in the middle: the waveform shrinks to a strip with a red edge while recording, and the takes start hidden. Back in a wide window, the panel is as you left it. *Coming in 0.2.1.*

### Shortcuts

| Key | Does |
|---|---|
| `Space` | Play or pause (in Edit) |
| `Ctrl+R` | Record or stop (in Record) |
| `Ctrl+E` | Export (in Edit) |
| `F2` / `Del` | Rename / delete the open take |
| `Tab`, `Shift+Tab` | Focus the next or the previous control |
| `←` `→` | Change the option in a group; move the slider (1 %, or 10 % with `Shift`) |
| `Enter` / `Space` | Press the focused control |
| `Esc` | Close the selector, or cancel renaming or deleting |

## From the console

`dictifex` with no arguments opens the window. With arguments it does what they say and exits. The console speaks Spanish for now, and so do the option values.

```
dictifex devices
dictifex record test.wav --seconds 10 --mic "RØDE"
dictifex measure test.wav
dictifex process test.wav clean.wav --noise medio --echo suave --voice calida --target voz
dictifex status --json
dictifex --version
```

- `devices` lists the microphones.
- `record` records N seconds (10 by default) to a WAV; `--mic` picks the microphone by part of its name.
- `measure` reports loudness, true peak and where the first silence is.
- `process` runs the same chain as the window. It does not overwrite an existing file without `--replace`.

  | Option | Values | Meaning |
  |---|---|---|
  | `--noise`, `--echo` | `no`, `suave`, `medio`, `fuerte` | off, soft, medium, strong |
  | `--voice` | `natural`, `calida`, `radio` | natural, warm, radio |
  | `--target` | `voz`, `video`, `emision` | voice-over, video, broadcast |

- `status` checks that the app works; `help` lists everything.

## Cleaning the voice of a Luminifex take

[Luminifex](https://github.com/israelazt/luminifex) records each Creator take in a folder, with the microphone apart in `audio-mic.wav`. With its **Microphone: Dictifex** selector this happens by itself. By hand, for a take already recorded:

```
dictifex process "C:\Videos\Luminifex\Toma 2026-12-08" --target video
```

`audio-mic-limpio.wav` appears beside the original, with the same number of samples and no offset. The original is not touched. Stay quiet for a second at the start so it can learn the background noise.

With `--json` the answer is one line another program can read (the format is in `crates/dictifex-app/tests/data/dictifex-process.json`). On failure the line carries `"error"` and the program exits with code 1.

## Where it keeps things

Everything is in `%LOCALAPPDATA%\Fexarium\Dictifex\`:

- `Proyectos\Mis tomas\Tomas\`: the takes (48 kHz, 24-bit, mono WAV) and `proyecto.json` with their names and choices.
- `Proyectos\Mis tomas\Papelera\`: what you delete. Nothing is really removed in v1; to empty it, delete the folder.
- `settings.json`: the microphone, the last export folder, the theme, the language, the panel and the window size.
- `dictifex.log` and `dictifex.old.log`: the program's log (it starts over at 1 MB).

If you close the window while recording, the take is saved; if the power goes, it is recovered on the next start. If the disk fails while recording, it stops, keeps what there was and says so.

## Privacy

Recordings stay in that folder, **unencrypted**, and **nothing leaves your computer**: Dictifex does not use the network. The log holds the program's warnings and errors: take file names (`toma-0007.wav`), folder paths (which may include your Windows user name), the microphone's identifier and drawing times. It holds no audio.

## If the microphone sounds "processed"

Dictifex asks Windows for RAW mode, which bypasses the system's noise suppression and automatic gain; the log says whether the microphone accepted it (`RAW: true`). If it did not, turn the enhancements off by hand: **Settings → System → Sound → your microphone → Audio enhancements → Off** (on Windows 10: Sound control panel → Recording → Properties → Enhancements).

## Built with

[Rust](https://www.rust-lang.org) and [Fexarium Kit](https://github.com/israelazt/fexarium-kit), the interface the whole family shares.

## Build from source

```
cargo build --release
target\release\dictifex.exe help
```

Before every commit: `powershell -File tools/check.ps1` (format, clippy with no warnings and tests, guards included). `tools/ship.ps1 -Message "..."` commits and pushes only if everything is green. To contribute, read `CONTRIBUTING.md`. The architecture is in `ARCHITECTURE.md` and third-party licenses in `THIRD_PARTY.md`.
