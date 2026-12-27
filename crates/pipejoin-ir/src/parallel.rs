//! Pure data-parallel planner over finalized pipeline IR and input profile.

use std::fmt;

use crate::{InputProfile, PipelineIr, PlanItem, StageOp};

/// Default minimum input size for a parallel prefix (8 MiB).
pub const PARALLEL_PREFIX_MIN_BYTES: u64 = 8 * 1024 * 1024;
/// Default minimum collected record size for a parallel sort (8 MiB).
pub const PARALLEL_SORT_MIN_BYTES: u64 = 8 * 1024 * 1024;

/// Tunable byte thresholds for parallel execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParallelThresholds {
    /// Minimum single-regular input size for any parallel execution.
    pub prefix_min_bytes: u64,
    /// Minimum collected record bytes before an eligible sort runs in parallel.
    pub sort_min_bytes: u64,
}

impl Default for ParallelThresholds {
    fn default() -> Self {
        Self {
            prefix_min_bytes: PARALLEL_PREFIX_MIN_BYTES,
            sort_min_bytes: PARALLEL_SORT_MIN_BYTES,
        }
    }
}

/// Inclusive range of original 1-based stage indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageRange {
    /// First original stage index.
    pub start: usize,
    /// Last original stage index.
    pub end: usize,
}

/// Why a pipeline must run serially.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SerialReason {
    /// Opaque run or whole-pipeline fallback is present.
    FallbackPresent,
    /// Effective worker count is 1.
    JobsOne,
    /// Input is multiple files.
    MultipleFiles,
    /// Input is streamed/unknown.
    StreamedInput,
    /// Single regular input is below the prefix threshold.
    SmallInput,
    /// Single regular input is not proven NUL-free.
    BinaryInput,
    /// No leading chunk-safe stage and no sort stage exist.
    NoChunkSafeOrSort,
}

impl SerialReason {
    /// Exact explain label for this reason.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::FallbackPresent => "fallback present",
            Self::JobsOne => "jobs=1",
            Self::MultipleFiles => "multiple files",
            Self::StreamedInput => "streamed input",
            Self::SmallInput => "small input",
            Self::BinaryInput => "binary input",
            Self::NoChunkSafeOrSort => "no chunk-safe leading stage or sort stage",
        }
    }
}

impl fmt::Display for SerialReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Parallel execution plan derived from finalized IR and input profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParallelPlan {
    /// Effective worker count.
    pub jobs: usize,
    /// Thresholds used to compute the plan.
    pub thresholds: ParallelThresholds,
    /// Longest leading chunk-safe stage range.
    pub prefix: Option<StageRange>,
    /// Original indices of parallel-sort-eligible `Sort` stages.
    pub parallel_sort: Vec<usize>,
    /// `None` when parallel execution is enabled; otherwise the serial reason.
    pub serial_reason: Option<SerialReason>,
}

impl ParallelPlan {
    /// Whether the plan is eligible for parallel execution.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.serial_reason.is_none()
    }

    /// Number of leading plan stages covered by `prefix`.
    #[must_use]
    pub fn prefix_stage_count(&self, ir: &PipelineIr) -> usize {
        let Some(range) = self.prefix else {
            return 0;
        };
        let mut count = 0;
        for item in &ir.items {
            match item {
                PlanItem::Stage(stage)
                    if (range.start..=range.end).contains(&stage.origin)
                        && stage.op.properties().chunk_safe =>
                {
                    count += 1;
                }
                _ => break,
            }
        }
        count
    }
}

fn has_fallback(ir: &PipelineIr) -> bool {
    ir.is_whole_fallback()
        || ir
            .items
            .iter()
            .any(|item| matches!(item, PlanItem::Opaque(_)))
}

fn leading_prefix(ir: &PipelineIr) -> Option<StageRange> {
    let mut range: Option<StageRange> = None;
    for item in &ir.items {
        let PlanItem::Stage(stage) = item else {
            break;
        };
        if !stage.op.properties().chunk_safe {
            break;
        }
        range = Some(match range {
            Some(mut current) => {
                current.end = stage.origin;
                current
            }
            None => StageRange {
                start: stage.origin,
                end: stage.origin,
            },
        });
    }
    range
}

fn eligible_sort_stages(ir: &PipelineIr) -> Vec<usize> {
    ir.items
        .iter()
        .filter_map(|item| match item {
            PlanItem::Stage(stage) if matches!(&stage.op, StageOp::Sort(_)) => Some(stage.origin),
            _ => None,
        })
        .collect()
}

fn serial_reason(
    ir: &PipelineIr,
    profile: &InputProfile,
    jobs: usize,
    thresholds: &ParallelThresholds,
    prefix: Option<StageRange>,
    parallel_sort: &[usize],
) -> Option<SerialReason> {
    if has_fallback(ir) {
        return Some(SerialReason::FallbackPresent);
    }
    if jobs <= 1 {
        return Some(SerialReason::JobsOne);
    }
    match profile {
        InputProfile::MultipleFiles => return Some(SerialReason::MultipleFiles),
        InputProfile::Streamed => return Some(SerialReason::StreamedInput),
        InputProfile::SingleRegular {
            size_bytes,
            nul_free,
        } => {
            if *size_bytes < thresholds.prefix_min_bytes {
                return Some(SerialReason::SmallInput);
            }
            if !*nul_free {
                return Some(SerialReason::BinaryInput);
            }
        }
    }
    if prefix.is_none() && parallel_sort.is_empty() {
        return Some(SerialReason::NoChunkSafeOrSort);
    }
    None
}

/// Compute the pure parallel plan for finalized IR and a probed input profile.
#[must_use]
pub fn plan_parallelism(
    ir: &PipelineIr,
    profile: &InputProfile,
    jobs: usize,
    thresholds: &ParallelThresholds,
) -> ParallelPlan {
    let prefix = leading_prefix(ir);
    let parallel_sort = eligible_sort_stages(ir);
    let reason = serial_reason(ir, profile, jobs, thresholds, prefix, &parallel_sort);
    ParallelPlan {
        jobs,
        thresholds: *thresholds,
        prefix,
        parallel_sort,
        serial_reason: reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AggregateSpec, FieldRange, FilterSpec, PassManager, PipelineIr, PlanItem, ProjectSpec,
        RangeSpec, RowStatus, SortSpec, Source, Stage, StageOp, StageRow, TrMode, TrSpec,
        WindowSpec,
    };

    const LARGE: InputProfile = InputProfile::SingleRegular {
        size_bytes: 8 * 1024 * 1024,
        nul_free: true,
    };

    fn filter() -> StageOp {
        StageOp::Filter(FilterSpec {
            pattern: b"a".to_vec(),
            invert: false,
            binary_mode: false,
        })
    }

    fn cut() -> StageOp {
        StageOp::Project(ProjectSpec::Cut {
            delimiter: b':',
            fields: vec![FieldRange { start: 1, end: 1 }],
        })
    }

    fn awk_print() -> StageOp {
        StageOp::Project(ProjectSpec::AwkPrint { fields: vec![1] })
    }

    fn jq_path() -> StageOp {
        StageOp::Project(ProjectSpec::JqPath {
            path: vec!["a".to_owned()],
        })
    }

    fn tr(mode: TrMode) -> StageOp {
        StageOp::Map(TrSpec {
            mode,
            set1: b"ab".to_vec(),
            set2: if mode == TrMode::Translate {
                b"cd".to_vec()
            } else {
                Vec::new()
            },
        })
    }

    fn sort() -> StageOp {
        StageOp::Sort(SortSpec {
            numeric: false,
            reverse: false,
            unique: false,
        })
    }

    fn uniq() -> StageOp {
        StageOp::Aggregate(AggregateSpec::Uniq { count: false })
    }

    fn wc() -> StageOp {
        StageOp::Aggregate(AggregateSpec::WcLines)
    }

    fn head() -> StageOp {
        StageOp::Window(WindowSpec::Head { count: 2 })
    }

    fn tail() -> StageOp {
        StageOp::Window(WindowSpec::Tail { count: 2 })
    }

    fn range() -> StageOp {
        StageOp::Range(RangeSpec { start: 1, end: 2 })
    }

    fn ir_from_ops(ops: Vec<StageOp>) -> PipelineIr {
        let rows = ops
            .iter()
            .enumerate()
            .map(|(index, op)| {
                StageRow::new(
                    index + 1,
                    format!("stage {}", index + 1),
                    "cmd".to_owned(),
                    op.kind().to_owned(),
                    op.properties().tier,
                    RowStatus::Supported,
                )
            })
            .collect();
        let items = ops
            .into_iter()
            .enumerate()
            .map(|(index, op)| {
                PlanItem::Stage(Stage {
                    raw: format!("stage {}", index + 1),
                    op,
                    origin: index + 1,
                })
            })
            .collect();
        let ir = PipelineIr {
            source: Source::Stdin,
            items,
            rows,
            whole_fallback: None,
        };
        PassManager::new().run(ir).expect("passes")
    }

    fn opaque_ir() -> PipelineIr {
        let mut ir = ir_from_ops(vec![filter(), cut()]);
        ir.items.insert(
            1,
            PlanItem::Opaque(crate::OpaqueRun {
                raw: "unknown".to_owned(),
                origins: vec![2],
            }),
        );
        ir.rows[1].status = RowStatus::Opaque;
        ir
    }

    fn plan(ir: &PipelineIr, profile: &InputProfile, jobs: usize) -> ParallelPlan {
        plan_parallelism(ir, profile, jobs, &ParallelThresholds::default())
    }

    #[test]
    fn pure_and_deterministic() {
        let ir = ir_from_ops(vec![filter(), cut(), wc()]);
        let first = plan(&ir, &LARGE, 4);
        let second = plan(&ir, &LARGE, 4);
        assert_eq!(first, second);
        assert!(first.is_enabled());
        assert_eq!(first.prefix, Some(StageRange { start: 1, end: 2 }));
        assert_eq!(first.prefix_stage_count(&ir), 2);
        assert!(first.parallel_sort.is_empty());
    }

    #[test]
    fn serial_reason_precedence() {
        let whole = PipelineIr::whole_fallback("cat a && grep b", None);
        assert_eq!(
            plan(&whole, &LARGE, 1).serial_reason,
            Some(SerialReason::FallbackPresent)
        );
        let mixed = opaque_ir();
        assert_eq!(
            plan(&mixed, &InputProfile::MultipleFiles, 4).serial_reason,
            Some(SerialReason::FallbackPresent)
        );
        let ir = ir_from_ops(vec![filter(), wc()]);
        assert_eq!(
            plan(&ir, &LARGE, 1).serial_reason,
            Some(SerialReason::JobsOne)
        );
        assert_eq!(
            plan(&ir, &InputProfile::MultipleFiles, 4).serial_reason,
            Some(SerialReason::MultipleFiles)
        );
        assert_eq!(
            plan(&ir, &InputProfile::Streamed, 4).serial_reason,
            Some(SerialReason::StreamedInput)
        );
        let small_binary = InputProfile::SingleRegular {
            size_bytes: 10,
            nul_free: false,
        };
        assert_eq!(
            plan(&ir, &small_binary, 4).serial_reason,
            Some(SerialReason::SmallInput)
        );
        let large_binary = InputProfile::SingleRegular {
            size_bytes: 8 * 1024 * 1024,
            nul_free: false,
        };
        assert_eq!(
            plan(&ir, &large_binary, 4).serial_reason,
            Some(SerialReason::BinaryInput)
        );
    }

    #[test]
    fn no_chunk_safe_stage_or_sort_serial_reason() {
        let ir = ir_from_ops(vec![jq_path(), wc()]);
        let result = plan(&ir, &LARGE, 4);
        assert_eq!(result.serial_reason, Some(SerialReason::NoChunkSafeOrSort));
        assert_eq!(result.prefix, None);
        assert!(result.parallel_sort.is_empty());
    }

    #[test]
    fn prefix_ranges_cover_chunk_safe_operators_only() {
        let safe_cases: Vec<Vec<StageOp>> = vec![
            vec![filter()],
            vec![filter(), cut()],
            vec![awk_print(), jq_path()],
            vec![tr(TrMode::Translate), wc()],
            vec![tr(TrMode::Delete), filter(), sort()],
        ];
        for ops in safe_cases {
            let ir = ir_from_ops(ops);
            let result = plan(&ir, &LARGE, 4);
            assert!(result.is_enabled(), "{result:?}");
            assert!(result.prefix.is_some(), "{result:?}");
        }
        let unsafe_cases: Vec<Vec<StageOp>> = vec![
            vec![jq_path()],
            vec![tr(TrMode::Squeeze)],
            vec![sort()],
            vec![uniq()],
            vec![wc()],
            vec![head()],
            vec![tail()],
            vec![range()],
            vec![jq_path(), filter()],
        ];
        for ops in unsafe_cases {
            let ir = ir_from_ops(ops);
            let result = plan(&ir, &LARGE, 4);
            assert_eq!(
                result.prefix, None,
                "expected no chunk-safe prefix for {result:?}"
            );
            if result.parallel_sort.is_empty() {
                assert_eq!(result.serial_reason, Some(SerialReason::NoChunkSafeOrSort));
            }
        }
    }

    #[test]
    fn empty_prefix_with_sort_is_enabled() {
        let ir = ir_from_ops(vec![sort(), head()]);
        let result = plan(&ir, &LARGE, 4);
        assert!(result.is_enabled());
        assert_eq!(result.prefix, None);
        assert_eq!(result.parallel_sort, vec![1]);
        assert_eq!(result.prefix_stage_count(&ir), 0);
    }

    #[test]
    fn parallel_sort_lists_all_sort_stages_independent_of_prefix() {
        let ir = ir_from_ops(vec![filter(), sort(), wc(), sort()]);
        let result = plan(&ir, &LARGE, 4);
        assert!(result.is_enabled());
        assert_eq!(result.prefix, Some(StageRange { start: 1, end: 1 }));
        assert_eq!(result.parallel_sort, vec![2, 4]);
        let sort_first = ir_from_ops(vec![sort(), wc()]);
        let result = plan(&sort_first, &LARGE, 4);
        assert_eq!(result.prefix, None);
        assert_eq!(result.parallel_sort, vec![1]);
        assert!(result.is_enabled());
    }

    #[test]
    fn parameterized_thresholds_and_jobs() {
        let ir = ir_from_ops(vec![filter(), sort()]);
        let thresholds = ParallelThresholds {
            prefix_min_bytes: 10,
            sort_min_bytes: 50,
        };
        let below = InputProfile::SingleRegular {
            size_bytes: 9,
            nul_free: true,
        };
        let at = InputProfile::SingleRegular {
            size_bytes: 10,
            nul_free: true,
        };
        let small = plan_parallelism(&ir, &below, 8, &thresholds);
        assert_eq!(small.serial_reason, Some(SerialReason::SmallInput));
        assert_eq!(small.jobs, 8);
        assert_eq!(small.thresholds, thresholds);
        let enabled = plan_parallelism(&ir, &at, 8, &thresholds);
        assert!(enabled.is_enabled());
        assert_eq!(enabled.jobs, 8);
        assert_eq!(enabled.thresholds.sort_min_bytes, 50);
    }
}
