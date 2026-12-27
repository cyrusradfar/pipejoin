# Launch MVP Burndown

**Initiative:** launch-mvp (Pipejoin v0.1.0)
**Design:** `docs/design/launch-mvp.md`
**Tickets:** `docs/tickets/launch-mvp.md`
**Total Story Points:** 62
**Status:** NOT STARTED (planning deliverables committed; execution awaits review approval)

## Story Point Breakdown

| Ticket | Description | Points | Deps | Status | Lint | Tests | Commit | Owner |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| PJ-001 | Workspace scaffold, lint baseline, justfile | 2 | — | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-002 | CI and release artifact workflow | 2 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-003 | CLI contract skeleton | 1 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-004 | Pipeline lexer and fallback detection | 3 | PJ-003 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-005 | Typed IR and pass framework | 3 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-006 | Command adapter registry | 2 | PJ-004, PJ-005 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-007 | Input, line scanner, buffered output | 3 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-008 | Fused operator engine and exit semantics | 3 | PJ-005, PJ-007 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-009 | `cat` source and identity | 2 | PJ-006, PJ-007, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-010 | `grep` literal filter | 2 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-011 | `cut` field projector | 2 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-012 | `awk` field projection (Tier 1) | 2 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-013 | `sort` operator | 3 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-014 | `uniq` and `wc -l` aggregates | 2 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-015 | `head` limit operator | 1 | PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-016 | `jq -r` simple path projection | 3 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-017 | `--explain` renderer | 2 | PJ-005, PJ-006 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-018 | Hybrid OS-pipe orchestrator and whole fallback | 3 | PJ-004, PJ-006, PJ-008, PJ-017 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-019 | Cranelift numeric kernel compiler | 3 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-020 | Content-addressed JIT artifact cache | 3 | PJ-019 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-021 | `awk` numeric sum via Tier 2 | 3 | PJ-006, PJ-008, PJ-019, PJ-020 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-022 | Differential parity harness and fuzz suite | 3 | PJ-009..PJ-016, PJ-018, PJ-021 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-023 | Benchmarks, fixture generator, demo command | 2 | PJ-010, PJ-012, PJ-014, PJ-016, PJ-021 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-024 | README, launch narrative, install script | 2 | PJ-003, PJ-023 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-025 | Homebrew tap and cargo install verification | 2 | PJ-002, PJ-024 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-026 | Release v0.1.0 checkpoint and launch package | 3 | PJ-001..PJ-025 | ⏳ Pending | ❌ | ❌ | — | — |
| **TOTAL** | | **62 SP** | | | | | | |

## Milestones

| Milestone | Tickets | SP | Exit criteria |
| --- | --- | --- | --- |
| M0 Bootstrap | PJ-001..PJ-003 | 5 | Workspace, lint gate, CI, CLI contract green |
| M1 Parse and plan | PJ-004..PJ-006 | 8 | Lexer, IR/passes, registry tested |
| M2 Fused Tier 1 runtime | PJ-007..PJ-017 | 25 | All Tier 1 operators + explain pass parity |
| M3 Fallback and Tier 2 | PJ-018..PJ-021 | 12 | Hybrid OS pipes + awk sum JIT/cache pass |
| M4 Verify and launch | PJ-022..PJ-026 | 12 | Parity/bench/README/release ready |

## Quality Standards

**MANDATORY: 100% pass rate**

- [ ] `cargo fmt --check` passes (zero diff)
- [ ] `cargo clippy --all-targets -- -D warnings` passes (zero warnings)
- [ ] Complexity < 10 (threshold 9); no exceptions, split helpers
- [ ] No `.unwrap()` / `.expect()` in production paths
- [ ] `just test` passes 100%; no skipped/ignored tests without a tracked ticket
- [ ] `just verify` passes after PJ-022 (adds differential parity + build)
- [ ] No hardcoded byte fixtures that should be differential; edge fixtures are pinned intentionally
- [ ] Each ticket = one atomic commit; burndown updated in the same step
- [ ] No TODO/FIXME comments in production code without a ticket reference

## Execution Readiness

- [x] Design written: `docs/design/launch-mvp.md` (Status: Proposed)
- [x] Tickets written: `docs/tickets/launch-mvp.md`
- [x] Burndown written (this file)
- [x] Private repo created: `cyrusradfar/pipejoin` (planning commit)
- [ ] User approves requirements/design/tickets (`/orchestrate-review design`)
- [ ] Toolchain verified in repo: workspace + justfile + CI (PJ-001/PJ-002)
- [ ] Quality gates defined per ticket (lint + parity tests)
- [ ] Dependencies mapped (see table)
- [ ] User go-ahead gates recorded for public release/tap at PJ-025/PJ-026

## Approvals

| Gate | Reviewer | Status | Date | Notes |
| --- | --- | --- | --- | --- |
| Requirements/UX | product-designer perspective | ✅ Reviewed in plan | 2026-12-26 | Scope narrowed to log + JSONL demo; no hooks/site in v0.1 |
| Technical design | systems-architect / EM perspective | ✅ Reviewed in plan | 2026-12-26 | Two simple passes; Tier 2 reduced to one awk sum form; host-native parity |
| QA | qa-engineer perspective | ✅ Reviewed in plan | 2026-12-26 | Edge list, differential fuzz, fallback/cache tests, cross-platform CI |
| User sign-off | user | ⏳ Pending | — | Approve via `/orchestrate-review design` |

## Handoff Tracking

- [ ] PJ-001..PJ-003 → M0 bootstrap complete, CI green
- [ ] PJ-004..PJ-006 → parse/IR/registry complete
- [ ] PJ-007..PJ-017 → Tier 1 operators and explain complete
- [ ] PJ-018..PJ-021 → hybrid fallback and Tier 2 complete
- [ ] PJ-022..PJ-026 → parity, benchmark, docs, release package complete
- [ ] Public go-ahead obtained before PJ-025/PJ-026 external actions

## Known Constraints / Decisions Recorded

- Host-native output layout + C-locale byte semantics (documented; jq 1.7.1 pinned).
- `sort` is in-memory for v0.1; external sort deferred.
- Tier 2 v0.1 covers one `awk` numeric sum form; JIT errors fall back to host awk.
- Repo stays private until explicit user approval at release time.
- No human-time estimates; story points and dependency phases only.
