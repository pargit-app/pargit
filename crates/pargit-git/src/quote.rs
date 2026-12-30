//! Paths as git writes them in a patch's headers.
//!
//! A path with a control character, a `"` or a `\` goes between double quotes with C escapes,
//! and so does one with a byte from 0x80 up, unless `core.quotePath` is false.

use anyhow::{Context as _, Result};
use gix::bstr::ByteSlice as _;

/// Whether to quote the bytes from 0x80 up, as `core.quotePath` asks; git quotes them by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QuotePath(pub(crate) bool);

impl QuotePath {
    pub(crate) fn of(repo: &gix::Repository) -> Result<Self> {
        let quote = repo
            .config_snapshot()
            .try_boolean("core.quotePath")
            .context("reading core.quotePath")?;
        Ok(Self(quote.unwrap_or(true)))
    }

    /// `prefix` and `path` as git writes them, quoted together when either needs it.
    pub(crate) fn path(self, prefix: &str, path: &[u8]) -> String {
        let mut whole = prefix.as_bytes().to_vec();
        whole.extend_from_slice(path);
        // Git writes such a path's raw bytes when `core.quotePath` is false,
        // which a patch, being a `String`, cannot hold; `git apply` reads the octal escapes the same.
        let quote = Self(self.0 || whole.to_str().is_err());
        if !whole.iter().any(|&byte| quote.needs_quotes(byte)) {
            return whole.to_str_lossy().into_owned();
        }
        let mut quoted = vec![b'"'];
        for &byte in &whole {
            let escape = match byte {
                0x07 => Some(b'a'),
                0x08 => Some(b'b'),
                b'\t' => Some(b't'),
                b'\n' => Some(b'n'),
                0x0b => Some(b'v'),
                0x0c => Some(b'f'),
                b'\r' => Some(b'r'),
                b'"' | b'\\' => Some(byte),
                _ => None,
            };
            match escape {
                Some(letter) => quoted.extend_from_slice(&[b'\\', letter]),
                None if quote.needs_quotes(byte) => {
                    quoted.extend_from_slice(format!("\\{byte:03o}").as_bytes());
                }
                None => quoted.push(byte),
            }
        }
        quoted.push(b'"');
        quoted.to_str_lossy().into_owned()
    }

    fn needs_quotes(self, byte: u8) -> bool {
        byte < 0x20 || matches!(byte, b'"' | b'\\' | 0x7f) || (byte >= 0x80 && self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::QuotePath;

    #[test]
    fn leaves_a_plain_path_as_it_is() {
        assert_eq!(
            QuotePath(true).path("a/", b"src/my lib.rs"),
            "a/src/my lib.rs"
        );
        assert_eq!(QuotePath(true).path("", b"a/b"), "a/b");
    }

    #[test]
    fn quotes_the_whole_name_with_c_escapes() {
        let quote = QuotePath(true);
        assert_eq!(quote.path("a/", b"tab\there"), r#""a/tab\there""#);
        assert_eq!(quote.path("b/", b"say \"hi\""), r#""b/say \"hi\"""#);
        assert_eq!(quote.path("", b"back\\slash"), r#""back\\slash""#);
        assert_eq!(quote.path("", b"\x07\x08\n\x0b\x0c\r"), r#""\a\b\n\v\f\r""#);
        assert_eq!(quote.path("", b"\x01 \x1f \x7f"), r#""\001 \037 \177""#);
    }

    #[test]
    fn quotes_bytes_from_0x80_up_unless_told_not_to() {
        assert_eq!(
            QuotePath(true).path("a/", "café".as_bytes()),
            r#""a/caf\303\251""#
        );
        assert_eq!(QuotePath(true).path("", b"\xff"), r#""\377""#);
        assert_eq!(QuotePath(false).path("a/", "café".as_bytes()), "a/café");
        assert_eq!(
            QuotePath(false).path("a/", b"\xe9t\xe9"),
            r#""a/\351t\351""#,
            "a path that is not UTF-8"
        );
        assert_eq!(
            QuotePath(false).path("a/", "café\t".as_bytes()),
            r#""a/café\t""#
        );
    }
}
