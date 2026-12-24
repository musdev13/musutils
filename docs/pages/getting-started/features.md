# Cargo features

No module is enabled by default. Enable only the modules your application uses:

| Feature | Module | Purpose |
| --- | --- | --- |
| `color` | `musutils::color` | ANSI colors and colored text |
| `fs` | `musutils::fs` | Filesystem helpers and JSON configuration |
| `http` | `musutils::http` | HTTP requests and downloads |
| `os` | `musutils::os` | Operating system and architecture detection |
| `types` | `musutils::types` | Status labels and line drawing |
| `vec` | `musutils::vec` | Pagination and JSON table helpers |

`types` enables `color` automatically. The other modules are independent.

```toml
[dependencies]
musutils = { version = "0.9", features = ["fs", "http", "os", "types", "vec"] }
```

Because features are ordinary Cargo features, `cargo test --all-features` and `cargo clippy --all-targets --all-features -- -D warnings` check the complete API.

When a module is disabled, its namespace is not compiled into the crate. The crate root always exposes `NAME` and `VERSION`.
