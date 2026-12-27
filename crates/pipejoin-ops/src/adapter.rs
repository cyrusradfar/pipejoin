//! Command adapter trait and exact-name registry.

use std::collections::BTreeMap;
use std::path::PathBuf;

use pipejoin_ir::StageOp;

/// Outcome of adapting one stage word list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandParse {
    /// Leading `cat FILE...` source extraction.
    Source(Vec<PathBuf>),
    /// Supported in-process stage.
    Stage(StageOp),
    /// Unsupported command or flags; fall back to the host shell.
    Unsupported,
}

/// Adapter for one exact command name.
pub trait CommandAdapter {
    /// Exact command name.
    fn name(&self) -> &'static str;
    /// Parse stage words including the command name.
    fn parse(&self, words: &[String]) -> CommandParse;
}

/// Registry keyed by exact command name.
pub struct CommandRegistry {
    adapters: BTreeMap<&'static str, Box<dyn CommandAdapter>>,
}

impl CommandRegistry {
    /// Build the registry with all v0.1 adapters.
    #[must_use]
    pub fn new() -> Self {
        let mut registry = Self {
            adapters: BTreeMap::new(),
        };
        registry.register(Box::new(crate::awk_print::AwkAdapter));
        registry.register(Box::new(crate::cat::CatAdapter));
        registry.register(Box::new(crate::cut::CutAdapter));
        registry.register(Box::new(crate::grep::GrepAdapter));
        registry.register(Box::new(crate::head::HeadAdapter));
        registry.register(Box::new(crate::jq::JqAdapter));
        registry.register(Box::new(crate::sed::SedAdapter));
        registry.register(Box::new(crate::sort::SortAdapter));
        registry.register(Box::new(crate::tail::TailAdapter));
        registry.register(Box::new(crate::tr::TrAdapter));
        registry.register(Box::new(crate::uniq::UniqAdapter));
        registry.register(Box::new(crate::wc::WcAdapter));
        registry
    }

    /// Register an adapter, replacing any adapter with the same name.
    pub fn register(&mut self, adapter: Box<dyn CommandAdapter>) {
        self.adapters.insert(adapter.name(), adapter);
    }

    /// Parse a stage's words; unknown commands are unsupported.
    #[must_use]
    pub fn parse(&self, words: &[String]) -> CommandParse {
        let Some(command) = words.first() else {
            return CommandParse::Unsupported;
        };
        self.adapters
            .get(command.as_str())
            .map_or(CommandParse::Unsupported, |adapter| adapter.parse(words))
    }

    /// Adapter names in sorted order.
    #[must_use]
    pub fn names(&self) -> Vec<&'static str> {
        self.adapters.keys().copied().collect()
    }
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::new()
    }
}
