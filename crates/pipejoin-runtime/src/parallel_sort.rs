//! Scoped-thread parallel sort with ordered k-way merge.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

use pipejoin_ir::SortSpec;
use pipejoin_ops::{
    Emit, Flow, Operator, OperatorError, Record, SortRecord, compare_sort, compare_sort_primary,
    sort_records,
};

fn chunk_size_for(len: usize, workers: usize) -> Option<usize> {
    if workers <= 1 || len < 2 {
        return None;
    }
    let ranges = workers.saturating_mul(4).min(len).max(2);
    Some(len.div_ceil(ranges))
}

fn parallel_sort_chunks(records: &mut [SortRecord], spec: SortSpec, chunk_size: usize) -> bool {
    let mut spawn_failed = false;
    std::thread::scope(|scope| {
        for (index, slice) in records.chunks_mut(chunk_size).enumerate() {
            let spawned = std::thread::Builder::new()
                .name(format!("pj-sort-{index}"))
                .spawn_scoped(scope, move || sort_records(spec, slice));
            if spawned.is_err() {
                spawn_failed = true;
                break;
            }
        }
    });
    !spawn_failed
}

struct MergeItem<'a> {
    spec: SortSpec,
    record: &'a SortRecord,
    run: usize,
    pos: usize,
}

impl MergeItem<'_> {
    fn order(&self, other: &Self) -> Ordering {
        compare_sort(self.spec, &self.record.bytes, &other.record.bytes)
            .then_with(|| self.run.cmp(&other.run))
            .then_with(|| self.pos.cmp(&other.pos))
    }
}

impl PartialEq for MergeItem<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.order(other) == Ordering::Equal
    }
}

impl Eq for MergeItem<'_> {}

impl Ord for MergeItem<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.order(other).reverse()
    }
}

impl PartialOrd for MergeItem<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn push_next<'a>(
    heap: &mut BinaryHeap<MergeItem<'a>>,
    spec: SortSpec,
    runs: &[&'a [SortRecord]],
    run: usize,
    pos: usize,
) {
    if let Some(record) = runs.get(run).and_then(|slice| slice.get(pos)) {
        heap.push(MergeItem {
            spec,
            record,
            run,
            pos,
        });
    }
}

fn emit_all<'a>(
    spec: SortSpec,
    runs: &[&'a [SortRecord]],
    heap: &mut BinaryHeap<MergeItem<'a>>,
    out: &mut dyn Emit,
) -> Result<(), OperatorError> {
    while let Some(item) = heap.pop() {
        out.emit(Record {
            bytes: &item.record.bytes,
            terminated: true,
        })?;
        push_next(heap, spec, runs, item.run, item.pos + 1);
    }
    Ok(())
}

fn emit_unique<'a>(
    spec: SortSpec,
    runs: &[&'a [SortRecord]],
    heap: &mut BinaryHeap<MergeItem<'a>>,
    out: &mut dyn Emit,
) -> Result<(), OperatorError> {
    let mut group: Option<&'a SortRecord> = None;
    let mut best: Option<&'a SortRecord> = None;
    while let Some(item) = heap.pop() {
        let current = item.record;
        let same_group = group.is_some_and(|first| {
            compare_sort_primary(spec, &first.bytes, &current.bytes) == Ordering::Equal
        });
        if same_group {
            if let Some(chosen) = best
                && current.index < chosen.index
            {
                best = Some(current);
            }
        } else {
            if let Some(chosen) = best {
                out.emit(Record {
                    bytes: &chosen.bytes,
                    terminated: true,
                })?;
            }
            group = Some(current);
            best = Some(current);
        }
        push_next(heap, spec, runs, item.run, item.pos + 1);
    }
    if let Some(chosen) = best {
        out.emit(Record {
            bytes: &chosen.bytes,
            terminated: true,
        })?;
    }
    Ok(())
}

fn merge_runs(
    records: &[SortRecord],
    chunk_size: usize,
    spec: SortSpec,
    out: &mut dyn Emit,
) -> Result<(), OperatorError> {
    let runs: Vec<&[SortRecord]> = records.chunks(chunk_size).collect();
    let mut heap: BinaryHeap<MergeItem<'_>> = BinaryHeap::with_capacity(runs.len());
    for (run_index, run) in runs.iter().enumerate() {
        if let Some(first) = run.first() {
            heap.push(MergeItem {
                spec,
                record: first,
                run: run_index,
                pos: 0,
            });
        }
    }
    if spec.unique {
        emit_unique(spec, &runs, &mut heap, out)
    } else {
        emit_all(spec, &runs, &mut heap, out)
    }
}

/// Runtime-built sort operator that merges in parallel above the sort threshold.
pub(crate) struct ParallelSortOp {
    spec: SortSpec,
    workers: usize,
    min_bytes: u64,
    collected_bytes: u64,
    used_parallel: Arc<AtomicBool>,
    records: Vec<SortRecord>,
}

impl ParallelSortOp {
    pub(crate) fn new(
        spec: SortSpec,
        workers: usize,
        min_bytes: u64,
        used_parallel: Arc<AtomicBool>,
    ) -> Self {
        Self {
            spec,
            workers,
            min_bytes,
            collected_bytes: 0,
            used_parallel,
            records: Vec::new(),
        }
    }
}

impl Operator for ParallelSortOp {
    fn push(&mut self, record: Record<'_>, _out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        let index = self.records.len();
        let len = u64::try_from(record.bytes.len()).unwrap_or(u64::MAX);
        self.collected_bytes = self.collected_bytes.saturating_add(len);
        self.records.push(SortRecord {
            bytes: record.bytes.to_vec(),
            index,
        });
        Ok(Flow::Continue)
    }

    fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
        if self.collected_bytes >= self.min_bytes
            && let Some(chunk_size) = chunk_size_for(self.records.len(), self.workers)
            && parallel_sort_chunks(&mut self.records, self.spec, chunk_size)
        {
            self.used_parallel.store(true, AtomicOrdering::Release);
            return merge_runs(&self.records, chunk_size, self.spec, out);
        }
        sort_records(self.spec, &mut self.records);
        if self.spec.unique {
            return merge_runs(&self.records, self.records.len().max(1), self.spec, out);
        }
        for record in &self.records {
            out.emit(Record {
                bytes: &record.bytes,
                terminated: true,
            })?;
        }
        Ok(())
    }
}
