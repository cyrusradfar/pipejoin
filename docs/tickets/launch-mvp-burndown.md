# Launch MVP Burndown

**Initiative:** launch-mvp (Pipejoin v0.1.0)
**Design:** `docs/design/launch-mvp.md`
**Tickets:** `docs/tickets/launch-mvp.md`
**Total Story Points:** 73
**Status:** NOT STARTED (design review completed 2026-12-26; awaiting user sign-off)

## Story Point Breakdown

| Ticket | Description | Points | Deps | Status | Lint | Tests | Commit | Owner |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| PJ-001 | Workspace scaffold, lint baseline, justfile | 2 | — | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-002 | CI and release artifact workflow | 2 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-003 | CLI contract skeleton (`--jobs`, `--explain`) | 1 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-004 | Pipeline lexer and fallback detection | 3 | PJ-003 | ⏳ Pending | ❌ | ❌ | — | — |
| PJ-005 | Typed IR, input-profile lowering, pass framework | 3 | PJ-001 | ⏳ Pending | ❌ | ❌ | — | — |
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
| PJ-028 | Benchmarks, fixture generator, demo command | 2 | PJ-010, PJ-012, PJ-013, PJ-014, PJ-015, PJ-017, PJ-019, PJ-021, PJ-022, PJ-026 | ⏳ Pending | ❌ | ❌ | — | — |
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
- [ ] NUL/binary and streamed inputs match host fallback for plain `grep` and all `awk` forms; `grep -a` binary parity; downstream plain `grep`/`awk` after `jq`/`tr` NUL output falls back
- [ ] Parallel path tested at/above threshold; every serial reason and precedence tested; bounded channels, stop-flag cleanup, and no deadlock/zombie/worker leak in tests
- [ ] Parallel sort tested with first-stage `sort` (`prefix=none`) and `-u`/`-nu` distinct-byte retention against `--jobs 1` and host
- [ ] `tail`, `tr`, `sed -n`, `jq` value streams, and runtime-lowered fallback edge cases are in the differential parity harness (not only fixed examples)
- [ ] `--explain` snapshots verify supported-vs-opaque boundary counts (across `Sort` barriers), whole-fallback shape, and every parallel serial reason

## Execution Readiness

- [x] Design written: `docs/design/launch-mvp.md` (Status: Proposed; awaiting user sign-off)
- [x] Tickets written: `docs/tickets/launch-mvp.md`
- [x] Burndown written (this file)
- [x] Private repo created: `cyrusradfar/pipejoin` (planning commit)
- [x] Design review completed and approvals recorded in design §9 (2026-12-26)
- [ ] User approves requirements/design/tickets (`/orchestrate-review design`)
- [ ] Toolchain verified in repo: workspace + justfile + CI (PJ-001/PJ-002)
- [ ] Quality gates defined per ticket (lint + parity tests)
- [ ] Dependencies mapped (see table)
- [ ] User go-ahead gates recorded for public release/tap at PJ-030/PJ-031

## Approvals

| Gate | Reviewer | Status | Date | Conditions / notes |
| --- | --- | --- | --- | --- |
| Requirements/UX | product-designer perspective | ✅ Approved | 2026-12-26 | Scope 31 tickets/73 SP; `--jobs` optional, `--explain` plan/reasons; README honest on C locale, 8 MiB NUL-free eligibility, serial `jq`, in-memory sort, measured numbers; no hooks/site in v0.1 |
| Technical design | systems-architect / EM perspective | ✅ Approved | 2026-12-26 | Pure `apply_input_profile` + `plan_parallelism`; `StageProperties` carries chunk/NUL properties; supported runs no OS pipes across barriers; parallel sort independent of prefix; Tier 2 running accumulator in input order; no new crates/thread-pool |
| QA | qa-engineer perspective | ✅ Approved | 2026-12-26 | Host parity under `LC_ALL=C`; jobs matrix 1/default/4 vs host; NUL/binary/streamed fallback; jq streams/partial errors; chunk boundaries/backpressure/stop cleanup; first-stage sort + `-u` retention; explain count/reason snapshots; CI macOS+Linux with jq 1.7.1 |
| User sign-off | user | ⏳ Pending | — | Explicit approval required; then run `/orchestrate-execute launch-mvp` |

## Handoff Tracking

- [ ] PJ-001..PJ-003 → M0 bootstrap complete, CI green
- [ ] PJ-004..PJ-006 → parse/IR/registry complete
- [ ] PJ-007..PJ-022 → Tier 1 operators, explain, parallel prefix and parallel sort complete
- [ ] PJ-023..PJ-026 → hybrid fallback and Tier 2 complete
- [ ] PJ-027..PJ-031 → jobs-matrix parity, benchmark scaling, docs, release package complete
- [ ] Public go-ahead obtained before PJ-030/PJ-031 external actions

## Known Constraints / Decisions Recorded

- Host-native output layout + C-locale byte semantics (documented; jq 1.7.1 pinned). stdout + exit status byte/exactly matched; stderr not byte-pinned.
- Plain `grep`, `awk` print, and `awk` sum fuse only on proven NUL-free single regular input; otherwise they lower to host fallback preserving original pipe topology (never rewrite piped grep to file arg). `jq -r` and NUL-producing `tr` set `can_introduce_nul` so downstream plain `grep`/`awk` fall back.
- `jq -r` is a serial Tier 1 stream of JSON values (JSONL, concatenated, pretty-printed multi-line), `chunk_safe = false`; objects/arrays/numbers use a jq-1.7.1-pinned serializer; downstream serial jq after a parallel prefix receives ordered records.
- Parallel fast path applies only to fully supported pipelines with a single regular NUL-free input >= 8 MiB (default threshold; explicit `--jobs 1..=256`, `1` / effective single worker serial). Small, streamed, multiple-file, binary, and fallback-present pipelines run serial with fixed reason precedence.
- Chunk-safe prefix operators in v0.1: fused `grep` (including `-a`), `cut`, `awk` field print, `tr` translate/`-d`. `jq`, `tr -s`, `head`, `tail`, `sed -n`, `uniq`, `wc -l`, and `awk` sum run serially; `sort` has a parallel merge path independent of prefix (including first-stage sort, `prefix=none`).
- Parallel execution uses ordered chunk collection with bounded per-worker channels; memory is bounded by workers × (scratch + 2 batches), not input size.
- `sort` is in-memory for v0.1; parallel chunk sort + merge applies at >= 8 MiB collected bytes; serial/parallel share exact comparator and `-u` retention rule; external sort deferred.
- Tier 2 v0.1 covers one `awk` numeric sum form with a running `f64` accumulator across batches to preserve serial addition order and `%.6g` parity; JIT errors fall back to host awk.
- Explain counts use original stage rows and supported-vs-opaque boundaries (supported-supported boundaries eliminated across `Sort` barriers too); whole-pipeline fallback has no counts.
- Repo stays private until explicit user approval at release time.
- No human-time estimates; story points and dependency phases only.
