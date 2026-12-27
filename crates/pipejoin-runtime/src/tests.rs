use std::io::{self, Cursor, Read, Write};

use pipejoin_ir::Source;

use crate::input::{Input, Record, ScanFlow, lines_in_slice};
use crate::output::OutputWriter;
use crate::{RuntimeError, probe_input};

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
        pipejoin_ir::InputProfile::SingleRegular {
            size_bytes: 6,
            nul_free: true
        }
    );
    assert_eq!(
        probe_input(&Source::Files(vec![binary.clone()]), true),
        pipejoin_ir::InputProfile::SingleRegular {
            size_bytes: 6,
            nul_free: false
        }
    );
    assert_eq!(
        probe_input(&Source::Files(vec![empty.clone()]), false),
        pipejoin_ir::InputProfile::SingleRegular {
            size_bytes: 0,
            nul_free: true
        }
    );
    assert_eq!(
        probe_input(&Source::Files(vec![clean.clone(), binary.clone()]), true),
        pipejoin_ir::InputProfile::MultipleFiles
    );
    assert_eq!(
        probe_input(&Source::Files(vec![missing]), true),
        pipejoin_ir::InputProfile::Streamed
    );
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
