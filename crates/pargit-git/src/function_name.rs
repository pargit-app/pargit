//! The line that git names after a hunk's `@@`: the nearest line above the hunk that starts a function or another item.
//!
//! Git picks the line with a pattern for the diff driver that the file's `diff` attribute names,
//! such as rust-lang/rust's `*.rs diff=rust`, and with a default rule otherwise.
//! Git's patterns are GPL-2.0 (`userdiff.c`), so Pargit has its own rules, written as code;
//! the tests check that they pick the lines git picks.

use gix::bstr::{BStr, ByteSlice as _};

/// The most bytes of the line that git shows after `@@`.
const MAX_LEN: usize = 80;

/// How a file's lines are told to start an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FunctionRule {
    /// Git's rule without a diff driver: a line that starts with a letter, `_` or `$`.
    Default,
    /// Git's rule for the `rust` driver: an item such as `fn`, `impl` or `struct`, which may be indented.
    Rust,
}

impl FunctionRule {
    /// The rule for the diff driver `driver`, or `None` when Pargit has no rule for it.
    pub(crate) fn for_driver(driver: &BStr) -> Option<Self> {
        (driver == "rust").then_some(Self::Rust)
    }

    /// What git shows after `@@` when `line` starts an item:
    /// the item's line, without the indentation the rule skips, cut to 80 bytes and without trailing whitespace.
    pub(crate) fn name(self, line: &[u8]) -> Option<String> {
        let shown = match self {
            Self::Default => line
                .first()
                .is_some_and(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'_' | b'$'))
                .then_some(line),
            Self::Rust => {
                let line = without_line_end(line);
                rust_item_start(line).map(|start| &line[start..])
            }
        }?;
        let shown = &shown[..shown.len().min(MAX_LEN)];
        let end = shown
            .iter()
            .rposition(|&byte| !is_git_space(byte))
            .map_or(0, |last| last + 1);
        Some(shown[..end].to_str_lossy().into_owned())
    }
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

/// Where the item starts in `line` if it starts one, after its indentation.
///
/// An item is an optional `pub` or `pub(...)`, then at most one of `async`, `const`, `unsafe` or `extern "abi"`,
/// then `struct`, `enum`, `union`, `mod`, `trait`, `fn`, `impl` or `macro_rules!`,
/// followed by a space, a tab or `<`, with no `;` in the rest of the line, which would end a declaration without a body.
/// Words are separated by spaces and tabs.
fn rust_item_start(line: &[u8]) -> Option<usize> {
    let start = line.iter().position(|&byte| !is_blank(byte))?;
    let text = &line[start..];
    let after_visibility = [Some(text), skip_visibility(text)];
    after_visibility
        .into_iter()
        .flatten()
        .flat_map(|text| [Some(text), skip_qualifier(text)])
        .flatten()
        .any(starts_item_keyword)
        .then_some(start)
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

/// `text` after `pub` or `pub(...)` and the blanks after it, if it starts with them.
fn skip_visibility(text: &[u8]) -> Option<&[u8]> {
    let mut rest = text.strip_prefix(b"pub")?;
    if let Some(inside) = rest.strip_prefix(b"(") {
        let close = inside.iter().position(|&byte| byte == b')')?;
        if close == 0 {
            return None;
        }
        rest = &inside[close + 1..];
    }
    skip_blanks(rest)
}

/// `text` after one of `async`, `const`, `unsafe` or `extern "abi"`, and the blanks after it.
fn skip_qualifier(text: &[u8]) -> Option<&[u8]> {
    for word in [&b"async"[..], b"const", b"unsafe"] {
        if let Some(rest) = text.strip_prefix(word) {
            return skip_blanks(rest);
        }
    }
    let rest = skip_blanks(text.strip_prefix(b"extern")?)?;
    let abi = rest.strip_prefix(b"\"")?;
    let close = abi.iter().position(|&byte| byte == b'"')?;
    if close == 0 {
        return None;
    }
    skip_blanks(&abi[close + 1..])
}

/// `text` after at least one blank and all the blanks that follow it.
fn skip_blanks(text: &[u8]) -> Option<&[u8]> {
    let blanks = text.iter().take_while(|&&byte| is_blank(byte)).count();
    (blanks > 0).then_some(&text[blanks..])
}

/// Whether `text` starts with an item's keyword, followed by a space, a tab or `<`, and has no `;` after it.
fn starts_item_keyword(text: &[u8]) -> bool {
    const KEYWORDS: [&[u8]; 8] = [
        b"struct",
        b"enum",
        b"union",
        b"mod",
        b"trait",
        b"fn",
        b"impl",
        b"macro_rules!",
    ];
    KEYWORDS.iter().any(|keyword| {
        text.strip_prefix(*keyword).is_some_and(|rest| {
            rest.first()
                .is_some_and(|&byte| is_blank(byte) || byte == b'<')
                && !rest.contains(&b';')
        })
    })
}

#[cfg(test)]
mod tests {
    use super::FunctionRule;

    fn rust(line: &str) -> Option<String> {
        FunctionRule::Rust.name(line.as_bytes())
    }

    #[test]
    fn names_rust_items_without_their_indentation() {
        assert_eq!(
            rust("    pub(crate) fn walk(&self) {\n").as_deref(),
            Some("pub(crate) fn walk(&self) {")
        );
        assert_eq!(
            rust("impl<T> Drop for Guard<T> {\r\n").as_deref(),
            Some("impl<T> Drop for Guard<T> {")
        );
        assert_eq!(
            rust("\tunsafe impl Send for Handle {}").as_deref(),
            Some("unsafe impl Send for Handle {}")
        );
        assert_eq!(
            rust("pub extern \"C\" fn entry() {").as_deref(),
            Some("pub extern \"C\" fn entry() {")
        );
        assert_eq!(
            rust("macro_rules! check {").as_deref(),
            Some("macro_rules! check {")
        );
    }

    #[test]
    fn skips_lines_that_start_no_item() {
        for line in [
            "mod tests;",
            "struct Unit;",
            "fn declared(&self) -> u32;",
            "let fnord = 1;",
            "implement() {",
            "pub const unsafe fn two_qualifiers() {",
            "pub() fn empty_visibility() {",
            "extern fn no_abi() {",
            "fn",
            "    ",
        ] {
            assert_eq!(rust(line), None, "{line:?}");
        }
    }

    #[test]
    fn cuts_the_name_to_eighty_bytes() {
        let line = format!("fn {}() {{", "long_name_".repeat(10));
        assert_eq!(rust(&line).unwrap(), line[..80]);
    }
}
