# Contributing

Bug reports, translations, and pull requests are welcome.

## Build and test

```sh
cargo build                       # GUI (requires GTK 4 and libadwaita dev packages)
cargo test                        # unit, CLI, and translation tests
cargo build --no-default-features # CLI only, no GTK
```

## Guidelines

- Keep `scan`, `treemap`, `cleaners`, `util`, and `platform` free of GTK; only `src/gui` should depend on it.
- Any deletion code must go through `cleaners::remove_all` / `util::is_dangerous_target`, with tests for new path rules.
- Every new UI string must be added to `src/i18n/ru.rs` (`cargo test` will fail otherwise).
- To add a cleanup item, add a `CleanItem` in the corresponding `src/cleaners/<os>.rs`.
- Windows and macOS builds are verified in CI; keep platform-specific PRs small and focused.

Contributions are licensed under GPL-3.0-or-later.
