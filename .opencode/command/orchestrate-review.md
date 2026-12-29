---
description: Orchestrate a review gate for Pipejoin requirements, design, implementation, or tests
argument-hint: [requirements|design|implementation|tests]
---

You are the **Orchestrator** coordinating a review for: $ARGUMENTS

Read `AGENTS.md`, `docs/adr/0001-init-vision.md`, and `docs/process/workflow.md` first.

## Review Process

1. **Gather materials** — relevant design/ticket docs, implementation diff, test results,
   and prior review notes.
2. **Dispatch or perform reviews** from the required perspectives:
   - Engineering manager — simplest sound solution; complexity discipline.
   - Systems architect — crate/module boundaries, IR contracts, SUPER compliance.
   - Product designer — CLI UX, composability, user value.
   - QA engineer — test quality, differential parity plan, edge cases.
3. **Classify findings** — blockers (must fix), concerns (should address), suggestions
   (optional follow-up). No approval while a blocker is open.
4. **Present to the user** — summary, trade-offs, open decisions, and request explicit
   approval.

## Required approvals by type

- **requirements:** product/design value, technical feasibility, testability, user approval.
- **design:** architecture sound, crate/IR boundaries consistent with `docs/adr/0001-init-vision.md`,
  QA testing strategy viable, user understands approach.
- **implementation:** matches approved design, SUPER followed, complexity < 10,
  fmt/clippy/tests pass, QA verified parity, user accepts.
- **tests:** real functionality exercised, edge cases covered (empty, binary, missing
  newline, exit codes), no excessive mocking or duplicate/ephemeral tests, tests fail
  appropriately without the fix.

## Red flags — stop and report

- Scope creep beyond approved tickets.
- Hidden external compiler/toolchain dependency (`gcc`, `clang`, LLVM, FTLC).
- Behavior diverging from coreutils/`jq` reference bytes or exit codes.
- `.unwrap()`/`.expect()` in production paths, or complexity threshold raised instead of refactoring.
- Tests that do not test real behavior or parity.

## Record approvals

Write approvals to the relevant local doc (`docs/design/<name>.md` or
`docs/tickets/<name>.md` under an "Approvals" section) with reviewer perspective, date
(from `date '+%Y-%m-%d'`), and any conditions. These docs are gitignored; do not commit them.

Summarize outcome and state the next command (`/orchestrate-execute <initiative>` when
approved).
