use crate::cli::{CliAction, CliError, MAX_JOBS, effective_jobs, parse_args};
use std::ffi::OsString;

fn args(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

#[test]
fn help_and_version_parse() {
    assert_eq!(
        parse_args(&args(&["--help"])).map(|o| o.action),
        Ok(CliAction::Help)
    );
    assert_eq!(
        parse_args(&args(&["-h"])).map(|o| o.action),
        Ok(CliAction::Help)
    );
    assert_eq!(
        parse_args(&args(&["--version"])).map(|o| o.action),
        Ok(CliAction::Version)
    );
    assert_eq!(
        parse_args(&args(&["-V"])).map(|o| o.action),
        Ok(CliAction::Version)
    );
}

#[test]
fn valid_pipeline_forms_parse() {
    let simple = parse_args(&args(&["cat a | wc -l"])).expect("simple pipeline");
    assert_eq!(
        simple.action,
        CliAction::Run {
            pipeline: "cat a | wc -l".into(),
            explain: false
        }
    );
    assert_eq!(simple.jobs, None);
    let dash = parse_args(&args(&["--", "-x | cat"])).expect("dash pipeline");
    assert_eq!(
        dash.action,
        CliAction::Run {
            pipeline: "-x | cat".into(),
            explain: false
        }
    );
    let jobs = parse_args(&args(&["--jobs", "4", "--explain", "cat a"])).expect("jobs explain");
    assert_eq!(jobs.jobs, Some(4));
    assert_eq!(
        jobs.action,
        CliAction::Run {
            pipeline: "cat a".into(),
            explain: true
        }
    );
    let eq_jobs = parse_args(&args(&["--jobs=256", "cat"])).expect("jobs=256");
    assert_eq!(eq_jobs.jobs, Some(256));
}

#[test]
fn missing_unknown_empty_extra_errors() {
    assert_eq!(parse_args(&args(&[])), Err(CliError::MissingPipeline));
    assert_eq!(parse_args(&args(&["--"])), Err(CliError::MissingPipeline));
    assert_eq!(
        parse_args(&args(&["--wat", "cat"])).map(|o| o.action),
        Err(CliError::UnknownOption("--wat".into()))
    );
    assert_eq!(parse_args(&args(&["cat", "tail"])), Err(CliError::ExtraArg));
    assert_eq!(parse_args(&args(&["   \t"])), Err(CliError::EmptyPipeline));
    assert_eq!(parse_args(&args(&[""])), Err(CliError::EmptyPipeline));
}

#[test]
fn non_utf8_pipeline_is_usage_error() {
    use std::os::unix::ffi::OsStringExt;
    let bad = OsString::from_vec(vec![b'c', b'a', b't', 0xff]);
    assert_eq!(parse_args(&[bad]), Err(CliError::NonUtf8Pipeline));
}

#[test]
fn jobs_validation_lower_and_upper() {
    assert_eq!(
        parse_args(&args(&["--jobs", "1", "cat"])).map(|o| o.jobs),
        Ok(Some(1))
    );
    assert_eq!(
        parse_args(&args(&["--jobs", "256", "cat"])).map(|o| o.jobs),
        Ok(Some(256))
    );
    assert_eq!(MAX_JOBS, 256);
}

#[test]
fn jobs_out_of_range_and_missing() {
    assert!(matches!(
        parse_args(&args(&["--jobs", "257", "cat"])),
        Err(CliError::JobsOutOfRange)
    ));
    assert!(parse_args(&args(&["--jobs"])).is_err());
    assert!(parse_args(&args(&["--jobs", "-2", "cat"])).is_err());
}

#[test]
fn default_jobs_policy_capped() {
    let default = effective_jobs(None);
    assert!((1..=32).contains(&default));
    assert_eq!(effective_jobs(Some(1)), 1);
    assert_eq!(effective_jobs(Some(256)), 256);
}

#[test]
fn help_and_version_exit_zero() {
    assert_eq!(crate::run(&args(&["--help"])), 0);
    assert_eq!(crate::run(&args(&["--version"])), 0);
    assert_eq!(crate::run(&args(&["--jobs", "0", "cat"])), 2);
    assert_eq!(crate::run(&args(&["--explain", "cat"])), 0);
}

mod explain_tests {
    use crate::render_explain;
    use pipejoin_ir::{
        AggregateSpec, InputProfile, PassManager, PipelineIr, PlanItem, RowStatus, Source, Stage,
        StageOp, StageRow, Tier, apply_input_profile,
    };
    use pipejoin_ops::{CommandRegistry, build_pipeline};

    const NUL_FREE: InputProfile = InputProfile::SingleRegular {
        size_bytes: 100,
        nul_free: true,
    };

    fn assert_contains_all(text: &str, expected: &[&str]) {
        for item in expected {
            assert!(text.contains(item), "missing {item:?} in:\n{text}");
        }
    }

    fn planned(pipeline: &str, profile: &InputProfile) -> PipelineIr {
        let registry = CommandRegistry::new();
        let ir = build_pipeline(pipeline, &registry);
        let lowered = apply_input_profile(ir, profile);
        PassManager::new().run(lowered).expect("passes")
    }

    #[test]
    fn all_fused_snapshot() {
        let pipeline = "cat data.txt | grep foo | cut -d: -f1";
        let ir = planned(pipeline, &NUL_FREE);
        let expected = "\
Pipeline: cat data.txt | grep foo | cut -d: -f1
Stage 1: source | cat data.txt | op=cat-source | Tier 1 | group=none
Stage 2: supported | grep foo | op=grep | Tier 1 | group=1
Stage 3: supported | cut -d: -f1 | op=cut | Tier 1 | group=1
Summary:
  Supported stages: 2
  Fusion groups: 1
  Tier 1 stages: 2
  Tier 2 stages: 0
  Opaque runs: 0
  Processes spawned by Pipejoin: 1
  Forks eliminated: 2
  OS-pipe copies eliminated: 2
  Fallback boundaries: 0
";
        assert_eq!(render_explain(pipeline, &ir, None), expected);
    }

    #[test]
    fn sort_barrier_snapshot_has_no_fallback_boundaries() {
        let pipeline = "cat data.txt | grep a | sort -n | uniq -c | wc -l";
        let ir = planned(pipeline, &NUL_FREE);
        let text = render_explain(pipeline, &ir, None);
        assert!(
            text.contains("Stage 3: supported | sort -n | op=sort | Tier 1 | group=2 | barrier\n")
        );
        assert!(text.contains("  Supported stages: 4\n"));
        assert!(text.contains("  Fusion groups: 3\n"));
        assert!(text.contains("  Processes spawned by Pipejoin: 1\n"));
        assert!(text.contains("  Forks eliminated: 4\n"));
        assert!(text.contains("  OS-pipe copies eliminated: 4\n"));
        assert!(text.contains("  Fallback boundaries: 0\n"));
    }

    #[test]
    fn mixed_fallback_multi_stage_opaque_run_counts() {
        let pipeline = "cat data.txt | grep a | unknown1 --x | unknown2 --y | wc -l";
        let ir = planned(pipeline, &NUL_FREE);
        let text = render_explain(pipeline, &ir, None);
        assert_contains_all(
            &text,
            &[
                "Stage 3: opaque | unknown1 --x | op=opaque | Tier 1 | group=none | fallback=unsupported\n",
                "Stage 4: opaque | unknown2 --y | op=opaque | Tier 1 | group=none | fallback=unsupported\n",
                "Stage 5: supported | wc -l | op=wc-l | Tier 1 | group=2\n",
                "  Supported stages: 2\n",
                "  Fusion groups: 2\n",
                "  Opaque runs: 1\n",
                "  Processes spawned by Pipejoin: 2\n",
                "  Forks eliminated: 1\n",
                "  OS-pipe copies eliminated: 1\n",
                "  Fallback boundaries: 3\n",
            ],
        );
        let summary = ir.summary().expect("summary");
        let original = ir.rows.len() - 1;
        assert_eq!(
            summary.forks_eliminated + summary.fallback_boundaries,
            original
        );
        assert_eq!(summary.processes, 1 + summary.opaque_runs);
    }

    #[test]
    fn profile_lowering_fallback_snapshot() {
        let pipeline = "grep a | wc -l";
        let binary = InputProfile::SingleRegular {
            size_bytes: 10,
            nul_free: false,
        };
        let ir = planned(pipeline, &binary);
        let text = render_explain(pipeline, &ir, None);
        let expected = "\
Pipeline: grep a | wc -l
Stage 1: opaque | grep a | op=grep | Tier 1 | group=none | fallback=profile fallback
Stage 2: supported | wc -l | op=wc-l | Tier 1 | group=1
Summary:
  Supported stages: 1
  Fusion groups: 1
  Tier 1 stages: 1
  Tier 2 stages: 0
  Opaque runs: 1
  Processes spawned by Pipejoin: 2
  Forks eliminated: 0
  OS-pipe copies eliminated: 0
  Fallback boundaries: 1
";
        assert_eq!(text, expected);
    }

    #[test]
    fn whole_fallback_shape_and_optional_detail() {
        let ir = PipelineIr::whole_fallback("cat a && grep b", None);
        assert_eq!(
            render_explain("cat a && grep b", &ir, None),
            "Pipeline: cat a && grep b\nWhole-pipeline fallback\n"
        );
        assert_eq!(
            render_explain("cat a && grep b", &ir, Some("non-C locale")),
            "Pipeline: cat a && grep b\nWhole-pipeline fallback (non-C locale)\n"
        );
        let syntax = build_pipeline("cat a && grep b", &CommandRegistry::new());
        assert!(syntax.is_whole_fallback());
        let text = render_explain("cat a && grep b", &syntax, None);
        assert!(!text.contains("Summary"));
        assert!(!text.contains("Supported"));
        assert!(!text.contains("Parallel"));
    }

    #[test]
    fn tier2_awk_sum_snapshot() {
        let raw = "awk '{s += $1} END {print s}'";
        let op = StageOp::Aggregate(AggregateSpec::AwkSum { field: 1 });
        let row = StageRow::new(
            1,
            raw.to_owned(),
            "awk".to_owned(),
            op.kind().to_owned(),
            Tier::Tier2,
            RowStatus::Supported,
        );
        let stage = Stage {
            raw: raw.to_owned(),
            op,
            origin: 1,
        };
        let ir = PipelineIr {
            source: Source::Stdin,
            items: vec![PlanItem::Stage(stage)],
            rows: vec![row],
            whole_fallback: None,
        };
        let ir = PassManager::new().run(ir).expect("passes");
        let text = render_explain(raw, &ir, None);
        let expected = "\
Pipeline: awk '{s += $1} END {print s}'
Stage 1: supported | awk '{s += $1} END {print s}' | op=awk-sum | Tier 2 (Cranelift) | group=1
Summary:
  Supported stages: 1
  Fusion groups: 1
  Tier 1 stages: 0
  Tier 2 stages: 1
  Opaque runs: 0
  Processes spawned by Pipejoin: 1
  Forks eliminated: 0
  OS-pipe copies eliminated: 0
  Fallback boundaries: 0
";
        assert_eq!(text, expected);
    }

    #[test]
    fn identity_cat_removed_and_source_rows_snapshot() {
        let pipeline = "cat data.txt | cat | wc -l";
        let ir = planned(pipeline, &NUL_FREE);
        let expected = "\
Pipeline: cat data.txt | cat | wc -l
Stage 1: source | cat data.txt | op=cat-source | Tier 1 | group=none
Stage 2: removed | cat | op=cat-identity | Tier 1 | group=none
Stage 3: supported | wc -l | op=wc-l | Tier 1 | group=1
Summary:
  Supported stages: 1
  Fusion groups: 1
  Tier 1 stages: 1
  Tier 2 stages: 0
  Opaque runs: 0
  Processes spawned by Pipejoin: 1
  Forks eliminated: 2
  OS-pipe copies eliminated: 2
  Fallback boundaries: 0
";
        assert_eq!(render_explain(pipeline, &ir, None), expected);
        let bare = planned("cat", &NUL_FREE);
        let bare_text = render_explain("cat", &bare, None);
        assert!(
            bare_text.contains("Stage 1: removed | cat | op=cat-identity | Tier 1 | group=none\n")
        );
        assert!(bare_text.contains("  Supported stages: 0\n"));
        assert!(bare_text.contains("  Fusion groups: 0\n"));
        assert!(bare_text.contains("  Forks eliminated: 0\n"));
    }
}
