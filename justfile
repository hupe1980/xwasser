# The same steps as .github/workflows/ci.yml: when one changes, change the other.
#
#   just          list the recipes
#   just check    format, lints and tests: before each commit
#   just ci       everything the CI runs

set shell := ["bash", "-euo", "pipefail", "-c"]

[private]
default:
    @just --list --unsorted

# Format, lints and tests.
check: fmt-check clippy test

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all --check

clippy:
    cargo clippy --locked --workspace --all-targets -- -D warnings

test *ARGS:
    cargo test --locked -p xwasser -p xwasser-web {{ ARGS }}

# On the oldest Rust that is supported.
msrv:
    cargo +1.85.0 test --locked

doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps

# Licences, advisories and sources of the dependencies.
deny:
    cargo deny --all-features check

# The Python package: build, lints, types, tests. Needs uv.
python:
    scripts/python-check.sh

# The module for the page that checks reports. Needs the target wasm32-unknown-unknown.
web:
    cargo build --locked -p xwasser-web --profile web --target wasm32-unknown-unknown
    cp target/wasm32-unknown-unknown/web/xwasser_web.wasm site/static/xwasser.wasm

# The site: every internal link. Needs zola.
site: web
    cd site && zola check --skip-external-links

site-serve: web
    cd site && zola serve

package:
    cargo package --locked --allow-dirty

ci: check msrv doc deny python site package

bench:
    cargo bench

# Five minutes by default. Needs nightly and cargo-fuzz.
fuzz SECONDS="300":
    cargo +nightly fuzz run report -- -max_total_time={{ SECONDS }}

# Compare the structure check with the official schemas in a folder. Needs xmllint.
schemas FOLDER:
    XWASSER_SCHEMAS="{{ FOLDER }}" cargo test --release --test official_schemas -- --ignored --nocapture

# Make the structure table again from the official schemas in a folder.
table FOLDER:
    python3 -I scripts/schema_table.py "{{ FOLDER }}" > target/table.rs && mv target/table.rs src/schema/table.rs
    git diff --stat src/schema/table.rs
