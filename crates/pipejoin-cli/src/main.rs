//! `pj` binary entrypoint.

use std::ffi::OsString;

fn main() {
    let mut raw = std::env::args_os();
    let argv0 = raw.next().unwrap_or_else(|| OsString::from("pj"));
    let args: Vec<OsString> = raw.collect();
    std::process::exit(pipejoin_cli::run_argv(&argv0, &args));
}
