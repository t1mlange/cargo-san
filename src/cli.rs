//! Everything from the first argument that is not one of ours onwards is
//! passed to cargo untouched, so we never have to know cargo's own
//! flags.

use std::ffi::OsString;

use crate::sanitizer::Sanitizer;

const BASH_COMPLETION: &str = include_str!("completion.bash");
const ZSH_COMPLETION: &str = include_str!("completion.zsh");

const HELP: &str = "\
Run any cargo command with {title} enabled

Usage: cargo {name} [OPTIONS] [+TOOLCHAIN] <CARGO-COMMAND> [ARGS]...

Examples:
  cargo {name} run --release -- --some-arg
  cargo {name} test -p my-crate my_test -- --nocapture
  cargo {name} +nightly-2026-11-19 build --example foo
  cargo {name} nextest run

Options (must come before the cargo command):
  +TOOLCHAIN      Use this rustup toolchain (must be a nightly)
      --dry-run   Print the environment and command instead of running it
      --completions <bash|zsh>
                  Print the shell completion script; install it with
                  echo 'eval \"$(cargo {name} --completions bash)\"' >> ~/.bashrc
                  echo 'eval \"$(cargo {name} --completions zsh)\"' >> ~/.zshrc
  -h, --help      Print this help
  -V, --version   Print version

Everything else is forwarded to cargo unchanged. `--` ends the options of
cargo {name} explicitly, e.g. `cargo {name} -- --list`.

What it does:
  - selects a nightly toolchain (the current one if it is nightly, otherwise
    $CARGO_ASAN_TOOLCHAIN or `nightly`)
  - adds {flags} to rustc and rustdoc through a compiler wrapper;
    your RUSTFLAGS, .cargo/config.toml rustflags and rustc-wrapper still apply
  - builds for the host triple explicitly, so build scripts and proc-macros
    stay uninstrumented
  - puts the artifacts in <target-dir>/{name}/, apart from normal builds

{notes}

{options_var} is passed to the program as usual.
";

pub fn help(sanitizer: &Sanitizer) -> String {
    HELP.replace("{name}", sanitizer.name)
        .replace("{title}", sanitizer.title)
        .replace("{flags}", sanitizer.flags)
        .replace("{notes}", sanitizer.notes)
        .replace("{options_var}", sanitizer.options_var)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Help,
    Version,
    Completions(&'static str),
    Run(Options),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    pub toolchain: Option<String>,
    pub dry_run: bool,
    pub cargo_args: Vec<OsString>,
}

pub fn parse<I: IntoIterator<Item = OsString>>(args: I) -> Result<Action, String> {
    let mut args = args.into_iter().peekable();
    let mut options = Options {
        toolchain: None,
        dry_run: false,
        cargo_args: Vec::new(),
    };

    while let Some(arg) = args.peek() {
        let Some(arg) = arg.to_str() else { break };
        match arg {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "--dry-run" => options.dry_run = true,
            "--completions" => {
                args.next();
                return match args.next().as_ref().and_then(|s| s.to_str()) {
                    Some("bash") => Ok(Action::Completions(BASH_COMPLETION)),
                    Some("zsh") => Ok(Action::Completions(ZSH_COMPLETION)),
                    Some(shell) => Err(format!(
                        "no completions for `{shell}`; only bash and zsh are supported"
                    )),
                    None => Err("`--completions` needs a shell, e.g. `--completions bash`".into()),
                };
            }
            "--" => {
                args.next();
                break;
            }
            _ => match arg.strip_prefix('+') {
                Some("") => return Err("`+` must be followed by a toolchain name".into()),
                Some(toolchain) => options.toolchain = Some(toolchain.to_owned()),
                None => break,
            },
        }
        args.next();
    }

    options.cargo_args = args.collect();
    if options.cargo_args.is_empty() {
        return Ok(Action::Help);
    }
    Ok(Action::Run(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Action, String> {
        parse(args.iter().map(OsString::from))
    }

    fn run(args: &[&str]) -> Options {
        match parse_strs(args) {
            Ok(Action::Run(options)) => options,
            other => panic!("expected Run, got {other:?}"),
        }
    }

    #[test]
    fn forwards_everything_after_the_command() {
        let options = run(&["test", "--release", "--", "--help", "+x", "--dry-run"]);
        assert_eq!(
            options.cargo_args,
            ["test", "--release", "--", "--help", "+x", "--dry-run"]
        );
        assert!(!options.dry_run);
        assert_eq!(options.toolchain, None);
    }

    #[test]
    fn own_options_before_the_command() {
        let options = run(&["+nightly-2026-01-01", "--dry-run", "run", "-q"]);
        assert!(options.dry_run);
        assert_eq!(options.toolchain.as_deref(), Some("nightly-2026-01-01"));
        assert_eq!(options.cargo_args, ["run", "-q"]);
    }

    #[test]
    fn cargo_global_flags_are_forwarded() {
        assert_eq!(run(&["-q", "build"]).cargo_args, ["-q", "build"]);
        assert_eq!(run(&["--", "--help"]).cargo_args, ["--help"]);
    }
}
