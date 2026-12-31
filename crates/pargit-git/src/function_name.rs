//! The line that git names after a hunk's `@@`: the nearest line above the hunk that starts a function or another item.
//!
//! Git picks the line with the patterns of the diff driver that the file's `diff` attribute names,
//! such as rust-lang/rust's `*.rs diff=rust`.
//! A driver's patterns are git's built-in ones, unless config sets them with `diff.<driver>.xfuncname`;
//! a file without them gets a default rule.

mod builtin;
mod posix;

use std::sync::{Arc, OnceLock};

use anyhow::{Context as _, Result, bail};
use gix::bstr::{BStr, ByteSlice as _};
use regex::bytes::{Regex, RegexBuilder};

use builtin::BUILTINS;

/// The most bytes of the line that git shows after `@@`.
const MAX_LEN: usize = 80;

/// How a file's lines are told to start an item.
#[derive(Clone, Debug)]
pub(crate) enum FunctionRule {
    /// Git's rule without patterns: a line that starts with a letter, `_` or `$`.
    Default,
    Patterns(Arc<FunctionPatterns>),
}

impl FunctionRule {
    /// What git shows after `@@` when `line` starts an item:
    /// the part of the line the rule shows, cut to 80 bytes and without trailing whitespace.
    /// It may be empty, which git does not show but still takes as the hunk's name.
    pub(crate) fn name(&self, line: &[u8]) -> Option<String> {
        let shown = match self {
            Self::Default => line
                .first()
                .is_some_and(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'_' | b'$'))
                .then_some(line),
            Self::Patterns(patterns) => patterns.shown(without_line_end(line)),
        }?;
        let shown = &shown[..shown.len().min(MAX_LEN)];
        let end = shown
            .iter()
            .rposition(|&byte| !is_git_space(byte))
            .map_or(0, |last| last + 1);
        Some(shown[..end].to_str_lossy().into_owned())
    }
}

/// A pattern of a built-in driver.
pub(crate) enum Pattern {
    /// Lines it matches start no item, whatever the patterns after it say.
    Skip(&'static str),
    /// Lines it matches start an item, shown from their first character that is not a space or a tab.
    Name(&'static str),
    /// Lines it matches start an item, shown as [`Shown::Part`] says.
    Part(&'static str),
}

/// What a pattern does with the lines it matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    /// They start no item.
    Skip,
    /// They start an item, shown from their first character that is not a space or a tab.
    /// This needs no search for where a group matches,
    /// which cost the 4,805 hunks of rust-lang/rust's f53c07b3ffd about 4 ms of the diff's 75 ms.
    FromIndentation,
    /// They start an item, shown as the first group of the pattern matches,
    /// or as all the pattern matches when that group takes no part, as git shows the lines of every pattern.
    Part,
}

/// A driver's patterns, tried in order until one matches a line.
#[derive(Debug)]
pub(crate) struct FunctionPatterns {
    patterns: Vec<(Regex, Shown)>,
}

impl FunctionPatterns {
    /// Whether git builds in a driver named `driver`.
    pub(crate) fn is_builtin(driver: &BStr) -> bool {
        builtin_index(driver).is_some()
    }

    /// The patterns of the built-in driver `driver`, or `None` when git builds in no driver by that name.
    pub(crate) fn builtin(driver: &BStr) -> Option<Arc<Self>> {
        static COMPILED: [OnceLock<Arc<FunctionPatterns>>; BUILTINS.len()] =
            [const { OnceLock::new() }; BUILTINS.len()];
        let index = builtin_index(driver)?;
        let builtin = &BUILTINS[index];
        let patterns = COMPILED[index].get_or_init(|| {
            let patterns = builtin
                .patterns
                .iter()
                .map(|pattern| {
                    let (text, shown) = match pattern {
                        Pattern::Skip(text) => (text, Shown::Skip),
                        Pattern::Name(text) => (text, Shown::FromIndentation),
                        Pattern::Part(text) => (text, Shown::Part),
                    };
                    let regex = compile(text, builtin.ignore_case)
                        .unwrap_or_else(|error| panic!("built-in pattern {text:?}: {error}"));
                    (regex, shown)
                })
                .collect();
            Arc::new(Self { patterns })
        });
        Some(Arc::clone(patterns))
    }

    /// The patterns that config sets in `value`, one per line, each skipping the lines it matches when it starts with `!`.
    /// They are extended regular expressions when `extended` is true, as `xfuncname` sets them,
    /// or basic ones, as `funcname` sets them.
    pub(crate) fn from_config(value: &[u8], extended: bool) -> Result<Self> {
        let lines: Vec<&[u8]> = value.split(|&byte| byte == b'\n').collect();
        let mut patterns = Vec::with_capacity(lines.len());
        for (index, line) in lines.iter().enumerate() {
            let (text, shown) = match line.strip_prefix(b"!") {
                Some(text) => (text, Shown::Skip),
                None => (*line, Shown::Part),
            };
            if shown == Shown::Skip && index + 1 == lines.len() {
                bail!("the last pattern must not start with !, as it would name no line");
            }
            let regex = posix::translate(text, extended)
                .and_then(|translated| Ok(compile(&translated, false)?))
                .with_context(|| format!("in the pattern {:?}", text.as_bstr()))?;
            patterns.push((regex, shown));
        }
        Ok(Self { patterns })
    }

    /// The part of `line` that git shows when the first pattern that matches it names it.
    fn shown<'line>(&self, line: &'line [u8]) -> Option<&'line [u8]> {
        let (regex, shown) = self
            .patterns
            .iter()
            .find(|(regex, _)| regex.is_match(line))?;
        match shown {
            Shown::Skip => None,
            Shown::FromIndentation => {
                let indentation = line
                    .iter()
                    .take_while(|&&byte| matches!(byte, b' ' | b'\t'));
                Some(&line[indentation.count()..])
            }
            Shown::Part if regex.captures_len() == 1 => Some(regex.find(line)?.as_bytes()),
            Shown::Part => {
                let captures = regex.captures(line)?;
                Some(captures.get(1).or_else(|| captures.get(0))?.as_bytes())
            }
        }
    }
}

fn builtin_index(driver: &BStr) -> Option<usize> {
    BUILTINS
        .binary_search_by(|builtin| builtin.name.as_bytes().cmp(driver.as_bytes()))
        .ok()
}

/// `pattern` compiled to match bytes as Git for Windows does, and as git elsewhere does in the C locale:
/// classes such as `[[:alpha:]]` hold only ASCII, and `.` matches any byte.
/// In a UTF-8 locale, git on Linux also puts letters beyond ASCII in those classes.
fn compile(pattern: &str, ignore_case: bool) -> std::result::Result<Regex, regex::Error> {
    RegexBuilder::new(pattern)
        .unicode(false)
        .case_insensitive(ignore_case)
        .build()
}

/// Whether git's own `isspace` counts `byte` as whitespace, which leaves out the form feed and the vertical tab.
fn is_git_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

/// `line` without its `\n` or `\r\n`.
fn without_line_end(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.strip_suffix(b"\r").unwrap_or(line)
}

#[cfg(test)]
mod tests;
