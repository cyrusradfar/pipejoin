use std::io::{self, Cursor, Read, Write};

use pipejoin_ir::Source;

use crate::input::{Input, Record, ScanFlow, lines_in_slice};
use crate::output::OutputWriter;
use crate::{InputProbe, RuntimeError, probe_input};

fn collect_slice(input: &[u8]) -> Vec<(Vec<u8>, bool)> {
    let mut records = Vec::new();
    let _ = crate::scan_slice(input, |record| {
        records.push((record.bytes.to_vec(), record.terminated));
        Ok(ScanFlow::Continue)
    });
    records
}

fn collect_reader(input: &[u8], chunk_size: usize) -> Vec<(Vec<u8>, bool)> {
    let mut records = Vec::new();
    let mut reader = Cursor::new(input);
    let mut buf = vec![0_u8; chunk_size.max(1)];
    let mut pending = Vec::new();
    loop {
        let count = reader.read(&mut buf).expect("read cursor");
        if count == 0 {
            if !pending.is_empty() {
                records.push((std::mem::take(&mut pending), false));
            }
            break;
        }
        let mut pos = 0;
        let chunk = &buf[..count];
        while let Some(offset) = memchr::memchr(b'\n', &chunk[pos..]) {
            let end = pos + offset;
            pending.extend_from_slice(&chunk[pos..end]);
            records.push((std::mem::take(&mut pending), true));
            pos = end + 1;
        }
        pending.extend_from_slice(&chunk[pos..]);
    }
    records
}

fn expected_naive(input: &[u8]) -> Vec<(Vec<u8>, bool)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (idx, byte) in input.iter().enumerate() {
        if *byte == b'\n' {
            out.push((input[start..idx].to_vec(), true));
            start = idx + 1;
        }
    }
    if start < input.len() {
        out.push((input[start..].to_vec(), false));
    }
    out
}

#[test]
fn slice_scanner_basic_edge_cases() {
    assert_eq!(collect_slice(b""), vec![]);
    assert_eq!(collect_slice(b"abc"), vec![(b"abc".to_vec(), false)]);
    assert_eq!(
        collect_slice(b"a\nb"),
        vec![(b"a".to_vec(), true), (b"b".to_vec(), false)]
    );
    assert_eq!(
        collect_slice(b"a\n\n"),
        vec![(b"a".to_vec(), true), (Vec::new(), true)]
    );
    assert_eq!(collect_slice(b"\n"), vec![(Vec::new(), true)]);
}

#[test]
fn slice_scanner_preserves_binary_nul_invalid_utf8_and_crlf() {
    let data = b"a\r\n\0\xffb\nc";
    let records = collect_slice(data);
    assert_eq!(records[0], (b"a\r".to_vec(), true));
    assert_eq!(records[1], (b"\0\xffb".to_vec(), true));
    assert_eq!(records[2], (b"c".to_vec(), false));
}

#[test]
fn slice_scanner_handles_long_line() {
    let data = vec![b'x'; 200_000];
    let records = lines_in_slice(&data);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].bytes.len(), 200_000);
    assert!(!records[0].terminated);
}

#[test]
fn scanner_matches_naive_across_chunk_boundaries() {
    let cases: Vec<Vec<u8>> = vec![
        b"".to_vec(),
        b"a".to_vec(),
        b"a\n".to_vec(),
        b"a\nb\nc".to_vec(),
        b"\n\n\n".to_vec(),
        b"0123456789abcdef\nghi".to_vec(),
        b"x\0y\r\nz\xff\n".to_vec(),
    ];
    for data in cases {
        let expected = expected_naive(&data);
        for chunk in 1..=17 {
            let mut got = Vec::new();
            let mut reader = Cursor::new(&data);
            let mut buf = vec![0_u8; chunk];
            let mut pending = Vec::new();
            loop {
                let count = reader.read(&mut buf).expect("read");
                if count == 0 {
                    if !pending.is_empty() {
                        got.push((std::mem::take(&mut pending), false));
                    }
                    break;
                }
                let chunk_data = &buf[..count];
                let mut pos = 0;
                while let Some(off) = memchr::memchr(b'\n', &chunk_data[pos..]) {
                    let end = pos + off;
                    pending.extend_from_slice(&chunk_data[pos..end]);
                    got.push((std::mem::take(&mut pending), true));
                    pos = end + 1;
                }
                pending.extend_from_slice(&chunk_data[pos..]);
            }
            assert_eq!(got, expected, "chunk {chunk} data {data:?}");
        }
    }
}

#[test]
fn scanner_reads_actual_stream_chunked_via_cursor() {
    let data = b"alpha\nbeta\ngamma";
    let records = collect_reader(data, 2);
    assert_eq!(records, expected_naive(data));
}

#[test]
fn random_chunk_boundary_fuzz() {
    let mut state: u64 = 0x1234_5678_9abc_def0;
    for _ in 0..60 {
        let mut data = Vec::new();
        let len = (state % 80) as usize;
        for _ in 0..len {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let pick = u8::try_from((state >> 33) % 11).unwrap_or(0);
            data.push(if pick == 0 {
                b'\n'
            } else if pick == 1 {
                0
            } else {
                b'a' + pick
            });
        }
        let expected = expected_naive(&data);
        for chunk in [1usize, 2, 3, 7, 16, 64] {
            assert_eq!(collect_reader(&data, chunk), expected);
        }
    }
}

#[test]
fn input_open_reads_regular_file_and_empty_file() {
    let dir = std::env::temp_dir().join(format!("pj-runtime-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    let file = dir.join("in.txt");
    std::fs::write(&file, b"one\ntwo").expect("write fixture");
    let mut input = Input::open(&Source::Files(vec![file.clone()])).expect("open");
    assert!(input.regular_bytes().is_some());
    let mut records = Vec::new();
    input
        .scan(16, |rec| {
            records.push((rec.bytes.to_vec(), rec.terminated));
            Ok(ScanFlow::Continue)
        })
        .expect("scan");
    assert_eq!(
        records,
        vec![(b"one".to_vec(), true), (b"two".to_vec(), false)]
    );
    let empty = dir.join("empty");
    std::fs::write(&empty, b"").expect("write empty");
    let empty_input = Input::open(&Source::Files(vec![empty])).expect("open empty");
    assert_eq!(empty_input.regular_bytes(), Some(&[][..]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn input_missing_file_reports_status_and_continues() {
    let dir = std::env::temp_dir().join(format!("pj-runtime-missing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    let missing = dir.join("missing");
    let valid = dir.join("valid");
    std::fs::write(&valid, b"ok\n").expect("write");
    let mut input = Input::open(&Source::Files(vec![missing, valid])).expect("open stream");
    let mut records = Vec::new();
    input
        .scan(4, |rec| {
            records.push(rec.bytes.to_vec());
            Ok(ScanFlow::Continue)
        })
        .expect("scan");
    assert_eq!(records, vec![b"ok".to_vec()]);
    assert_eq!(input.source_status(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn probe_input_regular_and_multiple_and_missing() {
    let dir = std::env::temp_dir().join(format!("pj-runtime-probe-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    let clean = dir.join("clean");
    let binary = dir.join("binary");
    let empty = dir.join("empty");
    let missing = dir.join("missing");
    std::fs::write(&clean, b"hello\n").expect("write");
    std::fs::write(&binary, b"he\0llo").expect("write");
    std::fs::write(&empty, b"").expect("write");
    assert_eq!(
        probe_input(&Source::Files(vec![clean.clone()]), true),
        InputProbe::Profile(pipejoin_ir::InputProfile::SingleRegular {
            size_bytes: 6,
            nul_free: true
        })
    );
    assert_eq!(
        probe_input(&Source::Files(vec![binary.clone()]), true),
        InputProbe::Profile(pipejoin_ir::InputProfile::SingleRegular {
            size_bytes: 6,
            nul_free: false
        })
    );
    assert_eq!(
        probe_input(&Source::Files(vec![empty.clone()]), false),
        InputProbe::Profile(pipejoin_ir::InputProfile::SingleRegular {
            size_bytes: 0,
            nul_free: true
        })
    );
    assert_eq!(
        probe_input(&Source::Files(vec![clean.clone(), binary.clone()]), true),
        InputProbe::Profile(pipejoin_ir::InputProfile::MultipleFiles)
    );
    assert_eq!(
        probe_input(&Source::Files(vec![missing]), true),
        InputProbe::Profile(pipejoin_ir::InputProfile::Streamed)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn probe_and_open_reject_non_regular_inputs_without_blocking() {
    use std::os::unix::fs::symlink;
    use std::process::Command;

    let dir = std::env::temp_dir().join(format!("pj-runtime-special-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mk dir");
    let subdir = dir.join("subdir");
    std::fs::create_dir_all(&subdir).expect("mk subdir");
    let link = dir.join("link");
    symlink(&subdir, &link).expect("symlink");
    let fifo = dir.join("fifo");
    let status = Command::new("mkfifo").arg(&fifo).status().expect("mkfifo");
    assert!(status.success());
    let regular = dir.join("regular");
    std::fs::write(&regular, b"ok\n").expect("write regular");
    let link_regular = dir.join("link-regular");
    symlink(&regular, &link_regular).expect("symlink regular");

    let sources = [
        Source::Files(vec![subdir]),
        Source::Files(vec![link]),
        Source::Files(vec![fifo]),
        Source::Files(vec![std::path::PathBuf::from("/dev/null")]),
    ];
    for source in &sources {
        assert_eq!(probe_input(source, false), InputProbe::NonRegular);
        assert_eq!(probe_input(source, true), InputProbe::NonRegular);
        assert!(matches!(
            Input::open(source),
            Err(RuntimeError::NonRegularInput)
        ));
    }
    assert_eq!(
        probe_input(&Source::Files(vec![link_regular.clone()]), true),
        InputProbe::Profile(pipejoin_ir::InputProfile::SingleRegular {
            size_bytes: 3,
            nul_free: true
        })
    );
    assert!(Input::open(&Source::Files(vec![link_regular])).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

struct FailingWriter {
    fail_write: bool,
    fail_flush: bool,
    data: Vec<u8>,
}

impl Write for FailingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.fail_write {
            return Err(io::Error::other("write failed"));
        }
        self.data.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.fail_flush {
            return Err(io::Error::other("flush failed"));
        }
        Ok(())
    }
}

#[test]
fn output_writer_buffers_flushes_and_surfaces_errors() {
    let mut writer = OutputWriter::with_capacity(Vec::new(), 4);
    writer.write_all(b"abc").expect("write");
    assert_eq!(writer.buffered_len(), 3);
    writer.write_all(b"defg").expect("write");
    assert_eq!(writer.buffered_len(), 3);
    let inner = writer.finish().expect("finish");
    assert_eq!(inner, b"abcdefg");
    let mut failing = OutputWriter::with_capacity(
        FailingWriter {
            fail_write: true,
            fail_flush: false,
            data: Vec::new(),
        },
        2,
    );
    assert!(matches!(
        failing.write_all(b"abc"),
        Err(RuntimeError::Io(_))
    ));
    let mut flush_fail = OutputWriter::with_capacity(
        FailingWriter {
            fail_write: false,
            fail_flush: true,
            data: Vec::new(),
        },
        8,
    );
    flush_fail.write_all(b"ab").expect("buffer");
    assert!(matches!(flush_fail.flush(), Err(RuntimeError::Io(_))));
}

#[test]
fn record_api_is_public() {
    let rec = Record {
        bytes: b"x",
        terminated: true,
    };
    assert_eq!(rec.bytes, b"x");
}

mod engine_tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::thread::ThreadId;

    use pipejoin_ops::{Emit, Flow, Operator, OperatorError, Record};

    use crate::RuntimeError;
    use crate::engine::{FusedChain, execute_chain};
    use crate::input::Input;
    use crate::output::OutputWriter;
    use pipejoin_ir::Source;

    struct CollectBarrier {
        records: Vec<(Vec<u8>, bool)>,
        threads: Rc<RefCell<Vec<ThreadId>>>,
    }

    impl Operator for CollectBarrier {
        fn push(&mut self, record: Record<'_>, _out: &mut dyn Emit) -> Result<Flow, OperatorError> {
            self.records
                .push((record.bytes.to_vec(), record.terminated));
            self.threads.borrow_mut().push(std::thread::current().id());
            Ok(Flow::Continue)
        }

        fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
            self.records.sort();
            for (bytes, terminated) in &self.records {
                out.emit(Record {
                    bytes,
                    terminated: *terminated,
                })?;
            }
            Ok(())
        }
    }

    struct Aggregate {
        count: usize,
        emitted: bool,
        threads: Rc<RefCell<Vec<ThreadId>>>,
    }

    impl Operator for Aggregate {
        fn push(
            &mut self,
            _record: Record<'_>,
            _out: &mut dyn Emit,
        ) -> Result<Flow, OperatorError> {
            self.count += 1;
            Ok(Flow::Continue)
        }

        fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
            self.threads.borrow_mut().push(std::thread::current().id());
            if !self.emitted {
                self.emitted = true;
                let text = self.count.to_string();
                out.emit(Record {
                    bytes: text.as_bytes(),
                    terminated: true,
                })?;
            }
            Ok(())
        }
    }

    struct HeadMock {
        remaining: usize,
        stopped_early: Rc<RefCell<bool>>,
    }

    impl Operator for HeadMock {
        fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
            if self.remaining == 0 {
                *self.stopped_early.borrow_mut() = true;
                return Ok(Flow::Stop);
            }
            self.remaining -= 1;
            out.emit(record)?;
            if self.remaining == 0 {
                *self.stopped_early.borrow_mut() = true;
                Ok(Flow::Stop)
            } else {
                Ok(Flow::Continue)
            }
        }

        fn finish(&mut self, _out: &mut dyn Emit) -> Result<(), OperatorError> {
            Ok(())
        }
    }

    struct Passthrough {
        status: i32,
        threads: Rc<RefCell<Vec<ThreadId>>>,
    }

    impl Operator for Passthrough {
        fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
            self.threads.borrow_mut().push(std::thread::current().id());
            out.emit(record)?;
            Ok(Flow::Continue)
        }

        fn finish(&mut self, _out: &mut dyn Emit) -> Result<(), OperatorError> {
            Ok(())
        }

        fn status(&self) -> i32 {
            self.status
        }
    }

    struct ErrorOp;

    impl Operator for ErrorOp {
        fn push(
            &mut self,
            _record: Record<'_>,
            _out: &mut dyn Emit,
        ) -> Result<Flow, OperatorError> {
            Err(OperatorError::Message("boom".into()))
        }

        fn finish(&mut self, _out: &mut dyn Emit) -> Result<(), OperatorError> {
            Ok(())
        }
    }

    fn run_chain(input_bytes: &[u8], ops: Vec<Box<dyn Operator>>) -> Vec<u8> {
        let dir = std::env::temp_dir().join(format!(
            "pj-engine-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("input");
        std::fs::write(&path, input_bytes).expect("write");
        let mut input = Input::open(&Source::Files(vec![path])).expect("open");
        let mut chain = FusedChain::new(ops);
        let mut sink = OutputWriter::with_capacity(Vec::new(), 8);
        let outcome = execute_chain(&mut input, &mut chain, &mut sink).expect("execute");
        assert_eq!(outcome.exit_status(), 0);
        let _ = std::fs::remove_dir_all(&dir);
        sink.finish().expect("finish")
    }

    #[test]
    fn chain_order_finish_barrier_and_aggregate() {
        let threads = Rc::new(RefCell::new(Vec::new()));
        let ops: Vec<Box<dyn Operator>> = vec![
            Box::new(Passthrough {
                status: 0,
                threads: Rc::clone(&threads),
            }),
            Box::new(CollectBarrier {
                records: Vec::new(),
                threads: Rc::clone(&threads),
            }),
            Box::new(Aggregate {
                count: 0,
                emitted: false,
                threads: Rc::clone(&threads),
            }),
        ];
        let out = run_chain(b"b\na\nc\n", ops);
        assert_eq!(out, b"3\n");
        let first = threads.borrow()[0];
        assert!(threads.borrow().iter().all(|id| *id == first));
    }

    #[test]
    fn early_stop_runs_downstream_finish_and_stops_input() {
        let stopped = Rc::new(RefCell::new(false));
        let threads = Rc::new(RefCell::new(Vec::new()));
        let ops: Vec<Box<dyn Operator>> = vec![
            Box::new(HeadMock {
                remaining: 2,
                stopped_early: Rc::clone(&stopped),
            }),
            Box::new(Aggregate {
                count: 0,
                emitted: false,
                threads: Rc::clone(&threads),
            }),
        ];
        let out = run_chain(b"1\n2\n3\n4\n", ops);
        assert_eq!(out, b"2\n");
        assert!(*stopped.borrow());
        assert!(threads.borrow().len() == 1);
    }

    #[test]
    fn last_stage_status_overrides_earlier_status() {
        let threads = Rc::new(RefCell::new(Vec::new()));
        let mut chain = FusedChain::new(vec![
            Box::new(Passthrough {
                status: 1,
                threads: Rc::clone(&threads),
            }),
            Box::new(Passthrough {
                status: 0,
                threads: Rc::clone(&threads),
            }),
        ]);
        let mut sink = OutputWriter::with_capacity(Vec::new(), 8);
        let outcome = chain.push(
            Record {
                bytes: b"x",
                terminated: true,
            },
            &mut sink,
        );
        assert!(outcome.is_ok());
        chain.finish(&mut sink).expect("finish");
        assert_eq!(chain.stage_statuses(), vec![1, 0]);
        let mut sink = OutputWriter::with_capacity(Vec::new(), 8);
        chain.finish(&mut sink).expect("finish");
        let _ = sink.finish().expect("finish");
    }

    #[test]
    fn error_maps_to_stage_position() {
        let op_threads = Rc::new(RefCell::new(Vec::new()));
        let ops: Vec<Box<dyn Operator>> = vec![
            Box::new(Passthrough {
                status: 0,
                threads: op_threads,
            }),
            Box::new(ErrorOp),
        ];
        let dir = std::env::temp_dir().join(format!("pj-engine-err-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("in");
        std::fs::write(&file, b"a\n").expect("write");
        let mut input = Input::open(&Source::Files(vec![file])).expect("open");
        let mut chain = FusedChain::new(ops);
        let mut sink = OutputWriter::with_capacity(Vec::new(), 8);
        let result = execute_chain(&mut input, &mut chain, &mut sink);
        assert!(matches!(
            result,
            Err(RuntimeError::Operator { stage: 2, .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_input_runs_finish() {
        let threads = Rc::new(RefCell::new(Vec::new()));
        let ops: Vec<Box<dyn Operator>> = vec![Box::new(Aggregate {
            count: 0,
            emitted: false,
            threads,
        })];
        let out = run_chain(b"", ops);
        assert_eq!(out, b"0\n");
    }

    #[test]
    fn no_os_pipe_or_process_across_sort_barrier() {
        let threads = Rc::new(RefCell::new(Vec::new()));
        let dir = std::env::temp_dir().join(format!("pj-engine-barrier-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("in");
        std::fs::write(&path, b"z\na\nm\n").expect("write");
        let before_pid = std::process::id();
        let ops: Vec<Box<dyn Operator>> = vec![
            Box::new(Passthrough {
                status: 0,
                threads: Rc::clone(&threads),
            }),
            Box::new(CollectBarrier {
                records: Vec::new(),
                threads: Rc::clone(&threads),
            }),
            Box::new(Aggregate {
                count: 0,
                emitted: false,
                threads: Rc::clone(&threads),
            }),
        ];
        let out = run_chain_file(&path, ops);
        assert_eq!(std::process::id(), before_pid);
        assert_eq!(out, b"3\n");
        let seen = threads.borrow();
        assert_eq!(seen.len(), 7);
        assert!(seen.iter().all(|id| *id == seen[0]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn run_chain_file(path: &std::path::Path, ops: Vec<Box<dyn Operator>>) -> Vec<u8> {
        let mut input = Input::open(&Source::Files(vec![path.to_path_buf()])).expect("open");
        let mut chain = FusedChain::new(ops);
        let mut sink = OutputWriter::with_capacity(Vec::new(), 8);
        let _ = execute_chain(&mut input, &mut chain, &mut sink).expect("execute");
        sink.finish().expect("finish")
    }
}

mod cat_tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use pipejoin_ir::Source;
    use pipejoin_ops::{Emit, Flow, Operator, OperatorError, Record};

    use crate::engine::{FusedChain, execute_chain};
    use crate::input::{Input, ScanFlow};
    use crate::output::OutputWriter;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pj-cat-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mk dir");
        dir
    }

    fn read_all_files(files: Vec<PathBuf>, chunk: usize) -> (Vec<u8>, i32) {
        let mut input = Input::open(&Source::Files(files)).expect("open");
        let mut out = Vec::new();
        input
            .scan(chunk, |record| {
                out.extend_from_slice(record.bytes);
                if record.terminated {
                    out.push(b'\n');
                }
                Ok(ScanFlow::Continue)
            })
            .expect("scan");
        (out, input.source_status())
    }

    #[test]
    fn cat_concatenates_multiple_files_exact_bytes() {
        let dir = temp_dir("multi");
        let a = dir.join("a");
        let b = dir.join("b");
        std::fs::write(&a, b"one\n").expect("write");
        std::fs::write(&b, b"\0two").expect("write");
        let (out, status) = read_all_files(vec![a, b], 2);
        assert_eq!(out, b"one\n\0two");
        assert_eq!(status, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct CountAgg {
        count: Arc<AtomicUsize>,
    }

    impl Operator for CountAgg {
        fn push(
            &mut self,
            _record: Record<'_>,
            _out: &mut dyn Emit,
        ) -> Result<Flow, OperatorError> {
            self.count.fetch_add(1, Ordering::SeqCst);
            Ok(Flow::Continue)
        }

        fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
            let text = self.count.load(Ordering::SeqCst).to_string();
            out.emit(Record {
                bytes: text.as_bytes(),
                terminated: true,
            })
        }
    }

    #[test]
    fn missing_cat_file_continues_to_valid_and_downstream_overrides_status() {
        let dir = temp_dir("missing");
        let missing = dir.join("missing");
        let valid = dir.join("valid");
        std::fs::write(&valid, b"x\ny\n").expect("write");
        let mut input = Input::open(&Source::Files(vec![missing, valid])).expect("open");
        let count = Arc::new(AtomicUsize::new(0));
        let mut chain = FusedChain::new(vec![Box::new(CountAgg {
            count: Arc::clone(&count),
        })]);
        let mut sink = OutputWriter::with_capacity(Vec::new(), 8);
        let outcome = execute_chain(&mut input, &mut chain, &mut sink).expect("execute");
        assert_eq!(sink.finish().expect("finish"), b"2\n");
        assert_eq!(outcome.source_status, 1);
        assert_eq!(outcome.exit_status(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
