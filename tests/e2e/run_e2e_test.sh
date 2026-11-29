#!/usr/bin/env bash
set -euo pipefail

if [[ $# -gt 1 ]]; then
    printf 'Usage: bash tests/e2e/run_e2e_test.sh [gitedit-binary]\n' >&2
    exit 2
fi

if [[ $# -eq 1 ]]; then
    if [[ ! -f $1 || ! -x $1 ]]; then
        printf 'gitedit is not executable at %s.\n' "$1" >&2
        exit 2
    fi
    binary=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
fi

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
cd "$script_dir/../.."

for command in git expect; do
    if ! command -v "$command" >/dev/null; then
        printf 'E2E tests require %s on PATH.\n' "$command" >&2
        exit 1
    fi
done

if [[ $# -eq 0 ]]; then
    target_dir=${CARGO_TARGET_DIR:-target}
    cargo build --locked --bin gitedit --target-dir "$target_dir"
    binary=$(cd "$target_dir" && pwd)/debug/gitedit
fi
if [[ ! -x $binary ]]; then
    printf 'gitedit is not executable at %s.\n' "$binary" >&2
    exit 1
fi

git_env_vars=$(git rev-parse --local-env-vars)
while IFS= read -r variable_name; do
    unset "$variable_name"
done <<< "$git_env_vars"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME='E2E Author' GIT_AUTHOR_EMAIL=author@example.invalid
export GIT_COMMITTER_NAME='E2E Committer' GIT_COMMITTER_EMAIL=committer@example.invalid
export TERM=xterm-256color TZ=UTC

source "$script_dir/cases.sh"

temp_dir=${TMPDIR:-/tmp}
work_dir=$(mktemp -d "${temp_dir%/}/gitedit-e2e.XXXXXXXX")
finish() {
    if [[ $1 -eq 0 ]]; then
        rm -rf -- "$work_dir"
    else
        printf 'E2E fixtures and logs are in %s\n' "$work_dir" >&2
    fi
}
trap 'finish "$?"' EXIT

for test_case in \
    startup_errors empty_repository paste_message narrow_confirm single_message single_date \
    batch_message regex_retry merge_history batch_date cancel_rewrite ref_conflict shallow_history
do
    printf 'Running %s\n' "$test_case"
    (
        mkdir "$work_dir/$test_case"
        cd "$work_dir/$test_case"
        git init -q --initial-branch=main --object-format=sha1 --template= 'test repository'
        cd 'test repository'
        "$test_case"
        assert_git '' status --porcelain
        git fsck --no-dangling
    )
done

printf 'All E2E tests passed.\n'
