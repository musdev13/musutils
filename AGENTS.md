# Agent instructions

- `musutils` is a reusable Rust utility crate; source modules live in `src/` and integration tests in `tests/`.
- Optional features are `fs`, `vec`, `http`, `color`, `os`, and `types` (`types` enables `color`). Check `Cargo.toml` before changing feature-gated code.
- For a task, inspect only the touched module, its nearby tests, and relevant feature definitions. Use `rg` for symbol searches; skip `target/` and generated output.
- Keep the public API and feature behavior stable unless the task requires a change. Account for path dependents such as `../rmlib` and `../rml`.
- Run the narrow relevant check; available targets are `make fmt-check`, `make test` (all features), `make clippy`, and `make check` (test plus lint).
- For release tasks, follow `.agents/skills/release/SKILL.md` and `.github/workflows/release.yml`.
