# Agent instructions

- `musutils` is a reusable Rust utility crate; source modules live in `src/` and integration tests in `tests/`.
- Optional features are `fs`, `vec`, `http`, `color`, `os`, and `types` (`types` enables `color`). Check `Cargo.toml` before changing feature-gated code.
- For a task, inspect only the touched module, its nearby tests, and relevant feature definitions. Use `rg` for symbol searches; skip `target/` and generated output.
- Keep the public API and feature behavior stable unless the task requires a change. Account for path dependents such as `../rmlib` and `../rml`.
- After an edit run only `make quick T=<part>` for what changed. Do not rerun checks that passed if the code has not changed since; on failure, fix and rerun only what failed. Run `make check` once, at the end of the whole update or before a release; the full feature matrix is CI's job.
- For release tasks, follow `.agents/skills/release/SKILL.md` and `.github/workflows/release.yml`.
