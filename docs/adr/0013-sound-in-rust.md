# ADR 0013: Rust plays the sounds, not the web view

## Status

Accepted, 2026-12-24. Replaces the playback part of ADR 0003.

## Context

The AppImage brings its own WebKitGTK, from the machine it is built on. On an Arch PC with Bluetooth headphones it stayed silent, with no error: the stream was open but carried only zeros. The same AppImage played on the laptop's speakers, and the `.deb`, which uses the system's WebKitGTK 2.54.5, played on both.

Measured with a small Web Audio page on the headphones: WebKitGTK 2.50.4 (Ubuntu 22.04) and 2.52.6 (24.04) are silent, 2.54.5 plays. A newer GStreamer or libpulse, a larger buffer and `<audio>` elements do not help. No released Ubuntu has 2.54.

## Decision

- `src-tauri/src/sound.rs` plays every sound with `rodio` (ALSA, WASAPI, CoreAudio). A thread owns the device and decodes. It opens the default device with the first sound, and again when the default changes or the device is lost.
- The UI still decides *when* a cue plays and passes the resolved cue on (`play_cue`, `set_heartbeat`). It has no audio code of its own.
- The sound files are in `src-tauri/sounds/` and compiled into the app.
- The AppImage no longer brings GStreamer.

Rejected: building WebKitGTK 2.54 ourselves (long builds to maintain), waiting for Ubuntu (no date), Flatpak (KataGo in the sandbox, and the same dependency on a WebKit version).

## Consequences

- Sound does not depend on the web view any more and works the same way on every system.
- Linux needs `libasound.so.2` and ALSA's route to PipeWire or PulseAudio (`pipewire-alsa` or the ALSA PulseAudio plugin). Desktop distributions install both. Building needs the ALSA headers.
- To measure sound, record the monitor of an own null sink. `parec --monitor-stream` can silently record another source, even the microphone.
