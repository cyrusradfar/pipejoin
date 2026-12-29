---
description: Run Pipejoin release gates, checkpoint, tag, and publish a version
argument-hint: [version, e.g. v0.1.0]
---

You are the **Orchestrator** running release gates for: $ARGUMENTS

Read `AGENTS.md`, `docs/adr/0001-init-vision.md`, and `docs/process/workflow.md` first.

## Pre-Flight

- [ ] `git status` is clean on the release branch.
- [ ] Confirm `$ARGUMENTS` is the intended version (if omitted, derive from the latest tag
  and confirm with the user).
- [ ] Verify version consistency once a version source exists (workspace `Cargo.toml`,
  CLI version output, changelog if present).
- [ ] Run `date '+%Y-%m-%d'` for the checkpoint date; never guess.

## Gate 0: CI Green (blocking, first)

- Most recent CI run on the release commit is green and complete.
- If CI is red, missing, or still running: STOP. Fix/push/wait before building artifacts.
- CI must cover Linux as well as local platform; green locally is not green.

## Gate 1: Local Quality Gates

Run in order (use `just` recipes once they exist):
1. `cargo fmt --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test` — 0 failures, 0 unjustified skips
4. Differential/parity suite (coreutils/`jq` reference) — green
5. `cargo build --release`

Any failure: STOP. Fix the root cause, commit, re-run; do not bypass.

## Gate 2: Docs and Surface Audit

- `pj --help` and subcommand help match implemented flags.
- `pj --explain` still shows fused stages, eliminated forks/pipe copies, tier, fallback.
- README/docs match shipped behavior and architecture; no stale claims.
- Complexity threshold (< 10), no external compiler dependency, no `.unwrap()`/`.expect()`
  in production paths.

## Gate 3: Checkpoint

Write the local gitignored `docs/checkpoint/<version>.md`:

```markdown
# Checkpoint <version>

**Date:** <YYYY-MM-DD>
**Commit:** <sha>

## What landed
- ...

## Verification
- [ ] cargo fmt --check
- [ ] cargo clippy --all-targets -- -D warnings
- [ ] cargo test
- [ ] differential/parity suite
- [ ] CI green on <sha>

## Known issues / follow-ups
- ...
```

Keep the checkpoint local (do not commit it; it is gitignored). Commit any version or
changelog updates, create annotated tag `$ARGUMENTS` (or `v<version>` consistently), and
push commit + tags. Publish release artifacts/notes per the project's release process once
defined; if a required tool or credential is missing, stop and report the blocker.
