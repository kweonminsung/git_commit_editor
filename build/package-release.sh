#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
    printf 'Usage: bash build/package-release.sh <rust-target>\n' >&2
    exit 2
fi

cd "$(dirname "${BASH_SOURCE[0]}")/.."
target=$1
case "$target" in
    x86_64-unknown-linux-musl | aarch64-unknown-linux-musl)
        target_env=${target//-/_}
        linker_env=$(printf '%s' "$target_env" | tr '[:lower:]' '[:upper:]')
        export "CC_$target_env=musl-gcc"
        export "CARGO_TARGET_${linker_env}_LINKER=musl-gcc"
        ;;
    aarch64-apple-darwin | x86_64-apple-darwin)
        ;;
    *)
        printf 'Unsupported release target %s\n' "$target" >&2
        exit 2
        ;;
esac

work_dir=$(mktemp -d "${TMPDIR:-/tmp}/gitedit-release.XXXXXXXX")
trap 'rm -rf -- "$work_dir"' EXIT

export LIBZ_SYS_STATIC=1
features=git2/vendored-libgit2
cargo build --locked --release --target "$target" --features "$features" --bin gitedit
cargo metadata --locked --format-version 1 --filter-platform "$target" --features "$features" > "$work_dir/metadata.json"
version=$(python3 -c 'import json, sys; print(next(package["version"] for package in json.load(sys.stdin)["packages"] if package["name"] == "gitedit"))' < "$work_dir/metadata.json")
target_dir=$(python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])' < "$work_dir/metadata.json")
binary="$target_dir/$target/release/gitedit"
package_name="gitedit-v$version-$target"
stage_dir="$work_dir/stage/$package_name"

mkdir -p "$stage_dir" "$work_dir/extracted" "$target_dir/dist"
install -m 755 "$binary" "$stage_dir/gitedit"
install -m 644 build/PACKAGE.md "$stage_dir/README.md"
install -m 644 LICENSE "$stage_dir/LICENSE"
cargo about generate --locked --fail --target "$target" --features "$features" \
    --config build/about.toml build/about.hbs --output-file "$stage_dir/THIRD_PARTY_LICENSES.html"

python3 - "$work_dir/metadata.json" "$stage_dir" <<'PY'
import json
from pathlib import Path
import shutil
import sys

packages = json.loads(Path(sys.argv[1]).read_text())["packages"]
stage_dir = Path(sys.argv[2])
for crate, relative_path, notice in [
    ("libgit2-sys", "libgit2/COPYING", "libgit2-COPYING"),
    ("libz-sys", "src/zlib/LICENSE", "zlib-LICENSE"),
]:
    manifest_path = next(package["manifest_path"] for package in packages if package["name"] == crate)
    shutil.copyfile(Path(manifest_path).parent / relative_path, stage_dir / notice)
PY

if [[ $target == *-linux-musl ]]; then
    program_headers=$(readelf -l "$binary")
    dynamic_section=$(readelf -d "$binary")
    if [[ $program_headers == *INTERP* || $dynamic_section == *NEEDED* ]]; then
        printf 'The Linux release binary must link statically.\n' >&2
        exit 1
    fi
    install -m 644 /usr/share/doc/musl/copyright "$stage_dir/musl-COPYRIGHT"
fi

archive="$work_dir/$package_name.tar.gz"
COPYFILE_DISABLE=1 tar -C "$work_dir/stage" -czf "$archive" "$package_name"
tar -xzf "$archive" -C "$work_dir/extracted"
packaged_binary="$work_dir/extracted/$package_name/gitedit"
cmp "$binary" "$packaged_binary"
reported_version=$("$packaged_binary" --version)
if [[ $reported_version != *" $version" ]]; then
    printf 'Expected version %s, got %s.\n' "$version" "$reported_version" >&2
    exit 1
fi
"$packaged_binary" --help >/dev/null

mv "$archive" "$target_dir/dist/"
printf '%s\n' "$target_dir/dist/$package_name.tar.gz"
