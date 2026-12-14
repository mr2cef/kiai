# Contributing

Thanks for helping! Small PRs are welcome. For bigger changes, open an issue first.

## Setup

Requirements: Rust (stable, ≥ 1.85, via rustup), Node 22+ with pnpm 10, and the [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```bash
git clone https://github.com/mr2cef/kiai.git
cd kiai
./scripts/fetch-katago.sh      # Windows: scripts\fetch-katago.ps1  (macOS: brew install katago first)
pnpm install
pnpm tauri dev
```

## Before opening a PR

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace -- --ignored   # optional: live tests against real KataGo
pnpm --dir ui lint && pnpm --dir ui test
```

- Use conventional commits (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`).
- Add tests for rules and rating logic.
- If behavior changes, update `docs/`. For architecture changes, add an ADR.
- AI-assisted contributions are fine. You are responsible for understanding and testing what you submit.

## Code of conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
