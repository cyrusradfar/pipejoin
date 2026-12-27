use crate::{
    AggregateSpec, FuseStreamingPass, InputProfile, OpaqueRun, Pass, PassManager, PipelineIr,
    PlanItem, PlanSummary, ProjectSpec, RowStatus, SortSpec, Source, Stage, StageOp, StageRow,
    Tier, TrMode, TrSpec, WindowSpec, apply_input_profile,
};

fn row(index: usize, command: &str, status: RowStatus, tier: Tier) -> StageRow {
    StageRow::new(
        index,
        command.to_owned(),
        command.split_whitespace().next().unwrap_or("").to_owned(),
        command.to_owned(),
        tier,
        status,
    )
}

fn stage(origin: usize, raw: &str, op: StageOp) -> PlanItem {
    PlanItem::Stage(Stage {
        raw: raw.to_owned(),
        op,
        origin,
    })
}

fn grep_op(binary: bool) -> StageOp {
    StageOp::Filter(crate::FilterSpec {
        pattern: b"x".to_vec(),
        invert: false,
        binary_mode: binary,
    })
}

fn awk_print_op() -> StageOp {
    StageOp::Project(ProjectSpec::AwkPrint { fields: vec![1] })
}

fn jq_op() -> StageOp {
    StageOp::Project(ProjectSpec::JqPath {
        path: vec!["a".to_owned()],
    })
}

fn sort_op() -> StageOp {
    StageOp::Sort(SortSpec {
        numeric: false,
        reverse: false,
        unique: false,
    })
}

fn tr_op(set2: &[u8], mode: TrMode) -> StageOp {
    StageOp::Map(TrSpec {
        mode,
        set1: vec![b'a'],
        set2: set2.to_vec(),
    })
}

fn base_ir(items: Vec<PlanItem>, rows: Vec<StageRow>) -> PipelineIr {
    PipelineIr {
        source: Source::Stdin,
        items,
        rows,
        whole_fallback: None,
    }
}

fn run_default(ir: PipelineIr) -> PipelineIr {
    PassManager::new().run(ir).expect("default passes succeed")
}

fn nulfree() -> InputProfile {
    InputProfile::SingleRegular {
        size_bytes: 1024,
        nul_free: true,
    }
}

fn binary() -> InputProfile {
    InputProfile::SingleRegular {
        size_bytes: 1024,
        nul_free: false,
    }
}

#[test]
fn identity_cat_removed_in_first_and_middle_positions() {
    let rows = vec![
        row(1, "cat", RowStatus::Supported, Tier::Tier1),
        row(2, "grep x", RowStatus::Supported, Tier::Tier1),
        row(3, "cat", RowStatus::Supported, Tier::Tier1),
        row(4, "wc -l", RowStatus::Supported, Tier::Tier1),
    ];
    let ir = base_ir(
        vec![
            stage(1, "cat ", StageOp::Identity),
            stage(2, " grep x ", grep_op(true)),
            stage(3, " cat ", StageOp::Identity),
            stage(4, " wc -l", StageOp::Aggregate(AggregateSpec::WcLines)),
        ],
        rows,
    );
    let planned = run_default(ir);
    assert_eq!(planned.items.len(), 2);
    assert_eq!(planned.rows[0].status, RowStatus::Removed);
    assert_eq!(planned.rows[2].status, RowStatus::Removed);
    let summary = planned.summary().expect("summary");
    assert_eq!(summary.supported_stages, 2);
    assert_eq!(summary.fused_groups, 1);
    assert_eq!(summary.forks_eliminated, 3);
    assert_eq!(summary.fallback_boundaries, 0);
}

fn sort_plan() -> PipelineIr {
    let rows = vec![
        row(1, "grep x", RowStatus::Supported, Tier::Tier1),
        row(2, "cat", RowStatus::Supported, Tier::Tier1),
        row(3, "sort", RowStatus::Supported, Tier::Tier1),
        row(4, "wc -l", RowStatus::Supported, Tier::Tier1),
        row(5, "head", RowStatus::Supported, Tier::Tier1),
    ];
    let ir = base_ir(
        vec![
            stage(1, "grep x ", grep_op(true)),
            stage(2, " cat ", StageOp::Identity),
            stage(3, " sort ", sort_op()),
            stage(4, " wc -l ", StageOp::Aggregate(AggregateSpec::WcLines)),
            stage(5, " head", StageOp::Window(WindowSpec::Head { count: 10 })),
        ],
        rows,
    );
    run_default(ir)
}

#[test]
fn trailing_identity_cat_is_kept_for_exit_status() {
    let rows = vec![
        row(1, "grep x", RowStatus::Supported, Tier::Tier1),
        row(2, "cat", RowStatus::Supported, Tier::Tier1),
    ];
    let ir = base_ir(
        vec![
            stage(1, " grep x ", grep_op(true)),
            stage(2, " cat ", StageOp::Identity),
        ],
        rows,
    );
    let planned = run_default(ir);
    assert_eq!(planned.items.len(), 2);
    assert_eq!(planned.rows[1].status, RowStatus::Supported);
    let rows = vec![
        row(1, "cat", RowStatus::Source, Tier::Tier1),
        row(2, "cat", RowStatus::Supported, Tier::Tier1),
    ];
    let mut ir = base_ir(vec![stage(1, " cat f ", StageOp::Identity)], rows);
    ir.source = Source::Files(vec![std::path::PathBuf::from("f")]);
    let planned = run_default(ir);
    assert_eq!(planned.items.len(), 1);
    assert_eq!(planned.rows[1].status, RowStatus::Supported);
}

#[test]
fn sort_is_its_own_barrier_group() {
    let planned = sort_plan();
    let rows = &planned.rows;
    assert_eq!(rows[0].group, Some(1));
    assert_eq!(rows[1].status, RowStatus::Removed);
    assert_eq!(rows[2].group, Some(2));
    assert!(rows[2].barrier);
    assert_eq!(rows[3].group, Some(3));
    assert_eq!(rows[4].group, Some(3));
}

#[test]
fn sort_plan_summary_counts() {
    let planned = sort_plan();
    let summary = planned.summary().expect("summary");
    assert_eq!(summary.fused_groups, 3);
    assert_eq!(summary.forks_eliminated, 4);
    assert_eq!(summary.fallback_boundaries, 0);
    assert_eq!(summary.processes, 1);
}

fn mixed_plan() -> PipelineIr {
    let rows = vec![
        row(1, "cat", RowStatus::Supported, Tier::Tier1),
        row(2, "grep x", RowStatus::Supported, Tier::Tier1),
        row(3, "unknown", RowStatus::Supported, Tier::Tier1),
        row(4, "tail", RowStatus::Supported, Tier::Tier1),
        row(5, "sort", RowStatus::Supported, Tier::Tier1),
        row(6, "wc -l", RowStatus::Supported, Tier::Tier1),
        row(7, "head", RowStatus::Supported, Tier::Tier1),
    ];
    let ir = base_ir(
        vec![
            PlanItem::Opaque(OpaqueRun {
                raw: "cat f ".into(),
                origins: vec![1],
            }),
            stage(2, " grep x ", grep_op(true)),
            PlanItem::Opaque(OpaqueRun {
                raw: " unknown ".into(),
                origins: vec![3],
            }),
            PlanItem::Opaque(OpaqueRun {
                raw: " tail ".into(),
                origins: vec![4],
            }),
            stage(5, " sort ", sort_op()),
            stage(6, " wc -l ", StageOp::Aggregate(AggregateSpec::WcLines)),
            stage(7, " head", StageOp::Window(WindowSpec::Head { count: 10 })),
        ],
        rows,
    );
    run_default(ir)
}

#[test]
fn mixed_opaque_summary_counts() {
    let planned = mixed_plan();
    let summary = planned.summary().expect("summary");
    assert_eq!(summary.supported_stages, 4);
    assert_eq!(summary.fused_groups, 3);
    assert_eq!(summary.opaque_runs, 2);
    assert_eq!(summary.processes, 3);
    assert_eq!(summary.fallback_boundaries, 4);
    assert_eq!(summary.forks_eliminated, 2);
}

#[test]
fn mixed_opaque_runs_merge_and_preserve_origins() {
    let planned = mixed_plan();
    let merged = planned.items.iter().find_map(|i| match i {
        PlanItem::Opaque(run) if run.origins.len() == 2 => Some(run),
        _ => None,
    });
    let merged = merged.expect("merged opaque run");
    assert_eq!(merged.raw, " unknown | tail ");
    assert_eq!(merged.origins, vec![3, 4]);
}

#[test]
fn whole_fallback_has_no_summary() {
    let ir = PipelineIr::whole_fallback("cat a && grep b", None);
    let planned = run_default(ir.clone());
    assert_eq!(planned, ir);
    assert!(planned.summary().is_none());
}

#[test]
fn passes_are_pure_and_ordered() {
    let ir = base_ir(
        vec![stage(1, "cat", StageOp::Identity)],
        vec![row(1, "cat", RowStatus::Supported, Tier::Tier1)],
    );
    let original = ir.clone();
    let manager = PassManager::new();
    assert_eq!(manager.names(), vec!["drop-identity-cat", "fuse-streaming"]);
    let planned = manager.run(ir).expect("passes");
    assert_eq!(original.items.len(), 1);
    assert!(planned.items.is_empty());
}

#[test]
fn profile_lowering_plain_grep_and_awk_require_nul_free() {
    let make = || {
        base_ir(
            vec![
                stage(1, "grep x ", grep_op(false)),
                stage(2, " awk '{print $1}' ", awk_print_op()),
            ],
            vec![
                row(1, "grep x", RowStatus::Supported, Tier::Tier1),
                row(2, "awk '{print $1}'", RowStatus::Supported, Tier::Tier1),
            ],
        )
    };
    let fused = apply_input_profile(make(), &nulfree());
    assert!(fused.items.iter().all(|i| matches!(i, PlanItem::Stage(_))));
    let lowered = apply_input_profile(make(), &binary());
    assert!(
        lowered
            .items
            .iter()
            .all(|i| matches!(i, PlanItem::Opaque(_)))
    );
    assert_eq!(lowered.rows[0].status, RowStatus::Opaque);
    let raw_concat = match &lowered.items[0] {
        PlanItem::Opaque(run) => run.raw.clone(),
        PlanItem::Stage(_) => String::new(),
    };
    assert_eq!(raw_concat, "grep x ");
}

#[test]
fn grep_binary_and_cut_do_not_require_proof() {
    let make = || {
        base_ir(
            vec![
                stage(1, "grep -a x ", grep_op(true)),
                stage(
                    2,
                    " cut -f1 ",
                    StageOp::Project(ProjectSpec::Cut {
                        delimiter: b'\t',
                        fields: vec![crate::FieldRange { start: 1, end: 1 }],
                    }),
                ),
            ],
            vec![
                row(1, "grep -a x", RowStatus::Supported, Tier::Tier1),
                row(2, "cut -f1", RowStatus::Supported, Tier::Tier1),
            ],
        )
    };
    for profile in [
        binary(),
        InputProfile::Streamed,
        InputProfile::MultipleFiles,
    ] {
        let lowered = apply_input_profile(make(), &profile);
        assert_eq!(lowered.items, make().items);
    }
}

#[test]
fn tr_and_jq_properties() {
    let tr_nul = tr_op(&[0], TrMode::Translate);
    let tr_other = tr_op(b"b", TrMode::Translate);
    let tr_delete = tr_op(&[], TrMode::Delete);
    let tr_squeeze = tr_op(&[], TrMode::Squeeze);
    assert!(tr_nul.properties().can_introduce_nul);
    assert!(!tr_other.properties().can_introduce_nul);
    assert!(!tr_delete.properties().can_introduce_nul);
    assert!(!tr_squeeze.properties().can_introduce_nul);
    assert!(jq_op().properties().can_introduce_nul);
}

#[test]
fn tr_squeeze_is_not_chunk_safe_but_translate_and_delete_are() {
    let tr_other = tr_op(b"b", TrMode::Translate);
    let tr_delete = tr_op(&[], TrMode::Delete);
    let tr_squeeze = tr_op(&[], TrMode::Squeeze);
    assert!(!tr_squeeze.properties().chunk_safe);
    assert!(tr_other.properties().chunk_safe);
    assert!(tr_delete.properties().chunk_safe);
}

#[test]
fn tr_nul_makes_downstream_plain_grep_opaque() {
    let tr_nul = tr_op(&[0], TrMode::Translate);
    let make = || {
        base_ir(
            vec![
                stage(1, "tr a '\\000' ", tr_nul.clone()),
                stage(2, " grep x ", grep_op(false)),
            ],
            vec![
                row(1, "tr a \\000", RowStatus::Supported, Tier::Tier1),
                row(2, "grep x", RowStatus::Supported, Tier::Tier1),
            ],
        )
    };
    let lowered = apply_input_profile(make(), &nulfree());
    assert!(matches!(lowered.items[0], PlanItem::Stage(_)));
    assert!(matches!(lowered.items[1], PlanItem::Opaque(_)));
    assert_eq!(lowered.rows[1].status, RowStatus::Opaque);
}

#[test]
fn jq_sets_nul_proof_false_after_output() {
    let make = || {
        base_ir(
            vec![
                stage(1, "jq -r .a ", jq_op()),
                stage(2, " awk '{print $1}' ", awk_print_op()),
            ],
            vec![
                row(1, "jq -r .a", RowStatus::Supported, Tier::Tier1),
                row(2, "awk '{print $1}'", RowStatus::Supported, Tier::Tier1),
            ],
        )
    };
    let lowered = apply_input_profile(make(), &nulfree());
    assert!(matches!(lowered.items[0], PlanItem::Stage(_)));
    assert!(matches!(lowered.items[1], PlanItem::Opaque(_)));
}

#[test]
fn awk_sum_is_tier2_and_requires_nul_free() {
    let op = StageOp::Aggregate(AggregateSpec::AwkSum { field: 2 });
    let props = op.properties();
    assert_eq!(props.tier, Tier::Tier2);
    assert!(props.requires_nul_free_input);
    assert!(!props.chunk_safe);
    let make = || {
        base_ir(
            vec![stage(1, " awk '{s += $2} END {print s}' ", op.clone())],
            vec![row(
                1,
                "awk '{s += $2} END {print s}'",
                RowStatus::Supported,
                Tier::Tier2,
            )],
        )
    };
    assert!(matches!(
        apply_input_profile(make(), &nulfree()).items[0],
        PlanItem::Stage(_)
    ));
    assert!(matches!(
        apply_input_profile(make(), &binary()).items[0],
        PlanItem::Opaque(_)
    ));
}

#[test]
fn existing_opaque_resets_proof() {
    let make = || {
        base_ir(
            vec![
                stage(1, "grep x ", grep_op(false)),
                PlanItem::Opaque(OpaqueRun {
                    raw: " unknown ".into(),
                    origins: vec![2],
                }),
                stage(3, " awk '{print $1}' ", awk_print_op()),
            ],
            vec![
                row(1, "grep x", RowStatus::Supported, Tier::Tier1),
                row(2, "unknown", RowStatus::Opaque, Tier::Tier1),
                row(3, "awk '{print $1}'", RowStatus::Supported, Tier::Tier1),
            ],
        )
    };
    let lowered = apply_input_profile(make(), &nulfree());
    assert!(matches!(lowered.items[0], PlanItem::Stage(_)));
    assert!(matches!(lowered.items[2], PlanItem::Opaque(_)));
}

#[test]
fn no_command_name_checks_in_properties_or_passes() {
    let fake = StageOp::Project(ProjectSpec::JqPath {
        path: vec!["x".into()],
    });
    assert!(!fake.properties().chunk_safe);
    let fake_filter = StageOp::Filter(crate::FilterSpec {
        pattern: vec![],
        invert: true,
        binary_mode: true,
    });
    let ir = base_ir(
        vec![stage(1, "custom-adapter ", fake_filter)],
        vec![row(1, "custom-adapter", RowStatus::Supported, Tier::Tier1)],
    );
    let planned = run_default(ir);
    let summary: PlanSummary = planned.summary().expect("summary");
    assert_eq!(summary.supported_stages, 1);
    assert_eq!(planned.rows[0].group, Some(1));
}

#[test]
fn fuse_pass_alone_is_pure() {
    let ir = base_ir(
        vec![
            stage(1, "grep x ", grep_op(true)),
            stage(2, " sort ", sort_op()),
        ],
        vec![
            row(1, "grep x", RowStatus::Supported, Tier::Tier1),
            row(2, "sort", RowStatus::Supported, Tier::Tier1),
        ],
    );
    let before = ir.clone();
    let planned = FuseStreamingPass.run(ir).expect("fuse");
    assert_eq!(planned.items, before.items);
    assert_eq!(before.rows[0].group, None);
    assert_eq!(planned.rows[0].group, Some(1));
}
