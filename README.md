# Git Commit Editor

`gitedit` is a terminal app for editing commit messages and dates in local Git
history. Select the commits you want to change, review the result, and apply the
rewrite from your keyboard.

## Install and run

You need stable Rust, Git on your `PATH`, and an interactive terminal at least
32 columns wide and 10 rows high. Install the binary from a checkout of this
repository.

```bash
cargo install --locked --path .
```

Then open the current repository or pass a repository path.

```bash
gitedit
gitedit /path/to/repository
gitedit --help
```

To try the app directly from this checkout, run `cargo run --locked -- /path/to/repository`.

## Edit history

1. Move through the history with the arrow keys. Names in brackets mark the
   tips of local branches. Press **Space** to select individual commits, or
   **Ctrl+A** to select all.
2. Press **Enter** and choose an edit mode.
3. Make your changes and press **Enter** to review how many commits will be
   rewritten and how many local branches will be updated. The confirmation
   shows how many commit signatures will be removed when applicable.
4. Press **Ctrl+S** in the confirmation to apply the rewrite, or **Esc** to
   return to the draft.

| Mode | What you can edit |
| --- | --- |
| Single commit | Edit the full message, including its body, and set an absolute date and time. Use **Ctrl+J** to insert a newline and **Tab** to move between fields. |
| Replace messages | Find and replace text in the selected messages. Enable **Regex** for patterns and capture groups. **All matches** applies the replacement to every match in each selected message. |
| Adjust dates | Shift the selected commits by years, months, days, hours, minutes, or seconds. The preview shows the adjusted date before you apply it. |

For example, to rename a prefix in selected messages, enable **Regex**, enter
`^fix: (.+)$` in **Find**, and enter `chore: $1` in **Replace**. Use **Tab** to move
between the batch inputs and preview, or **F1** to see the keys for the current
screen. In the preview, `>` is the cursor, `*` marks a selected commit, and `+`
marks a change.

Dates are shown and edited in UTC. For an absolute date edit, both the author
and committer get the entered time. Batch date adjustments shift both original
timestamps. Each Git timestamp retains its original timezone offset.

> [!WARNING]
> Applying an edit changes commit IDs, including those of any descendants that
> must point to a new parent. Coordinate changes to shared history before
> applying them.

## Development and tests

```bash
cargo fmt --all --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
bash tests/e2e/run_e2e_test.sh
```

The end-to-end suite requires Bash and Expect on Linux or macOS. It drives the
compiled binary in a pseudo-terminal, uses a fresh Git repository for
each scenario, and checks the resulting commits, refs, and failure paths.
On failure it prints the location of the test repository and diagnostic logs.

[GitHub Actions](.github/workflows/ci.yml) runs these checks on Linux and macOS
for pull requests and pushes targeting `develop` or `main`.
[Renovate](renovate.json) opens dependency updates against `develop`. Major
updates require manual review.

## License

[MIT](LICENSE)
