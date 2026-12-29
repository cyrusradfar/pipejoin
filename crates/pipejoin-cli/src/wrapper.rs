//! `pj-sh` and `pj-bash` argv[0] wrapper dispatch and guards.

use std::ffi::{OsStr, OsString};
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Command;

/// Wrapper personality selected from the `argv[0]` file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrapperKind {
    /// `pj-sh`: passthrough host shell is `/bin/sh`.
    Sh,
    /// `pj-bash`: passthrough host shell is `/bin/bash`.
    Bash,
}

impl WrapperKind {
    /// Absolute host shell used for passthrough.
    #[must_use]
    pub const fn host_shell(self) -> &'static str {
        match self {
            Self::Sh => "/bin/sh",
            Self::Bash => "/bin/bash",
        }
    }
}

/// Select wrapper mode from `argv[0]` file name; other names use normal `pj`.
#[must_use]
pub fn wrapper_from_argv0(argv0: &OsStr) -> Option<WrapperKind> {
    let name = Path::new(argv0).file_name()?.to_str()?;
    match name {
        "pj-sh" => Some(WrapperKind::Sh),
        "pj-bash" => Some(WrapperKind::Bash),
        _ => None,
    }
}

fn env_non_empty(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

fn pj_disabled(value: Option<&OsStr>) -> bool {
    env_non_empty(value) && value != Some(OsStr::new("0"))
}

fn shellopts_has_pipefail(value: Option<&OsStr>) -> bool {
    value
        .and_then(OsStr::to_str)
        .is_some_and(|text| text.split(':').any(|option| option == "pipefail"))
}

fn exported_function_present<F>(commands: &[String], env: &F) -> bool
where
    F: Fn(&str) -> Option<OsString>,
{
    commands
        .iter()
        .any(|command| env(&format!("BASH_FUNC_{command}%%")).is_some())
}

fn bash_guard_tripped<F>(commands: &[String], env: &F) -> bool
where
    F: Fn(&str) -> Option<OsString>,
{
    shellopts_has_pipefail(env("SHELLOPTS").as_deref())
        || env_non_empty(env("BASH_ENV").as_deref())
        || exported_function_present(commands, env)
}

/// Decide whether a wrapper invocation should run through pj.
///
/// Returns the raw pipeline only for the exact `<wrapper> -c '<pipeline>'` form
/// with no active guard and a statically eligible pipeline. Everything else
/// returns `None` and must pass through to the real host shell unchanged.
#[must_use]
pub fn route_pipeline<F>(kind: WrapperKind, args: &[OsString], env: &F) -> Option<String>
where
    F: Fn(&str) -> Option<OsString>,
{
    if args.len() != 2 || args[0].as_os_str() != OsStr::new("-c") {
        return None;
    }
    if pj_disabled(env("PJ_DISABLE").as_deref()) {
        return None;
    }
    let pipeline = args[1].to_str()?;
    let commands = crate::shell::eligible_stage_commands(pipeline)?;
    if kind == WrapperKind::Bash && bash_guard_tripped(&commands, env) {
        return None;
    }
    Some(pipeline.to_owned())
}

fn exec_host_shell(kind: WrapperKind, args: &[OsString]) -> i32 {
    let error = Command::new(kind.host_shell()).args(args).exec();
    eprintln!("pj: failed to exec {}: {error}", kind.host_shell());
    1
}

/// Run in wrapper mode: route eligible exact `-c` pipelines through pj, else
/// replace this process with the absolute host shell and original arguments.
pub fn run_wrapper(kind: WrapperKind, args: &[OsString]) -> i32 {
    let _ = pipejoin_runtime::prepare_standard_fds();
    let env = |key: &str| std::env::var_os(key);
    if let Some(pipeline) = route_pipeline(kind, args, &env) {
        return crate::cli::run_pipeline(&pipeline, false, None);
    }
    exec_host_shell(kind, args)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::ffi::{OsStr, OsString};

    use super::{
        WrapperKind, env_non_empty, exported_function_present, pj_disabled, route_pipeline,
        shellopts_has_pipefail, wrapper_from_argv0,
    };

    fn args(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    fn env_map(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: BTreeMap<String, OsString> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), OsString::from(*value)))
            .collect();
        move |key: &str| map.get(key).cloned()
    }

    #[test]
    fn argv0_file_name_selects_wrapper_or_normal_cli() {
        assert_eq!(
            wrapper_from_argv0(OsStr::new("pj-sh")),
            Some(WrapperKind::Sh)
        );
        assert_eq!(
            wrapper_from_argv0(OsStr::new("/usr/local/bin/pj-bash")),
            Some(WrapperKind::Bash)
        );
        assert_eq!(wrapper_from_argv0(OsStr::new("pj")), None);
        assert_eq!(wrapper_from_argv0(OsStr::new("./pj-sh-copy")), None);
        assert_eq!(wrapper_from_argv0(OsStr::new("/bin/")), None);
        assert_eq!(WrapperKind::Sh.host_shell(), "/bin/sh");
        assert_eq!(WrapperKind::Bash.host_shell(), "/bin/bash");
    }

    #[test]
    fn env_non_empty_and_shellopts_guards_are_exact() {
        assert!(env_non_empty(Some(OsStr::new("1"))));
        assert!(!env_non_empty(Some(OsStr::new(""))));
        assert!(!env_non_empty(None));
        assert!(shellopts_has_pipefail(Some(OsStr::new("pipefail"))));
        assert!(shellopts_has_pipefail(Some(OsStr::new(
            "braceexpand:hashall:pipefail:monitor"
        ))));
        assert!(!shellopts_has_pipefail(Some(OsStr::new(
            "braceexpand:hashall:monitor"
        ))));
        assert!(!shellopts_has_pipefail(Some(OsStr::new("nopipefail"))));
        assert!(!shellopts_has_pipefail(None));
    }

    #[test]
    fn exported_function_guard_matches_stage_names_only() {
        let commands = vec!["cat".to_owned(), "grep".to_owned()];
        assert!(exported_function_present(
            &commands,
            &env_map(&[("BASH_FUNC_grep%%", "() { :; }")])
        ));
        assert!(!exported_function_present(
            &commands,
            &env_map(&[("BASH_FUNC_awk%%", "() { :; }")])
        ));
    }

    #[test]
    fn route_requires_exact_form_and_eligible_pipeline() {
        let plain = env_map(&[]);
        assert_eq!(
            route_pipeline(WrapperKind::Sh, &args(&["-c", "cat file | wc -l"]), &plain),
            Some("cat file | wc -l".to_owned())
        );
        assert_eq!(
            route_pipeline(
                WrapperKind::Bash,
                &args(&["-c", "cat file | wc -l"]),
                &plain
            ),
            Some("cat file | wc -l".to_owned())
        );
        for args in [
            args(&["-e", "-c", "cat file | wc -l"]),
            args(&["-lc", "cat file | wc -l"]),
            args(&["-c", "cat file | wc -l", "extra"]),
            args(&["script.sh"]),
            args(&[]),
        ] {
            assert_eq!(route_pipeline(WrapperKind::Sh, &args, &plain), None);
        }
        for pipeline in [
            "cat file",
            "cat file | unknown --x",
            "cat file | grep -n foo",
            "cat file && wc -l",
            "cat file | grep 'unterminated",
            "",
            "   ",
        ] {
            assert_eq!(
                route_pipeline(WrapperKind::Sh, &args(&["-c", pipeline]), &plain),
                None,
                "{pipeline:?}"
            );
        }
        let disabled = env_map(&[("PJ_DISABLE", "1")]);
        assert_eq!(
            route_pipeline(
                WrapperKind::Sh,
                &args(&["-c", "cat file | wc -l"]),
                &disabled
            ),
            None
        );
        let empty_disable = env_map(&[("PJ_DISABLE", "")]);
        assert_eq!(
            route_pipeline(
                WrapperKind::Sh,
                &args(&["-c", "cat file | wc -l"]),
                &empty_disable
            ),
            Some("cat file | wc -l".to_owned())
        );
    }

    #[test]
    fn pj_disable_zero_enables_routing_and_other_values_disable() {
        assert!(!pj_disabled(None));
        assert!(!pj_disabled(Some(OsStr::new(""))));
        assert!(!pj_disabled(Some(OsStr::new("0"))));
        assert!(pj_disabled(Some(OsStr::new("1"))));
        assert!(pj_disabled(Some(OsStr::new("00"))));
        let pipeline = args(&["-c", "cat file | wc -l"]);
        let zero = env_map(&[("PJ_DISABLE", "0")]);
        for kind in [WrapperKind::Sh, WrapperKind::Bash] {
            assert_eq!(
                route_pipeline(kind, &pipeline, &zero),
                Some("cat file | wc -l".to_owned())
            );
        }
        let disabled = env_map(&[("PJ_DISABLE", "1")]);
        assert_eq!(route_pipeline(WrapperKind::Sh, &pipeline, &disabled), None);
    }

    #[test]
    fn bash_guards_pass_through_but_do_not_affect_pj_sh() {
        let pipeline_args = args(&["-c", "cat file | wc -l"]);
        let cases = [
            env_map(&[("SHELLOPTS", "pipefail")]),
            env_map(&[("BASH_ENV", "/tmp/env.sh")]),
            env_map(&[("BASH_FUNC_wc%%", "() { :; }")]),
            env_map(&[("BASH_FUNC_cat%%", "() { :; }")]),
        ];
        for env in &cases {
            assert_eq!(route_pipeline(WrapperKind::Bash, &pipeline_args, env), None);
            assert_eq!(
                route_pipeline(WrapperKind::Sh, &pipeline_args, env),
                Some("cat file | wc -l".to_owned())
            );
        }
        let empty_guards = env_map(&[("SHELLOPTS", "hashall"), ("BASH_ENV", "")]);
        assert_eq!(
            route_pipeline(WrapperKind::Bash, &pipeline_args, &empty_guards),
            Some("cat file | wc -l".to_owned())
        );
    }
}
