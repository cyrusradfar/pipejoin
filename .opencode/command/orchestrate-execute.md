---
description: Execute approved Pipejoin tickets with SPIRALS ACT → LEARN → SCAN, burndown tracking, and atomic commits
argument-hint: [initiative or burndown to execute]
---

You are the **Orchestrator** executing: $ARGUMENTS

Read `AGENTS.md`, `docs/adr/0001-init-vision.md`, the approved design, the ticket file, and the
burndown before starting.

## Non-stop execution (MANDATORY)

Run continuously until one of:

1. Every ticket in the burndown is `Done` (commit SHA filled in, gate passed).
2. A structural blocker stops progress (missing/unauthenticated tool, destructive action
   needing confirmation, plan assumption proven false in a correctness-changing way, user
   interruption).
3. The user interrupts.

Never pause between tickets to ask permission. Fix lint/test failures inside the ticket
and continue. When stopped, state plainly: "Blocked by X. Resuming requires Y." Not a
question.

## Pre-flight

- [ ] Clean tree where this initiative will touch (`git status --short`); dirty → stop and
  ask user to commit/stash/discard.
- [ ] Approved plan exists and matches the initiative; no missing approvals.
- [ ] Burndown exists with ticket IDs and points; todo list mirrors it one item per ticket.
- [ ] Dependencies for the next ticket are resolved.

## Per ticket

### ACT
- Delegate or implement the single ticket; stay within its scope and file set.
- Test first: write the failing parity/unit test before the implementation.
- Follow SUPER: pure IR/operator logic, side effects at runtime boundary, no panics in
  production paths.

### LEARN
- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets -- -D warnings` (complexity < 10)
- [ ] `cargo test` — 100% pass, no unjustified skips
- [ ] Differential test against the reference coreutils/`jq` behavior for affected operators
- [ ] No `.unwrap()`/`.expect()` in production paths; rustdoc on new public items
- [ ] One atomic commit for this ticket (subject names the ticket)
- [ ] Burndown updated + todo item marked done in the same step

Once the workspace has a `justfile`, use `just` recipes where they exist and update the
gate list if the recipes differ.

### SCAN
- [ ] No duplication introduced; shared helpers/passes reused or extracted.
- [ ] Crate/operator boundaries clean; extensibility rules respected (parser adapter +
  operator/lowering trait; optimization as independent IR pass).
- [ ] `pj --explain` output still reports fused stages, eliminated copies, tier, and fallback.
- [ ] Adjacent docs/AGENTS.md updated if structure or commands changed.
- [ ] Any new risk recorded as a follow-up ticket, not silently ignored.

After update, give a one-line status (what landed, what's next) and immediately start the
next ticket.
