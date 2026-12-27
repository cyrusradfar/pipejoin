# Agent Benchmark Suite Burndown

**Initiative:** benchmark-suite
**Design:** `docs/design/benchmark-suite.md`
**Tickets:** `docs/tickets/benchmark-suite.md`
**Total Story Points:** 51
**Status:** DESIGN REVIEWED — all four reviewer perspectives approved, conditions closed; awaiting user approval (0/19 tickets, 0/51 SP)

## Story Point Breakdown

| Ticket | Description | Points | Deps | Status | Lint | Tests | Commit | Owner |
| --- | --- | ---: | --- | --- | --- | --- | --- | --- |
| PJ-101 | Shared benchmark helpers and linted gate (`benchmarks/common.rs`) | 2 | — | ⬜ Planned | — | — | — | — |
| PJ-102 | Core suite runner, raw schemas, validation and claim rules | 3 | PJ-101 | ⬜ Planned | — | — | — | — |
| PJ-103 | Runner verification: edge self-tests and negative fixtures | 3 | PJ-102 | ⬜ Planned | — | — | — | — |
| PJ-104 | Pinned corpus manifest and fetch/pin tooling | 3 | PJ-102 | ⬜ Planned | — | — | — | — |
| PJ-105 | Slice materialization and corpus docs/licenses | 2 | PJ-102, PJ-104 | ⬜ Planned | — | — | — | — |
| PJ-106 | Search & Extraction headline cases | 3 | PJ-102, PJ-105 | ⬜ Planned | — | — | — | — |
| PJ-107 | Analysis & Aggregation Tier 1 cases | 3 | PJ-102, PJ-105 | ⬜ Planned | — | — | — | — |
| PJ-108 | Tier 2 `awk` sum and cold/warm JIT cache mode | 2 | PJ-102, PJ-107 | ⬜ Planned | — | — | — | — |
| PJ-109 | Fallback matrix and wrapper overhead | 2 | PJ-102, PJ-105, PJ-108 | ⬜ Planned | — | — | — | — |
| PJ-110 | Docker image, pinned toolchain, offline smoke | 3 | PJ-102, PJ-103 | ⬜ Planned | — | — | — | — |
| PJ-111 | Docker full runner: container-local data, checksums, metadata | 3 | PJ-110, PJ-105..PJ-109 | ⬜ Planned | — | — | — | — |
| PJ-112 | Shared validated model and multi-host Markdown report v1 | 3 | PJ-106..PJ-109 | ⬜ Planned | — | — | — | — |
| PJ-113 | CI smoke, recipes, runbook v1 | 2 | PJ-103, PJ-110, PJ-112 | ⬜ Planned | — | — | — | — |
| PJ-114 | Static routing census from pinned sources | 3 | PJ-102, PJ-104 | ⬜ Planned | — | — | — | — |
| PJ-115 | Coding command-mix replay and modeled savings | 3 | PJ-106..PJ-109, PJ-114 | ⬜ Planned | — | — | — | — |
| PJ-116 | Savings calculator, sensitivity, report integration | 3 | PJ-112, PJ-115 | ⬜ Planned | — | — | — | — |
| PJ-117 | Presentation dataset export, data dictionary, chart specs | 3 | PJ-112, PJ-114, PJ-115, PJ-116 | ⬜ Planned | — | — | — | — |
| PJ-118 | Full runs and committed raw/presentation snapshot | 3 | PJ-101..PJ-117 | ⬜ Planned | — | — | — | — |
| PJ-119 | Report audit, AC verification, docs closeout, burndown | 2 | PJ-118 | ⬜ Planned | — | — | — | — |
| **TOTAL** | | **51 SP** | | | | | | |

## Milestones

| Milestone | Tickets | SP | Exit criteria |
| --- | --- | ---: | --- |
| M0 Tooling and verification | PJ-101..PJ-105 | 13 | Linted helper gate (incl. pure-std SHA-256); core runner; edge self-tests + negative fixtures; pinned corpus fetch; line-aligned slices + corpus docs |
| M1 Local data lanes | PJ-106..PJ-109 | 10 | Search + Tier 1 analysis cases; Tier 2 `analysis-sum` cold/warm; fallback/wrapper matrix as `results.tsv` rows |
| M2 Docker, report, CI | PJ-110..PJ-113 | 11 | Pinned image + offline smoke; full Docker lane with container-local data + metadata; shared validated model + report v1; CI smoke + runbook v1 |
| M3 Coding-agent evidence | PJ-114..PJ-116 | 9 | Routing census funnel from NL2Bash + snapshot; pre-registered replay modeled savings; calculator + sensitivity + report section |
| M4 Presentation export | PJ-117 | 3 | Tidy CSV/JSON export, manifest hashes, data dictionary, `charts.json` chart map, reconciliation + drift checks |
| M5 Snapshot and closeout | PJ-118..PJ-119 | 5 | Full Linux Docker + macOS runs; committed raw + export snapshot + report; AC-1..AC-13 audit, docs, burndown Done |

## Claim and Gate Reminders

- Headline speedups: measured rows with `headline_eligible=1`, `n >= 5`, CI low > 1.0 (`outcome=faster`). CI spanning 1.0 or n < 5 is `inconclusive` (no claim).
- Every row carries separate `evidence_class` (`measured`/`modeled`/`observed`) and `outcome` (`faster`/`inconclusive`/`regression`/`baseline`/`not_applicable`).
- Per-task and USD numbers: modeled ranges with assumptions and sensitivity; default-jobs arm is never priced; no token savings claim.
- Fallback/wrapper/self-test rows live in `results.tsv` with `case_class` and `exclusion_reason`; there is no separate `fallback.tsv`.
- Presentation export (`benchmarks/exports/<run-id>/`) is generated from the same validated model as the report; `--check` drift gates must pass.
- Live agent A/B: deferred; gated by the census stop rule (< 2.0% eligible share or median 0 eligible/task stops).
- Every ticket: `just check` green; one atomic commit; burndown row updated in the same commit. Run `date '+%Y-%m-%d'` before writing dates.

## Execution Order

1. PJ-101 → PJ-102 → PJ-103 (helper + runner + verification). PJ-104 → PJ-105 after PJ-102.
2. PJ-106, PJ-107, PJ-114 in parallel once their dependencies land; PJ-108 after PJ-107; PJ-109 after PJ-108.
3. PJ-110 → PJ-111 (Docker) in parallel with PJ-106..PJ-109; PJ-112 after PJ-106..PJ-109; PJ-113 after PJ-103, PJ-110, PJ-112.
4. PJ-115 after PJ-106..PJ-109 + PJ-114; PJ-116 after PJ-112 + PJ-115; PJ-117 after PJ-112, PJ-114, PJ-115, PJ-116.
5. PJ-118 → PJ-119 close the initiative.

Next ticket: **PJ-101** after user approval (see design §9 Approvals).
