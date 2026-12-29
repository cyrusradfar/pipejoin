//! Parser and gate for `pj --explain` plan expectations.

use crate::constants::PLAN_ASSERTIONS;
use crate::model::PlanExpectation;

const SUMMARY_PREFIX: &str = "  ";
const WHOLE_PREFIX: &str = "Whole-pipeline fallback";
const PARALLEL_PREFIX: &str = "Parallel: ";

/// Parsed fields of one `pj --explain` output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedPlan {
    pub whole_fallback: bool,
    pub whole_detail: String,
    pub tier: String,
    pub tier1_stages: u32,
    pub tier2_stages: u32,
    pub opaque_runs: u32,
    pub fallback_boundaries: u32,
    pub parallel: String,
    pub serial_reason: String,
    pub jobs: Option<u32>,
    pub raw: String,
}

impl ParsedPlan {
    /// Tier label recorded on result rows.
    pub(crate) fn plan_tier(&self) -> String {
        self.tier.clone()
    }

    /// Opaque runs recorded on result rows (absent for whole fallback).
    pub(crate) fn plan_opaque(&self) -> Option<u32> {
        (!self.whole_fallback).then_some(self.opaque_runs)
    }

    /// Fallback boundaries recorded on result rows (absent for whole fallback).
    pub(crate) fn plan_boundaries(&self) -> Option<u32> {
        (!self.whole_fallback).then_some(self.fallback_boundaries)
    }
}

fn parse_parallel_line(line: &str) -> Result<(String, String, Option<u32>), String> {
    if let Some(rest) = line.strip_prefix("Parallel: enabled") {
        let jobs = rest
            .split("jobs=")
            .nth(1)
            .and_then(|tail| tail.split(',').next())
            .and_then(|digits| digits.trim().parse::<u32>().ok());
        return Ok(("enabled".to_owned(), String::new(), jobs));
    }
    if let Some(rest) = line.strip_prefix("Parallel: serial (reason=") {
        let Some(reason) = rest.strip_suffix(')') else {
            return Err(format!("malformed Parallel line: {line}"));
        };
        return Ok(("serial".to_owned(), reason.to_owned(), None));
    }
    Err(format!("unrecognised Parallel line: {line}"))
}

fn parse_whole_detail(line: &str) -> String {
    let Some(open) = line.find('(') else {
        return String::new();
    };
    let Some(close) = line.rfind(')') else {
        return String::new();
    };
    if close <= open + 1 {
        return String::new();
    }
    line[open + 1..close].to_owned()
}

fn tier_label(tier1: u32, tier2: u32) -> String {
    match (tier1, tier2) {
        (0, 0) => "none".to_owned(),
        (_, 0) => "Tier 1".to_owned(),
        (0, _) => "Tier 2".to_owned(),
        _ => "mixed".to_owned(),
    }
}

/// Parse `pj --explain` output, handling whole-fallback output separately.
pub(crate) fn parse_explain(raw: &str) -> Result<ParsedPlan, String> {
    let mut whole_fallback = false;
    let mut whole_detail = String::new();
    let mut tier1_stages = 0_u32;
    let mut tier2_stages = 0_u32;
    let mut opaque_runs = 0_u32;
    let mut fallback_boundaries = 0_u32;
    let mut parallel_line = None;
    for line in raw.lines() {
        if line.starts_with(WHOLE_PREFIX) {
            whole_fallback = true;
            whole_detail = parse_whole_detail(line);
        } else if let Some(rest) = line.strip_prefix(SUMMARY_PREFIX) {
            if let Some(value) = rest.strip_prefix("Tier 1 stages: ") {
                tier1_stages = value.trim().parse::<u32>().unwrap_or(0);
            } else if let Some(value) = rest.strip_prefix("Tier 2 stages: ") {
                tier2_stages = value.trim().parse::<u32>().unwrap_or(0);
            } else if let Some(value) = rest.strip_prefix("Opaque runs: ") {
                opaque_runs = value.trim().parse::<u32>().unwrap_or(0);
            } else if let Some(value) = rest.strip_prefix("Fallback boundaries: ") {
                fallback_boundaries = value.trim().parse::<u32>().unwrap_or(0);
            }
        } else if line.starts_with(PARALLEL_PREFIX) {
            parallel_line = Some(line.to_owned());
        }
    }
    let Some(parallel_raw) = parallel_line else {
        return Err("explain output is missing a Parallel line".to_owned());
    };
    let (parallel, serial_reason, jobs) = parse_parallel_line(&parallel_raw)?;
    if whole_fallback {
        return Ok(ParsedPlan {
            whole_fallback,
            whole_detail,
            tier: "none".to_owned(),
            tier1_stages: 0,
            tier2_stages: 0,
            opaque_runs: 0,
            fallback_boundaries: 0,
            parallel,
            serial_reason,
            jobs,
            raw: raw.to_owned(),
        });
    }
    if !raw.contains("Summary:") {
        return Err("explain output is missing Summary counters".to_owned());
    }
    Ok(ParsedPlan {
        whole_fallback,
        whole_detail,
        tier: tier_label(tier1_stages, tier2_stages),
        tier1_stages,
        tier2_stages,
        opaque_runs,
        fallback_boundaries,
        parallel,
        serial_reason,
        jobs,
        raw: raw.to_owned(),
    })
}

fn compare_field(label: &str, expected: &str, observed: &str, mismatches: &mut Vec<String>) {
    if expected != observed {
        mismatches.push(format!(
            "{label} expected={expected:?} observed={observed:?}"
        ));
    }
}

fn verify_whole(expectation: &PlanExpectation, parsed: &ParsedPlan, mismatches: &mut Vec<String>) {
    if !expectation.expected_whole_detail.is_empty()
        && !parsed
            .whole_detail
            .starts_with(&expectation.expected_whole_detail)
    {
        mismatches.push(format!(
            "whole_detail expected prefix={:?} observed={:?}",
            expectation.expected_whole_detail, parsed.whole_detail
        ));
    }
    compare_field(
        "parallel",
        &expectation.expected_parallel,
        &parsed.parallel,
        mismatches,
    );
    compare_field(
        "serial_reason",
        &expectation.expected_serial_reason,
        &parsed.serial_reason,
        mismatches,
    );
}

fn verify_stage_plan(
    expectation: &PlanExpectation,
    parsed: &ParsedPlan,
    mismatches: &mut Vec<String>,
) {
    compare_field("tier", &expectation.expected_tier, &parsed.tier, mismatches);
    let counters = [
        (
            "tier1_stages",
            expectation.expected_tier1_stages,
            parsed.tier1_stages,
        ),
        (
            "tier2_stages",
            expectation.expected_tier2_stages,
            parsed.tier2_stages,
        ),
        ("opaque", expectation.expected_opaque, parsed.opaque_runs),
    ];
    for (label, expected, observed) in counters {
        if expected != observed {
            mismatches.push(format!("{label} expected={expected} observed={observed}"));
        }
    }
    let assert_boundaries = expectation.plan_assertion != "static_explain_runtime_fallback";
    if assert_boundaries && expectation.expected_boundaries != parsed.fallback_boundaries {
        mismatches.push(format!(
            "boundaries expected={} observed={}",
            expectation.expected_boundaries, parsed.fallback_boundaries
        ));
    }
    compare_field(
        "parallel",
        &expectation.expected_parallel,
        &parsed.parallel,
        mismatches,
    );
    compare_field(
        "serial_reason",
        &expectation.expected_serial_reason,
        &parsed.serial_reason,
        mismatches,
    );
}

/// Assert parsed output against an expectation. `expected_jobs` is `Some` for
/// fixed-job arms (`pj_serial` = 1, `pj_j4` = 4) and `None` for default jobs.
pub(crate) fn verify_expectation(
    expectation: &PlanExpectation,
    parsed: &ParsedPlan,
    expected_jobs: Option<u32>,
    parsed_has_summary: bool,
) -> Result<(), String> {
    if !PLAN_ASSERTIONS.contains(&expectation.plan_assertion.as_str()) {
        return Err(format!(
            "unknown plan_assertion {:?} for case={} slice={} arm={}",
            expectation.plan_assertion, expectation.case_id, expectation.slice_id, expectation.arm
        ));
    }
    let mut mismatches = Vec::new();
    if parsed.whole_fallback != expectation.expected_whole_fallback {
        mismatches.push(format!(
            "whole_fallback expected={} observed={}",
            expectation.expected_whole_fallback, parsed.whole_fallback
        ));
    } else if expectation.expected_whole_fallback {
        verify_whole(expectation, parsed, &mut mismatches);
    } else {
        if !parsed_has_summary {
            mismatches.push("expected Summary counters but output has none".to_owned());
        }
        verify_stage_plan(expectation, parsed, &mut mismatches);
    }
    if let Some(jobs) = expected_jobs
        && parsed.parallel == "enabled"
        && parsed.jobs != Some(jobs)
    {
        mismatches.push(format!("jobs expected={jobs} observed={:?}", parsed.jobs));
    }
    if mismatches.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "plan gate mismatch for case={} slice={} arm={}: {}",
            expectation.case_id,
            expectation.slice_id,
            expectation.arm,
            mismatches.join("; ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPLAIN_TIER1: &str = concat!(
        "Pipeline: cat input | grep -F 'ERROR' | wc -l\n",
        "Stage 1: source | cat input | op=cat-source | Tier 1 | group=none\n",
        "Stage 2: supported | grep -F 'ERROR' | op=grep | Tier 1 | group=1\n",
        "Stage 3: supported | wc -l | op=wc-l | Tier 1 | group=1\n",
        "Summary:\n",
        "  Supported stages: 2\n",
        "  Fusion groups: 1\n",
        "  Tier 1 stages: 2\n",
        "  Tier 2 stages: 0\n",
        "  Opaque runs: 0\n",
        "  Processes spawned by Pipejoin: 1\n",
        "  Forks eliminated: 2\n",
        "  OS-pipe copies eliminated: 2\n",
        "  Fallback boundaries: 0\n",
        "Parallel: serial (reason=jobs=1)\n",
    );

    const EXPLAIN_WHOLE: &str = concat!(
        "Pipeline: cat input && echo done\n",
        "Whole-pipeline fallback (non-C locale; hint: export LC_ALL=C to fuse)\n",
        "Parallel: serial (reason=fallback present)\n",
    );

    #[test]
    fn parses_tier1_serial_plan() {
        let parsed = match parse_explain(EXPLAIN_TIER1) {
            Ok(parsed) => parsed,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert!(!parsed.whole_fallback);
        assert_eq!(parsed.tier, "Tier 1");
        assert_eq!(parsed.tier1_stages, 2);
        assert_eq!(parsed.tier2_stages, 0);
        assert_eq!(parsed.opaque_runs, 0);
        assert_eq!(parsed.fallback_boundaries, 0);
        assert_eq!(parsed.parallel, "serial");
        assert_eq!(parsed.serial_reason, "jobs=1");
        assert_eq!(parsed.plan_opaque(), Some(0));
    }

    #[test]
    fn parses_whole_fallback_without_summary_counters() {
        let parsed = match parse_explain(EXPLAIN_WHOLE) {
            Ok(parsed) => parsed,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert!(parsed.whole_fallback);
        assert_eq!(
            parsed.whole_detail,
            "non-C locale; hint: export LC_ALL=C to fuse"
        );
        assert_eq!(parsed.tier, "none");
        assert_eq!(parsed.parallel, "serial");
        assert_eq!(parsed.serial_reason, "fallback present");
        assert_eq!(parsed.plan_opaque(), None);
        assert_eq!(parsed.plan_boundaries(), None);
    }

    #[test]
    fn parses_enabled_parallel_jobs() {
        let raw = EXPLAIN_TIER1
            .replace("Tier 1 stages: 2", "Tier 1 stages: 1")
            .replace("Tier 2 stages: 0", "Tier 2 stages: 1")
            .replace(
                "Parallel: serial (reason=jobs=1)",
                "Parallel: enabled (jobs=4, prefix=stages 2-2, parallel_sort=none, thresholds=prefix>=8388608,sort>=8388608)",
            );
        let parsed = match parse_explain(&raw) {
            Ok(parsed) => parsed,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert_eq!(parsed.tier, "mixed");
        assert_eq!(parsed.parallel, "enabled");
        assert_eq!(parsed.jobs, Some(4));
        assert_eq!(parsed.serial_reason, "");
    }

    fn expectation() -> PlanExpectation {
        PlanExpectation {
            case_id: "smoke".to_owned(),
            slice_id: "xs".to_owned(),
            arm: "pj_serial".to_owned(),
            expected_tier: "Tier 1".to_owned(),
            expected_tier1_stages: 2,
            expected_tier2_stages: 0,
            expected_opaque: 0,
            expected_boundaries: 0,
            expected_parallel: "serial".to_owned(),
            expected_serial_reason: "jobs=1".to_owned(),
            expected_whole_fallback: false,
            expected_whole_detail: String::new(),
            plan_assertion: "explain".to_owned(),
        }
    }

    #[test]
    fn verify_accepts_matching_plan_and_rejects_drift() {
        let parsed = match parse_explain(EXPLAIN_TIER1) {
            Ok(parsed) => parsed,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert!(verify_expectation(&expectation(), &parsed, Some(1), true).is_ok());
        let mut drifted = expectation();
        drifted.expected_opaque = 1;
        let error = verify_expectation(&drifted, &parsed, Some(1), true);
        assert!(error.is_err());
        let mut job_drift = parsed.clone();
        job_drift.parallel = "enabled".to_owned();
        job_drift.serial_reason = String::new();
        job_drift.jobs = Some(4);
        let mut expect_enabled = expectation();
        expect_enabled.expected_parallel = "enabled".to_owned();
        expect_enabled.expected_serial_reason = String::new();
        assert!(verify_expectation(&expect_enabled, &job_drift, Some(4), true).is_ok());
        assert!(verify_expectation(&expect_enabled, &job_drift, Some(1), true).is_err());
    }

    #[test]
    fn verify_handles_whole_fallback_and_static_jit_assertion() {
        let parsed = match parse_explain(EXPLAIN_WHOLE) {
            Ok(parsed) => parsed,
            Err(error) => panic!("parse failed: {error}"),
        };
        let mut whole = expectation();
        whole.expected_tier = "none".to_owned();
        whole.expected_tier1_stages = 0;
        whole.expected_tier2_stages = 0;
        whole.expected_parallel = "serial".to_owned();
        whole.expected_serial_reason = "fallback present".to_owned();
        whole.expected_whole_fallback = true;
        whole.expected_whole_detail = "non-C locale; hint: export LC_ALL=C to fuse".to_owned();
        assert!(verify_expectation(&whole, &parsed, Some(1), false).is_ok());

        let mut jit = expectation();
        jit.arm = "pj_j4".to_owned();
        jit.expected_tier = "Tier 2".to_owned();
        jit.expected_tier1_stages = 0;
        jit.expected_tier2_stages = 1;
        jit.expected_parallel = "serial".to_owned();
        jit.expected_serial_reason = "no chunk-safe leading stage or sort stage".to_owned();
        jit.plan_assertion = "static_explain_runtime_fallback".to_owned();
        let raw = EXPLAIN_TIER1
            .replace("Tier 1 stages: 2", "Tier 1 stages: 0")
            .replace("Tier 2 stages: 0", "Tier 2 stages: 1")
            .replace(
                "reason=jobs=1",
                "reason=no chunk-safe leading stage or sort stage",
            )
            .replace("Fallback boundaries: 0", "Fallback boundaries: 2");
        let parsed_jit = match parse_explain(&raw) {
            Ok(parsed) => parsed,
            Err(error) => panic!("parse failed: {error}"),
        };
        assert!(verify_expectation(&jit, &parsed_jit, Some(4), true).is_ok());
    }
}
