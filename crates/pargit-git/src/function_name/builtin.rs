//! The patterns of git's built-in diff drivers, written from `drivers.md`.
//! TODO(clean room): write each driver's patterns from `drivers.md` alone.

use super::Pattern::{self, Name, Part, Skip};

/// A diff driver git builds in.
pub(super) struct Builtin {
    pub(super) name: &'static str,
    /// Whether its patterns match letters of either case.
    pub(super) ignore_case: bool,
    pub(super) patterns: &'static [Pattern],
}

/// The drivers, sorted by name for the lookup.
pub(super) const BUILTINS: &[Builtin] = &[
    Builtin {
        name: "ada",
        ignore_case: true,
        patterns: &[],
    },
    Builtin {
        name: "bash",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "bibtex",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "cpp",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "csharp",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "css",
        ignore_case: true,
        patterns: &[],
    },
    Builtin {
        name: "dts",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "elixir",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "fortran",
        ignore_case: true,
        patterns: &[],
    },
    Builtin {
        name: "fountain",
        ignore_case: true,
        patterns: &[],
    },
    Builtin {
        name: "golang",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "html",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "ini",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "java",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "kotlin",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "markdown",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "matlab",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "objc",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "pascal",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "perl",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "php",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "python",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "r",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "ruby",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "rust",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "scheme",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "swift",
        ignore_case: false,
        patterns: &[],
    },
    Builtin {
        name: "tex",
        ignore_case: false,
        patterns: &[],
    },
];
