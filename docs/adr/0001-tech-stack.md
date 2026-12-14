# ADR 0001: Rust + Tauri 2 + Svelte, KataGo as sidecar

- Status: accepted
- Date: 2026-12-14

## Context

We want a cross-platform desktop app that ships as one download, gives fast and responsive live feedback, and stays open source. The analysis has to come from KataGo (C++, GPU backends).

## Options

1. **Python + Kivy (fork KaTrain)**: fastest start and reuses KaTrain logic. But packaging is heavy (PyInstaller) and the UI is dated.
2. **Rust + Tauri 2 + web UI**: small native binary, first-class sidecar support, and the board is easy to build in SVG. Installers for all 3 OS come from `tauri build`.
3. **Go (lang) + Fyne/Wails**: also a single binary, with a smaller ecosystem for rich UI.
4. **Electron**: large bundle, no benefit over Tauri.

## Decision

Option 2. KataGo stays an external process that speaks the JSON analysis protocol. We reimplement KaTrain's ideas and do not copy its code. KaTrain is MIT, so borrowing with attribution would be allowed, but its Python code does not port 1:1.

## Consequences

- Contributors need Rust + Node/pnpm.
- "Single binary" means an installer bundle with the sidecar, not one static file (see ARCHITECTURE.md).
- Game logic in Rust can be tested without the UI.
