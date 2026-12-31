//! The patterns of git's built-in diff drivers.
//! They are Pargit's own, written in a clean room from `drivers.md` alone, without git's source (ADR 0010).

use super::Pattern::{self, Name, Part, Skip};

/// A diff driver git builds in.
pub(super) struct Builtin {
    pub(super) name: &'static str,
    /// Whether its patterns match letters of either case.
    pub(super) ignore_case: bool,
    pub(super) patterns: &'static [Pattern],
}

/// A word, as the csharp section of `drivers.md` defines it.
macro_rules! csharp_word {
    () => {
        r"(?:[A-Za-z0-9@_.\[\]](?:<[A-Za-z0-9@_,\[\] \t<>]+>)?)+"
    };
}

/// Two or more words, as the csharp section of `drivers.md` defines them.
macro_rules! csharp_words {
    () => {
        concat!(csharp_word!(), r"(?:[ \t]+", csharp_word!(), ")+")
    };
}

/// The drivers, sorted by name for the lookup.
pub(super) const BUILTINS: &[Builtin] = &[
    Builtin {
        name: "ada",
        ignore_case: true,
        patterns: &[
            Skip(r"(?:^|[ \t])(?:renames|is[ \t]+(?:new|separate))(?:[ \t]|$)"),
            Skip(r"^[ \t]*with[ \t]"),
            Name(r"^[ \t]*(?:procedure|function|package|protected|task)[ \t]"),
        ],
    },
    Builtin {
        name: "bash",
        ignore_case: false,
        patterns: &[Name(
            r"^[ \t]*(?:[A-Za-z_][A-Za-z0-9_]*[ \t]*\([ \t]*\)|function[ \t]+[A-Za-z_][A-Za-z0-9_]*(?:[ \t]*\([ \t]*\)|[ \t]))",
        )],
    },
    Builtin {
        name: "bibtex",
        ignore_case: false,
        patterns: &[Part(r#"@[A-Za-z]+[ \t]*\{?[ \t]*[^ \t"@',\\#}{~%]*"#)],
    },
    Builtin {
        name: "cpp",
        ignore_case: false,
        patterns: &[
            Skip(r"^[ \t]*[A-Za-z_][A-Za-z0-9_]*:\s*(?:$|//|/\*)"),
            Name(r"^(?:[A-Za-z_]|::\s*[A-Za-z_])"),
        ],
    },
    Builtin {
        name: "csharp",
        ignore_case: false,
        patterns: &[
            Skip(
                r"(?:^|[ \t])(?:do|while|for|foreach|if|else|new|default|return|switch|case|throw|catch|using|lock|fixed)(?:[ \t(]|$)",
            ),
            Name(concat!(r"^[ \t]*", csharp_words!(), r"[ \t]*\([^;]*$")),
            Name(concat!(r"^[ \t]*", csharp_words!(), r"[^;=:,()]*$")),
            Name(
                r"^[ \t]*(?:(?:static|public|internal|private|protected|new|unsafe|sealed|abstract|partial)[ \t]+)*(?:class|enum|interface|struct|record)[ \t]",
            ),
            Name(r"^[ \t]*namespace[ \t]"),
        ],
    },
    Builtin {
        name: "css",
        ignore_case: true,
        patterns: &[Skip(r"[:;]\s*$"), Name(r"^[:\[@.#]?[A-Za-z0-9_]")],
    },
    Builtin {
        name: "dts",
        ignore_case: false,
        patterns: &[
            Skip(";"),
            Skip("="),
            Name(r"^[ \t]*(?:/[ \t]*\{|&?[A-Za-z_])"),
        ],
    },
    Builtin {
        name: "elixir",
        ignore_case: false,
        patterns: &[Name(
            r"^[ \t]*(?:test|def(?:p|macro|module|impl|protocol)?)[ \t]",
        )],
    },
    Builtin {
        name: "fortran",
        ignore_case: true,
        patterns: &[
            Skip(r"^(?:[C*]|[ \t]*!)"),
            Skip(r"^[ \t]*MODULE[ \t]+PROCEDURE[ \t]"),
            Name(
                r#"^[ \t]*(?:END[ \t]+)?(?:PROGRAM|MODULE|BLOCK[ \t]+DATA|(?:[^!'" \t]+[ \t]+)*(?:SUBROUTINE|FUNCTION))[ \t]+[A-Za-z]"#,
            ),
        ],
    },
    Builtin {
        name: "fountain",
        ignore_case: true,
        patterns: &[Name(
            r"^(?:\.[^.]|(?:INT|EXT|EST|INT/EXT|INT\./EXT|I/E)[. ])",
        )],
    },
    Builtin {
        name: "golang",
        ignore_case: false,
        patterns: &[
            Name(r"^[ \t]*func"),
            Part(r"^[ \t]*(type[ \t].*(?:struct|interface)(?:[ \t]*\{)?)"),
        ],
    },
    Builtin {
        name: "html",
        ignore_case: false,
        patterns: &[Name(r"^[ \t]*<[hH][1-6](?:[ \t].*)?>")],
    },
    Builtin {
        name: "ini",
        ignore_case: false,
        patterns: &[Part(r"^[ \t]*\[[^\]]+\]")],
    },
    Builtin {
        name: "java",
        ignore_case: false,
        patterns: &[
            Skip(r"^[ \t]*(?:catch|do|for|if|instanceof|new|return|switch|throw|while)"),
            Name(r"^[ \t]*(?:[a-z-]+[ \t]+)*(?:class|enum|interface|record)[ \t]"),
            Name(
                r"^[ \t]*(?:[A-Za-z_<>&][A-Za-z0-9_\[\]?&<>.,]*[ \t]+)+[A-Za-z_][A-Za-z0-9_]*[ \t]*\([^;]*$",
            ),
        ],
    },
    Builtin {
        name: "kotlin",
        ignore_case: false,
        patterns: &[Name(
            r"^[ \t]*(?:[a-z]+[ \t]+)*(?:fun|class|interface)[ \t]",
        )],
    },
    Builtin {
        name: "markdown",
        ignore_case: false,
        patterns: &[Part(r"^ {0,3}#{1,6}[ \t].*")],
    },
    Builtin {
        name: "matlab",
        ignore_case: false,
        patterns: &[
            Part(r"^\s*((?:classdef|function)\s.*)"),
            Part(r"^(?:%%%?|##)\s.*"),
        ],
    },
    Builtin {
        name: "objc",
        ignore_case: false,
        patterns: &[
            Skip(r"^[ \t]*(?:do|for|if|else|return|switch|while)"),
            Name(r"^[ \t]*[-+][ \t]*\([ \t]*[A-Za-z_][A-Za-z0-9_* \t]*\)[ \t]*[A-Za-z_]"),
            Name(r"^[ \t]*(?:[A-Za-z_][A-Za-z0-9_]*[ \t]+)+[A-Za-z_][A-Za-z0-9_]*[ \t]*\([^;]*$"),
            Name(r"^@(?:implementation|interface|protocol)[ \t]"),
        ],
    },
    Builtin {
        name: "pascal",
        ignore_case: false,
        patterns: &[
            Name(
                r"^(?:(?:class[ \t]+)?(?:procedure|function)|constructor|destructor|interface|implementation|initialization|finalization)",
            ),
            Part(r"^.*=[ \t]*(?:class|record).*"),
        ],
    },
    Builtin {
        name: "perl",
        ignore_case: false,
        patterns: &[
            Part(r"^package .*"),
            // The prototype is the group, so a sub without one is shown whole.
            Part(
                r"^sub [A-Za-z0-9_':]+[ \t]*(?:(\([^)]*\))[ \t]*)?(?::[^;#]*)?(?:\{[ \t]*)?(?:#.*)?$",
            ),
            Part(r"^(BEGIN|END|INIT|CHECK|UNITCHECK|AUTOLOAD|DESTROY)[ \t]*(?:\{[ \t]*)?(?:#.*)?$"),
            Part(r"^=head[0-9] .*"),
        ],
    },
    Builtin {
        name: "php",
        ignore_case: false,
        patterns: &[
            Name(r"^[ \t]*(?:(?:public|protected|private|static|abstract|final)[ \t]+)*function"),
            Name(r"^[ \t]*(?:(?:(?:final|abstract)[ \t]+)?class|enum|interface|trait)"),
        ],
    },
    Builtin {
        name: "python",
        ignore_case: false,
        patterns: &[Name(r"^[ \t]*(?:class|(?:async[ \t]+)?def)[ \t]")],
    },
    Builtin {
        name: "r",
        ignore_case: false,
        patterns: &[Name(
            r"^[ \t]*[A-z][A-Za-z0-9_.]*[ \t]*(?:<-|=)[ \t]*function",
        )],
    },
    Builtin {
        name: "ruby",
        ignore_case: false,
        patterns: &[Name(r"^[ \t]*(?:class|module|def)[ \t]")],
    },
    Builtin {
        name: "rust",
        ignore_case: false,
        patterns: &[Name(
            r#"^[ \t]*(?:pub(?:\([^)\\]+\))?[ \t]+)?(?:(?:async|const|unsafe|extern[ \t]+"[^"]+")[ \t]+)?(?:struct|enum|union|mod|trait|fn|impl|macro_rules!)[< \t][^;]*$"#,
        )],
    },
    Builtin {
        name: "scheme",
        ignore_case: false,
        patterns: &[
            Name(r"^\("),
            Name(
                r"^[ \t]*\((?:(?:define|def(?:struct|syntax|class|method|rules|record|proto|alias)?)[-*/ \t]|(?:library|module|struct|class)[*+ \t])",
            ),
            Name(r"^ {1,2}\((?i:def)"),
        ],
    },
    Builtin {
        name: "swift",
        ignore_case: false,
        patterns: &[Name(
            r"^[ \t]*(?:@[A-Za-z_][A-Za-z0-9_]*(?:\([^()]*\))?[ \t]+)*(?:[a-z]+[ \t]+)*(?:func|init|deinit|subscript|class|struct|enum|protocol|extension|actor)[ \t(?!<]",
        )],
    },
    Builtin {
        name: "tex",
        ignore_case: false,
        patterns: &[Name(r"^\\(?:(?:sub)*section|chapter|part)\*?\{")],
    },
];
