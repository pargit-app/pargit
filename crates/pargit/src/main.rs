//! Pargit application entry point.
//! All logic lives in the library crates, so recompiling this crate after a change there is cheap.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: pargit [<path>] [--commit <revision>]";

/// What the command line asks for.
/// The spike opens the repository that the path is in, or the current directory,
/// and `--commit` opens the diff of a commit, which the benchmark measures.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Open {
        path: PathBuf,
        commit: Option<String>,
    },
    Help,
}

fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let mut path = None;
    let mut commit = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let revision = if arg == "--commit" {
            Some(args.next().ok_or("--commit needs a revision")?)
        } else {
            arg.to_str()
                .and_then(|arg| arg.strip_prefix("--commit="))
                .map(OsString::from)
        };
        if let Some(revision) = revision {
            let revision = revision.into_string().map_err(|revision| {
                format!(
                    "the revision {} is not valid Unicode",
                    revision.to_string_lossy()
                )
            })?;
            commit = Some(revision);
        } else if arg == "--help" || arg == "-h" {
            return Ok(Command::Help);
        } else if arg.to_str().is_some_and(|arg| arg.starts_with('-')) {
            return Err(format!("unknown option {}", arg.to_string_lossy()));
        } else if path.is_none() {
            path = Some(PathBuf::from(arg));
        } else {
            return Err(format!("unexpected argument {}", arg.to_string_lossy()));
        }
    }
    Ok(Command::Open {
        path: path.unwrap_or_else(|| PathBuf::from(".")),
        commit,
    })
}

fn main() -> ExitCode {
    match parse(std::env::args_os().skip(1)) {
        Ok(Command::Open { path, commit }) => {
            pargit_ui::run(path, commit);
            ExitCode::SUCCESS
        }
        Ok(Command::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    fn open(path: &str, commit: Option<&str>) -> Result<Command, String> {
        Ok(Command::Open {
            path: path.into(),
            commit: commit.map(str::to_owned),
        })
    }

    #[test]
    fn opens_the_current_directory_by_default() {
        assert_eq!(parse(args(&[])), open(".", None));
    }

    #[test]
    fn takes_a_path_and_a_commit_in_either_order_and_form() {
        assert_eq!(
            parse(args(&["repo", "--commit", "HEAD~1"])),
            open("repo", Some("HEAD~1"))
        );
        assert_eq!(
            parse(args(&["--commit=f53c07b3ffd", "repo"])),
            open("repo", Some("f53c07b3ffd"))
        );
    }

    #[test]
    fn refuses_what_it_does_not_understand() {
        assert_eq!(
            parse(args(&["--commit"])),
            Err("--commit needs a revision".into())
        );
        assert_eq!(
            parse(args(&["--verbose", "x"])),
            Err("unknown option --verbose".into())
        );
        assert_eq!(
            parse(args(&["one", "two"])),
            Err("unexpected argument two".into())
        );
        assert_eq!(parse(args(&["--help"])), Ok(Command::Help));
    }

    #[cfg(windows)]
    #[test]
    fn says_when_a_revision_is_not_unicode() {
        use std::os::windows::ffi::OsStringExt as _;
        // An unpaired surrogate, which no UTF-8 string holds.
        let revision = OsString::from_wide(&[0xd800]);
        let error = parse([OsString::from("--commit"), revision]).unwrap_err();
        assert!(error.contains("not valid Unicode"), "{error}");
    }
}
