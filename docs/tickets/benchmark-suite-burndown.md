# Agent Benchmark Suite Burndown

**Initiative:** benchmark-suite
**Design:** `docs/design/benchmark-suite.md`
**Tickets:** `docs/tickets/benchmark-suite.md`
**Total Story Points:** 35
**Status:** PLANNED — awaiting design review (0/13 tickets, 0/35 SP)

## Story Point Breakdown

| Ticket | Description | Points | Deps | Status | Lint | Tests | Commit | Owner |
| --- | --- | ---: | --- | --- | --- | --- | --- | --- |
| PJ-101 | Shared benchmark helper module (`benchmarks/common.rs`) | 2 | — | ⬜ Planned | — | — | — | — |
| PJ-102 | Suite driver, schemas, timing rigor, smoke lane | 3 | PJ-101 | ⬜ Planned | — | — | — | — |
| PJ-103 | Pinned corpora manifest, fetch, and slices | 3 | PJ-102 | ⬜ Planned | — | — | — | — |
| PJ-104 | Search & Extraction segment cases | 3 | PJ-103 | ⬜ Planned | — | — | — | — |
| PJ-105 | Analysis & Aggregation segment + cold/warm Tier 2 | 3 | PJ-103 | ⬜ Planned | — | — | — | — |
| PJ-106 | Fallback matrix, wrapper overhead, edge self-tests | 2 | PJ-102, PJ-105 | ⬜ Planned | — | — | — | — |
| PJ-107 | Docker Linux lane (primary) | 3 | PJ-102, PJ-103 | ⬜ Planned | — | — | — | — |
| PJ-108 | Multi-host merge and report generator v1 | 2 | PJ-104, PJ-105, PJ-106 | ⬜ Planned | — | — | — | — |
| PJ-109 | CI smoke, recipes, runbook docs | 2 | PJ-107, PJ-108 | ⬜ Planned | — | — | — | — |
| PJ-110 | Static routing census from real agent commands | 3 | PJ-103, PJ-109 | ⬜ Planned | — | — | — | — |
| PJ-111 | Coding command-mix replay and modeled savings | 3 | PJ-104, PJ-105, PJ-106, PJ-110 | ⬜ Planned | — | — | — | — |
| PJ-112 | Savings calculator and report integration | 3 | PJ-108, PJ-111 | ⬜ Planned | — | — | — | — |
| PJ-113 | Full runs, generated report snapshot, docs verification | 3 | PJ-101..PJ-112 | ⬜ Planned | — | — | — | — |
| **TOTAL** | | **35 SP** | | | | | | |

## Milestones

| Milestone | Tickets | SP | Exit criteria |
| --- | --- | ---: | --- |
| M0 Tooling and schemas | PJ-101..PJ-102 | 5 | Shared helper module, example driver, result schema, parity + plan gates, negative tests, offline smoke green |
| M1 Data lanes (local) | PJ-103..PJ-106 | 11 | Pinned external corpora verified; search + analysis cases with size sweep and cold/warm Tier 2; fallback matrix measured separately |
| M2 Docker and report | PJ-107..PJ-109 | 7 | Linux Docker lane green with container-local inputs and pinned image; deterministic multi-host report; CI smoke + runbook docs |
| M3 Coding-agent evidence | PJ-110..PJ-112 | 9 | Routing census funnel from NL2Bash + SWE-bench trajectories; pre-registered replay modeled savings; calculator with measured vs modeled labels |
| M4 Snapshot and close | PJ-113 | 3 | Full Linux + macOS runs, generated report + raw results committed, docs verified, AC-1..AC-12 met, burndown Done |

## Claim and Gate Reminders

- Headline speedups: **Measured** only (`faster` label, bootstrap CI lower bound > 1.0).
- Per-task and USD numbers: **Modeled** ranges with explicit assumptions; no token savings claim.
- Live agent A/B: **deferred**; gated by the census stop rule and user budget/API key.
- Every ticket: `just check` green; one atomic commit; burndown row updated in the same commit.
- Run `date '+%Y-%m-%d'` before writing dates.

## Execution Order

1. PJ-101 → PJ-102 (foundation).
2. PJ-103, then PJ-104 and PJ-105 in parallel; PJ-106 after PJ-102 + PJ-105.
3. PJ-107 (Docker) in parallel with PJ-104..PJ-106 once PJ-102/PJ-103 land.
4. PJ-108 → PJ-109 (report + CI/docs).
5. PJ-110 → PJ-111 → PJ-112.
6. PJ-113 closes the initiative.

Next ticket: **PJ-101** after design review sign-off.
