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
    for flag in ["--help", "-h"] {
        assert_eq!(
            parse_args(&args(&["init", flag])).map(|o| o.action),
            Ok(CliAction::InitHelp)
        );
        assert_eq!(
            parse_args(&args(&["shell-eligible", flag])).map(|o| o.action),
            Ok(CliAction::ShellEligibleHelp)
        );
    }
    assert_eq!(
        parse_args(&args(&["init", "--help", "extra"])),
        Err(CliError::ExtraArg)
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
    for pipeline in ["-h", "--help"] {
        let after_dash = parse_args(&args(&["--", pipeline])).expect("dash help text pipeline");
        assert_eq!(
            after_dash.action,
            CliAction::Run {
                pipeline: pipeline.into(),
                explain: false
            }
        );
    }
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
    for pipeline in ["   \t", ""] {
        assert_eq!(
            parse_args(&args(&[pipeline])).map(|o| o.action),
            Ok(CliAction::Run {
                pipeline: pipeline.into(),
                explain: false
            })
        );
    }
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
fn shell_eligible_parse_forms() {
    assert_eq!(
        parse_args(&args(&["shell-eligible", "--", "cat a | wc -l"])),
        Ok(crate::CliOptions {
            jobs: None,
            action: CliAction::ShellEligible {
                pipeline: "cat a | wc -l".into()
            }
        })
    );
    assert_eq!(
        parse_args(&args(&["shell-eligible", "grep a | wc -l"])),
        Ok(crate::CliOptions {
            jobs: None,
            action: CliAction::ShellEligible {
                pipeline: "grep a | wc -l".into()
            }
        })
    );
    for pipeline in ["", "   \t "] {
        assert_eq!(
            parse_args(&args(&["shell-eligible", "--", pipeline])),
            Ok(crate::CliOptions {
                jobs: None,
                action: CliAction::ShellEligible {
                    pipeline: pipeline.into()
                }
            })
        );
    }
}

#[test]
fn shell_eligible_parse_errors() {
    assert_eq!(
        parse_args(&args(&["shell-eligible"])),
        Err(CliError::MissingPipeline)
    );
    assert_eq!(
        parse_args(&args(&["shell-eligible", "--"])),
        Err(CliError::MissingPipeline)
    );
    assert_eq!(
        parse_args(&args(&["shell-eligible", "cat a", "extra"])),
        Err(CliError::ExtraArg)
    );
    assert_eq!(
        parse_args(&args(&["shell-eligible", "--wat"])).map(|o| o.action),
        Err(CliError::UnknownOption("--wat".into()))
    );
}

#[test]
fn shell_eligible_run_exit_codes() {
    assert_eq!(
        crate::run(&args(&["shell-eligible", "--", "cat a | wc -l"])),
        0
    );
    assert_eq!(crate::run(&args(&["shell-eligible", "cat a"])), 1);
    assert_eq!(crate::run(&args(&["shell-eligible", "--", ""])), 1);
    assert_eq!(crate::run(&args(&["shell-eligible", "--", "   "])), 1);
    assert_eq!(crate::run(&args(&["shell-eligible"])), 2);
}

#[test]
fn init_parse_forms() {
    for shell in ["zsh", "bash", "fish"] {
        assert_eq!(
            parse_args(&args(&["init", shell])),
            Ok(crate::CliOptions {
                jobs: None,
                action: CliAction::Init {
                    shell: shell.to_owned()
                }
            })
        );
    }
}

#[test]
fn init_parse_errors() {
    assert_eq!(parse_args(&args(&["init"])), Err(CliError::MissingShell));
    assert_eq!(
        parse_args(&args(&["init", "sh"])),
        Err(CliError::UnknownShell("sh".into()))
    );
    assert_eq!(
        parse_args(&args(&["init", "zsh", "extra"])),
        Err(CliError::ExtraArg)
    );
    assert_eq!(crate::run(&args(&["init"])), 2);
    assert_eq!(crate::run(&args(&["init", "tcsh"])), 2);
    assert_eq!(crate::run(&args(&["init", "zsh"])), 0);
}

#[test]
fn help_and_version_exit_zero() {
    assert_eq!(crate::run(&args(&["--help"])), 0);
    assert_eq!(crate::run(&args(&["--version"])), 0);
    assert_eq!(crate::run(&args(&["init", "--help"])), 0);
    assert_eq!(crate::run(&args(&["shell-eligible", "--help"])), 0);
    assert_eq!(crate::run(&args(&["--jobs", "0", "cat"])), 2);
    assert_eq!(crate::run(&args(&["--explain", "cat"])), 0);
}

mod explain_tests {
    use crate::explain::parallel_line;
    use crate::render_explain;
    use pipejoin_ir::{
        AggregateSpec, InputProfile, ParallelThresholds, PassManager, PipelineIr, PlanItem,
        RowStatus, Source, Stage, StageOp, StageRow, Tier, apply_input_profile, plan_parallelism,
    };
    use pipejoin_ops::{CommandRegistry, build_pipeline};

    const LARGE: InputProfile = InputProfile::SingleRegular {
        size_bytes: 8 * 1024 * 1024,
        nul_free: true,
    };
    const LARGE_BINARY: InputProfile = InputProfile::SingleRegular {
        size_bytes: 8 * 1024 * 1024,
        nul_free: false,
    };
    const SMALL: InputProfile = InputProfile::SingleRegular {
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

    fn rendered(pipeline: &str, profile: &InputProfile, jobs: usize) -> String {
        let ir = planned(pipeline, profile);
        let parallel = plan_parallelism(&ir, profile, jobs, &ParallelThresholds::default());
        render_explain(pipeline, &ir, None, &parallel)
    }

    #[test]
    fn all_fused_snapshot() {
        let pipeline = "cat data.txt | grep foo | cut -d: -f1";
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
Parallel: enabled (jobs=4, prefix=stages 2-3, parallel_sort=none, thresholds=prefix>=8388608,sort>=8388608)
";
        assert_eq!(rendered(pipeline, &LARGE, 4), expected);
    }

    #[test]
    fn sort_barrier_snapshot_has_no_fallback_boundaries() {
        let pipeline = "cat data.txt | grep a | sort -n | uniq -c | wc -l";
        let text = rendered(pipeline, &LARGE, 4);
        assert_contains_all(
            &text,
            &[
                "Stage 3: supported | sort -n | op=sort | Tier 1 | group=2 | barrier\n",
                "  Supported stages: 4\n",
                "  Fusion groups: 3\n",
                "  Processes spawned by Pipejoin: 1\n",
                "  Forks eliminated: 4\n",
                "  OS-pipe copies eliminated: 4\n",
                "  Fallback boundaries: 0\n",
                "Parallel: enabled (jobs=4, prefix=stages 2-2, parallel_sort=stages 3, thresholds=prefix>=8388608,sort>=8388608)\n",
            ],
        );
    }

    #[test]
    fn empty_prefix_sort_plan_is_enabled() {
        let pipeline = "sort";
        let text = rendered(pipeline, &LARGE, 4);
        assert_contains_all(
            &text,
            &[
                "Stage 1: supported | sort | op=sort | Tier 1 | group=1 | barrier\n",
                "  Supported stages: 1\n",
                "  Fusion groups: 1\n",
                "  Forks eliminated: 0\n",
                "  Fallback boundaries: 0\n",
                "Parallel: enabled (jobs=4, prefix=none, parallel_sort=stages 1, thresholds=prefix>=8388608,sort>=8388608)\n",
            ],
        );
    }

    #[test]
    fn mixed_fallback_multi_stage_opaque_run_counts() {
        let pipeline = "cat data.txt | grep a | unknown1 --x | unknown2 --y | wc -l";
        let ir = planned(pipeline, &LARGE);
        let parallel = plan_parallelism(&ir, &LARGE, 4, &ParallelThresholds::default());
        let text = render_explain(pipeline, &ir, None, &parallel);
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
                "Parallel: serial (reason=fallback present)\n",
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
Parallel: serial (reason=fallback present)
";
        assert_eq!(rendered(pipeline, &binary, 4), expected);
    }

    #[test]
    fn whole_fallback_shape_and_optional_detail() {
        let ir = PipelineIr::whole_fallback("cat a && grep b", None);
        let parallel = plan_parallelism(
            &ir,
            &InputProfile::Streamed,
            4,
            &ParallelThresholds::default(),
        );
        assert_eq!(
            render_explain("cat a && grep b", &ir, None, &parallel),
            "Pipeline: cat a && grep b\nWhole-pipeline fallback\nParallel: serial (reason=fallback present)\n"
        );
        assert_eq!(
            render_explain(
                "cat a && grep b",
                &ir,
                Some("non-C locale; hint: export LC_ALL=C to fuse"),
                &parallel
            ),
            "Pipeline: cat a && grep b\nWhole-pipeline fallback (non-C locale; hint: export LC_ALL=C to fuse)\nParallel: serial (reason=fallback present)\n"
        );
        let syntax = build_pipeline("cat a && grep b", &CommandRegistry::new());
        let text = render_explain("cat a && grep b", &syntax, None, &parallel);
        assert!(!text.contains("Summary"));
        assert!(!text.contains("Supported"));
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
        let parallel = plan_parallelism(&ir, &LARGE, 4, &ParallelThresholds::default());
        let text = render_explain(raw, &ir, None, &parallel);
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
Parallel: serial (reason=no chunk-safe leading stage or sort stage)
";
        assert_eq!(text, expected);
    }

    #[test]
    fn identity_cat_removed_and_source_rows_snapshot() {
        let pipeline = "cat data.txt | cat | wc -l";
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
Parallel: serial (reason=no chunk-safe leading stage or sort stage)
";
        assert_eq!(rendered(pipeline, &LARGE, 4), expected);
        let bare = rendered("cat", &LARGE, 4);
        assert_contains_all(
            &bare,
            &[
                "Stage 1: removed | cat | op=cat-identity | Tier 1 | group=none\n",
                "  Supported stages: 0\n",
                "  Fusion groups: 0\n",
                "  Forks eliminated: 0\n",
                "Parallel: serial (reason=no chunk-safe leading stage or sort stage)\n",
            ],
        );
    }

    #[test]
    fn every_serial_reason_appears_in_parallel_line() {
        let pipeline = "grep -a x";
        let ir = planned(pipeline, &SMALL);
        let jobs_one = plan_parallelism(&ir, &LARGE, 1, &ParallelThresholds::default());
        assert_eq!(parallel_line(&jobs_one), "Parallel: serial (reason=jobs=1)");
        let multiple = plan_parallelism(
            &ir,
            &InputProfile::MultipleFiles,
            4,
            &ParallelThresholds::default(),
        );
        assert_eq!(
            parallel_line(&multiple),
            "Parallel: serial (reason=multiple files)"
        );
        let streamed = plan_parallelism(
            &ir,
            &InputProfile::Streamed,
            4,
            &ParallelThresholds::default(),
        );
        assert_eq!(
            parallel_line(&streamed),
            "Parallel: serial (reason=streamed input)"
        );
        let small = plan_parallelism(&ir, &SMALL, 4, &ParallelThresholds::default());
        assert_eq!(
            parallel_line(&small),
            "Parallel: serial (reason=small input)"
        );
        let binary = plan_parallelism(&ir, &LARGE_BINARY, 4, &ParallelThresholds::default());
        assert_eq!(
            parallel_line(&binary),
            "Parallel: serial (reason=binary input)"
        );
        let custom = ParallelThresholds {
            prefix_min_bytes: 10,
            sort_min_bytes: 20,
        };
        let large = planned("cat data.txt | grep -a x", &LARGE);
        let enabled = plan_parallelism(&large, &LARGE, 8, &custom);
        assert_eq!(
            parallel_line(&enabled),
            "Parallel: enabled (jobs=8, prefix=stages 2-2, parallel_sort=none, thresholds=prefix>=10,sort>=20)"
        );
    }
}
