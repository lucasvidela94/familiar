set shell := ["bash", "-euo", "pipefail", "-c"]

default: check

fmt-check:
    cargo fmt --all -- --check

fmt:
    cargo fmt --all

lines:
    ./scripts/check-lines.sh

clippy:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

test:
    cargo nextest run --locked --workspace --all-targets --no-tests=warn

deny:
    cargo deny check

audit:
    cargo audit

machete:
    cargo machete

check: fmt-check lines clippy test deny audit

check-all: check machete
