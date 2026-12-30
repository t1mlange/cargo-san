use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::toolchain::Toolchain;

#[derive(Debug, PartialEq, Eq)]
pub struct ConfigValue {
    /// Still TOML-encoded.
    pub value: String,
    /// A file path, or e.g. an environment variable.
    pub origin: String,
}

/// Returns `None` if the key is not set or cargo cannot tell.
pub fn config_get(toolchain: &Toolchain, key: &str) -> Option<ConfigValue> {
    parse_config_line(config_output(toolchain, key)?.lines().next()?, key)
}

/// Unlike [`config_get`], this also works for lists.
pub fn is_config_set(toolchain: &Toolchain, key: &str) -> bool {
    config_output(toolchain, key).is_some()
}

fn config_output(toolchain: &Toolchain, key: &str) -> Option<String> {
    let output = toolchain
        .cargo_command()
        .args(["-Zunstable-options", "config", "get", "--show-origin", key])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

/// Parse `key = value # origin`.
fn parse_config_line(line: &str, key: &str) -> Option<ConfigValue> {
    let rest = line.strip_prefix(key)?.strip_prefix(" = ")?;
    let (value, origin) = rest.rsplit_once(" # ")?;
    Some(ConfigValue {
        value: value.to_owned(),
        origin: origin.to_owned(),
    })
}

/// The program named by the `build.rustc-wrapper` config, resolved the way
/// cargo does: a bare name is looked up in `PATH`, a path is relative to the
/// directory containing `.cargo/` (or the current one for env/CLI values).
pub fn config_rustc_wrapper(toolchain: &Toolchain) -> Option<OsString> {
    let config = config_get(toolchain, "build.rustc-wrapper")?;
    let program = unquote(&config.value)?;
    if program.is_empty() {
        return None;
    }
    if !program.contains('/') && !program.contains('\\') {
        return Some(program.into());
    }
    let origin = Path::new(&config.origin);
    let base = if origin.is_absolute() {
        origin.parent()?.parent()?.to_path_buf()
    } else {
        env::current_dir().ok()?
    };
    Some(base.join(program).into_os_string())
}

/// Decode a TOML basic string.
fn unquote(value: &str) -> Option<String> {
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            out.push(match chars.next()? {
                'n' => '\n',
                't' => '\t',
                other => other,
            });
        } else {
            out.push(c);
        }
    }
    Some(out)
}

/// Honours `--manifest-path` in `cargo_args`. Returns `None` outside a project.
pub fn target_dir(toolchain: &Toolchain, cargo_args: &[OsString]) -> Option<PathBuf> {
    let mut command = toolchain.cargo_command();
    command.args(["metadata", "--no-deps", "--format-version", "1"]);
    if let Some(manifest) = manifest_path(cargo_args) {
        command.arg("--manifest-path").arg(manifest);
    }
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    json_string_field(&String::from_utf8(output.stdout).ok()?, "target_directory")
        .map(PathBuf::from)
}

fn manifest_path(args: &[OsString]) -> Option<OsString> {
    let mut args = args.iter().take_while(|arg| *arg != "--");
    while let Some(arg) = args.next() {
        if arg == "--manifest-path" {
            return args.next().cloned();
        }
        if let Some(path) = arg
            .to_str()
            .and_then(|a| a.strip_prefix("--manifest-path="))
        {
            return Some(path.into());
        }
    }
    None
}

fn json_string_field(json: &str, field: &str) -> Option<String> {
    let needle = format!("\"{field}\":\"");
    // Cargo prints the workspace-level fields after the `packages` array;
    // the last occurrence is the top-level one.
    let start = json.rfind(&needle)? + needle.len();
    let mut out = String::new();
    let mut chars = json[start..].chars();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
}

impl Toolchain {
    pub fn cargo_command(&self) -> Command {
        let mut command = Command::new(&self.cargo);
        if let Some(name) = &self.rustup_toolchain {
            command.env("RUSTUP_TOOLCHAIN", name);
        }
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_config_lines() {
        assert_eq!(
            parse_config_line(
                r#"build.rustc-wrapper = "a b" # /p/.cargo/config.toml"#,
                "build.rustc-wrapper"
            ),
            Some(ConfigValue {
                value: "\"a b\"".into(),
                origin: "/p/.cargo/config.toml".into()
            })
        );
        assert_eq!(unquote(r#""C:\\x\"y""#).as_deref(), Some("C:\\x\"y"));
    }

    #[test]
    fn finds_manifest_path() {
        let os = |a: &[&str]| a.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(
            manifest_path(&os(&["run", "--manifest-path", "a/Cargo.toml"])),
            Some("a/Cargo.toml".into())
        );
        assert_eq!(
            manifest_path(&os(&["run", "--manifest-path=b"])),
            Some("b".into())
        );
        assert_eq!(
            manifest_path(&os(&["run", "--", "--manifest-path", "c"])),
            None
        );
    }

    #[test]
    fn extracts_json_strings() {
        let json = r#"{"packages":[{"target_directory":"no"}],"target_directory":"/a\\b\"c\u00e9","version":1}"#;
        assert_eq!(
            json_string_field(json, "target_directory").as_deref(),
            Some("/a\\b\"c\u{e9}")
        );
    }
}
