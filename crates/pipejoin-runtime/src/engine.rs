//! Fused in-process operator chain engine.

use std::io::Write;

use pipejoin_ops::{Emit, Flow, Operator, OperatorDiagnostic, OperatorError, Record};

use crate::RuntimeError;
use crate::error::StageDiagnostic;
use crate::input::{Input, STREAM_CHUNK_BYTES, ScanFlow};
use crate::output::OutputWriter;

/// Error attributed to a chain stage position.
fn map_operator_error(error: OperatorError, stage: usize) -> RuntimeError {
    match error {
        OperatorError::Stage { stage, message } => RuntimeError::Operator { stage, message },
        OperatorError::Message(message) => RuntimeError::Operator { stage, message },
        OperatorError::Io(error) => RuntimeError::Io(error),
    }
}

fn map_downstream_error(error: RuntimeError, _stage: usize) -> OperatorError {
    match error {
        RuntimeError::Operator { stage, message } => OperatorError::Stage { stage, message },
        RuntimeError::Io(error) => OperatorError::Io(error),
        RuntimeError::Internal(message)
        | RuntimeError::JitUnavailable(message)
        | RuntimeError::Worker(message) => OperatorError::Message(message),
        RuntimeError::NonRegularInput => OperatorError::Message("non-regular input".to_owned()),
        RuntimeError::ChannelClosed { chunk } => {
            OperatorError::Message(format!("worker channel closed before chunk {chunk}"))
        }
    }
}

impl<W: Write> Emit for OutputWriter<W> {
    fn emit(&mut self, record: Record<'_>) -> Result<(), OperatorError> {
        self.write_all(record.bytes).map_err(map_logical_error)?;
        if record.terminated {
            self.write_all(b"\n").map_err(map_logical_error)?;
        }
        Ok(())
    }
}

fn map_logical_error(error: RuntimeError) -> OperatorError {
    match error {
        RuntimeError::Io(error) => OperatorError::Io(error),
        other => OperatorError::Message(other.to_string()),
    }
}

struct ChainState {
    stopped: bool,
}

struct ChainEmit<'a, 'b> {
    rest: &'a mut [Box<dyn Operator>],
    sink: &'b mut dyn Emit,
    state: &'a mut ChainState,
    base: usize,
    suppress_on_stop: bool,
}

fn push_chain(
    ops: &mut [Box<dyn Operator>],
    record: Record<'_>,
    sink: &mut dyn Emit,
    state: &mut ChainState,
    base: usize,
    suppress_on_stop: bool,
) -> Result<Flow, RuntimeError> {
    let Some((head, tail)) = ops.split_first_mut() else {
        if state.stopped && suppress_on_stop {
            return Ok(Flow::Stop);
        }
        return sink
            .emit(record)
            .map(|()| Flow::Continue)
            .map_err(|error| map_operator_error(error, base + 1));
    };
    let mut emit = ChainEmit {
        rest: tail,
        sink,
        state,
        base: base + 1,
        suppress_on_stop,
    };
    let flow = head
        .push(record, &mut emit)
        .map_err(|error| map_operator_error(error, base + 1))?;
    if flow == Flow::Stop {
        state.stopped = true;
    }
    Ok(flow)
}

impl Emit for ChainEmit<'_, '_> {
    fn emit(&mut self, record: Record<'_>) -> Result<(), OperatorError> {
        if self.suppress_on_stop && self.state.stopped {
            return Ok(());
        }
        match push_chain(
            self.rest,
            record,
            self.sink,
            self.state,
            self.base,
            self.suppress_on_stop,
        ) {
            Ok(Flow::Stop) => {
                self.state.stopped = true;
                Ok(())
            }
            Ok(Flow::Continue) => Ok(()),
            Err(error) => Err(map_downstream_error(error, self.base)),
        }
    }
}

/// Fused in-process chain of operators.
pub struct FusedChain {
    ops: Vec<Box<dyn Operator>>,
    state: ChainState,
}

impl FusedChain {
    /// Build a chain from operators in pipeline order.
    #[must_use]
    pub fn new(ops: Vec<Box<dyn Operator>>) -> Self {
        Self {
            ops,
            state: ChainState { stopped: false },
        }
    }

    /// Number of stages in the chain.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ops.len()
    }

    /// Whether the chain has no stages.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// Push one record through the chain.
    pub fn push(&mut self, record: Record<'_>, sink: &mut dyn Emit) -> Result<Flow, RuntimeError> {
        if self.state.stopped {
            return Ok(Flow::Stop);
        }
        let flow = push_chain(&mut self.ops, record, sink, &mut self.state, 0, true)?;
        Ok(if self.state.stopped { Flow::Stop } else { flow })
    }

    /// Finish all stages in pipeline order.
    pub fn finish(&mut self, sink: &mut dyn Emit) -> Result<(), RuntimeError> {
        let mut rest: &mut [Box<dyn Operator>] = &mut self.ops;
        let mut base = 0;
        while let Some((head, tail)) = rest.split_first_mut() {
            {
                let mut emit = ChainEmit {
                    rest: tail,
                    sink,
                    state: &mut self.state,
                    base: base + 1,
                    suppress_on_stop: false,
                };
                head.finish(&mut emit)
                    .map_err(|error| map_operator_error(error, base + 1))?;
            }
            rest = tail;
            base += 1;
        }
        Ok(())
    }

    /// Whether an early stop was requested by a downstream stage.
    #[must_use]
    pub fn stop_requested(&self) -> bool {
        self.state.stopped
    }

    /// Stage statuses in pipeline order.
    #[must_use]
    pub fn stage_statuses(&self) -> Vec<i32> {
        self.ops.iter().map(|op| op.status()).collect()
    }

    /// Stage diagnostics in pipeline order with 1-based stage attribution.
    #[must_use]
    pub fn stage_diagnostics(&self) -> Vec<StageDiagnostic> {
        self.stage_diagnostics_with_offset(0)
    }

    /// Stage diagnostics with an added stage offset for chained execution.
    #[must_use]
    pub fn stage_diagnostics_with_offset(&self, offset: usize) -> Vec<StageDiagnostic> {
        self.ops
            .iter()
            .enumerate()
            .flat_map(|(index, op)| {
                op.diagnostics()
                    .into_iter()
                    .map(move |diagnostic| map_stage_diagnostic(offset + index + 1, diagnostic))
            })
            .collect()
    }
}

fn map_stage_diagnostic(stage: usize, diagnostic: OperatorDiagnostic) -> StageDiagnostic {
    StageDiagnostic {
        stage,
        status: diagnostic.status,
        message: diagnostic.message,
    }
}

/// Outcome of driving a fused chain from an input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    /// Source stage status (`cat` missing file -> 1).
    pub source_status: i32,
    /// Per-stage status evidence in pipeline order.
    pub stage_statuses: Vec<i32>,
    /// Stage diagnostics in pipeline order.
    pub diagnostics: Vec<StageDiagnostic>,
    /// Whether early stop or broken pipe ended input scanning.
    pub stopped: bool,
    /// Whether a broken pipe was treated as normal termination.
    pub broken_pipe: bool,
}

impl RunOutcome {
    /// Pipeline exit status: last stage status, or source status with no stages.
    #[must_use]
    pub fn exit_status(&self) -> i32 {
        self.stage_statuses
            .last()
            .copied()
            .unwrap_or(self.source_status)
    }
}

/// Drive an input through a fused chain into an emission sink.
pub fn execute_chain(
    input: &mut Input,
    chain: &mut FusedChain,
    sink: &mut dyn Emit,
) -> Result<RunOutcome, RuntimeError> {
    let scan = input.scan(STREAM_CHUNK_BYTES, |record| {
        let op_record = Record {
            bytes: record.bytes,
            terminated: record.terminated,
        };
        let flow = chain.push(op_record, sink)?;
        Ok(if flow == Flow::Stop || chain.stop_requested() {
            ScanFlow::Stop
        } else {
            ScanFlow::Continue
        })
    });
    let broken_pipe = match scan {
        Ok(()) => false,
        Err(error) if error.is_broken_pipe() => true,
        Err(error) => return Err(error),
    };
    if !broken_pipe {
        match chain.finish(sink) {
            Ok(()) => {}
            Err(error) if error.is_broken_pipe() => {}
            Err(error) => return Err(error),
        }
    }
    Ok(RunOutcome {
        source_status: input.source_status(),
        stage_statuses: chain.stage_statuses(),
        diagnostics: chain.stage_diagnostics(),
        stopped: broken_pipe || chain.stop_requested(),
        broken_pipe,
    })
}
