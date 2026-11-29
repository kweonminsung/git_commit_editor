# Git Commit Editor

Lightweight TUI Git commit editor

Saving edits requires the Git command-line tool on `PATH`.

> [!WARNING]
> Using this tool will rewrite Git history. Make sure you understand the implications of rewriting history before using it.

```bash
gitedit

gitedit --help

gitedit <file-path>
```

## End-to-end tests

Run on macOS or Linux with Rust, Git, Bash, and Expect installed.

```bash
bash scripts/e2e/run_e2e_test.sh
```

The suite builds `gitedit`, drives its keyboard flows in a pseudo-terminal,
and checks the resulting Git history in temporary repositories. When a test
fails, the runner prints the path to its fixtures and terminal logs.
