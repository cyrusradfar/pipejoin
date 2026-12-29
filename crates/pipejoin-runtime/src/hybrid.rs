//! Hybrid orchestrator: in-process supported runs bridged with host `sh` runs over OS pipes.

use std::io::Write;
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use pipejoin_ir::{PipelineIr, PlanItem, Source, StageOp};
use pipejoin_ops::{Emit, OperatorError, build_operator};

use crate::engine::{FusedChain, RunOutcome, execute_chain};
use crate::error::{RuntimeError, StageDiagnostic};
use crate::input::{Input, STREAM_CHUNK_BYTES, ScanFlow};
use crate::output::{OutputWriter, ProcessStdout};

/// Grace period for upstream opaque children after a downstream stop or error.
const STOPPED_CHILD_GRACE: Duration = Duration::from_millis(250);
/// Poll interval while waiting for a stopped child to exit on its own.
const CHILD_POLL_INTERVAL: Duration = Duration::from_millis(5);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Component {
    Supported(Vec<StageOp>),
    Opaque(String),
}

fn partition(ir: &PipelineIr) -> Vec<Component> {
    let mut components: Vec<Component> = Vec::new();
    for item in &ir.items {
        match item {
            PlanItem::Stage(stage) => match components.last_mut() {
                Some(Component::Supported(ops)) => ops.push(stage.op.clone()),
                _ => components.push(Component::Supported(vec![stage.op.clone()])),
            },
            PlanItem::Opaque(run) => match components.last_mut() {
                Some(Component::Opaque(raw)) => {
                    raw.push('|');
                    raw.push_str(&run.raw);
                }
                _ => components.push(Component::Opaque(run.raw.clone())),
            },
        }
    }
    components
}

fn exit_code(status: ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}

fn operator_error(error: OperatorError, stage: usize) -> RuntimeError {
    match error {
        OperatorError::Stage { stage, message } => RuntimeError::Operator { stage, message },
        OperatorError::Message(message) => RuntimeError::Operator { stage, message },
        OperatorError::Io(error) => RuntimeError::Io(error),
    }
}

/// Execute one contiguous supported run in one process.
pub fn execute_supported_run(
    ops: &[StageOp],
    input: &mut Input,
    sink: &mut dyn Emit,
) -> Result<RunOutcome, RuntimeError> {
    let mut operators = Vec::with_capacity(ops.len());
    for (index, op) in ops.iter().enumerate() {
        if let Some(tier2) = crate::tier2::build_tier2_operator(op)? {
            operators.push(tier2);
            continue;
        }
        let built = build_operator(op).map_err(|error| operator_error(error, index + 1))?;
        operators.push(built);
    }
    let mut chain = FusedChain::new(operators);
    execute_chain(input, &mut chain, sink)
}

fn finish_sink<W: Write>(writer: OutputWriter<W>) -> Result<bool, RuntimeError> {
    match writer.finish() {
        Ok(_) => Ok(false),
        Err(error) if error.is_broken_pipe() => Ok(true),
        Err(error) => Err(error),
    }
}

fn combine_run(
    result: Result<RunOutcome, RuntimeError>,
    flushed: Result<bool, RuntimeError>,
) -> Result<(Option<RunOutcome>, bool), RuntimeError> {
    let flushed_broken = flushed?;
    match result {
        Ok(outcome) => {
            let broken = outcome.broken_pipe || flushed_broken;
            Ok((Some(outcome), broken))
        }
        Err(error) if error.is_broken_pipe() => Ok((None, true)),
        Err(error) => Err(error),
    }
}

fn run_into<W: Write>(
    ops: &[StageOp],
    mut input: Input,
    mut writer: OutputWriter<W>,
) -> (Result<Option<RunOutcome>, RuntimeError>, bool) {
    let result = execute_supported_run(ops, &mut input, &mut writer);
    let flushed = finish_sink(writer);
    match combine_run(result, flushed) {
        Ok((outcome, broken)) => (Ok(outcome), broken),
        Err(error) => (Err(error), false),
    }
}

fn run_supported_job(
    component_index: usize,
    ops: &[StageOp],
    input: Input,
    sink: Sink,
) -> ThreadResult {
    let (outcome, stdout_broken_pipe) = match sink {
        Sink::Pipe(writer) => {
            let (outcome, _internal_broken_pipe) = run_into(ops, input, writer);
            (outcome, false)
        }
        Sink::Stdout(writer) => run_into(ops, input, writer),
    };
    ThreadResult {
        component_index,
        outcome,
        stdout_broken_pipe,
    }
}

fn pump_files(mut input: Input, mut writer: ChildStdin) -> Result<(), RuntimeError> {
    let scan = input.scan(STREAM_CHUNK_BYTES, |record| {
        writer.write_all(record.bytes)?;
        if record.terminated {
            writer.write_all(b"\n")?;
        }
        Ok(ScanFlow::Continue)
    });
    match scan {
        Ok(()) => Ok(()),
        Err(error) if error.is_broken_pipe() => Ok(()),
        Err(error) => Err(error),
    }
}

struct ThreadResult {
    component_index: usize,
    outcome: Result<Option<RunOutcome>, RuntimeError>,
    stdout_broken_pipe: bool,
}

/// Outcome of executing a pipeline with opaque runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HybridOutcome {
    /// Final pipeline status from the last component.
    pub status: i32,
    /// Whether a supported component hit EPIPE on pj's own stdout.
    pub broken_pipe: bool,
    /// Stage diagnostics from supported components for CLI stderr printing.
    pub diagnostics: Vec<StageDiagnostic>,
}

enum Sink {
    Pipe(OutputWriter<ChildStdin>),
    Stdout(OutputWriter<ProcessStdout>),
}

enum Job {
    Supported {
        component_index: usize,
        ops: Vec<StageOp>,
        input: Input,
        sink: Sink,
    },
    Pump {
        input: Input,
        writer: ChildStdin,
    },
}

fn cleanup_children(children: &mut [Option<Child>]) {
    for slot in children {
        if let Some(mut child) = slot.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn wait_with_grace(child: &mut Child, grace: Duration) -> i32 {
    let deadline = Instant::now() + grace;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return exit_code(status),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                return child.wait().map_or(1, exit_code);
            }
            Ok(None) => std::thread::sleep(CHILD_POLL_INTERVAL),
            Err(_) => {
                let _ = child.kill();
                return child.wait().map_or(1, exit_code);
            }
        }
    }
}

fn component_input(
    index: usize,
    source: &Source,
    stdout_handles: &mut [Option<ChildStdout>],
) -> Result<Input, RuntimeError> {
    if index == 0 {
        return Input::open(source);
    }
    let Some(stdout) = stdout_handles[index - 1].take() else {
        return Err(RuntimeError::Internal(
            "missing upstream opaque stdout pipe".to_owned(),
        ));
    };
    Ok(Input::from_reader(Box::new(stdout)))
}

fn component_sink(
    index: usize,
    components_len: usize,
    stdin_handles: &mut [Option<ChildStdin>],
) -> Result<Sink, RuntimeError> {
    if index + 1 < components_len {
        let Some(stdin) = stdin_handles[index + 1].take() else {
            return Err(RuntimeError::Internal(
                "missing downstream opaque stdin pipe".to_owned(),
            ));
        };
        return Ok(Sink::Pipe(OutputWriter::new(stdin)));
    }
    Ok(Sink::Stdout(OutputWriter::new(ProcessStdout)))
}

fn prepare_jobs(
    components: &[Component],
    source: &Source,
    stdin_handles: &mut [Option<ChildStdin>],
    stdout_handles: &mut [Option<ChildStdout>],
) -> Result<Vec<Job>, RuntimeError> {
    let mut jobs = Vec::new();
    for (index, component) in components.iter().enumerate() {
        match component {
            Component::Opaque(_) => {
                if index == 0
                    && matches!(source, Source::Files(_))
                    && let Some(writer) = stdin_handles[index].take()
                {
                    jobs.push(Job::Pump {
                        input: Input::open(source)?,
                        writer,
                    });
                }
            }
            Component::Supported(ops) => {
                let input = component_input(index, source, stdout_handles)?;
                let sink = component_sink(index, components.len(), stdin_handles)?;
                jobs.push(Job::Supported {
                    component_index: index,
                    ops: ops.clone(),
                    input,
                    sink,
                });
            }
        }
    }
    Ok(jobs)
}

struct ChildSlots {
    children: Vec<Option<Child>>,
    stdin: Vec<Option<ChildStdin>>,
    stdout: Vec<Option<ChildStdout>>,
}

fn spawn_opaque_children(
    components: &[Component],
    source: &Source,
) -> Result<ChildSlots, RuntimeError> {
    let mut slots = ChildSlots {
        children: Vec::with_capacity(components.len()),
        stdin: Vec::with_capacity(components.len()),
        stdout: Vec::with_capacity(components.len()),
    };
    for (index, component) in components.iter().enumerate() {
        slots.children.push(None);
        slots.stdin.push(None);
        slots.stdout.push(None);
        let Component::Opaque(raw) = component else {
            continue;
        };
        let stdin = if index == 0 && matches!(source, Source::Stdin) {
            Stdio::inherit()
        } else {
            Stdio::piped()
        };
        let stdout = if index + 1 < components.len() {
            Stdio::piped()
        } else {
            Stdio::inherit()
        };
        let spawned = Command::new("/bin/sh")
            .arg("-c")
            .arg(raw)
            .stdin(stdin)
            .stdout(stdout)
            .stderr(Stdio::inherit())
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(error) => {
                cleanup_children(&mut slots.children);
                return Err(RuntimeError::Io(error));
            }
        };
        slots.stdin[index] = child.stdin.take();
        slots.stdout[index] = child.stdout.take();
        slots.children[index] = Some(child);
    }
    Ok(slots)
}

fn run_jobs(jobs: Vec<Job>) -> (Vec<ThreadResult>, Option<RuntimeError>) {
    let mut results = Vec::new();
    let mut spawn_error = None;
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        let mut pending = jobs.into_iter();
        for job in pending.by_ref() {
            let spawned = match job {
                Job::Supported {
                    component_index,
                    ops,
                    input,
                    sink,
                } => std::thread::Builder::new()
                    .name(format!("pj-run-{component_index}"))
                    .spawn_scoped(scope, move || {
                        run_supported_job(component_index, &ops, input, sink)
                    }),
                Job::Pump { input, writer } => std::thread::Builder::new()
                    .name("pj-cat-files".to_owned())
                    .spawn_scoped(scope, move || ThreadResult {
                        component_index: 0,
                        outcome: pump_files(input, writer).map(|()| None),
                        stdout_broken_pipe: false,
                    }),
            };
            match spawned {
                Ok(handle) => handles.push(handle),
                Err(error) => {
                    spawn_error = Some(RuntimeError::Io(error));
                    break;
                }
            }
        }
        drop(pending);
        for handle in handles {
            results.push(handle.join().unwrap_or_else(|_| ThreadResult {
                component_index: usize::MAX,
                outcome: Err(RuntimeError::Worker("pipeline thread panicked".to_owned())),
                stdout_broken_pipe: false,
            }));
        }
    });
    (results, spawn_error)
}

fn stop_component_index(results: &[ThreadResult]) -> Option<usize> {
    results
        .iter()
        .filter(|result| match &result.outcome {
            Err(_) => true,
            Ok(Some(outcome)) => outcome.stopped,
            Ok(None) => false,
        })
        .map(|result| result.component_index)
        .min()
}

fn wait_children(slots: &mut ChildSlots, stop_index: Option<usize>) -> Vec<Option<i32>> {
    let mut statuses = vec![None; slots.children.len()];
    for (index, slot) in slots.children.iter_mut().enumerate() {
        let Some(child) = slot.as_mut() else {
            continue;
        };
        let status = if stop_index.is_some_and(|stop| index < stop) {
            wait_with_grace(child, STOPPED_CHILD_GRACE)
        } else {
            child.wait().map_or(1, exit_code)
        };
        statuses[index] = Some(status);
    }
    statuses
}

fn supported_stage_offsets(components: &[Component]) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(components.len());
    let mut supported = 0;
    for component in components {
        offsets.push(supported);
        if let Component::Supported(ops) = component {
            supported += ops.len();
        }
    }
    offsets
}

fn collect_component_diagnostics(
    outcome: &RunOutcome,
    offset: usize,
    diagnostics: &mut Vec<StageDiagnostic>,
) {
    diagnostics.extend(
        outcome
            .diagnostics
            .iter()
            .map(|diagnostic| StageDiagnostic {
                stage: diagnostic.stage + offset,
                status: diagnostic.status,
                message: diagnostic.message.clone(),
            }),
    );
}

struct HybridCollected {
    statuses: Vec<Option<i32>>,
    broken_pipe: bool,
    diagnostics: Vec<StageDiagnostic>,
}

fn collect_results(
    results: Vec<ThreadResult>,
    mut statuses: Vec<Option<i32>>,
    stage_offsets: &[usize],
) -> Result<HybridCollected, RuntimeError> {
    let mut error = None;
    let mut stdout_broken_pipe = false;
    let mut diagnostics = Vec::new();
    for result in results {
        stdout_broken_pipe |= result.stdout_broken_pipe;
        match result.outcome {
            Ok(Some(outcome)) => {
                if result.component_index < statuses.len() {
                    statuses[result.component_index] = Some(outcome.exit_status());
                }
                let offset = stage_offsets
                    .get(result.component_index)
                    .copied()
                    .unwrap_or(0);
                collect_component_diagnostics(&outcome, offset, &mut diagnostics);
            }
            Ok(None) => {}
            Err(failure) => {
                if error.is_none() {
                    error = Some(failure);
                }
            }
        }
    }
    match error {
        Some(failure) => Err(failure),
        None => Ok(HybridCollected {
            statuses,
            broken_pipe: stdout_broken_pipe,
            diagnostics,
        }),
    }
}

/// Execute a pipeline with opaque runs bridged to host shells over OS pipes.
pub fn execute_hybrid(ir: &PipelineIr) -> Result<HybridOutcome, RuntimeError> {
    let components = partition(ir);
    if !components
        .iter()
        .any(|component| matches!(component, Component::Opaque(_)))
    {
        return Err(RuntimeError::Internal(
            "hybrid execution requires at least one opaque run".to_owned(),
        ));
    }
    let mut slots = spawn_opaque_children(&components, &ir.source)?;
    let jobs = match prepare_jobs(&components, &ir.source, &mut slots.stdin, &mut slots.stdout) {
        Ok(jobs) => jobs,
        Err(error) => {
            slots.stdin.clear();
            slots.stdout.clear();
            cleanup_children(&mut slots.children);
            return Err(error);
        }
    };
    slots.stdin.clear();
    slots.stdout.clear();
    let (results, spawn_error) = run_jobs(jobs);
    let stop_index = stop_component_index(&results);
    let statuses = wait_children(&mut slots, stop_index);
    if let Some(error) = spawn_error {
        return Err(error);
    }
    let stage_offsets = supported_stage_offsets(&components);
    let collected = collect_results(results, statuses, &stage_offsets)?;
    let status = collected
        .statuses
        .last()
        .and_then(|status| *status)
        .unwrap_or(0);
    Ok(HybridOutcome {
        status,
        broken_pipe: collected.broken_pipe,
        diagnostics: collected.diagnostics,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pipejoin_ir::{
        AggregateSpec, InputProfile, OpaqueRun, PassManager, PipelineIr, PlanItem, Stage,
    };
    use pipejoin_ops::{CommandRegistry, build_pipeline};

    fn planned(pipeline: &str, profile: &InputProfile) -> PipelineIr {
        let registry = CommandRegistry::new();
        let ir = build_pipeline(pipeline, &registry);
        let lowered = pipejoin_ir::apply_input_profile(ir, profile);
        PassManager::new().run(lowered).expect("passes")
    }

    #[test]
    fn partition_keeps_supported_run_across_sort_barrier_together() {
        let profile = InputProfile::SingleRegular {
            size_bytes: 100,
            nul_free: true,
        };
        let ir = planned(
            "cat data.txt | grep -a a | sort -n | wc -l | sed 's/^/N=/'",
            &profile,
        );
        let components = partition(&ir);
        assert_eq!(components.len(), 2);
        assert!(matches!(&components[0], Component::Supported(ops) if ops.len() == 3));
        assert!(matches!(&components[1], Component::Opaque(raw) if raw.contains("sed")));
    }

    #[test]
    fn hybrid_outcome_carries_supported_component_diagnostics() {
        let data = b"{\"a\":1}\n{\"a\":}\n";
        let dir = std::env::temp_dir().join(format!("pj-hybrid-diag-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("in.jsonl");
        std::fs::write(&path, data).expect("write fixture");
        let profile = InputProfile::SingleRegular {
            size_bytes: data.len() as u64,
            nul_free: true,
        };
        let pipeline = format!("cat '{}' | sed 's/^/ /' | jq -r '.a'", path.display());
        let ir = planned(&pipeline, &profile);
        let outcome = execute_hybrid(&ir).expect("hybrid");
        assert_eq!(outcome.status, 5);
        assert!(!outcome.broken_pipe);
        assert_eq!(outcome.diagnostics.len(), 1);
        assert_eq!(outcome.diagnostics[0].stage, 1);
        assert_eq!(outcome.diagnostics[0].status, 5);
        assert!(
            outcome.diagnostics[0]
                .message
                .starts_with("jq: parse error")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn partition_merges_adjacent_opaque_items() {
        let ir = PipelineIr {
            source: Source::Stdin,
            items: vec![
                PlanItem::Opaque(OpaqueRun {
                    raw: "printf x ".to_owned(),
                    origins: vec![1],
                }),
                PlanItem::Opaque(OpaqueRun {
                    raw: " sort -k1 ".to_owned(),
                    origins: vec![2],
                }),
                PlanItem::Stage(Stage {
                    raw: " wc -l".to_owned(),
                    op: StageOp::Aggregate(AggregateSpec::WcLines),
                    origin: 3,
                }),
            ],
            rows: Vec::new(),
            whole_fallback: None,
        };
        let components = partition(&ir);
        assert_eq!(components.len(), 2);
        assert!(matches!(&components[0], Component::Opaque(raw) if raw == "printf x | sort -k1 "));
        assert!(matches!(&components[1], Component::Supported(ops) if ops.len() == 1));
    }
}
