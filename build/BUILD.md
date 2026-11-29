# Build from source

Run the commands from the repository root. You need stable Rust with Cargo,
Git on your `PATH`, and an interactive terminal to run the editor.

## Build and run

```bash
cargo build --release --locked
./target/release/gitedit /path/to/repository
```

Cargo writes the release binary to `target/release/gitedit` by default
(`gitedit.exe` on Windows). To build and run a debug binary in one step, use
`cargo run --locked -- /path/to/repository`.

## Test and lint

The formatting and lint checks need Rustfmt and Clippy. The end-to-end tests
also need Bash and Expect on Linux or macOS.

```bash
cargo fmt --all --check
cargo test --locked
cargo test --locked --no-default-features
cargo clippy --locked --all-targets -- -D warnings
bash tests/e2e/run_e2e_test.sh
```

The E2E runner drives `gitedit` in a pseudo-terminal against fresh Git
repositories. If a test fails, it prints where to find the fixtures and logs.
The [CI workflow](../.github/workflows/ci.yml) runs the same checks on Linux
and macOS.

See the [release packaging guide](RELEASE.md) for distributable archives.
See the [Rust library guide](../docs/lib.md) for the public API.
