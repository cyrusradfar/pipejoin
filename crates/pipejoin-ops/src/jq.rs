//! `jq -r` simple path projection: adapter and serial streaming operator.

use pipejoin_ir::{ProjectSpec, StageOp};

use crate::adapter::{CommandAdapter, CommandParse};
use crate::jq_json::{find_value_end, is_whitespace, parse_json, render_result, select_path};
use crate::operator::{Emit, Flow, Operator, OperatorDiagnostic, OperatorError, Record};

/// Exact `jq` adapter for `jq -r '.a'` and `jq -r '.a.b'`.
pub struct JqAdapter;

fn valid_identifier(segment: &str) -> bool {
    let mut bytes = segment.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn parse_filter(filter: &str) -> Option<Vec<String>> {
    let rest = filter.strip_prefix('.')?;
    if rest.is_empty() {
        return None;
    }
    let mut path = Vec::new();
    for segment in rest.split('.') {
        if !valid_identifier(segment) {
            return None;
        }
        path.push(segment.to_owned());
    }
    Some(path)
}

impl CommandAdapter for JqAdapter {
    fn name(&self) -> &'static str {
        "jq"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        if words.len() != 3 || words[0] != "jq" || words[1] != "-r" {
            return CommandParse::Unsupported;
        }
        let Some(path) = parse_filter(&words[2]) else {
            return CommandParse::Unsupported;
        };
        CommandParse::Stage(StageOp::Project(ProjectSpec::JqPath { path }))
    }
}

enum EvalError {
    Parse,
    Runtime,
    Emit(OperatorError),
}

fn emit_output(bytes: &[u8], out: &mut dyn Emit) -> Result<(), OperatorError> {
    let mut start = 0;
    while let Some(offset) = memchr::memchr(b'\n', &bytes[start..]) {
        let end = start + offset;
        out.emit(Record {
            bytes: &bytes[start..end],
            terminated: true,
        })?;
        start = end + 1;
    }
    if start < bytes.len() {
        out.emit(Record {
            bytes: &bytes[start..],
            terminated: false,
        })?;
    }
    Ok(())
}

const JQ_ERROR_STATUS: i32 = 5;
const JQ_PARSE_ERROR_MESSAGE: &str = "jq: parse error: invalid JSON input";

/// Serial streaming `jq -r` path operator.
pub struct JqOp {
    path: Vec<String>,
    buffer: Vec<u8>,
    serialized: Vec<u8>,
    last_status: i32,
    parse_failed: bool,
    stream_start: bool,
    diagnostics: Vec<OperatorDiagnostic>,
}

impl JqOp {
    /// Construct an operator for a simple path.
    #[must_use]
    pub fn new(path: Vec<String>) -> Self {
        Self {
            path,
            buffer: Vec::new(),
            serialized: Vec::new(),
            last_status: 0,
            parse_failed: false,
            stream_start: true,
            diagnostics: Vec::new(),
        }
    }

    fn wait_for_stream_start(&mut self, eof: bool) -> bool {
        const BOM: &[u8] = b"\xef\xbb\xbf";
        if !self.stream_start {
            return false;
        }
        if self.buffer.starts_with(BOM) {
            self.buffer.drain(..BOM.len());
            self.stream_start = false;
            return false;
        }
        if !eof && BOM.starts_with(&self.buffer) {
            return true;
        }
        self.stream_start = false;
        false
    }

    fn push_diagnostic(&mut self, status: i32, message: String) {
        self.diagnostics
            .push(OperatorDiagnostic { status, message });
    }

    fn mark_parse_error(&mut self) {
        if !self.parse_failed {
            self.push_diagnostic(JQ_ERROR_STATUS, JQ_PARSE_ERROR_MESSAGE.to_owned());
        }
        self.parse_failed = true;
        self.last_status = JQ_ERROR_STATUS;
        self.buffer.clear();
    }

    fn path_error_message(&self) -> String {
        format!("jq: error: Cannot index path \".{}\"", self.path.join("."))
    }

    fn evaluate(&mut self, raw: &[u8], out: &mut dyn Emit) -> Result<(), EvalError> {
        let value = parse_json(raw).map_err(|()| EvalError::Parse)?;
        let Ok(selected) = select_path(value, &self.path) else {
            self.last_status = JQ_ERROR_STATUS;
            self.push_diagnostic(JQ_ERROR_STATUS, self.path_error_message());
            return Err(EvalError::Runtime);
        };
        let mut serialized = std::mem::take(&mut self.serialized);
        serialized.clear();
        let result = render_result(&selected, &mut serialized)
            .map_err(|()| EvalError::Parse)
            .and_then(|()| emit_output(&serialized, out).map_err(EvalError::Emit));
        self.serialized = serialized;
        result?;
        self.last_status = 0;
        Ok(())
    }

    fn process(&mut self, eof: bool, out: &mut dyn Emit) -> Result<(), OperatorError> {
        if self.parse_failed {
            self.buffer.clear();
            return Ok(());
        }
        if self.wait_for_stream_start(eof) {
            return Ok(());
        }
        let mut consumed = 0;
        loop {
            while consumed < self.buffer.len() && is_whitespace(self.buffer[consumed]) {
                consumed += 1;
            }
            if consumed >= self.buffer.len() {
                break;
            }
            let rest = &self.buffer[consumed..];
            let end = match find_value_end(rest, eof) {
                Err(()) => {
                    self.mark_parse_error();
                    return Ok(());
                }
                Ok(None) => break,
                Ok(Some(len)) => consumed + len,
            };
            let raw = self.buffer[consumed..end].to_vec();
            match self.evaluate(&raw, out) {
                Ok(()) | Err(EvalError::Runtime) => consumed = end,
                Err(EvalError::Parse) => {
                    self.mark_parse_error();
                    return Ok(());
                }
                Err(EvalError::Emit(error)) => {
                    if consumed > 0 {
                        self.buffer.drain(..consumed);
                    }
                    return Err(error);
                }
            }
        }
        if consumed > 0 {
            self.buffer.drain(..consumed);
        }
        Ok(())
    }
}

impl Operator for JqOp {
    fn push(&mut self, record: Record<'_>, out: &mut dyn Emit) -> Result<Flow, OperatorError> {
        if self.parse_failed {
            return Ok(Flow::Stop);
        }
        self.buffer.extend_from_slice(record.bytes);
        if record.terminated {
            self.buffer.push(b'\n');
        }
        self.process(false, out)?;
        Ok(if self.parse_failed {
            Flow::Stop
        } else {
            Flow::Continue
        })
    }

    fn finish(&mut self, out: &mut dyn Emit) -> Result<(), OperatorError> {
        if !self.parse_failed {
            self.process(true, out)?;
        }
        Ok(())
    }

    fn status(&self) -> i32 {
        self.last_status
    }

    fn diagnostics(&self) -> Vec<OperatorDiagnostic> {
        self.diagnostics.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CollectEmit(Vec<u8>);

    impl Emit for CollectEmit {
        fn emit(&mut self, record: Record<'_>) -> Result<(), OperatorError> {
            self.0.extend_from_slice(record.bytes);
            if record.terminated {
                self.0.push(b'\n');
            }
            Ok(())
        }
    }

    #[test]
    fn stream_start_bom_handles_split_chunks_and_bom_only_input() {
        let mut op = JqOp::new(vec!["a".to_owned()]);
        let mut out = CollectEmit(Vec::new());
        let flow = op
            .push(
                Record {
                    bytes: b"\xef",
                    terminated: false,
                },
                &mut out,
            )
            .expect("push 1");
        assert_eq!(flow, Flow::Continue);
        let flow = op
            .push(
                Record {
                    bytes: b"\xbb\xbf{\"a\":1}",
                    terminated: true,
                },
                &mut out,
            )
            .expect("push 2");
        assert_eq!(flow, Flow::Continue);
        op.finish(&mut out).expect("finish");
        assert_eq!(out.0, b"1\n");
        assert_eq!(op.status(), 0);

        let mut only = JqOp::new(vec!["a".to_owned()]);
        let mut only_out = CollectEmit(Vec::new());
        for byte in b"\xef\xbb\xbf" {
            only.push(
                Record {
                    bytes: std::slice::from_ref(byte),
                    terminated: false,
                },
                &mut only_out,
            )
            .expect("push bom only");
        }
        only.finish(&mut only_out).expect("finish bom only");
        assert!(only_out.0.is_empty());
        assert_eq!(only.status(), 0);
    }

    #[test]
    fn jq_reports_parse_diagnostic() {
        let mut op = JqOp::new(vec!["a".to_owned()]);
        let mut out = CollectEmit(Vec::new());
        op.push(
            Record {
                bytes: b"{\"a\":}",
                terminated: true,
            },
            &mut out,
        )
        .expect("push malformed");
        op.finish(&mut out).expect("finish malformed");
        assert_eq!(op.status(), 5);
        let diagnostics = op.diagnostics();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].status, 5);
        assert!(diagnostics[0].message.starts_with("jq: parse error"));
    }

    #[test]
    fn jq_reports_path_diagnostic() {
        let mut op = JqOp::new(vec!["a".to_owned()]);
        let mut out = CollectEmit(Vec::new());
        op.push(
            Record {
                bytes: b"5",
                terminated: true,
            },
            &mut out,
        )
        .expect("push number");
        op.finish(&mut out).expect("finish number");
        assert_eq!(op.status(), 5);
        let diagnostics = op.diagnostics();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].status, 5);
        assert!(diagnostics[0].message.starts_with("jq: error"));
        assert!(diagnostics[0].message.contains("Cannot index"));
    }

    #[test]
    fn filter_parser_accepts_simple_ascii_paths() {
        let path = parse_filter(".a.b_1");
        assert_eq!(path, Some(vec!["a".to_owned(), "b_1".to_owned()]));
        assert_eq!(parse_filter("._x"), Some(vec!["_x".to_owned()]));
        for bad in [
            "", ".", "..a", ".a.", ".a-b", ".a[0]", ".a[]", ".a | .b", ".\"a\"", ".1a", ".é",
            "a.b", ".a?", ".a,.b", ".a b",
        ] {
            assert_eq!(parse_filter(bad), None, "{bad}");
        }
    }

    #[test]
    fn adapter_requires_exact_shape() {
        let adapter = JqAdapter;
        let words = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(matches!(
            adapter.parse(&words(&["jq", "-r", ".a.b"])),
            CommandParse::Stage(StageOp::Project(ProjectSpec::JqPath { .. }))
        ));
        for argv in [
            &["jq", ".a"][..],
            &["jq", "-rc", ".a"],
            &["jq", "-r", "--", ".a"],
            &["jq", "-r", ".a", "file"],
            &["jq", "-r", "."],
            &["jq", "-r", ".a[0]"],
        ] {
            assert_eq!(
                adapter.parse(&words(argv)),
                CommandParse::Unsupported,
                "{argv:?}"
            );
        }
    }
}
