//! `cargo asan`, `cargo lsan`, `cargo hwasan` and `cargo tsan`: run any cargo
//! command with a sanitizer enabled. Each is a binary of its own calling
//! [`main`]; this library is not meant for other uses.
//!
//! The sanitizer flags are added by this same binary acting as cargo's
//! `RUSTC_WRAPPER` and `RUSTDOC` (see `wrapper`), so the user's command
//! line, `RUSTFLAGS` and `.cargo/config.toml` all reach cargo unchanged, and
//! every subcommand (including third-party ones like `cargo nextest`) works.

#![forbid(unsafe_code)]

mod cargo;
mod cli;
pub mod sanitizer;
mod toolchain;
mod wrapper;

use std::env;
use std::ffi::OsString;
use std::process::{self, Command, ExitStatus};

use cli::{Action, Options};
use sanitizer::Sanitizer;
use toolchain::Toolchain;

const BUILD_STD: &str = "CARGO_UNSTABLE_BUILD_STD";

pub fn main(sanitizer: &Sanitizer) {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if let Some((program, args)) = wrapper::command(&args) {
        process::exit(wrapper::exec(&program, args));
    }

    let mut args = args.into_iter().peekable();
    // As a cargo subcommand we are run as `cargo-asan asan ...`.
    if args.peek().is_some_and(|arg| arg == sanitizer.name) {
        args.next();
    }

    let code = match cli::parse(args) {
        Ok(Action::Help) => {
            print!("{}", cli::help(sanitizer));
            0
        }
        Ok(Action::Completions(script)) => {
            print!("{script}");
            0
        }
        Ok(Action::Version) => {
            println!("cargo-{} {}", sanitizer.name, env!("CARGO_PKG_VERSION"));
            0
        }
        Ok(Action::Run(options)) => match run(sanitizer, options) {
            Ok(code) => code,
            Err(message) => {
                eprintln!("{}: {message}", style::error());
                1
            }
        },
        Err(message) => {
            eprintln!(
                "{}: {message}\n\nRun `cargo {} --help` for usage.",
                style::error(),
                sanitizer.name
            );
            1
        }
    };
    process::exit(code);
}

fn run(sanitizer: &Sanitizer, options: Options) -> Result<i32, String> {
    let toolchain = toolchain::resolve(options.toolchain)?;
    let env = environment(sanitizer, &toolchain, &options.cargo_args)?;
    let mut command = Command::new(&toolchain.cargo);
    command
        .args(&options.cargo_args)
        .envs(env.iter().map(|(k, v)| (k, v)));

    if options.dry_run {
        print_command(&toolchain.cargo, &options.cargo_args, &env);
        return Ok(0);
    }

    let status = command
        .status()
        .map_err(|e| format!("could not run {}: {e}", toolchain.cargo.to_string_lossy()))?;
    Ok(exit_code(status))
}

fn environment(
    sanitizer: &Sanitizer,
    toolchain: &Toolchain,
    cargo_args: &[OsString],
) -> Result<Vec<(&'static str, OsString)>, String> {
    let this = env::current_exe()
        .map_err(|e| format!("cannot locate cargo-{} itself: {e}", sanitizer.name))?;
    // Run from a program of another session, whose RUSTC_WRAPPER and RUSTDOC
    // are us. Running those from our wrapper would never end.
    let nested = env::var_os(wrapper::FLAGS).is_some();
    let user_rustdoc = env::var_os("RUSTDOC").filter(|_| !nested);
    let rustdoc = user_rustdoc.unwrap_or_else(|| {
        toolchain
            .sysroot
            .join("bin")
            .join(format!("rustdoc{}", env::consts::EXE_SUFFIX))
            .into_os_string()
    });

    let flags = [&[sanitizer.flag], sanitizer.extra_flags]
        .concat()
        .join(" ");

    let mut vars = vec![
        (wrapper::FLAGS, flags.into()),
        (wrapper::RUSTDOC, rustdoc),
        ("RUSTC_WRAPPER", this.clone().into_os_string()),
        ("RUSTDOC", this.into_os_string()),
    ];
    // Keep the user's wrapper (e.g. sccache) by running it from ours. An
    // empty RUSTC_WRAPPER disables the configured one, as in cargo.
    let user_wrapper = match env::var_os("RUSTC_WRAPPER") {
        Some(_) if nested => env::var_os(wrapper::INNER_WRAPPER),
        Some(wrapper) => Some(wrapper).filter(|w| !w.is_empty()),
        None => cargo::config_rustc_wrapper(toolchain),
    };
    if let Some(user_wrapper) = user_wrapper {
        vars.push((wrapper::INNER_WRAPPER, user_wrapper));
    }
    // An explicit target is what tells the wrapper which crates to
    // instrument: cargo passes `--target` to rustc for the program's crates
    // but not for build scripts and proc-macros. `--target` on the command
    // line still overrides this, but the `build.target` config would not.
    if env::var_os("CARGO_BUILD_TARGET").is_none()
        && !cargo::is_config_set(toolchain, "build.target")
    {
        vars.push(("CARGO_BUILD_TARGET", toolchain.host.clone().into()));
    }
    // The same as passing `-Zbuild-std`, which overrides this.
    if sanitizer.build_std && env::var_os(BUILD_STD).is_none() {
        vars.push((BUILD_STD, "std".into()));
    }
    // Cargo does not see the flags our wrapper adds, so keep the artifacts of
    // each sanitizer apart from all others, or each could be mistaken for the other.
    if let Some(dir) = cargo::target_dir(toolchain, cargo_args) {
        vars.push((
            "CARGO_TARGET_DIR",
            dir.join(sanitizer.name).into_os_string(),
        ));
    }
    if let Some(name) = &toolchain.rustup_toolchain {
        vars.push(("RUSTUP_TOOLCHAIN", name.into()));
    }
    Ok(vars)
}

fn print_command(cargo: &OsString, args: &[OsString], env: &[(&str, OsString)]) {
    let quote = |s: &str| {
        let plain = !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_=+./:,@%".contains(c));
        if plain {
            s.to_owned()
        } else if s.chars().all(|c| !c.is_control() && c != '\'') {
            format!("'{s}'")
        } else {
            let escaped: String = s.chars().flat_map(char::escape_default).collect();
            format!("$'{escaped}'")
        }
    };
    let mut words = vec![String::from("env")];
    for (key, value) in env {
        words.push(format!("{key}={}", quote(&value.to_string_lossy())));
    }
    words.push(quote(&cargo.to_string_lossy()));
    words.extend(args.iter().map(|arg| quote(&arg.to_string_lossy())));
    println!("{}", words.join(" "));
}

/// Uses the shell's `128 + signal` convention if cargo was killed by a signal.
fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    status.code().unwrap_or(1)
}

mod style {
    use std::io::IsTerminal as _;

    fn paint(label: &str, color: u8) -> String {
        if std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
            format!("\x1b[1;{color}m{label}\x1b[0m")
        } else {
            label.to_owned()
        }
    }

    pub fn error() -> String {
        paint("error", 31)
    }

    pub fn note() -> String {
        paint("note", 36)
    }
}
