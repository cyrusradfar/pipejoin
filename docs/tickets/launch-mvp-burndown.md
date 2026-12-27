# Launch MVP Burndown

**Initiative:** launch-mvp (Pipejoin v0.1.0)
**Design:** `docs/design/launch-mvp.md`
**Tickets:** `docs/tickets/launch-mvp.md`
**Total Story Points:** 84
**Status:** COMPLETE — v0.1.0 released 2026-12-27 (35/35 tickets, 84/84 SP)

## Story Point Breakdown

| Ticket | Description | Points | Deps | Status | Lint | Tests | Commit | Owner |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| PJ-001 | Workspace scaffold, lint baseline, justfile | 2 | — | ✅ Done | ✅ | ✅ | 7fb9e51 | — |
| PJ-002 | CI and release artifact workflow | 2 | PJ-001 | ✅ Done | ✅ | ✅ | 14e6c22 | — |
| PJ-003 | CLI contract skeleton (`--jobs`, `--explain`) | 1 | PJ-001 | ✅ Done | ✅ | ✅ | 374c97a | — |
| PJ-004 | Pipeline lexer and fallback detection | 3 | PJ-003 | ✅ Done | ✅ | ✅ | 60168c2 | — |
| PJ-005 | Typed IR, input-profile lowering, pass framework | 3 | PJ-001 | ✅ Done | ✅ | ✅ | 297172c | — |
| PJ-006 | Command adapter registry | 2 | PJ-004, PJ-005 | ✅ Done | ✅ | ✅ | b9af35f | — |
| PJ-007 | Input, line scanner, buffered output | 3 | PJ-001 | ✅ Done | ✅ | ✅ | 148ce90 | — |
| PJ-008 | Fused operator engine and exit semantics | 3 | PJ-005, PJ-007 | ✅ Done | ✅ | ✅ | 3b16ce3 | — |
| PJ-009 | `cat` source and identity | 2 | PJ-006, PJ-007, PJ-008 | ✅ Done | ✅ | ✅ | 1f96a33 | — |
| PJ-010 | `grep` literal filter | 2 | PJ-006, PJ-008 | ✅ Done | ✅ | ✅ | 615279c | — |
| PJ-011 | `cut` field projector | 2 | PJ-006, PJ-008 | ✅ Done | ✅ | ✅ | 9bb6654 | — |
| PJ-012 | `awk` field projection (Tier 1) | 2 | PJ-006, PJ-008 | ✅ Done | ✅ | ✅ | 1f4270a | — |
| PJ-013 | `sort` operator | 3 | PJ-006, PJ-008 | ✅ Done | ✅ | ✅ | ea18f55 | — |
| PJ-014 | `uniq` and `wc -l` aggregates | 2 | PJ-006, PJ-008 | ✅ Done | ✅ | ✅ | 95c8662 | — |
| PJ-015 | `head` limit operator | 1 | PJ-008 | ✅ Done | ✅ | ✅ | 1d05588 | — |
| PJ-016 | `tail` window operator | 1 | PJ-006, PJ-008 | ✅ Done | ✅ | ✅ | 750b2e2 | — |
| PJ-017 | `tr` byte translator | 2 | PJ-006, PJ-008 | ✅ Done | ✅ | ✅ | 41401a9 | — |
| PJ-018 | `sed -n` line-range selector | 2 | PJ-006, PJ-008 | ✅ Done | ✅ | ✅ | d99b2cc | — |
| PJ-019 | `jq -r` simple path projection | 3 | PJ-006, PJ-008 | ✅ Done | ✅ | ✅ | b46d58c | — |
| PJ-020 | `--explain` renderer | 2 | PJ-005, PJ-006 | ✅ Done | ✅ | ✅ | d6dd108 | — |
| PJ-021 | Data-parallel fused chunk executor | 3 | PJ-003, PJ-007, PJ-008, PJ-010..PJ-012, PJ-017, PJ-019, PJ-020 | ✅ Done | ✅ | ✅ | f12c32f | — |
| PJ-022 | Parallel sort merge | 3 | PJ-013, PJ-021 | ✅ Done | ✅ | ✅ | 6f774df | — |
| PJ-023 | Hybrid OS-pipe orchestrator, locale gate, whole fallback | 3 | PJ-003, PJ-004, PJ-006, PJ-008, PJ-020 | ✅ Done | ✅ | ✅ | a7a9671 | — |
| PJ-024 | Cranelift numeric kernel compiler | 3 | PJ-001 | ✅ Done | ✅ | ✅ | d00f196 | — |
| PJ-025 | Content-addressed JIT artifact cache | 3 | PJ-024 | ✅ Done | ✅ | ✅ | 74c425d | — |
| PJ-026 | `awk` numeric sum via Tier 2 | 3 | PJ-006, PJ-008, PJ-024, PJ-025 | ✅ Done | ✅ | ✅ | aced337 | — |
| PJ-027 | Shell eligibility probe and pj-aware wrappers | 3 | PJ-003, PJ-004, PJ-006, PJ-020, PJ-023 | ✅ Done | ✅ | ✅ | 910cadf | — |
| PJ-028 | `pj init` interactive hooks (zsh, bash >= 4, fish) | 3 | PJ-027 | ✅ Done | ✅ | ✅ | b912bac | — |
| PJ-029 | Shell activation safety matrix, parity, CI shells | 2 | PJ-027, PJ-028 | ✅ Done | ✅ | ✅ | accb24f | — |
| PJ-030 | Differential parity harness and jobs matrix | 3 | PJ-009..PJ-023, PJ-026, PJ-027..PJ-029 | ✅ Done | ✅ | ✅ | f8c16dd | — |
| PJ-031 | Upstream parity corpus adaptation and `parity-full` lane | 3 | PJ-030 | ✅ Done | ✅ | ✅ | 150b0e5 | — |
| PJ-032 | Benchmarks, fixture generator, demo command | 2 | PJ-010, PJ-012, PJ-013, PJ-014, PJ-015, PJ-017, PJ-019, PJ-021, PJ-022, PJ-026, PJ-028 | ✅ Done | ✅ | ✅ | cccde21 | — |
| PJ-033 | README, launch narrative, install script | 2 | PJ-003, PJ-027, PJ-028, PJ-029, PJ-030, PJ-031, PJ-032 | ✅ Done | ✅ | ✅ | 8035db9 | — |
| PJ-034 | Homebrew tap and cargo install verification | 2 | PJ-002, PJ-033 | ✅ Done | ✅ | ✅ | 296a287 | — |
| PJ-035 | Release v0.1.0 checkpoint and launch package | 3 | PJ-001..PJ-034 | ✅ Done | ✅ | ✅ | pending | — |
| **TOTAL** | | **84 SP** | | | | | | |

## Milestones

| Milestone | Tickets | SP | Exit criteria |
| --- | --- | --- | --- |
| M0 Bootstrap | PJ-001..PJ-003 | 5 | Workspace, lint gate, CI, CLI contract (`--jobs`, `--explain`) green |
| M1 Parse and plan | PJ-004..PJ-006 | 8 | Lexer, IR/passes, registry tested |
| M2 Fused Tier 1 runtime and parallelism | PJ-007..PJ-022 | 36 | All Tier 1 operators (`tail`, `tr`, `sed -n` included), explain with parallel plan, parallel prefix and parallel sort pass parity |
| M3 Fallback and Tier 2 | PJ-023..PJ-026 | 12 | Locale gate + hybrid OS pipes + awk sum JIT/cache pass |
| M4 Shell activation | PJ-027..PJ-029 | 8 | Static eligibility, pj-sh/pj-bash wrappers, `pj init` hooks (zsh, bash >= 4, fish) pass PTY/safety/parity matrix in CI |
| M5 Verify and launch | PJ-030..PJ-035 | 15 | Live-oracle differential parity + jobs matrix, adapted upstream corpus lane, benchmark scaling, activation docs, release ready |

## Quality Standards

**MANDATORY: 100% pass rate**

- [x] `cargo fmt --check` passes (zero diff)
- [x] `cargo clippy --all-targets -- -D warnings` passes (zero warnings)
- [x] Complexity < 10 (threshold 9); no exceptions, split helpers
- [x] No `.unwrap()` / `.expect()` in production paths
- [x] `just test` passes 100%; no skipped/ignored tests without a tracked ticket
- [x] `just verify` passes after PJ-030 (adds offline parity smoke + build; shell activation tests run in `cargo test`)
- [x] No pj-generated goldens; expectations come from the live host oracle or small structural explain assertions
- [x] Each ticket = one atomic commit; burndown updated in the same step
- [x] No TODO/FIXME comments in production code without a ticket reference
- [x] Fully supported pipelines produce identical stdout + exit status for `--jobs 1`, default jobs, `--jobs 4`, and the host reference
- [x] Differential parity covers regular-file and pipe input, jobs matrix, seeded fuzzing over every operator, and `--explain` path assertions
- [x] NUL/binary and streamed inputs match host fallback for plain `grep` and all `awk` forms; `grep -a` binary parity; downstream plain `grep`/`awk` after `jq`/`tr` NUL output falls back
- [x] Parallel path tested at/above threshold; every serial reason and precedence tested; bounded channels, stop-flag cleanup, and no deadlock/zombie/worker leak in tests
- [x] Parallel sort tested with first-stage `sort` (`prefix=none`) and `-u`/`-nu` distinct-byte retention against `--jobs 1` and host
- [x] `tail`, `tr`, `sed -n`, `jq` value streams, and runtime-lowered fallback edge cases are in the differential parity harness (not only fixed examples)
- [x] `--explain` snapshots verify supported-vs-opaque boundary counts (across `Sort` barriers), whole-fallback shapes (including non-C locale), and every parallel serial reason
- [x] Locale gate (LC_ALL > category > LANG for CTYPE/COLLATE/NUMERIC) fuses only C/POSIX; non-C delegates whole pipeline to `/bin/sh -c` and matches host
- [x] Shell activation: `shell-eligible` static/no side effects; `pj init` hooks syntax+PTY tested on zsh, bash >= 4, fish; alias/function/builtin/pipefail/`PJ_DISABLE` pass through; wrappers exact `-c` + guards + absolute exec passthrough; no skipped shell tests in CI
- [x] `just parity` offline; `just parity-full` fetches pinned checksum-verified snapshots into gitignored `target/corpus/` and compares adapted cases against live host oracle (no upstream goldens committed)

## Execution Readiness

- [x] Design written: `docs/design/launch-mvp.md` (Status: Approved 2026-12-26)
- [x] Tickets written: `docs/tickets/launch-mvp.md`
- [x] Burndown written (this file)
- [x] Private repo created: `cyrusradfar/pipejoin` (planning commit)
- [x] Design review completed and approvals recorded in design §9 (2026-12-26), including re-review of shell activation and parity validation
- [x] User approved revised requirements/design/tickets (2026-12-26; "signing off")
- [x] Toolchain verified in repo: workspace + justfile + CI (PJ-001/PJ-002)
- [x] Quality gates defined per ticket (lint + parity tests)
- [x] Dependencies mapped (see table)
- [x] User go-ahead gates recorded for public release/tap at PJ-034/PJ-035

## Approvals

| Gate | Reviewer | Status | Date | Conditions / notes |
| --- | --- | --- | --- | --- |
| Requirements/UX | product-designer perspective | ✅ Approved | 2026-12-26 | Scope 35 tickets/84 SP; normal `\|` works without typing `pj` via opt-in Phase 4 hooks/wrappers, explicit `pj` stays for explain/jobs/tests; shell safety checks, `PJ_DISABLE`, supported shells and limits documented; `--explain` accurate incl. locale fallback; README honest on C locale, 8 MiB NUL-free eligibility, serial `jq`, in-memory sort, measured numbers; no site |
| Technical design | systems-architect / EM perspective | ✅ Approved | 2026-12-26 | Pure `apply_input_profile` + `plan_parallelism`; CLI-edge locale gate (LC_ALL > category > LANG) delegates non-C to `/bin/sh -c`; activation in `pipejoin-cli` (embedded hooks, static eligibility, argv[0] wrappers, absolute `exec` passthrough); no new crates/thread-pool; supported runs no OS pipes across barriers; parallel sort independent of prefix; Tier 2 running accumulator in input order; max 3 SP per ticket |
| QA | qa-engineer perspective | ✅ Approved | 2026-12-26 | Live host `/bin/sh -c` oracle under `LC_ALL=C` on same bytes; compare stdout bytes + exit status only; regular-file + pipe inputs; jobs matrix 1/default/4 vs host; `--explain` path assertions; no pj-generated goldens; seeded differential suite; adapted upstream corpus fetched pinned+checksummed to gitignored `target/corpus/` for `just parity-full`, offline smoke in CI; PTY hook tests (zsh, bash >= 4, fish) + wrapper guards/passthrough; CI macOS+Linux installs shells and pins jq 1.7.1 |
| User sign-off | user | ✅ Approved | 2026-12-26 | Explicit approval ("signing off") of revised design (35 tickets/84 SP); allows `/orchestrate-execute launch-mvp`; public repo switch and Homebrew tap still need explicit go-ahead at release time |
| Release go-ahead | user | ✅ Approved | 2026-12-27 | Approved making `cyrusradfar/pipejoin` public, using an in-repo Homebrew formula, and publishing tag/release `v0.1.0` if all tests pass; order: publish release first, then finalize and test formula locally; launch post deferred to user's personal website |

## Handoff Tracking

- [x] PJ-001..PJ-003 → M0 bootstrap complete, CI green
- [x] PJ-004..PJ-006 → parse/IR/registry complete
- [x] PJ-007..PJ-022 → Tier 1 operators, explain, parallel prefix and parallel sort complete
- [x] PJ-023..PJ-026 → locale gate, hybrid fallback, and Tier 2 complete
- [x] PJ-027..PJ-029 → shell eligibility, wrappers, interactive hooks, safety/parity matrix complete
- [x] PJ-030..PJ-035 → jobs-matrix parity, upstream corpus lane, benchmark scaling, docs, release package complete
- [x] Public go-ahead obtained before PJ-034/PJ-035 external actions

## Known Constraints / Decisions Recorded

- Host-native output layout + C-locale byte semantics (documented; jq 1.7.1 pinned). stdout + exit status matched; stderr not byte-pinned.
- Locale gate: effective `LC_CTYPE`, `LC_COLLATE`, `LC_NUMERIC` must be C/POSIX (`LC_ALL` > category var > `LANG`; unset/empty/`C`/`POSIX` only); otherwise explicit, hook, and wrapper execution run the original pipeline via `/bin/sh -c` and `--explain` prints `Whole-pipeline fallback (non-C locale)`. Bench/parity run with `LC_ALL=C`.
- Plain `grep`, `awk` print, and `awk` sum fuse only on proven NUL-free single regular input; otherwise they lower to host fallback preserving original pipe topology (never rewrite piped grep to file arg). `jq -r` and NUL-producing `tr` set `can_introduce_nul` so downstream plain `grep`/`awk` fall back.
- `jq -r` is a serial Tier 1 stream of JSON values (JSONL, concatenated, pretty-printed multi-line), `chunk_safe = false`; objects/arrays/numbers use a jq-1.7.1-pinned serializer; downstream serial jq after a parallel prefix receives ordered records.
- Parallel fast path applies only to fully supported pipelines with a single regular NUL-free input >= 8 MiB (default threshold; explicit `--jobs 1..=256`, `1` / effective single worker serial). Small, streamed, multiple-file, binary, and fallback-present pipelines run serial with fixed reason precedence.
- Chunk-safe prefix operators in v0.1: fused `grep` (including `-a`), `cut`, `awk` field print, `tr` translate/`-d`. `jq`, `tr -s`, `head`, `tail`, `sed -n`, `uniq`, `wc -l`, and `awk` sum run serially; `sort` has a parallel merge path independent of prefix (including first-stage sort, `prefix=none`).
- Parallel execution uses ordered chunk collection with bounded per-worker channels; memory is bounded by workers × (scratch + 2 batches), not input size.
- `sort` is in-memory for v0.1; parallel chunk sort + merge applies at >= 8 MiB collected bytes; serial/parallel share exact comparator and `-u` retention rule; external sort deferred.
- Tier 2 v0.1 covers one `awk` numeric sum form with a running `f64` accumulator across batches to preserve serial addition order and `%.6g` parity; JIT errors fall back to host awk.
- Explain counts use original stage rows and supported-vs-opaque boundaries (supported-supported boundaries eliminated across `Sort` barriers too); whole-pipeline fallback has no counts.
- Transparent activation is opt-in: hooks via `eval "$(pj init zsh|bash|fish)"` (zsh 5.x, bash >= 4.0, fish; no rc edits; macOS bash 3.2 unsupported for interactive hooks); wrappers `pj-sh`/`pj-bash` (symlinks to `pj`) handle exact `pj-sh -c '<pipeline>'`/`pj-bash -c '<pipeline>'` only and passthrough by absolute-path `exec` `/bin/sh`/`/bin/bash` otherwise; `pj-bash` guards `SHELLOPTS` pipefail, `BASH_ENV`, exported `BASH_FUNC_*`; `PJ_DISABLE` disables hook/wrapper routing (explicit pj unaffected). Hooks check pipefail and alias/function/builtin/keyword resolution before routing; ineligible lines run unchanged. Multi-command scripts, absolute `/bin/sh` calls, and interactive bash 3.2 are not intercepted (documented).
- Parity validation: live host `/bin/sh -c` oracle under `LC_ALL=C` on same raw bytes; stdout bytes + exit status only; regular-file + pipe inputs; jobs matrix 1/default/4; path asserted via `--explain`; no pj-generated goldens; seeded differential fuzzer; adapted upstream suites (GNU coreutils/grep, one-true-awk/GNU awk, jq 1.7.1, JSONTestSuite) fetched pinned+checksummed into gitignored `target/corpus/` only for `just parity-full`; offline smoke stays in `just parity`/CI.
- Release installers create `pj-sh`/`pj-bash` symlinks: install script and Homebrew formula install symlinks; cargo install docs show the `ln -s` step.
- Release go-ahead recorded 2026-12-27: repository made public, in-repo Homebrew formula added and verified via public tap, and tag/release `v0.1.0` published at release commit `0d55e38`; post-release formula commit `296a287`. Launch narrative deferred to the user's personal website (no `docs/launch/v0.1.0-hn.md`).
- Release workflow run `52072703510` initially hit GitHub-hosted macOS runner acquisition timeouts (jobs cancelled at 15 minutes); re-running failed jobs succeeded and the final run and publish job are green. Artifact, install-script, Docker, Homebrew, and cargo-install verification are recorded in `docs/checkpoint/v0.1.0.md`.
- No human-time estimates; story points and dependency phases only.
