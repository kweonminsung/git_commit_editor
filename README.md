# Git Commit Editor

`gitedit` is a terminal app for editing commit messages and dates in local Git
history.

## Download

When packages are published, download the one for your platform from
[GitHub Releases](https://github.com/kweonminsung/git_commit_editor/releases).
Run the downloaded binary with Git on your `PATH`.

```bash
./gitedit /path/to/repository
```

Run the binary from a Git repository to use the current directory.

## Usage

1. Select commits with **Space** and press **Enter** to choose an edit mode.
2. Edit a commit, replace messages in bulk, or adjust dates in UTC. Press
   **Enter** to review the rewrite.
3. Press **Ctrl+S** to apply or **Esc** to return to editing. Press **F1** for
   keyboard help.

> [!WARNING]
> Applying changes rewrites Git history and changes commit IDs.

## Screenshots

![Commit list with local branch names and two selected commits](assets/screenshots/commit-list.png)

![Before and after preview for replacing commit message prefixes](assets/screenshots/bulk-preview.png)

See the [build and test guide](build/BUILD.md) to build from source.

[MIT License](LICENSE)
