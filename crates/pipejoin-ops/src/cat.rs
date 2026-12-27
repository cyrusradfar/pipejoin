//! `cat` adapter: leading file source, bare identity, or unsupported flags.

use std::path::PathBuf;

use pipejoin_ir::StageOp;

use crate::adapter::{CommandAdapter, CommandParse};

/// Exact `cat` adapter.
pub struct CatAdapter;

impl CommandAdapter for CatAdapter {
    fn name(&self) -> &'static str {
        "cat"
    }

    fn parse(&self, words: &[String]) -> CommandParse {
        let Some(command) = words.first() else {
            return CommandParse::Unsupported;
        };
        if command != "cat" {
            return CommandParse::Unsupported;
        }
        let args = &words[1..];
        if args.is_empty() {
            return CommandParse::Stage(StageOp::Identity);
        }
        if args.iter().any(|arg| arg.starts_with('-')) {
            return CommandParse::Unsupported;
        }
        CommandParse::Source(args.iter().map(PathBuf::from).collect())
    }
}
