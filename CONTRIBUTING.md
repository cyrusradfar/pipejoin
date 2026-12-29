# Contributing to Pipejoin

Pipejoin is source-available under the [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE-MITNC), not OSI open source. The license defines who may use and redistribute the project. Read [`LICENSE-MITNC`](LICENSE-MITNC) before contributing.

There are two contribution paths: a manual workflow for any contributor, and an OpenCode workflow used by maintainers.

## Manual contributor workflow

The [mission board](docs/missions.md) lists PR-sized coverage work with scope, dependencies, and parity checks. Pick an unclaimed mission and keep the change scoped to that mission.

1. **Claim the mission.** Open a GitHub issue titled `Mission M-xx: <title>`, or comment on the existing issue for that ID, and state that you are taking it. Wait for a maintainer acknowledgment before starting large or design-first work. Design missions need agreement on the design in the issue before implementation code.
2. **Branch.** Branch from `main` as `mission/m-xx-short-name` (for example `mission/m-01-grep-x`).
3. **Read first.** Read [`AGENTS.md`](AGENTS.md), [`docs/adr/0001-init-vision.md`](docs/adr/0001-init-vision.md), the mission entry, and the existing operator and parity tests.
4. **Write the failing test first.** Add parity cases against the live host oracle (`/bin/sh -c` under `LC_ALL=C`) and `--explain` assertions before implementing. Keep supported behavior byte-identical on stdout and exit status; unsupported forms must stay on host fallback.
5. **Implement the smallest change.** Follow the crate boundaries: a command is a parser adapter plus an operator or lowering path; an optimization is an independent IR pass. Keep functions below cognitive complexity 10, no `.unwrap()` or `.expect()` in production paths, and rustdoc on public items.
6. **Run the gates.**
   - `just check` — formatting, strict Clippy, and all tests.
   - `just parity` — seeded differential parity against the live host.
   - `just parity-full` — larger seeded run plus pinned upstream corpus.
   - `just verify` — full check, parity smoke, and release build.
   - Relevant PTY/hook tests with `PJ_REQUIRE_SHELLS=1` when hooks change.
   - `just bench-suite-test` when benchmark tooling or generated outputs change.
7. **Update docs.** Update the supported table in `README.md`, `CHANGELOG.md` under `Unreleased`, and the mission board entry. Do not hand-edit generated reports, exports, or golden fixtures; change the generator and regenerate.
8. **Open the PR.** Use title `M-xx: <title>` and include `Closes #<issue>`. In the body, give parity evidence (stdout bytes and exit status, including edge cases), fallback cases, `--explain` before/after output, the gates you ran, and any benchmark changes. Keep custom exceptions out of the PR unless the mission explicitly requires them.

## Maintainer OpenCode workflow

Maintainers use the repository's OpenCode commands for planning, review, execution, and releases:

1. `/orchestrate-plan <initiative>` runs SENSE → PLAN → INQUIRE → REFINE and writes local, gitignored plan docs under `docs/design/`, `docs/tickets/`, and `docs/tickets/<name>-burndown.md`.
2. `/orchestrate-review <requirements|design|implementation|tests>` records approvals and blockers before work proceeds.
3. `/orchestrate-execute <initiative>` implements and verifies tickets non-stop, one atomic commit per ticket, updating the burndown in the same step.
4. `/orchestrate-release <version>` runs release gates, writes a local checkpoint note, tags, and publishes.
5. `/developer-writer <file or text>` rewrites developer-facing content for clarity without changing generated outputs.

Local design, ticket, and checkpoint files are not committed. Durable architecture decisions become ADRs under `docs/adr/`. The maintainer workflow follows the same parity, complexity, and gate rules as the manual path.

## Reporting bugs and proposing changes

- **Parity bug:** include the exact pipeline, input bytes or fixture, host tool and version, `pj` version, expected stdout bytes and exit status, actual output, and whether the input is regular-file or streamed.
- **New command or flag:** use the mission issue template in `.github/ISSUE_TEMPLATE/mission.md` or open a mission-board suggestion before implementation.
- **Security report:** do not open a public issue for a vulnerability that could bypass host fallback or corrupt data; contact the maintainer through the repository profile.
