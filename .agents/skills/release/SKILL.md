---
name: release
description: Use when preparing or changing the musutils release process.
---

# musutils release workflow

1. Read `.github/workflows/release.yml` and `.github/workflows/ci.yml` first. The release workflow itself only validates the tag format and creates a GitHub release; it runs no Rust, docs, or build checks.
2. Before a release, reproduce CI locally: `make fmt-check`, `make clippy`, `make test`, and `mkdocs build --strict` (install docs dependencies from `req.txt` if needed). `make check` covers the first three, but not the docs build.
3. Update `Cargo.toml`'s package version and ensure the tag is exactly `v<X.Y.Z>` matching that version; the release workflow rejects other tag formats. Check dependent projects' version references and release notes as applicable.
4. The workflow triggers on `v*` tags and creates a GitHub release with generated notes. It does not publish the crate to crates.io or build/upload binaries.
5. For release workflow changes, inspect the exact tag validation and release action inputs. Do not push a tag or publish unless explicitly requested.
