# gitedit

Lightweight TUI Git commit editor. Edit commit messages and dates in local Git
history.

## Download

When a package is available for your platform, download it from
[GitHub Releases](https://github.com/kweonminsung/gitedit/releases).
Extract the archive and run `gitedit` from the extracted directory. Saving
changes requires Git on your `PATH`.

```bash
./gitedit /path/to/repository
```

Omit the path when running from the repository you want to edit.

## Use as a Rust library

The `gitedit` crate can list commits, preview a rewrite, and apply message or
date edits. Use `default-features = false` to build only the library. See the
[Rust usage example](docs/lib.md).

## Usage

1. Select commits with **Space** and press **Enter** to choose an edit mode.
2. Make your changes and press **Enter** to review the rewrite.
3. Press **Ctrl+S** to apply or **Esc** to return to the editor. Press **F1**
   to see the keys for the current mode.

> [!WARNING]
> Saving rewrites Git history. It changes the IDs of edited commits and can
> change the IDs of their descendants.

## Features

### Select commits across branches

Labels identify local branch tips. Yellow marks the current row, and blue
marks selected commits. Press **Ctrl+A** to select all or clear the selection
once all commits are selected.

![Commit list with local branch names and two selected commits](assets/screenshots/commit-list.png)

### Edit a single commit

Type or paste a multiline commit message. You can also set the author and
committer timestamps to a specific date and time in UTC.

![Single-commit editor with a message subject and body, plus UTC date and time fields](assets/screenshots/single-edit.png)

### Replace messages in bulk

Find literal text or enable **Use Regex** to search with a pattern and use
capture groups in the replacement. Use **Case Sensitive** to match case and
**Search All Matches** to replace every match per message. Compare the results
in **Before** and **After**.

![Before and After panes showing fix replaced with chore in two selected messages](assets/screenshots/bulk-preview.png)

### Shift commit dates

Shift the author and committer timestamps of selected commits by years,
months, days, hours, minutes, or seconds. The preview uses UTC, and each
timestamp keeps its original time zone offset when saved.

![Date preview showing a one-month shift from January 31 to February 28 and from March 15 to April 15](assets/screenshots/date-preview.png)

### Review the rewrite

The confirmation counts the commits to rewrite, local branches to update, and
any signatures to remove. Applying a rewrite preserves file snapshots and
merge parent order and updates affected branches in one transaction.

<img src="assets/screenshots/rewrite-confirmation.png" alt="Confirmation showing three commits to rewrite, two local branches to update, and one signature to remove" width="640">

For source builds and tests, see the [build and test guide](build/BUILD.md).

[MIT License](LICENSE)
