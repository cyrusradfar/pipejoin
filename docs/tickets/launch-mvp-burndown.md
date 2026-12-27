# Launch MVP Burndown

**Initiative:** launch-mvp (Pipejoin v0.1.0)
**Design:** `docs/design/launch-mvp.md`
**Tickets:** `docs/tickets/launch-mvp.md`
**Total Story Points:** 73
**Status:** NOT STARTED (planning deliverables committed; execution awaits review approval)

## Story Point Breakdown

| Ticket | Description | Points | Deps | Status | Lint | Tests | Commit | Owner |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| PJ-001 | Workspace scaffold, lint baseline, justfile | 2 | — | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-002 | CI and release artifact workflow | 2 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-003 | CLI contract skeleton (`--jobs`, `--explain`) | 1 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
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
| PJ-016 | `tail` window operator | 1 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-017 | `tr` byte translator | 2 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-018 | `sed -n` line-range selector | 2 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-019 | `jq -r` simple path projection | 3 | PJ-006, PJ-008 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-020 | `--explain` renderer | 2 | PJ-005, PJ-006 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-021 | Data-parallel fused chunk executor | 3 | PJ-003, PJ-007, PJ-008, PJ-010..PJ-012, PJ-017, PJ-019, PJ-020 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-022 | Parallel sort merge | 3 | PJ-013, PJ-021 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-023 | Hybrid OS-pipe orchestrator and whole fallback | 3 | PJ-004, PJ-006, PJ-008, PJ-020 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-024 | Cranelift numeric kernel compiler | 3 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-025 | Content-addressed JIT artifact cache | 3 | PJ-024 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-026 | `awk` numeric sum via Tier 2 | 3 | PJ-006, PJ-008, PJ-024, PJ-025 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-027 | Differential parity harness and fuzz suite | 3 | PJ-009..PJ-023, PJ-026 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-028 | Benchmarks, fixture generator, demo command | 2 | PJ-010, PJ-012, PJ-014, PJ-017, PJ-019, PJ-021, PJ-022, PJ-026 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-029 | README, launch narrative, install script | 2 | PJ-003, PJ-028 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-030 | Homebrew tap and cargo install verification | 2 | PJ-002, PJ-029 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-031 | Release v0.1.0 checkpoint and launch package | 3 | PJ-001..PJ-030 | ⏳ Pending | ❌ | ❌ | — | — |
| **TOTAL** | | **73 SP** | | | | | | |

## Milestones

| Milestone | Tickets | SP | Exit criteria |
| --- | --- | --- | --- |
| M0 Bootstrap | PJ-001..PJ-003 | 5 | Workspace, lint gate, CI, CLI contract (`--jobs`, `--explain`) green |
| M1 Parse and plan | PJ-004..PJ-006 | 8 | Lexer, IR/passes, registry tested |
| M2 Fused Tier 1 runtime and parallelism | PJ-007..PJ-022 | 36 | All Tier 1 operators (`tail`, `tr`, `sed -n` included), explain with parallel plan, parallel prefix and parallel sort pass parity |
| M3 Fallback and Tier 2 | PJ-023..PJ-026 | 12 | Hybrid OS pipes + awk sum JIT/cache pass |
| M4 Verify and launch | PJ-027..PJ-031 | 12 | Jobs-matrix parity, benchmark scaling, README, release ready |

## Quality Standards

**MANDATORY: 100% pass rate**

- [ ] `cargo fmt --check` passes (zero diff)
- [ ] `cargo clippy --all-targets -- -D warnings` passes (zero warnings)
- [ ] Complexity < 10 (threshold 9); no exceptions, split helpers
- [ ] No `.unwrap()` / `.expect()` in production paths
- [ ] `just test` passes 100%; no skipped/ignored tests without a tracked ticket
- [ ] `just verify` passes after PJ-027 (adds differential parity + build)
- [ ] No hardcoded byte fixtures that should be differential; edge fixtures are pinned intentionally
- [ ] Each ticket = one atomic commit; burndown updated in the same step
- [ ] No TODO/FIXME comments in production code without a ticket reference
- [ ] Fully supported pipelines produce identical stdout + exit status for `--jobs 1`, default jobs, `--jobs 4`, and the host reference
- [ ] Parallel path tested at/above threshold; every serial reason tested; bounded channels, stop-flag cleanup, and no deadlock/zombie/worker leak in tests
- [ ] `tail`, `tr`, `sed -n` edge cases are in the differential parity harness (not only fixed examples)

## Execution Readiness

- [x] Design written: `docs/design/launch-mvp.md` (Status: Proposed)
- [x] Tickets written: `docs/tickets/launch-mvp.md`
- [x] Burndown written (this file)
- [x] Private repo created: `cyrusradfar/pipejoin` (planning commit)
- [ ] User approves requirements/design/tickets (`/orchestrate-review design`)
- [ ] Toolchain verified in repo: workspace + justfile + CI (PJ-001/PJ-002)
- [ ] Quality gates defined per ticket (lint + parity tests)
- [ ] Dependencies mapped (see table)
- [ ] User go-ahead gates recorded for public release/tap at PJ-030/PJ-031

## Approvals

| Gate | Reviewer | Status | Date | Notes |
| --- | --- | --- | --- | --- |
| Requirements/UX | product-designer perspective | ✅ Reviewed in plan | 2026-12-26 | Added agent/subagent command audit (`tail`, `tr`, `sed -n`) and data-parallel fast path (`--jobs`); log + JSONL demo; no hooks/site in v0.1 |
| Technical design | systems-architect / EM perspective | ✅ Reviewed in plan | 2026-12-26 | Two passes; Tier 2 one awk sum; host-native parity; pure parallel planner + `chunk_safe` metadata; scoped threads + bounded ordered channels; parallel sort exact comparator; FP sum serial |
| QA | qa-engineer perspective | ✅ Reviewed in plan | 2026-12-26 | Edge list, differential fuzz, fallback/cache tests, cross-platform CI; jobs matrix (1/default/4 vs host), chunk-boundary, jq error-order, sort-tie tests, explain snapshots |
| User sign-off | user | ⏳ Pending | — | Approve via `/orchestrate-review design` |

## Handoff Tracking

- [ ] PJ-001..PJ-003 → M0 bootstrap complete, CI green
- [ ] PJ-004..PJ-006 → parse/IR/registry complete
- [ ] PJ-007..PJ-022 → Tier 1 operators, explain, parallel prefix and parallel sort complete
- [ ] PJ-023..PJ-026 → hybrid fallback and Tier 2 complete
- [ ] PJ-027..PJ-031 → jobs-matrix parity, benchmark scaling, docs, release package complete
- [ ] Public go-ahead obtained before PJ-030/PJ-031 external actions

## Known Constraints / Decisions Recorded

- Host-native output layout + C-locale byte semantics (documented; jq 1.7.1 pinned).
- Parallel fast path applies only to fully supported pipelines with a single regular input ≥ 8 MiB (default threshold; explicit `--jobs 1..=256`, `1` serial). Small, streamed, multiple-file, and fallback-present pipelines run serial.
- Chunk-safe prefix operators in v0.1: literal `grep`, `cut`, `awk` field print, `jq -r` path, `tr` translate/`-d`. `tr -s` is not chunk-safe; `awk` sum stays serial (floating-point order affects byte parity).
- Parallel execution uses ordered chunk collection with bounded per-worker channels; memory is bounded by workers × (scratch + 2 batches), not input size.
- `sort` is in-memory for v0.1; parallel chunk sort + merge applies at ≥ 8 MiB collected bytes; external sort deferred.
- Tier 2 v0.1 covers one `awk` numeric sum form; JIT errors fall back to host awk.
- Repo stays private until explicit user approval at release time.
- No human-time estimates; story points and dependency phases only.
