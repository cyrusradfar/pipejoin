//! `pj` binary entrypoint.

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    std::process::exit(pipejoin_cli::run(&args));
}
