---
name: Mission proposal or claim
about: Claim a mission from the mission board or propose a new PR-sized mission
title: "Mission M-xx: <title>"
labels: mission
---

## Mission

- Mission ID: M-xx
- Title:
- Mission board entry: `docs/missions.md#...`
- Dependencies: none / M-xx
- Size: 1-3 SP

## Claim

- [ ] I am claiming this mission (or on behalf of a contributor)
- [ ] Maintainer acknowledgment received (required for design missions and large changes)

## Scope and parity cases

List the exact flags, shapes, and inputs in scope and the cases that must match the live host oracle (`/bin/sh -c` under `LC_ALL=C`, stdout bytes and exit status; `jq 1.7.1` for jq filters):

- Supported:
- Parity cases (empty input, missing trailing newline, binary/NUL, edge flags, exit status):
- Explicitly out of scope / fallback cases:

## Plan and explain expectations

- Expected tier and operator shape:
- Expected `--explain` rows, fallback boundaries, and parallel/serial reason:
- Whether `--jobs 1`, default, and `--jobs 4` must match:

## Gates

- [ ] `just check`
- [ ] `just parity`
- [ ] `just parity-full`
- [ ] `just verify`
- [ ] Hook PTY tests with `PJ_REQUIRE_SHELLS=1` (if hooks change)
- [ ] Benchmark tooling tests and report/export drift checks (if benchmarks change)
- [ ] README supported table, CHANGELOG `Unreleased`, and mission board updated

## Additional notes

Links to design notes, benchmark evidence, or open questions:
