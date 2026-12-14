Run the full quality gate and fix any problems you find:

1. `cargo fmt --all`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `pnpm --dir ui lint && pnpm --dir ui test`

Report what failed and what you changed. Do not disable lints or skip tests to make things pass.
