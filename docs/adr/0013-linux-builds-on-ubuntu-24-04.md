# ADR 0013: Linux packages are built on Ubuntu 24.04

## Status

Accepted, 2026-12-24.

## Context

The AppImage brings WebKit, GStreamer and libpulse from the machine it is built on. Built on Ubuntu 22.04 (GStreamer 1.20, WebKitGTK 2.50.4) it stayed silent on an Arch PC with PipeWire 1.6: the app's stream was open, but carried only zeros. A small Web Audio page in the same WebKit was silent in 3 of 8 runs, while its audio graph had a signal. The system's WebKitGTK 2.54.5 played it every time. The logs of the silent runs show clock corrections in the audio sink, so the samples probably arrive too late; this is not proven.

## Decision

- The release workflow builds the Linux packages on `ubuntu-24.04`.
- Started by hand on a branch, the workflow only builds and keeps the AppImage as an artifact, so its sound can be measured before a release.

## Consequences

- All Linux packages need glibc 2.39. Ubuntu 22.04 and Debian 12 are no longer supported.
- The fault is intermittent. Test a change to the bundled audio libraries with many starts, and measure the stream (`parec --monitor-stream`), not only the audio graph.
