.PHONY: all quick test fmt fmt-check clippy lint check clean help

all: check

quick:
	@sh scripts/quick.sh "$(T)" $(F)

test:
	cargo test --all-features

fmt:
	cargo fmt

fmt-check:
	cargo fmt --check

clippy:
	cargo clippy --all-targets --all-features -- -D warnings

lint: fmt-check clippy

check: test lint

clean:
	cargo clean

help:
	@echo "Usage: make <target>"
	@echo "  quick      fmt-check, Clippy and the tests matching T: make quick T=vec"
	@echo "  test       Run all tests with all modules enabled"
	@echo "  fmt        Format Rust code"
	@echo "  fmt-check  Check Rust formatting"
	@echo "  clippy     Run Clippy with all modules and -D warnings"
	@echo "  lint       Check formatting and run Clippy"
	@echo "  check      Run tests and lint"
	@echo "  clean      Remove build artifacts"
	@echo "  help       Show this help"
