//! The mpv of the system: where it is and what it can do.

use std::collections::{HashMap, HashSet};
use std::env;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

use crate::error::{Error, Result};

/// The first version that has everything the app needs.
const OLDEST: (u32, u32) = (0, 37);
/// Set by packages that bring their own mpv or a fixed one, such as on NixOS.
const VARIABLE: &str = "MAGGI_MPV";
const USUAL_PLACES: [&str; 2] = ["/usr/bin/mpv", "/usr/local/bin/mpv"];

pub fn find_mpv() -> Result<PathBuf> {
    if let Some(path) = env::var_os(VARIABLE).filter(|path| !path.is_empty()) {
        return Some(PathBuf::from(path))
            .filter(|path| is_program(path))
            .ok_or(Error::Missing);
    }
    let search = env::var_os("PATH").unwrap_or_default();
    USUAL_PLACES
        .map(PathBuf::from)
        .into_iter()
        .chain(
            env::split_paths(&search)
                .filter(|folder| folder.is_absolute())
                .map(|folder| folder.join("mpv")),
        )
        .find(|path| is_program(path))
        .ok_or(Error::Missing)
}

fn is_program(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|data| data.is_file() && data.permissions().mode() & 0o111 != 0)
}

/// Options that switch off something older versions do not have. Without the
/// feature there is nothing to protect from.
const MAY_BE_MISSING: [&str; 11] = [
    // Scripts that came later. The first name is the old one of the second.
    "load-osd-console",
    "load-console",
    "load-commands",
    "load-context-menu",
    "load-positioning",
    "load-select",
    "save-watch-history",
    "media-controls",
    "input-builtin-dragging",
    "input-builtin-drag-and-drop",
    // Black is the default.
    "background-color",
];

/// Removes arguments that this version of mpv does not know and does not need. It
/// would refuse to start. Any other unknown argument is an error, because the user's
/// own setup or an unsafe default would come back.
pub fn keep_known(executable: &Path, arguments: &mut Vec<String>) -> Result<()> {
    inspect(executable)?.keep_known(arguments)
}

fn name(argument: &str) -> &str {
    let text = argument.strip_prefix("--").unwrap_or(argument);
    text.split('=').next().unwrap_or(text)
}

struct Program {
    version: String,
    options: HashSet<String>,
}

impl Program {
    fn keep_known(&self, arguments: &mut Vec<String>) -> Result<()> {
        let known = |argument: &str| self.options.contains(name(argument));
        if arguments
            .iter()
            .any(|argument| !known(argument) && !MAY_BE_MISSING.contains(&name(argument)))
        {
            return Err(Error::TooOld(self.version.clone()));
        }
        arguments.retain(|argument| known(argument));
        Ok(())
    }
}

/// Asks mpv once per run of the app.
fn inspect(executable: &Path) -> Result<Arc<Program>> {
    static KNOWN: Mutex<Option<HashMap<PathBuf, Arc<Program>>>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_or_insert_default();
    if let Some(program) = known.get(executable) {
        return Ok(Arc::clone(program));
    }
    let answer = ask(executable, "--version")?;
    let version = answer.split_whitespace().nth(1).unwrap_or_default();
    if parse_version(version).is_some_and(|version| version < OLDEST) {
        return Err(Error::TooOld(version.to_owned()));
    }
    let program = Arc::new(Program {
        version: version.to_owned(),
        options: parse_options(&ask(executable, "--list-options")?)?,
    });
    known.insert(executable.to_owned(), Arc::clone(&program));
    Ok(program)
}

fn ask(executable: &Path, question: &str) -> Result<String> {
    let output = Command::new(executable)
        .args(["--config=no", question])
        .env_remove("MPV_HOME")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(Error::Spawn)?;
    if !output.status.success() {
        return Err(unusable());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn unusable() -> Error {
    Error::Spawn(io::Error::new(
        io::ErrorKind::InvalidData,
        "unexpected answer about its version and options",
    ))
}

/// `None` for builds that only name a commit. They are assumed to be new.
fn parse_version(version: &str) -> Option<(u32, u32)> {
    let mut numbers = version.trim_start_matches('v').split(['.', '-']);
    Some((numbers.next()?.parse().ok()?, numbers.next()?.parse().ok()?))
}

fn parse_options(text: &str) -> Result<HashSet<String>> {
    let options: HashSet<String> = text
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("--"))
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect();
    // Cut off or not a list at all. Every version has several hundred.
    if options.len() < 300 || !options.contains("config") {
        return Err(unusable());
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MpvConfig;

    #[test]
    fn reads_versions() {
        assert_eq!(parse_version("0.37.0"), Some((0, 37)));
        assert_eq!(parse_version("v0.40.0-dev-g1234"), Some((0, 40)));
        assert_eq!(parse_version("v1.0"), Some((1, 0)));
        assert_eq!(parse_version("git-1234567"), None);
        assert_eq!(parse_version(""), None);
    }

    fn program(options: &str) -> Program {
        Program {
            version: "test".into(),
            options: parse_options(options).unwrap(),
        }
    }

    /// The names from `mpv --list-options` of two real versions.
    fn versions() -> [Program; 2] {
        [
            program(include_str!("../../../testdata/options-0.37.txt")),
            program(include_str!("../../../testdata/options-0.42.txt")),
        ]
    }

    #[test]
    fn keeps_everything_that_protects() {
        let mut all = MpvConfig::new("mpv", "cache").arguments();
        all.extend(super::super::ARGUMENTS.map(str::to_owned));
        for (program, dropped) in versions().iter().zip([10, 0]) {
            let mut arguments = all.clone();
            program.keep_known(&mut arguments).unwrap();
            assert_eq!(all.len() - arguments.len(), dropped);
            for argument in [
                "--config=no",
                "--load-scripts=no",
                "--ytdl=no",
                "--access-references=no",
                "--autoload-files=no",
                "--tls-verify=yes",
            ] {
                assert!(arguments.iter().any(|kept| kept == argument), "{argument}");
            }
        }
    }

    #[test]
    fn refuses_a_version_without_a_needed_option() {
        for program in versions() {
            for unknown in ["--no-config", "--protects-from-something=yes"] {
                let mut arguments = vec![unknown.to_owned()];
                let result = program.keep_known(&mut arguments);
                assert!(matches!(result, Err(Error::TooOld(_))), "{unknown}");
            }
        }
    }

    #[test]
    fn refuses_an_implausible_list() {
        assert!(parse_options("").is_err());
        assert!(parse_options("Options:\n --config   Flag\n --vo   List\n").is_err());
    }
}
