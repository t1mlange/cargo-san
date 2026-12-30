//! These tests need a nightly toolchain with rust-src (for the tests rebuilding std);
//! set `CARGO_SAN_TOOLCHAIN` if plain `nightly` is not the one to use.

use std::path::Path;
use std::process::{Command, Output};

fn cargo_asan(args: &[&str]) -> Output {
    subcommand("asan", env!("CARGO_BIN_EXE_cargo-asan"), args)
}

fn cargo_tsan(args: &[&str]) -> Output {
    subcommand("tsan", env!("CARGO_BIN_EXE_cargo-tsan"), args)
}

#[cfg(target_os = "linux")]
fn cargo_lsan(args: &[&str]) -> Output {
    subcommand("lsan", env!("CARGO_BIN_EXE_cargo-lsan"), args)
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn cargo_hwasan(args: &[&str]) -> Output {
    subcommand("hwasan", env!("CARGO_BIN_EXE_cargo-hwasan"), args)
}

fn subcommand(name: &str, program: &str, args: &[&str]) -> Output {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/uaf");
    Command::new(program)
        .arg(name)
        .args(args)
        .current_dir(fixture)
        .env_remove("CARGO_BUILD_TARGET")
        .output()
        .expect("the subcommand runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn passes_program_arguments_and_succeeds() {
    let output = cargo_asan(&["run", "-q", "--", "--help", "x y"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "args: [\"--help\", \"x y\"]\n"
    );
}

#[test]
fn detects_heap_use_after_free() {
    let output = cargo_asan(&["run", "-q", "--", "use-after-free"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("heap-use-after-free"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn detects_stack_overflow_in_release() {
    let output = cargo_asan(&["run", "-q", "--release", "--", "stack-overflow"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("stack-buffer-overflow"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn detects_errors_in_tests() {
    let output = cargo_asan(&["test", "-q", "heap_overflow"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("heap-buffer-overflow"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn dry_run_shows_the_environment() {
    let output = cargo_asan(&["--dry-run", "build", "--release"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let line = String::from_utf8_lossy(&output.stdout);
    assert!(
        line.contains("CARGO_SAN_FLAGS=-Zsanitizer=address "),
        "{line}"
    );
    assert!(line.contains("/target/asan"), "{line}");
    assert!(!line.contains("BUILD_STD"), "{line}");
    assert!(line.trim_end().ends_with(" build --release"), "{line}");
}

#[test]
fn keeps_config_rustflags() {
    let output = cargo_asan(&["run", "-q", "--", "config"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "from_config: true\n"
    );
}

#[test]
fn detects_errors_in_doctests() {
    let output = cargo_asan(&["test", "-q", "--doc"]);
    assert!(!output.status.success());
    // The doctest harness reports a failed test's stderr on its stdout.
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("heap-buffer-overflow"), "{stdout}");
}

#[test]
fn user_can_rebuild_std() {
    let output = cargo_asan(&["run", "-q", "-Zbuild-std", "--", "use-after-free"]);
    assert!(
        stderr(&output).contains("heap-use-after-free"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn tsan_detects_data_races() {
    let output = cargo_tsan(&["run", "-q", "--", "data-race"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("ThreadSanitizer: data race"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn tsan_accepts_correct_programs() {
    let output = cargo_tsan(&["run", "-q", "--", "x"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "args: [\"x\"]\n");
}

#[test]
#[cfg(target_os = "linux")]
fn lsan_detects_leaks() {
    let output = cargo_lsan(&["run", "-q", "--", "leak"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("LeakSanitizer: detected memory leaks"),
        "{}",
        stderr(&output)
    );
}

#[test]
#[cfg(target_os = "linux")]
fn lsan_accepts_correct_programs() {
    let output = cargo_lsan(&["run", "-q", "--", "x"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "args: [\"x\"]\n");
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn hwasan_detects_heap_use_after_free() {
    let output = cargo_hwasan(&["run", "-q", "--", "use-after-free"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("HWAddressSanitizer: tag-mismatch"),
        "{}",
        stderr(&output)
    );
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn hwasan_accepts_correct_programs() {
    let output = cargo_hwasan(&["run", "-q", "--", "x"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "args: [\"x\"]\n");
}

#[test]
fn nested_session_does_not_wrap_itself() {
    let this = env!("CARGO_BIN_EXE_cargo-asan");
    let output = Command::new(env!("CARGO_BIN_EXE_cargo-tsan"))
        .args(["tsan", "--dry-run", "build"])
        .env("CARGO_SAN_FLAGS", "-Zsanitizer=address")
        .env("CARGO_SAN_INNER_WRAPPER", "sccache")
        .env("RUSTC_WRAPPER", this)
        .env("RUSTDOC", this)
        .output()
        .expect("the subcommand runs");
    assert!(output.status.success(), "{}", stderr(&output));
    let line = String::from_utf8_lossy(&output.stdout);
    assert!(line.contains("CARGO_SAN_INNER_WRAPPER=sccache"), "{line}");
    assert!(!line.contains(this), "{line}");
}
