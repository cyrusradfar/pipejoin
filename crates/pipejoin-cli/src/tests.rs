use crate::cli::{CliAction, CliError, MAX_JOBS, effective_jobs, parse_args};
use std::ffi::OsString;

fn args(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

#[test]
fn help_and_version_parse() {
    assert_eq!(
        parse_args(&args(&["--help"])).map(|o| o.action),
        Ok(CliAction::Help)
    );
    assert_eq!(
        parse_args(&args(&["-h"])).map(|o| o.action),
        Ok(CliAction::Help)
    );
    assert_eq!(
        parse_args(&args(&["--version"])).map(|o| o.action),
        Ok(CliAction::Version)
    );
    assert_eq!(
        parse_args(&args(&["-V"])).map(|o| o.action),
        Ok(CliAction::Version)
    );
}

#[test]
fn valid_pipeline_forms_parse() {
    let simple = parse_args(&args(&["cat a | wc -l"])).expect("simple pipeline");
    assert_eq!(
        simple.action,
        CliAction::Run {
            pipeline: "cat a | wc -l".into(),
            explain: false
        }
    );
    assert_eq!(simple.jobs, None);
    let dash = parse_args(&args(&["--", "-x | cat"])).expect("dash pipeline");
    assert_eq!(
        dash.action,
        CliAction::Run {
            pipeline: "-x | cat".into(),
            explain: false
        }
    );
    let jobs = parse_args(&args(&["--jobs", "4", "--explain", "cat a"])).expect("jobs explain");
    assert_eq!(jobs.jobs, Some(4));
    assert_eq!(
        jobs.action,
        CliAction::Run {
            pipeline: "cat a".into(),
            explain: true
        }
    );
    let eq_jobs = parse_args(&args(&["--jobs=256", "cat"])).expect("jobs=256");
    assert_eq!(eq_jobs.jobs, Some(256));
}

#[test]
fn missing_unknown_empty_extra_errors() {
    assert_eq!(parse_args(&args(&[])), Err(CliError::MissingPipeline));
    assert_eq!(parse_args(&args(&["--"])), Err(CliError::MissingPipeline));
    assert_eq!(
        parse_args(&args(&["--wat", "cat"])).map(|o| o.action),
        Err(CliError::UnknownOption("--wat".into()))
    );
    assert_eq!(parse_args(&args(&["cat", "tail"])), Err(CliError::ExtraArg));
    assert_eq!(parse_args(&args(&["   \t"])), Err(CliError::EmptyPipeline));
    assert_eq!(parse_args(&args(&[""])), Err(CliError::EmptyPipeline));
}

#[test]
fn non_utf8_pipeline_is_usage_error() {
    use std::os::unix::ffi::OsStringExt;
    let bad = OsString::from_vec(vec![b'c', b'a', b't', 0xff]);
    assert_eq!(parse_args(&[bad]), Err(CliError::NonUtf8Pipeline));
}

#[test]
fn jobs_validation_lower_and_upper() {
    assert_eq!(
        parse_args(&args(&["--jobs", "1", "cat"])).map(|o| o.jobs),
        Ok(Some(1))
    );
    assert_eq!(
        parse_args(&args(&["--jobs", "256", "cat"])).map(|o| o.jobs),
        Ok(Some(256))
    );
    assert_eq!(MAX_JOBS, 256);
}

#[test]
fn jobs_out_of_range_and_missing() {
    assert!(matches!(
        parse_args(&args(&["--jobs", "257", "cat"])),
        Err(CliError::JobsOutOfRange)
    ));
    assert!(parse_args(&args(&["--jobs"])).is_err());
    assert!(parse_args(&args(&["--jobs", "-2", "cat"])).is_err());
}

#[test]
fn default_jobs_policy_capped() {
    let default = effective_jobs(None);
    assert!((1..=32).contains(&default));
    assert_eq!(effective_jobs(Some(1)), 1);
    assert_eq!(effective_jobs(Some(256)), 256);
}

#[test]
fn help_and_version_exit_zero() {
    assert_eq!(crate::run(&args(&["--help"])), 0);
    assert_eq!(crate::run(&args(&["--version"])), 0);
    assert_eq!(crate::run(&args(&["--jobs", "0", "cat"])), 2);
    assert_eq!(crate::run(&args(&["--explain", "cat"])), 0);
}
