# SPIRALS — Development Process

Every task in Pipejoin follows SPIRALS. No exceptions. It is the order in which you think
before you touch anything.

## 1. SENSE — Understand current state

- Read the relevant code, `docs/adr/0001-init-vision.md`, and any local `docs/design/` and `docs/tickets/` notes.
- Identify what already exists, dependencies, and prior decisions.
- Check `git status` — the tree must be clean where the initiative will work.

## 2. PLAN — Design the approach

- Consider multiple approaches; record the chosen one and why.
- Break work into tickets ≤ 3 story points each, with clear acceptance criteria.
- Define success criteria and verification before coding (parity tests, benchmarks,
  byte-identical output, exit codes).

## 3. INQUIRE — Collaborate and validate

- Dispatch the relevant review perspectives (engineering manager, systems architect,
  product designer, QA) when subagents are available; challenge assumptions yourself
  otherwise.
- Surface gaps and resolve them before acting.
- Confirm the approach with the user at planning gates.

## 4. REFINE — Simplify ruthlessly

- Remove anything not load-bearing.
- Apply the 80/20 rule; split tickets over 3 points.
- Make the change surgical and keep the complexity ceiling in mind.

## 5. ACT — Execute with precision

- Delegate to the right specialist when available; otherwise implement directly.
- Work one ticket at a time; each ticket = one atomic commit.
- Follow SUPER while writing code and tests.

## 6. LEARN — Verify and measure

- Run the full gate: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` (or `just check` / `just test` once the workspace lands).
- Verify output byte-for-byte against the reference utility, including exit codes.
- Update the burndown and mark the matching todo item done in the same step.

## 7. SCAN — Check broadly

- Look for duplication you introduced and adjacent issues the change exposed.
- Confirm crate/operator boundaries stayed clean and `--explain` output still matches.
- Update docs that are now stale.

## Patterns

- **Feature addition:** sense neighbors and IR → plan integration → inquire scope → refine
  to MVP → act incrementally → learn from differential tests → scan for shared passes.
- **Bug fix:** sense root cause and failing input → plan minimal fix → inquire about
  regressions → refine to a precise test + diff → act → learn → scan sibling operators.
- **New operator:** sense reference coreutils/jq behavior and flags → plan parser adapter +
  operator trait + tests → inquire parity edge cases → refine scope → act → learn via
  differential fuzzing → scan reusable SIMD/scan helpers.
- **Performance work:** sense with `--explain` and benchmarks → plan the bottleneck fix →
  inquire about correctness risk → refine → act → learn with parity + before/after
  measurements → scan for regressions on other tiers.

## Key rules

- Every task follows SPIRALS, including documentation and release work.
- Push back on complexity when you see it — simplicity wins.
- Loop back when evidence contradicts the plan; SPIRALS is not strictly linear.
- No human-time estimates. Use story points and dependency phases.

See `super.md` for code principles, `workflow.md` for orchestration and gates, and
`~/code/super-spiral/` for the canonical write-up.
