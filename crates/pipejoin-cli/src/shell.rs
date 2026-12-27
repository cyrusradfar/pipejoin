//! Static shell eligibility probe shared by `pj shell-eligible` and wrappers.

use pipejoin_ir::RowStatus;
use pipejoin_ops::{CommandRegistry, build_pipeline};

/// Stage command names for a statically eligible simple pipeline.
///
/// A pipeline is eligible when static lexing yields a simple pipeline with at
/// least two stages and every stage parses as statically supported (including a
/// leading `cat FILE...` source) with no statically opaque stage. Runtime
/// profile lowering may still fall back later. This helper performs no input
/// probing, file reads, process spawns, JIT compilation, cache access, or stage
/// execution.
#[must_use]
pub fn eligible_stage_commands(pipeline: &str) -> Option<Vec<String>> {
    let registry = CommandRegistry::new();
    let ir = build_pipeline(pipeline, &registry);
    if ir.whole_fallback.is_some() || ir.rows.len() < 2 {
        return None;
    }
    let mut commands = Vec::with_capacity(ir.rows.len());
    for row in &ir.rows {
        if !matches!(row.status, RowStatus::Supported | RowStatus::Source) {
            return None;
        }
        commands.push(row.command.clone());
    }
    Some(commands)
}

#[cfg(test)]
mod tests {
    use super::eligible_stage_commands;

    #[test]
    fn multi_stage_supported_pipelines_are_eligible() {
        let cases: &[(&str, &[&str])] = &[
            (
                "cat data.txt | grep foo | cut -d: -f1",
                &["cat", "grep", "cut"],
            ),
            ("grep foo | wc -l", &["grep", "wc"]),
            ("cat data.txt | awk '{print $1}'", &["cat", "awk"]),
            (
                "cat data.txt | awk '{s += $1} END {print s}'",
                &["cat", "awk"],
            ),
            ("jq -r '.name' | sort", &["jq", "sort"]),
            ("cat a b | tr a-z A-Z | head -n 2", &["cat", "tr", "head"]),
            ("cat data.txt | cat | wc -l", &["cat", "cat", "wc"]),
            ("sort | uniq -c", &["sort", "uniq"]),
        ];
        for (pipeline, expected) in cases {
            let commands = eligible_stage_commands(pipeline)
                .unwrap_or_else(|| panic!("expected eligible: {pipeline}"));
            assert_eq!(commands, *expected, "{pipeline}");
        }
    }

    #[test]
    fn single_stage_and_unsupported_pipelines_are_ineligible() {
        for pipeline in [
            "cat data.txt",
            "grep foo",
            "wc -l",
            "cat data.txt | rg foo",
            "cat data.txt | grep -n foo",
            "cat data.txt | sort -k1",
            "cat data.txt | jq '.name'",
            "cat data.txt | awk '{print $0}'",
            "cat data.txt | head -c 10",
            "wc -l | cat data.txt",
            "cat data.txt && grep foo",
            "cat data.txt > out | wc -l",
            "cat $FILE | wc -l",
            "cat *.txt | wc -l",
            "cat data.txt | grep 'unterminated",
            "cat data.txt |",
            "| cat data.txt",
            "if true; then cat data.txt; fi",
            "# comment",
            "",
            "   \t ",
        ] {
            assert_eq!(eligible_stage_commands(pipeline), None, "{pipeline:?}");
        }
    }
}
