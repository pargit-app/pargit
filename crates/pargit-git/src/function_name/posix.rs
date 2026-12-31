//! POSIX regular expressions, as `diff.<driver>.xfuncname` and `diff.<driver>.funcname` set them,
//! rewritten in the syntax of the `regex` crate.
//!
//! Git matches with the C library's POSIX engine,
//! which prefers the longest match where the `regex` crate prefers the first alternative that matches.
//! A pattern whose alternatives can match different lengths at the same place may thus show a different part of a line.

use anyhow::{Result, anyhow, bail};

/// `pattern` in the syntax of the `regex` crate:
/// an extended regular expression when `extended` is true, as `xfuncname` sets it,
/// or else a basic one, as `funcname` sets it, with the GNU additions `\+`, `\?` and `\|`.
pub(super) fn translate(pattern: &[u8], extended: bool) -> Result<String> {
    let mut out = Output::default();
    let mut at = 0;
    // Where a basic expression's `*` is a plain character and its `^` an anchor: at the start and after `\(` or `\|`.
    let mut at_start = true;
    while at < pattern.len() {
        let byte = pattern[at];
        at += 1;
        let was_at_start = std::mem::replace(&mut at_start, false);
        match byte {
            b'\\' => {
                let Some(&escaped) = pattern.get(at) else {
                    bail!("the pattern ends in a backslash");
                };
                at += 1;
                match escaped {
                    b'(' if !extended => {
                        out.open();
                        at_start = true;
                    }
                    b')' if !extended => out.close(),
                    b'|' if !extended => {
                        out.other("|");
                        at_start = true;
                    }
                    b'{' if !extended => {
                        let rest = &pattern[at..];
                        let (close, bounds) = rest
                            .windows(2)
                            .position(|pair| pair == br"\}")
                            .and_then(|close| Some((close, interval(&rest[..close])?)))
                            .ok_or_else(|| anyhow!(r"\{{ opens no interval such as \{{1,2\}}"))?;
                        out.quantifier(&bounds)?;
                        at += close + 2;
                    }
                    b'+' | b'?' if !extended => out.quantifier(&(escaped as char).to_string())?,
                    b'w' | b'W' | b's' | b'S' => out.atom(&format!("\\{}", escaped as char)),
                    b'b' | b'B' => out.other(&format!("\\{}", escaped as char)),
                    b'<' => out.other(r"\b{start}"),
                    b'>' => out.other(r"\b{end}"),
                    b'`' => out.other(r"\A"),
                    b'\'' => out.other(r"\z"),
                    b'1'..=b'9' => bail!(
                        "back-references such as \\{} are not supported",
                        escaped as char
                    ),
                    _ => out.atom(&literal(escaped)),
                }
            }
            b'[' => {
                let mut bracket = String::new();
                at = push_bracket(&mut bracket, pattern, at)?;
                out.atom(&bracket);
            }
            b'.' => out.atom("."),
            b'*' if extended || !was_at_start => out.quantifier("*")?,
            b'^' if extended || was_at_start => {
                out.other("^");
                at_start = !extended;
            }
            b'$' if extended || ends_basic_branch(&pattern[at..]) => out.other("$"),
            b'(' if extended => {
                out.open();
                at_start = true;
            }
            // As the GNU C library reads it, a `)` that closes no group is a plain character.
            b')' if extended && out.groups.is_empty() => out.atom(&literal(byte)),
            b')' if extended => out.close(),
            b'|' if extended => {
                out.other("|");
                at_start = true;
            }
            b'+' | b'?' if extended => out.quantifier(&(byte as char).to_string())?,
            b'{' if extended => {
                let rest = &pattern[at..];
                let (close, bounds) = rest
                    .iter()
                    .position(|&byte| byte == b'}')
                    .and_then(|close| Some((close, interval(&rest[..close])?)))
                    .ok_or_else(|| anyhow!("{{ opens no interval such as {{1,2}}"))?;
                out.quantifier(&bounds)?;
                at += close + 1;
            }
            _ => out.atom(&literal(byte)),
        }
    }
    Ok(out.text)
}

/// The rewritten pattern as it grows, with what a quantifier after it applies to.
#[derive(Default)]
struct Output {
    text: String,
    /// Where the last atom or group starts in `text`, if a quantifier may follow it.
    last_atom: Option<usize>,
    /// Whether that atom already has a quantifier.
    quantified: bool,
    /// Where each open group starts in `text`.
    groups: Vec<usize>,
}

impl Output {
    fn atom(&mut self, text: &str) {
        self.last_atom = Some(self.text.len());
        self.quantified = false;
        self.text.push_str(text);
    }

    /// Adds a quantifier such as `*` or `{2,}`.
    /// POSIX reads a second quantifier, as in `a+?`, as applying to the first one's result,
    /// which the `regex` crate needs in a group, since it reads `+?` as a lazy `+`.
    /// A quantifier with nothing before it is refused, as git refuses it,
    /// so that `(?i)` cannot pass as one of the `regex` crate's flags.
    fn quantifier(&mut self, text: &str) -> Result<()> {
        let Some(start) = self.last_atom else {
            bail!("{text} follows nothing it could repeat");
        };
        if self.quantified {
            self.text.insert_str(start, "(?:");
            self.text.push(')');
        }
        self.quantified = true;
        self.text.push_str(text);
        Ok(())
    }

    fn open(&mut self) {
        self.groups.push(self.text.len());
        self.other("(");
    }

    fn close(&mut self) {
        self.text.push(')');
        self.last_atom = self.groups.pop();
        self.quantified = false;
    }

    /// Adds an anchor, `|` or anything else that no quantifier may follow.
    fn other(&mut self, text: &str) {
        self.last_atom = None;
        self.text.push_str(text);
    }
}

/// Whether a basic expression's `$` before `rest` is an anchor: at the end, or before `\)` or `\|`.
fn ends_basic_branch(rest: &[u8]) -> bool {
    rest.is_empty() || rest.starts_with(br"\)") || rest.starts_with(br"\|")
}

/// The interval whose bounds are `inside` its braces, `m`, `m,`, `m,n` or `,n`, in the `regex` crate's syntax.
/// The GNU C library reads a missing lower bound as 0.
fn interval(inside: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(inside).ok()?;
    let (low, high) = match text.split_once(',') {
        Some((low, high)) => (low, Some(high)),
        None => (text, None),
    };
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(low) || !high.is_none_or(digits) || (low.is_empty() && high.is_none()) {
        return None;
    }
    let low = if low.is_empty() { "0" } else { low };
    Some(match high {
        Some(high) => format!("{{{low},{high}}}"),
        None => format!("{{{low}}}"),
    })
}

/// `byte` as a character that matches only itself.
fn literal(byte: u8) -> String {
    if byte.is_ascii_alphanumeric() || byte == b' ' {
        (byte as char).to_string()
    } else {
        format!(r"\x{byte:02X}")
    }
}

/// Adds the bracket expression that starts in `pattern` at `at`, after its `[`, and returns where it ends.
/// A backslash in it is a plain character, as POSIX has it.
fn push_bracket(out: &mut String, pattern: &[u8], mut at: usize) -> Result<usize> {
    let unclosed = || anyhow!("a bracket expression has no closing ]");
    out.push('[');
    if pattern.get(at) == Some(&b'^') {
        out.push('^');
        at += 1;
    }
    let mut first = true;
    loop {
        let byte = *pattern.get(at).ok_or_else(unclosed)?;
        if byte == b']' && !first {
            out.push(']');
            return Ok(at + 1);
        }
        first = false;
        if byte == b'[' && matches!(pattern.get(at + 1), Some(b':' | b'.' | b'=')) {
            let kind = pattern[at + 1];
            let inside = at + 2;
            let close = pattern[inside..]
                .windows(2)
                .position(|pair| pair == [kind, b']'])
                .ok_or_else(unclosed)?;
            let name = &pattern[inside..inside + close];
            at = inside + close + 2;
            if kind == b':' {
                if !CLASSES.contains(&name) {
                    bail!(
                        "[:{}:] is not a character class",
                        String::from_utf8_lossy(name)
                    );
                }
                out.push_str(&format!("[:{}:]", String::from_utf8_lossy(name)));
                if pattern.get(at) == Some(&b'-') && pattern.get(at + 1) != Some(&b']') {
                    bail!("a range cannot start at a character class");
                }
            } else if let [character] = name {
                out.push_str(&literal(*character));
            } else {
                bail!(
                    "collating elements such as [.{}.] are not supported",
                    String::from_utf8_lossy(name)
                );
            }
            continue;
        }
        at += 1;
        out.push_str(&literal(byte));
        if pattern.get(at) == Some(&b'-') && pattern.get(at + 1).is_some_and(|&next| next != b']') {
            out.push('-');
            out.push_str(&literal(pattern[at + 1]));
            at += 2;
        }
    }
}

/// The character classes POSIX names, such as `[:alpha:]`.
const CLASSES: [&[u8]; 12] = [
    b"alnum", b"alpha", b"blank", b"cntrl", b"digit", b"graph", b"lower", b"print", b"punct",
    b"space", b"upper", b"xdigit",
];

#[cfg(test)]
mod tests {
    use super::translate;

    fn matches(pattern: &str, extended: bool, text: &str) -> Option<String> {
        let regex =
            regex::bytes::RegexBuilder::new(&translate(pattern.as_bytes(), extended).unwrap())
                .unicode(false)
                .build()
                .unwrap();
        regex
            .find(text.as_bytes())
            .map(|found| String::from_utf8_lossy(found.as_bytes()).into_owned())
    }

    #[test]
    fn reads_an_extended_expression() {
        assert_eq!(
            matches(r"^(fn|sub) +[a-z]+", true, "sub  walk(").as_deref(),
            Some("sub  walk")
        );
        assert_eq!(matches(r"a{2,}", true, "caaab").as_deref(), Some("aaa"));
        assert_eq!(matches(r"b{,2}\)", true, "abb)").as_deref(), Some("bb)"));
        assert_eq!(matches(r"(a|b)) ", true, "ab) ").as_deref(), Some("b) "));
        assert_eq!(matches(r"\.\*", true, "a.*b").as_deref(), Some(".*"));
        assert_eq!(
            matches(r"\<end\>", true, "the end.").as_deref(),
            Some("end")
        );
        assert_eq!(matches(r"\<end\>", true, "ends"), None);
    }

    #[test]
    fn keeps_a_second_quantifier_greedy_as_posix_does() {
        assert_eq!(
            matches(r"^fn [a-z]+?", true, "fn abc").as_deref(),
            Some("fn abc")
        );
        assert_eq!(matches(r"(ab)+?c", true, "ababc").as_deref(), Some("ababc"));
        assert_eq!(matches(r"[0-9]{2}?x", true, "123x").as_deref(), Some("23x"));
        assert_eq!(matches(r"a**", true, "aaa").as_deref(), Some("aaa"));
        assert_eq!(matches(r"a\+\?", false, "aaa").as_deref(), Some("aaa"));
    }

    #[test]
    fn reads_a_basic_expression() {
        assert_eq!(
            matches(r"^\(fn\|sub\) \+(", false, "fn  (").as_deref(),
            Some("fn  (")
        );
        assert_eq!(matches(r"a\{2\}+?", false, "aa+?").as_deref(), Some("aa+?"));
        assert_eq!(
            matches(r"a\{1,\}b", false, "caaab").as_deref(),
            Some("aaab")
        );
        assert_eq!(matches(r"b\{,2\})", false, "abb)").as_deref(), Some("bb)"));
        assert_eq!(matches(r"*x", false, "a*x").as_deref(), Some("*x"));
        assert_eq!(matches(r"a^b$c", false, "a^b$c").as_deref(), Some("a^b$c"));
        assert_eq!(matches(r"\(^a\)", false, "ab").as_deref(), Some("a"));
    }

    #[test]
    fn reads_bracket_expressions_as_posix_does() {
        assert_eq!(matches(r"[]a]+", true, "x]a]y").as_deref(), Some("]a]"));
        assert_eq!(matches(r"[^]a]+", true, "]]bc").as_deref(), Some("bc"));
        assert_eq!(matches(r"[\n]+", true, r"x\nn").as_deref(), Some(r"\nn"));
        assert_eq!(matches(r"[a-c-]+", true, "xa-cbz").as_deref(), Some("a-cb"));
        assert_eq!(
            matches(r"[[:digit:]&~]+", true, "x1&~2y").as_deref(),
            Some("1&~2")
        );
        assert_eq!(matches(r"[[.-.]]", true, "a-b").as_deref(), Some("-"));
    }

    #[test]
    fn refuses_what_it_cannot_rewrite() {
        for pattern in [
            r"(a)\1",
            "[a",
            "[[:word:]]",
            r"a\",
            "[[.ch.]]",
            "x{y",
            "a{",
            "(?i)abc",
            "^*a",
            "m|*x",
            "[[:alpha:]-z]",
        ] {
            assert!(translate(pattern.as_bytes(), true).is_err(), "{pattern:?}");
        }
        for pattern in [r"a\{1", r"a\{x\}", r"\{1\}a"] {
            assert!(translate(pattern.as_bytes(), false).is_err(), "{pattern:?}");
        }
    }
}
