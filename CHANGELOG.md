# Changelog

## 0.2.1

- With the window at half a screen (nearly as tall as wide, or more), Record stays in the middle with the waveform shrunk to a strip, edged in red while recording, and the takes start hidden.
- Opening Dictifex from the Start menu no longer shows a terminal behind it: the shortcut uses `dictifexw.exe`. The `dictifex` command is unchanged.

## 0.2.0

Luminifex can ask Dictifex to clean the voice of its takes, and the interface uses Fexarium Kit, the one the whole family shares.

- **Settings**, like Luminifex's: theme (automatic, dark or light), language (automatic, English or Spanish) and open the log. The window now speaks English too, and on automatic follows Windows. The console stays in Spanish.
- **`process --json`**: answers one line for another program, also when it fails. With no silence to learn the noise from, it cleans the rest and says so.
- **`process` overwrites nothing**: if the output file exists, `--replace` is needed, and the output can never be the input.
- A one-hour take is cleaned using a quarter less memory.
- **Dictifex icon** on the program, the taskbar and Alt+Tab.
- **Header** with the Dictifex logo. The project and the format sit together on the right, and the takes button is just an icon.
- The name is slanted next to the logo, the window buttons match Luminifex's and the panels of the dark theme are a little darker.
- **Takes panel** with lower rows and the duration on the right.
- **Footer buttons, options, slider, meter, microphone list and notices** with the shared look. Icons are centred in their place.
- In a narrow window the footer buttons drop their icon so their name can be read whole.
- The program is about 100 KB smaller.

## 0.1.0

The first version: record, clean and export your voice.

- **Record.** Choose the microphone, watch the level meter and set the input volume. Each take saves itself, uncompressed. If the disk fails, recording stops, what there was is kept and the app says so. If the power goes, the take is recovered on the next start.
- **Remove noise.** Soft, Medium or Strong, learned from the first silence of the take. The card says how far below the voice the noise ends up.
- **Remove echo.** Soft, Medium or Strong, for the room echo that follows each sentence.
- **Voice character.** Natural, Warm or Radio.
- **Volume.** Voice-over (−16 LUFS), Video (−14 LUFS) or Broadcast (−23 LUFS), without peaking over −1 dB. The result does not depend on how loud it was recorded.
- **Listen** to the original or the clean take, at the same volume, with no gap when switching.
- **Export** a clean WAV wherever you want; the original is never changed. What you delete goes to a bin.
- A ten-minute take is cleaned in under five seconds and opens without freezing the window.
- The window remembers its size, scrolls when things do not fit and works entirely from the keyboard.
- Console commands: `devices`, `record`, `measure`, `process` and `status`.
