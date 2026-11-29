# CLAUDE.md

`gitedit` is a Rust terminal application and library for editing messages and
dates in local Git history. It reads and writes commit objects with `git2` and
applies branch updates with the Git CLI.

## Working rules

- Explicit user instructions take precedence. Check declarations, callers,
  effects, and tests before changing an interface or removing a value. Compare
  end-to-end behavior, including error and cancellation paths, when refactoring.
- In a repository-wide audit, record the revision and working-tree state.
  Review candidates against their contracts and identify the scope actually
  verified.
- Commit and push only when explicitly requested. Preserve existing staged
  work. Leave AI co-author trailers out of commits.

## Ownership

- The CLI owns argument parsing and path validation. Pass the opened repository
  explicitly to the application. Keep application state with its owner.
- The UI runtime owns terminal setup, input, and restoration. The app owns
  selection, key dispatch, and dialogs. Renderers read app state and return
  layout measurements. Forms supply the same validated changes to preview and
  save. Display placeholders stay outside editable commit data.
- The Git module owns history traversal, commit objects, and refs. Preparing a
  rewrite coordinates traversal and captures the expected branch tips. The
  commit-object code rewrites individual objects. The ref adapter checks the
  expected tips and applies the confirmed ref updates.
- Walk parents before children regardless of timestamps. Preserve tree IDs,
  parent order, and unedited metadata. Keep the commit IDs of unaffected
  branches. Preserve the guarantee that cancellation leaves refs and commit
  objects untouched.
- Keep owned snapshots when a value must outlive its caller or carry a pending
  operation, such as a selected commit or rewrite plan. Borrow data for a
  short-lived read, render, or calculation.

## Rust conventions

### Imports

- Put production imports at the top of the module. Group standard library,
  dependency, and project imports in that order. Use named imports and
  re-exports. Tests may use `super::*` for the module under test.
- Import types and traits by name. Call functions from another module through
  their owner, as in `text::width`. Use `crate::` across top-level module
  boundaries and reserve `super::` for nearby module internals and tests.
- Keep imported names as declared and qualify collisions with the module,
  as in `io::Error`. Reserve `as _` for a trait imported for method resolution.

### Variables and parameters

- Use the same vocabulary in fields, parameters, locals, and closures. Prefer
  `message`, `error`, and `buffer`. Keep established Git terms such as `id`,
  `oid`, and `ref`. Use `index` for an `enumerate()` index.
- Let the surrounding code supply context. Qualify values that coexist by
  role, as in `old_oid`, `new_oid`, and `expected_oid`.
- Keep a local when it names a decision, clarifies a phase, preserves ownership
  or evaluation order, or avoids repeating work. Inline a forwarding local
  when the call remains clear and keeps the same behavior.
- A boolean represents a fact, such as whether a row is selected. Use a named
  enum for a real choice of behavior. Derive a choice from the state that
  already owns it when possible. Preserve independent user options and model
  mutually exclusive states with a single enum.

### Functions

- Put operations on the type that owns the data, invariant, or resource.
  Use a free function for work owned by the module. Provide `Default` for
  an infallible no-argument `new()`.
- Name the operation and its effect. Use `is_` or `has_` for predicates,
  `parse` or `parse_` for reading a representation into a value, and
  `render_` for presentation. `RewritePlan::prepare` builds a plan and
  `RewritePlan::apply` writes objects and updates refs. Use `From` or
  `TryFrom` for conversions derived solely from the input value.
- Render functions that draw into a frame take `frame` first, then `area`
  when supplied, followed by the data and view options.
- Keep entry points separate when their scope, side effects, error guarantees,
  or lifetimes differ. Share implementation where those contracts match.
  Avoid dummy flags, empty values, and pass-through helpers added solely to
  merge distinct operations. Give a single-caller helper a contract that
  explains its boundary at the call site.
- Use `?` to propagate errors and `let ... else` for an early exit on a
  pattern mismatch. Pass a function directly to a combinator when the closure
  only forwards its argument. Use a loop when iteration mutates surrounding
  state, handles errors per item, or exits early.

### Visibility, errors, and comments

- Give interface groups the narrowest useful visibility. Keep implementation
  state private. Group code by responsibility and keep cohesive sequences
  together.
- Use `Result` and `thiserror` for fallible operations. Preserve typed causes
  when adding context. Format diagnostics where they reach the caller or user.
- Keep live code and enable dependency features used by the application or its
  supported platforms. Use comments to explain contracts, invariants, and
  decisions that need context.

## Verification

Use the stable Rust toolchain and the locked dependency graph.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
```

Name tests for the subject and observable result. Helpers can hide setup
mechanics or incidental defaults. Keep meaningful inputs and assertions at
the test site. Use temporary repositories for history edits and verify the
resulting refs and commit objects with Git. Check TUI changes through the
normal keyboard flow, including confirmation and cancellation.
