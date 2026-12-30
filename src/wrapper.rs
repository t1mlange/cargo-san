//! Cargo runs us as `RUSTC_WRAPPER` (`cargo-asan <rustc> <args>...`) and as
//! `RUSTDOC` (`cargo-asan <args>...`). We add the sanitizer flags to every
//! invocation that compiles for an explicit `--target`, i.e. the crates of
//! the program and std, but not build scripts and proc-macros, which cargo
//! compiles for the host without `--target`. The user's `RUSTFLAGS` and
//! `.cargo/config.toml` rustflags reach the compiler untouched, since cargo
//! still passes them itself.

use std::env;
use std::ffi::{OsStr, OsString};
use std::process::Command;

use crate::sanitizer;

/// Separated by spaces.
pub const FLAGS: &str = "CARGO_SAN_FLAGS";
/// The real rustdoc, when we are `RUSTDOC`.
pub const RUSTDOC: &str = "CARGO_SAN_RUSTDOC";
/// The user's own `RUSTC_WRAPPER`, which we run instead of rustc.
pub const INNER_WRAPPER: &str = "CARGO_SAN_INNER_WRAPPER";

/// Returns `None` if cargo did not start us as a compiler wrapper.
pub fn command(args: &[OsString]) -> Option<(OsString, Vec<OsString>)> {
    plan(
        args,
        &env::var(FLAGS).ok()?,
        env::var_os(RUSTDOC),
        env::var_os(INNER_WRAPPER),
    )
}

fn plan(
    args: &[OsString],
    flags: &str,
    rustdoc: Option<OsString>,
    inner_wrapper: Option<OsString>,
) -> Option<(OsString, Vec<OsString>)> {
    // One of our subcommands run from a test or program of another.
    if args
        .first()
        .is_some_and(|arg| sanitizer::ALL.iter().any(|s| arg == s.name))
    {
        return None;
    }

    // As RUSTC_WRAPPER the first argument is a program (rustc, or the user's
    // RUSTC_WORKSPACE_WRAPPER); as RUSTDOC cargo always starts with options.
    let is_rustdoc = args
        .first()
        .map_or(true, |arg| arg.to_string_lossy().starts_with('-'));
    let (program, mut rest) = if is_rustdoc {
        (rustdoc?, args.to_vec())
    } else {
        match inner_wrapper {
            Some(wrapper) => (wrapper, args.to_vec()),
            None => (args[0].clone(), args[1..].to_vec()),
        }
    };

    let for_target = rest
        .iter()
        .any(|arg| arg == "--target" || arg.to_string_lossy().starts_with("--target="));
    // The sanitizer runtime uses the atomics of `compiler_builtins` on AArch64
    // Linux before it is initialized, which crashes if they are instrumented.
    let instrument = !rest
        .windows(2)
        .any(|args| args[0] == "--crate-name" && args[1] == "compiler_builtins");
    if for_target {
        for flag in flags
            .split(' ')
            .filter(|f| !f.is_empty() && (instrument || !f.starts_with("-Zsanitizer=")))
        {
            if !rest.iter().any(|arg| arg == flag) {
                rest.push(flag.into());
            }
        }
    }
    Some((program, rest))
}

/// On Unix this replaces the process, so it returns only on failure.
pub fn exec(program: &OsStr, args: Vec<OsString>) -> i32 {
    let mut command = Command::new(program);
    command.args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        let error = command.exec();
        eprintln!(
            "cargo-san: could not run {}: {error}",
            program.to_string_lossy()
        );
        1
    }
    #[cfg(not(unix))]
    match command.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            eprintln!(
                "cargo-san: could not run {}: {error}",
                program.to_string_lossy()
            );
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASAN: &str = "-Zsanitizer=address -Cfoo";

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    fn plan_strs(args: &[&str], inner: Option<&str>) -> Option<(OsString, Vec<OsString>)> {
        plan(
            &os(args),
            ASAN,
            Some("real-rustdoc".into()),
            inner.map(OsString::from),
        )
    }

    #[test]
    fn target_crates_get_the_flags() {
        let (program, args) =
            plan_strs(&["/rustc", "--crate-name", "x", "--target", "t"], None).unwrap();
        assert_eq!(program, "/rustc");
        assert_eq!(
            args,
            os(&[
                "--crate-name",
                "x",
                "--target",
                "t",
                "-Zsanitizer=address",
                "-Cfoo"
            ])
        );
        let (_, args) = plan_strs(&["/rustc", "--target=t", "-Cfoo"], None).unwrap();
        assert_eq!(args, os(&["--target=t", "-Cfoo", "-Zsanitizer=address"]));
    }

    #[test]
    fn compiler_builtins_is_not_instrumented() {
        let args = ["/rustc", "--crate-name", "compiler_builtins", "--target=t"];
        let (_, args) = plan_strs(&args, None).unwrap();
        assert_eq!(
            args,
            os(&["--crate-name", "compiler_builtins", "--target=t", "-Cfoo"])
        );
    }

    #[test]
    fn host_crates_and_queries_stay_plain() {
        let (program, args) =
            plan_strs(&["/rustc", "--crate-name", "build_script_build"], None).unwrap();
        assert_eq!(program, "/rustc");
        assert_eq!(args, os(&["--crate-name", "build_script_build"]));
        assert_eq!(plan_strs(&["/rustc", "-vV"], None).unwrap().1, os(&["-vV"]));
    }

    #[test]
    fn user_wrapper_runs_rustc() {
        let (program, args) = plan_strs(&["/rustc", "--target", "t"], Some("sccache")).unwrap();
        assert_eq!(program, "sccache");
        assert_eq!(
            args,
            os(&["/rustc", "--target", "t", "-Zsanitizer=address", "-Cfoo"])
        );
    }

    #[test]
    fn rustdoc() {
        let (program, args) =
            plan_strs(&["--crate-name", "x", "--test", "--target", "t"], None).unwrap();
        assert_eq!(program, "real-rustdoc");
        assert_eq!(
            args,
            os(&[
                "--crate-name",
                "x",
                "--test",
                "--target",
                "t",
                "-Zsanitizer=address",
                "-Cfoo"
            ])
        );
    }

    #[test]
    fn nested_cargo_asan_is_not_a_wrapper_call() {
        assert_eq!(plan_strs(&["asan", "build"], None), None);
        assert_eq!(plan_strs(&["tsan", "build"], None), None);
    }
}
