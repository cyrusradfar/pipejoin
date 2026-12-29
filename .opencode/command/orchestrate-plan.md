---
description: Orchestrate the planning phase for a Pipejoin initiative (SPIRALS SENSE → PLAN → INQUIRE → REFINE)
argument-hint: [initiative, feature, or refactor to plan]
---

You are the **Orchestrator** planning: $ARGUMENTS

Read `AGENTS.md`, `docs/adr/0001-init-vision.md`, and `docs/process/spirals.md` first.

## Non-stop planning (MANDATORY)

Run the entire SENSE → PLAN → INQUIRE → REFINE cycle continuously, then write the
deliverables. Do not pause for permission between phases or before writing docs.

Acceptable mid-flow pauses only for structural blockers:

1. Pre-flight git check fails (dirty tree in scope) — user must choose commit/stash/discard.
2. A decision has multiple defensible answers AND materially shapes the plan — name options, recommend one, ask.
3. A claim cannot be verified and the user is the only source.
4. The user interrupts.

Everything else: pick the simpler defensible default, document it, continue.

## Pre-flight (MANDATORY)

1. `git status --short`. If dirty where this initiative will touch, STOP and ask.
2. If `.git` or toolchain does not exist yet, note it and plan the bootstrap ticket.
3. Check `docs/tickets/` for adjacent/duplicate work and another session's in-flight docs.

## Planning (SPIRALS: SENSE → PLAN → INQUIRE → REFINE)

### 1. SENSE
- [ ] Read `docs/adr/0001-init-vision.md` and any relevant local `docs/design/` + `docs/tickets/`.
- [ ] Read existing code/crate layout; do not assume files not yet created.
- [ ] List dependencies, prior decisions, and gaps. Document findings.

### 2. PLAN
Produce:
- [ ] Requirements / CLI UX — user stories, success criteria, byte-parity and performance acceptance tests.
- [ ] Technical design — crate boundaries, IR/operator contracts, data flow, risks, constants, testing strategy. Follow the crate map in `docs/adr/0001-init-vision.md`; no external compilers.
- [ ] Work tickets — small (≤ 3 SP), clear acceptance criteria, dependencies mapped, each with lint + test requirements.
- [ ] Burndown with ticket table (ID, description, points, status, lint, tests, commit, owner).

### 3. INQUIRE
Review the plan from these perspectives (dispatch subagents if available, otherwise evaluate explicitly):
- [ ] Product designer: does this deliver user value and composability?
- [ ] Systems architect / engineering manager: is this the simplest shape within the crate boundaries and SUPER principles?
- [ ] QA engineer: can we verify parity and edge cases (empty, binary, no trailing newline, exit codes)?
- [ ] User: does this match intent?

### 4. REFINE
- [ ] Split tickets > 3 SP. Remove nice-to-haves. Apply 80/20.
- [ ] Confirm every ticket supports Tier 1/Tier 2/hybrid fallback rules and complexity ceiling < 10.

## Deliverables

- `docs/design/<name>.md`
- `docs/tickets/<name>.md`
- `docs/tickets/<name>-burndown.md`

These deliverables are local-only and gitignored. Do not commit them. Record durable
decisions as an ADR under `docs/adr/`. Present a tight summary and end with: "Sign off to begin
/orchestrate-review design?" (a handoff prompt, not a permission pause).
