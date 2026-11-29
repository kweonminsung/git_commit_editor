# gitedit

Lightweight TUI Git commit editor. The same package also provides a Rust
library for reading local Git history and editing commit messages and dates.

## Use from Rust

Disable default features to build only the library:

```toml
[dependencies]
gitedit = { version = "0.1.1", default-features = false }
```

Pass a repository path and the full SHA-1 commit ID. This example prints the
plan and applies it when given `--apply`.

```no_run
use gitedit::{CommitEdit, Repository};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().ok_or("expected a repository path")?;
    let id = args.next().ok_or("expected a commit ID")?;
    let id = id.to_str().ok_or("expected a hexadecimal commit ID")?.parse()?;
    let repository = Repository::open(path)?;
    let plan = repository.prepare_rewrite([CommitEdit {
        id,
        message: Some("Update the commit message".into()),
        dates: None,
    }])?;

    println!("{} commits to rewrite", plan.commit_count());
    println!("Branches: {:?}", plan.affected_branches().collect::<Vec<_>>());
    println!("Signatures to remove: {}", plan.signatures_removed());
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--apply")) {
        plan.apply()?;
    }
    Ok(())
}
```

`Repository::commits` lists commits reachable from local branches in
parent-first order. For date edits, use whole-second `chrono::DateTime<Utc>`
values in `CommitEdit::dates`. The original Git timezone offsets are preserved.

Preparing or dropping a plan leaves refs and commit objects intact. The
library uses `git2` to read history and work with commit objects. Applying a
nonempty plan calls `git update-ref` to update branch tips and requires Git on
`PATH`.

The ref transaction locks all affected branches and checks their tips against
the values captured in the plan. If any tip has changed or a ref cannot be
locked, the transaction aborts before updating the refs. A failed apply can
leave newly written commit objects unreachable.

## Use from the terminal

The default `cli` feature builds the `gitedit` executable. Download a
[GitHub release](https://github.com/kweonminsung/gitedit/releases) for your
platform or run `cargo install gitedit --locked` after the crate is published.
