# ADR 0013: Linux packages are built on Ubuntu 24.04

## Status

Proposed, 2026-12-24. Waits for a listening test of the AppImage.

## Context

The AppImage brings WebKit, GStreamer and libpulse from the machine it is built on. Built on Ubuntu 22.04 (GStreamer 1.20, WebKitGTK 2.50.4), 0.9.2 and 0.9.3 were silent for the user on an Arch PC with PipeWire 1.6. The same code with the system's WebKitGTK 2.54.5 (`pnpm tauri dev`) was audible.

The cause is not known. A small Web Audio page in the AppImage's WebKit played in 12 of 12 runs, and in 8 of 8 with the 24.04 build (WebKitGTK 2.52.6), so this test does not show the fault.

## Decision

- The release workflow builds the Linux packages on `ubuntu-24.04`.
- Started by hand on a branch, the workflow only builds and keeps the AppImage as an artifact, so its sound can be measured before a release.

## Consequences

- All Linux packages need glibc 2.39. Ubuntu 22.04 and Debian 12 are no longer supported.
- To measure sound, record the monitor of an own null sink. `parec --monitor-stream` can silently record another source, even the microphone.
