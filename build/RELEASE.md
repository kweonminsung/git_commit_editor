# Release packages

The [Release workflow](../.github/workflows/release.yml) builds and tests a
portable archive on each platform. Each archive contains `gitedit`, the README,
and license notices. The workflow also generates `SHA256SUMS` for the complete set.

| Platform | Rust target |
| --- | --- |
| Linux x86-64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| macOS Intel | `x86_64-apple-darwin` |

## Build and test an archive locally

Use stable Rust and Python 3. The Linux packaging environment uses Ubuntu
with `build-essential`, `musl-tools`, and `binutils` on the matching CPU
architecture. On macOS, install the Xcode Command Line Tools. Git, Bash, and
Expect are required for the E2E checks.

Install the Rust target for your platform and `cargo-about`, then build the
archive. This example uses Apple Silicon.

```bash
rustup target add aarch64-apple-darwin
cargo install cargo-about --locked --version 0.9.2 --features cli
bash build/package-release.sh aarch64-apple-darwin
```

Archives appear in `target/dist` by default. To exercise the packaged
executable in a pseudo-terminal, extract the archive and pass the executable
to the E2E runner.

```bash
package=gitedit-v0.1.1-aarch64-apple-darwin
check_dir=$(mktemp -d)
tar -xzf "target/dist/$package.tar.gz" -C "$check_dir"
bash tests/e2e/run_e2e_test.sh "$check_dir/$package/gitedit"
```

## Stage and publish a release

Once the workflow is on the default branch, use **Run workflow** in GitHub
Actions to build the package matrix and download the `release-assets` artifact
for review. From the extracted artifact directory, check the archive hashes
with `shasum -a 256 --check SHA256SUMS`.

Add the release notes in `build/releases/<version>.md` and push the tag that
matches `Cargo.toml`. The workflow tests each packaged executable before
creating the release.

```bash
git tag -a v0.1.1 -m 'Release v0.1.1'
git push origin refs/tags/v0.1.1
```

## Publish the Cargo package

Publish the `gitedit` crate from the same commit as the GitHub release. Check
the files in the package and verify the build before uploading.

```bash
cargo package --locked --list
cargo publish --locked --dry-run
cargo publish --locked
```
