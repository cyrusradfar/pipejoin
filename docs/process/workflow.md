# Development Workflow

How SUPER and SPIRALS apply day-to-day in Pipejoin.

## Orchestration commands

The Orchestrator runs the loop; specialists review and implement.

| Command | SPIRALS phase | Output |
| --- | --- | --- |
| `/orchestrate-plan <initiative>` | Sense → Plan → Inquire → Refine | `docs/design/<name>.md`, `docs/tickets/<name>.md`, `docs/tickets/<name>-burndown.md` (local-only, gitignored) |
| `/orchestrate-review <type>` | Inquire / approval gate | documented approvals and blockers |
| `/orchestrate-execute <initiative>` | Act → Learn → Scan | code, tests, atomic commits, updated burndown |
| `/orchestrate-release <version>` | Learn / Scan + release gate | `docs/checkpoint/<version>.md` (local-only, gitignored), tag, published artifacts |
| `/developer-writer <file or text>` | Learn / closeout | clear developer docs, ADRs, release notes, README prose |

Work docs under `docs/design/`, `docs/tickets/`, `docs/checkpoint/`, and `docs/launch/` are
ephemeral and gitignored. Commit only durable docs: ADRs in `docs/adr/`, the mission board,
process docs, benchmark records/reports, and repo READMEs.

Preferred flow: plan → review → execute → release. No code changes outside an approved
ticket unless the user explicitly directs otherwise.

## Open-source contributors

Community contributors work from [`docs/missions.md`](../missions.md). Pick a mission,
open an issue with its ID, branch `mission/m-xx-short-name`, write the failing parity test
first, and follow the mission's definition of done. Run the same gates as maintainers:
`just check`, `just parity`, `just parity-full`, and `just verify` before opening one PR
per mission. Design missions record the design in the mission issue, or in an ADR under
`docs/adr/` when the decision changes architecture or constraints, before implementation
starts. Maintainers keep the mission board and the README supported table current.

## Roles (when subagents are available)

```
Orchestrator (main session)
├── product-designer       — CLI UX, composability, simplicity
├── engineering-manager    — technical leadership, complexity gatekeeper
│   ├── systems-architect  — crate/module boundaries, IR design, Rust idioms
│   │   ├── runtime/jit engineers — mmap, OS-pipe fallback, Cranelift lowering
│   │   └── operator engineers    — Tier 1 SIMD operators
│   └── qa-engineer        — zero-trust verification, differential parity
└── developer-writer       — contributor docs, ADRs, release notes
```

Subagents do not share context — paste the paths, constraints, and acceptance criteria they
need. Disputes on architecture go to the engineering manager; everything unresolved goes to
the user.

## Orchestration rules

1. Run the full phase without pausing for permission between steps.
2. Never pause between tickets for permission; start the next ticket immediately.
3. Stop only on a structural blocker: missing/unauthenticated tool, destructive action
   needing confirmation, plan assumption proven false in a way that changes scope or
   correctness, or user interruption.
4. Present a blocker plainly: "Blocked by X. Resuming requires Y." Not as a question.
5. Track the local gitignored `docs/tickets/<name>-burndown.md` as the source of truth; the
   todo list mirrors it. Update both in the same step and re-sync from disk after
   compaction/resume.
6. Clean repo before starting work; one atomic commit per ticket; stage explicit paths.
7. Never amend a published commit. Never bypass safety or quality gates — fix the root cause.

## Quality gates

### Before implementation

- Tree clean where the initiative will touch; no unapproved scope.
- Success criteria and verification plan written down.
- Ticket ≤ 3 story points with acceptance criteria and dependencies.

### Per ticket (ACT / LEARN)

- Test first: the new test fails before implementation and passes after.
- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings` (complexity < 10)
- `cargo test` — 100% pass, no skipped/ignored tests without a tracked ticket
- Differential/parity checks for any operator behavior change
- One atomic commit; subject names the ticket
- Burndown updated (status, lint, tests, commit SHA)

Once the workspace and `justfile` land, prefer `just check` / `just test` / `just clippy`
recipes over raw toolchain calls, and update these gates if the recipes differ.

### Release gates (`/orchestrate-release`)

- Pre-flight clean tree and intended version confirmed.
- CI on the release commit is green; local gates above pass.
- Docs and `--help` output match implemented flags.
- Checkpoint written, version bumped consistently, tag created.

## Git workflow

- Check `git status` before every ticket; do not start on a dirty tree.
- Branches: `feature/`, `fix/`, `chore/`, `release/` (hyphens).
- Each ticket = one atomic commit; subject = ticket subject.
- Handoff: name the SPIRALS step, what is complete, what remains, blockers, and the next
  command or agent.

## Estimation

- Story points and file/function counts only.
- No human-time estimates. This project is built by AI in dependencies and phases.
- A ticket over 3 points gets split.

## Dates

Run `date '+%Y-%m-%d'` before writing any date in a doc, checkpoint, or commit. Never guess.
