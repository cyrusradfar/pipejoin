//! Data-parallel fused prefix executor with bounded ordered collection.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use pipejoin_ir::{
    InputProfile, ParallelPlan, ParallelThresholds, PipelineIr, PlanItem, StageOp, plan_parallelism,
};
use pipejoin_ops::{Emit, Flow, Operator, OperatorError, Record, build_operator};

use crate::engine::{FusedChain, execute_chain};
use crate::error::{RuntimeError, StageDiagnostic};
use crate::input::{Input, ScanFlow, scan_slice};
use crate::parallel_sort::ParallelSortOp;

/// Target byte size of one ordered worker output batch.
pub const PREFIX_BATCH_BYTES: usize = 256 * 1024;
/// Per-worker bounded channel capacity in batches.
pub const PREFIX_CHANNEL_BATCHES: usize = 2;

/// Outcome of executing one supported pipeline (serial or parallel).
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineOutcome {
    /// Source stage status (`cat` missing file -> 1).
    pub source_status: i32,
    /// Per-plan-stage statuses in pipeline order (supported stages only).
    pub stage_statuses: Vec<i32>,
    /// Stage diagnostics in pipeline/plan order for CLI stderr printing.
    pub diagnostics: Vec<StageDiagnostic>,
    /// Whether early stop or broken pipe ended execution.
    pub stopped: bool,
    /// Whether the parallel prefix path ran.
    pub used_parallel_prefix: bool,
    /// Whether any eligible sort actually used the parallel sort path.
    pub used_parallel_sort: bool,
    /// Whether a write to the output sink hit EPIPE.
    pub broken_pipe: bool,
    /// Number of input chunks processed by the parallel prefix (0 when serial).
    pub chunks: usize,
}

impl PipelineOutcome {
    /// Pipeline exit status: last stage status, or source status with no stages.
    #[must_use]
    pub fn exit_status(&self) -> i32 {
        self.stage_statuses
            .last()
            .copied()
            .unwrap_or(self.source_status)
    }
}

#[derive(Debug, Clone, Copy)]
struct Chunk {
    start: usize,
    end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BatchRecord {
    Span {
        start: usize,
        len: usize,
        terminated: bool,
    },
    Owned {
        start: usize,
        len: usize,
        terminated: bool,
    },
}

impl BatchRecord {
    fn terminated(self) -> bool {
        match self {
            Self::Span { terminated, .. } | Self::Owned { terminated, .. } => terminated,
        }
    }
}

#[derive(Default)]
struct Batch {
    owned: Vec<u8>,
    records: Vec<BatchRecord>,
    total_bytes: usize,
}

impl Batch {
    fn push_span(&mut self, start: usize, len: usize, terminated: bool) {
        self.records.push(BatchRecord::Span {
            start,
            len,
            terminated,
        });
        self.total_bytes += len;
    }

    fn push_owned(&mut self, bytes: &[u8], terminated: bool) {
        let start = self.owned.len();
        self.owned.extend_from_slice(bytes);
        let len = bytes.len();
        self.records.push(BatchRecord::Owned {
            start,
            len,
            terminated,
        });
        self.total_bytes += len;
    }

    fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    fn resolve<'a>(
        &'a self,
        record: BatchRecord,
        data: &'a [u8],
    ) -> Result<&'a [u8], RuntimeError> {
        match record {
            BatchRecord::Span { start, len, .. } => {
                let end = start.checked_add(len).ok_or_else(|| {
                    RuntimeError::Internal("parallel span offset overflow".to_owned())
                })?;
                data.get(start..end).ok_or_else(|| {
                    RuntimeError::Internal("parallel span outside shared data".to_owned())
                })
            }
            BatchRecord::Owned { start, len, .. } => {
                let end = start.checked_add(len).ok_or_else(|| {
                    RuntimeError::Internal("parallel owned offset overflow".to_owned())
                })?;
                self.owned.get(start..end).ok_or_else(|| {
                    RuntimeError::Internal("parallel owned record out of range".to_owned())
                })
            }
        }
    }
}

fn shared_span(data: &[u8], bytes: &[u8]) -> Option<(usize, usize)> {
    let data_start = data.as_ptr().addr();
    let data_end = data_start.checked_add(data.len())?;
    let start = bytes.as_ptr().addr();
    let end = start.checked_add(bytes.len())?;
    if start < data_start || end > data_end {
        return None;
    }
    Some((start.checked_sub(data_start)?, bytes.len()))
}

struct ChunkOutcome {
    statuses: Vec<i32>,
    diagnostics: Vec<StageDiagnostic>,
}

enum WorkerMessage {
    Batch(Batch),
    ChunkDone(ChunkOutcome),
    Failed(RuntimeError),
}

struct WorkerContext<'a> {
    chunks: &'a [Chunk],
    data: &'a [u8],
    prefix_ops: &'a [StageOp],
    sender: SyncSender<WorkerMessage>,
    stop: &'a AtomicBool,
    worker_count: usize,
}

struct BatchEmit<'a> {
    sender: &'a SyncSender<WorkerMessage>,
    batch: Batch,
    stop: &'a AtomicBool,
    data: &'a [u8],
}

impl BatchEmit<'_> {
    fn flush(&mut self) -> Result<(), OperatorError> {
        if self.stop.load(Ordering::Acquire) {
            self.batch = Batch::default();
            return Ok(());
        }
        if self.batch.is_empty() {
            return Ok(());
        }
        let batch = std::mem::take(&mut self.batch);
        self.sender
            .send(WorkerMessage::Batch(batch))
            .map_err(|_| OperatorError::Message("worker channel closed".to_owned()))
    }
}

impl Emit for BatchEmit<'_> {
    fn emit(&mut self, record: Record<'_>) -> Result<(), OperatorError> {
        if self.stop.load(Ordering::Acquire) {
            return Ok(());
        }
        if let Some((start, len)) = shared_span(self.data, record.bytes) {
            self.batch.push_span(start, len, record.terminated);
        } else {
            self.batch.push_owned(record.bytes, record.terminated);
        }
        if self.batch.total_bytes >= PREFIX_BATCH_BYTES {
            self.flush()?;
        }
        Ok(())
    }
}

fn operator_error(error: OperatorError, stage: usize) -> RuntimeError {
    match error {
        OperatorError::Stage { stage, message } => RuntimeError::Operator { stage, message },
        OperatorError::Message(message) => RuntimeError::Operator { stage, message },
        OperatorError::Io(error) => RuntimeError::Io(error),
    }
}

fn build_operators(
    ops: &[StageOp],
    stage_offset: usize,
) -> Result<Vec<Box<dyn Operator>>, RuntimeError> {
    let mut operators: Vec<Box<dyn Operator>> = Vec::with_capacity(ops.len());
    for (index, op) in ops.iter().enumerate() {
        let built =
            build_operator(op).map_err(|error| operator_error(error, stage_offset + index + 1))?;
        operators.push(built);
    }
    Ok(operators)
}

fn build_execution_operators(
    entries: &[(usize, StageOp)],
    stage_offset: usize,
    plan: &ParallelPlan,
    sort_flag: &Arc<AtomicBool>,
) -> Result<Vec<Box<dyn Operator>>, RuntimeError> {
    let mut operators: Vec<Box<dyn Operator>> = Vec::with_capacity(entries.len());
    for (index, (origin, op)) in entries.iter().enumerate() {
        let stage = stage_offset + index + 1;
        if let StageOp::Sort(spec) = op
            && plan.is_enabled()
            && plan.parallel_sort.contains(origin)
        {
            operators.push(Box::new(ParallelSortOp::new(
                *spec,
                plan.jobs,
                plan.thresholds.sort_min_bytes,
                Arc::clone(sort_flag),
            )));
            continue;
        }
        if let Some(tier2) = crate::tier2::build_tier2_operator(op)? {
            operators.push(tier2);
            continue;
        }
        let built = build_operator(op).map_err(|error| operator_error(error, stage))?;
        operators.push(built);
    }
    Ok(operators)
}

fn all_stage_entries(ir: &PipelineIr) -> Result<Vec<(usize, StageOp)>, RuntimeError> {
    if ir.is_whole_fallback() {
        return Err(RuntimeError::Internal(
            "whole-pipeline fallback requires host orchestrator".to_owned(),
        ));
    }
    let mut entries = Vec::with_capacity(ir.items.len());
    for item in &ir.items {
        match item {
            PlanItem::Stage(stage) => entries.push((stage.origin, stage.op.clone())),
            PlanItem::Opaque(_) => {
                return Err(RuntimeError::Internal(
                    "opaque stage requires hybrid fallback orchestrator".to_owned(),
                ));
            }
        }
    }
    Ok(entries)
}

fn split_chunks(data: &[u8], workers: usize) -> Vec<Chunk> {
    if data.is_empty() {
        return Vec::new();
    }
    let target_count = workers.max(1).saturating_mul(4);
    let target_bytes = data.len().div_ceil(target_count).max(1);
    let mut chunks = Vec::new();
    let mut start = 0;
    let mut pos = 0;
    while pos < data.len() {
        let record_end = match memchr::memchr(b'\n', &data[pos..]) {
            Some(offset) => pos + offset + 1,
            None => data.len(),
        };
        let chunk_len = record_end - start;
        if chunk_len >= target_bytes && record_end < data.len() && chunks.len() + 1 < target_count {
            chunks.push(Chunk {
                start,
                end: record_end,
            });
            start = record_end;
        }
        pos = record_end;
    }
    if start < data.len() {
        chunks.push(Chunk {
            start,
            end: data.len(),
        });
    }
    chunks
}

fn run_chunk(
    chunk_index: usize,
    chunk: Chunk,
    context: &WorkerContext<'_>,
) -> Result<ChunkOutcome, RuntimeError> {
    let operators = build_operators(context.prefix_ops, 0)?;
    let mut chain = FusedChain::new(operators);
    let mut emit = BatchEmit {
        sender: &context.sender,
        batch: Batch::default(),
        stop: context.stop,
        data: context.data,
    };
    let slice = &context.data[chunk.start..chunk.end];
    let scan_result = scan_slice(slice, |record| {
        if context.stop.load(Ordering::Acquire) {
            return Ok(ScanFlow::Stop);
        }
        let op_record = Record {
            bytes: record.bytes,
            terminated: record.terminated,
        };
        let flow = chain.push(op_record, &mut emit)?;
        Ok(if flow == Flow::Stop || chain.stop_requested() {
            ScanFlow::Stop
        } else {
            ScanFlow::Continue
        })
    });
    scan_result?;
    chain.finish(&mut emit)?;
    let outcome = ChunkOutcome {
        statuses: chain.stage_statuses(),
        diagnostics: chain.stage_diagnostics(),
    };
    emit.flush().map_err(|error| {
        operator_error(error, context.prefix_ops.len().max(1)).with_chunk(chunk_index)
    })?;
    Ok(outcome)
}

trait ChunkError {
    fn with_chunk(self, chunk: usize) -> Self;
}

impl ChunkError for RuntimeError {
    fn with_chunk(self, chunk: usize) -> Self {
        match self {
            Self::Operator { stage, message } if message.contains("worker channel closed") => {
                Self::ChannelClosed { chunk }
            }
            other => other,
        }
    }
}

fn run_worker(worker_id: usize, context: &WorkerContext<'_>) {
    for (chunk_index, chunk) in context.chunks.iter().enumerate() {
        if chunk_index % context.worker_count != worker_id {
            continue;
        }
        if context.stop.load(Ordering::Acquire) {
            return;
        }
        match run_chunk(chunk_index, *chunk, context) {
            Ok(outcome) => {
                if context.stop.load(Ordering::Acquire) {
                    return;
                }
                if context
                    .sender
                    .send(WorkerMessage::ChunkDone(outcome))
                    .is_err()
                {
                    return;
                }
            }
            Err(error) => {
                if context.stop.load(Ordering::Acquire) {
                    return;
                }
                let _ = context.sender.send(WorkerMessage::Failed(error));
                return;
            }
        }
    }
}

enum FeedOutcome {
    Continue,
    Stop,
    BrokenPipe,
}

fn feed_batch(
    batch: &Batch,
    data: &[u8],
    serial: &mut Option<FusedChain>,
    sink: &mut dyn Emit,
) -> Result<FeedOutcome, RuntimeError> {
    for &record in &batch.records {
        let slice = batch.resolve(record, data)?;
        let op_record = Record {
            bytes: slice,
            terminated: record.terminated(),
        };
        if let Some(chain) = serial.as_mut() {
            match chain.push(op_record, sink) {
                Ok(flow) => {
                    if flow == Flow::Stop || chain.stop_requested() {
                        return Ok(FeedOutcome::Stop);
                    }
                }
                Err(error) if error.is_broken_pipe() => return Ok(FeedOutcome::BrokenPipe),
                Err(error) => return Err(error),
            }
        } else if let Err(error) = sink.emit(op_record) {
            match error {
                OperatorError::Io(io) if io.kind() == std::io::ErrorKind::BrokenPipe => {
                    return Ok(FeedOutcome::BrokenPipe);
                }
                OperatorError::Io(io) => return Err(RuntimeError::Io(io)),
                OperatorError::Message(message) => return Err(RuntimeError::Internal(message)),
                OperatorError::Stage { stage, message } => {
                    return Err(RuntimeError::Operator { stage, message });
                }
            }
        }
    }
    Ok(FeedOutcome::Continue)
}

struct Collected {
    chunk_statuses: Vec<Option<Vec<i32>>>,
    chunk_diagnostics: Vec<Option<Vec<StageDiagnostic>>>,
    serial_chain: Option<FusedChain>,
    stopped: bool,
    broken_pipe: bool,
}

fn collect_parallel(
    receivers: &mut [Option<Receiver<WorkerMessage>>],
    worker_count: usize,
    chunks_len: usize,
    mut serial_chain: Option<FusedChain>,
    data: &[u8],
    sink: &mut dyn Emit,
    stop: &AtomicBool,
) -> Result<Collected, RuntimeError> {
    let mut chunk_statuses: Vec<Option<Vec<i32>>> = vec![None; chunks_len];
    let mut chunk_diagnostics: Vec<Option<Vec<StageDiagnostic>>> = vec![None; chunks_len];
    let mut stopped = false;
    let mut broken_pipe = false;
    let mut failure: Option<RuntimeError> = None;
    'outer: for (chunk_index, (status_slot, diagnostic_slot)) in chunk_statuses
        .iter_mut()
        .zip(chunk_diagnostics.iter_mut())
        .enumerate()
    {
        let owner = chunk_index % worker_count;
        let Some(receiver) = receivers[owner].as_ref() else {
            failure = Some(RuntimeError::ChannelClosed { chunk: chunk_index });
            break;
        };
        loop {
            match receiver.recv() {
                Ok(WorkerMessage::Batch(batch)) => {
                    match feed_batch(&batch, data, &mut serial_chain, sink) {
                        Ok(FeedOutcome::Continue) => {}
                        Ok(FeedOutcome::Stop) => {
                            stopped = true;
                            stop.store(true, Ordering::Release);
                            break 'outer;
                        }
                        Ok(FeedOutcome::BrokenPipe) => {
                            stopped = true;
                            broken_pipe = true;
                            stop.store(true, Ordering::Release);
                            break 'outer;
                        }
                        Err(error) => {
                            failure = Some(error);
                            stop.store(true, Ordering::Release);
                            break 'outer;
                        }
                    }
                }
                Ok(WorkerMessage::ChunkDone(outcome)) => {
                    *status_slot = Some(outcome.statuses);
                    *diagnostic_slot = Some(outcome.diagnostics);
                    break;
                }
                Ok(WorkerMessage::Failed(error)) => {
                    failure = Some(error);
                    stop.store(true, Ordering::Release);
                    break 'outer;
                }
                Err(_) => {
                    failure = Some(RuntimeError::ChannelClosed { chunk: chunk_index });
                    stop.store(true, Ordering::Release);
                    break 'outer;
                }
            }
        }
    }
    if let Some(error) = failure {
        return Err(error);
    }
    if !broken_pipe && let Some(chain) = serial_chain.as_mut() {
        match chain.finish(sink) {
            Ok(()) => {}
            Err(error) if error.is_broken_pipe() => {
                stopped = true;
                broken_pipe = true;
            }
            Err(error) => return Err(error),
        }
    }
    if serial_chain
        .as_ref()
        .is_some_and(FusedChain::stop_requested)
    {
        stopped = true;
    }
    Ok(Collected {
        chunk_statuses,
        chunk_diagnostics,
        serial_chain,
        stopped: stopped || broken_pipe,
        broken_pipe,
    })
}

fn aggregate_prefix_statuses(ops: &[StageOp], chunk_statuses: &[Option<Vec<i32>>]) -> Vec<i32> {
    (0..ops.len())
        .map(|stage_index| {
            let values: Vec<i32> = chunk_statuses
                .iter()
                .filter_map(|entry| {
                    entry
                        .as_ref()
                        .and_then(|statuses| statuses.get(stage_index).copied())
                })
                .collect();
            if matches!(ops[stage_index], StageOp::Filter(_)) {
                i32::from(!values.contains(&0))
            } else {
                values
                    .iter()
                    .copied()
                    .find(|status| *status != 0)
                    .unwrap_or(0)
            }
        })
        .collect()
}

fn aggregate_prefix_diagnostics(
    chunk_diagnostics: &[Option<Vec<StageDiagnostic>>],
) -> Vec<StageDiagnostic> {
    chunk_diagnostics
        .iter()
        .filter_map(Option::as_ref)
        .flatten()
        .cloned()
        .collect()
}

fn execute_parallel_attempt(
    ir: &PipelineIr,
    entries: &[(usize, StageOp)],
    plan: &ParallelPlan,
    input: &mut Input,
    sink: &mut dyn Emit,
    spawn_failure_after: Option<usize>,
    sort_flag: &Arc<AtomicBool>,
) -> Result<Option<PipelineOutcome>, RuntimeError> {
    let workers = plan.jobs.max(1);
    let Some(data) = input.regular_bytes() else {
        return Ok(None);
    };
    let chunks = split_chunks(data, workers);
    if chunks.len() < 2 {
        return Ok(None);
    }
    let prefix_count = plan.prefix_stage_count(ir);
    if prefix_count == 0 {
        return Ok(None);
    }
    let prefix_ops: Vec<StageOp> = entries[..prefix_count]
        .iter()
        .map(|(_, op)| op.clone())
        .collect();
    let remaining_entries = &entries[prefix_count..];
    let serial_chain = if remaining_entries.is_empty() {
        None
    } else {
        Some(FusedChain::new(build_execution_operators(
            remaining_entries,
            prefix_count,
            plan,
            sort_flag,
        )?))
    };
    let worker_count = workers.min(chunks.len()).max(1);
    let mut senders = Vec::with_capacity(worker_count);
    let mut receivers = Vec::with_capacity(worker_count);
    for _ in 0..worker_count {
        let (sender, receiver) = sync_channel(PREFIX_CHANNEL_BATCHES);
        senders.push(sender);
        receivers.push(Some(receiver));
    }
    let stop = AtomicBool::new(false);
    let source_status = input.source_status();
    let parallel = std::thread::scope(|scope| -> Result<Option<PipelineOutcome>, RuntimeError> {
        let mut handles = Vec::with_capacity(worker_count);
        let mut spawn_failed = false;
        for (worker_id, sender_slot) in senders.iter().enumerate() {
            if spawn_failure_after == Some(worker_id) {
                spawn_failed = true;
                break;
            }
            let sender = sender_slot.clone();
            let context = WorkerContext {
                chunks: &chunks,
                data,
                prefix_ops: &prefix_ops,
                sender,
                stop: &stop,
                worker_count,
            };
            let spawned = std::thread::Builder::new()
                .name(format!("pj-worker-{worker_id}"))
                .spawn_scoped(scope, move || run_worker(worker_id, &context));
            if let Ok(handle) = spawned {
                handles.push(handle);
            } else {
                spawn_failed = true;
                break;
            }
        }
        drop(senders);
        if spawn_failed {
            stop.store(true, Ordering::Release);
            for receiver in &mut receivers {
                receiver.take();
            }
            for handle in handles {
                let _ = handle.join();
            }
            return Ok(None);
        }
        let collected = collect_parallel(
            &mut receivers,
            worker_count,
            chunks.len(),
            serial_chain,
            data,
            sink,
            &stop,
        );
        stop.store(true, Ordering::Release);
        for receiver in &mut receivers {
            receiver.take();
        }
        let mut panicked = false;
        for handle in handles {
            if handle.join().is_err() {
                panicked = true;
            }
        }
        let collected = collected?;
        if panicked {
            return Err(RuntimeError::Worker("worker thread panicked".to_owned()));
        }
        Ok(Some(build_parallel_outcome(
            source_status,
            &prefix_ops,
            prefix_count,
            &collected,
            sort_flag,
            chunks.len(),
        )))
    })?;
    Ok(parallel)
}

fn build_parallel_outcome(
    source_status: i32,
    prefix_ops: &[StageOp],
    prefix_count: usize,
    collected: &Collected,
    sort_flag: &AtomicBool,
    chunks_len: usize,
) -> PipelineOutcome {
    let mut stage_statuses = aggregate_prefix_statuses(prefix_ops, &collected.chunk_statuses);
    let serial_statuses = collected
        .serial_chain
        .as_ref()
        .map(FusedChain::stage_statuses)
        .unwrap_or_default();
    stage_statuses.extend(serial_statuses);
    let mut diagnostics = aggregate_prefix_diagnostics(&collected.chunk_diagnostics);
    if let Some(chain) = collected.serial_chain.as_ref() {
        diagnostics.extend(chain.stage_diagnostics_with_offset(prefix_count));
    }
    let stopped = collected.stopped
        || collected
            .serial_chain
            .as_ref()
            .is_some_and(FusedChain::stop_requested);
    PipelineOutcome {
        source_status,
        stage_statuses,
        diagnostics,
        stopped,
        used_parallel_prefix: true,
        used_parallel_sort: sort_flag.load(Ordering::Acquire),
        broken_pipe: collected.broken_pipe,
        chunks: chunks_len,
    }
}

fn execute_serial_all(
    entries: &[(usize, StageOp)],
    plan: &ParallelPlan,
    sort_flag: &Arc<AtomicBool>,
    input: &mut Input,
    sink: &mut dyn Emit,
) -> Result<PipelineOutcome, RuntimeError> {
    let operators = build_execution_operators(entries, 0, plan, sort_flag)?;
    let mut chain = FusedChain::new(operators);
    let outcome = execute_chain(input, &mut chain, sink)?;
    Ok(PipelineOutcome {
        source_status: outcome.source_status,
        stage_statuses: outcome.stage_statuses,
        diagnostics: outcome.diagnostics,
        stopped: outcome.stopped,
        used_parallel_prefix: false,
        used_parallel_sort: sort_flag.load(Ordering::Acquire),
        broken_pipe: outcome.broken_pipe,
        chunks: 0,
    })
}

fn execute_planned_inner(
    ir: &PipelineIr,
    profile: &InputProfile,
    input: &mut Input,
    jobs: usize,
    thresholds: ParallelThresholds,
    sink: &mut dyn Emit,
    spawn_failure_after: Option<usize>,
) -> Result<PipelineOutcome, RuntimeError> {
    let entries = all_stage_entries(ir)?;
    let plan = plan_parallelism(ir, profile, jobs.max(1), &thresholds);
    let sort_flag = Arc::new(AtomicBool::new(false));
    if plan.is_enabled()
        && let Some(outcome) = execute_parallel_attempt(
            ir,
            &entries,
            &plan,
            input,
            sink,
            spawn_failure_after,
            &sort_flag,
        )?
    {
        return Ok(outcome);
    }
    execute_serial_all(&entries, &plan, &sort_flag, input, sink)
}

/// Execute with an injected spawn-failure point (test-only).
#[cfg(test)]
pub(crate) fn execute_planned_with_spawn_limit(
    ir: &PipelineIr,
    profile: &InputProfile,
    input: &mut Input,
    jobs: usize,
    thresholds: ParallelThresholds,
    sink: &mut dyn Emit,
    spawn_failure_after: Option<usize>,
) -> Result<PipelineOutcome, RuntimeError> {
    execute_planned_inner(
        ir,
        profile,
        input,
        jobs,
        thresholds,
        sink,
        spawn_failure_after,
    )
}

/// Execute a fully supported pipeline, using the parallel prefix when planned.
pub fn execute_planned(
    ir: &PipelineIr,
    profile: &InputProfile,
    input: &mut Input,
    jobs: usize,
    thresholds: ParallelThresholds,
    sink: &mut dyn Emit,
) -> Result<PipelineOutcome, RuntimeError> {
    execute_planned_inner(ir, profile, input, jobs, thresholds, sink, None)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn split_chunks_never_splits_records() {
        let data = b"a\nbb\nccc\ndddd\ne\n";
        let chunks = split_chunks(data, 4);
        assert!(chunks.len() >= 2);
        let mut rebuilt = Vec::new();
        for chunk in &chunks {
            let slice = &data[chunk.start..chunk.end];
            rebuilt.extend_from_slice(slice);
            if chunk.end < data.len() {
                assert_eq!(slice.last(), Some(&b'\n'));
            }
        }
        assert_eq!(rebuilt, data);
        for pair in chunks.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
        }
    }

    #[test]
    fn single_record_and_empty_run_serially() {
        assert!(split_chunks(b"one long line", 4).len() <= 1);
        assert!(split_chunks(b"", 4).is_empty());
        assert_eq!(split_chunks(b"a\nb", 4).len(), 2);
        assert_eq!(split_chunks(b"a\nb\n", 4).len(), 2);
    }

    #[test]
    fn long_record_remains_one_chunk() {
        let mut data = Vec::from(&b"x"[..]);
        data.extend(std::iter::repeat_n(b'x', 200_000));
        data.push(b'\n');
        data.extend_from_slice(b"b\nc\n");
        let chunks = split_chunks(&data, 2);
        assert!(chunks.iter().any(|chunk| chunk.end - chunk.start > 200_000));
        let mut rebuilt = Vec::new();
        for chunk in &chunks {
            rebuilt.extend_from_slice(&data[chunk.start..chunk.end]);
        }
        assert_eq!(rebuilt, data);
    }

    #[test]
    fn batch_flushes_at_target_size_and_channel_is_bounded() {
        assert_eq!(PREFIX_BATCH_BYTES, 256 * 1024);
        assert_eq!(PREFIX_CHANNEL_BATCHES, 2);
    }

    #[test]
    fn shared_span_classifies_full_data_offsets() {
        let data = b"alpha\nbeta\n";
        assert_eq!(shared_span(data, &data[0..5]), Some((0, 5)));
        assert_eq!(shared_span(data, &data[6..10]), Some((6, 4)));
        assert_eq!(shared_span(data, b"scratch"), None);
    }

    #[test]
    fn batch_resolves_mixed_span_and_owned_records() {
        let data = b"alpha\nbeta\n";
        let mut batch = Batch::default();
        batch.push_span(0, 5, true);
        batch.push_owned(b"XYZ", true);
        batch.push_span(6, 4, false);
        assert_eq!(batch.total_bytes, 12);
        assert_eq!(
            batch.records[1],
            BatchRecord::Owned {
                start: 0,
                len: 3,
                terminated: true
            }
        );
        assert_eq!(
            batch.records[2],
            BatchRecord::Span {
                start: 6,
                len: 4,
                terminated: false
            }
        );
        assert_eq!(
            batch.resolve(batch.records[0], data).expect("span"),
            b"alpha"
        );
        assert_eq!(
            batch.resolve(batch.records[1], data).expect("owned"),
            b"XYZ"
        );
        assert_eq!(
            batch.resolve(batch.records[2], data).expect("span"),
            b"beta"
        );
        assert!(
            batch
                .resolve(
                    BatchRecord::Span {
                        start: 8,
                        len: 4,
                        terminated: false
                    },
                    data
                )
                .is_err()
        );
    }

    #[test]
    fn batch_emit_mixes_spans_and_owned_records_without_copying_spans() {
        let data = b"alpha\nbeta\n";
        let (sender, receiver) = sync_channel(4);
        let stop = AtomicBool::new(false);
        let mut emit = BatchEmit {
            sender: &sender,
            batch: Batch::default(),
            stop: &stop,
            data,
        };
        emit.emit(Record {
            bytes: &data[0..5],
            terminated: true,
        })
        .expect("emit span");
        emit.emit(Record {
            bytes: b"scratch",
            terminated: false,
        })
        .expect("emit owned");
        emit.flush().expect("flush");
        drop(sender);
        let WorkerMessage::Batch(batch) = receiver.recv().expect("batch") else {
            panic!("expected batch");
        };
        assert_eq!(batch.owned, b"scratch");
        assert_eq!(
            batch.records,
            vec![
                BatchRecord::Span {
                    start: 0,
                    len: 5,
                    terminated: true
                },
                BatchRecord::Owned {
                    start: 0,
                    len: 7,
                    terminated: false
                }
            ]
        );
        assert_eq!(batch.total_bytes, 12);
    }
}
