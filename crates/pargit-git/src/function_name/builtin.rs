//! The patterns of git's built-in diff drivers, as of git 2.98.0, whose `userdiff.c` has the same ones as 2.56.1's.
//!
//! Git's own patterns are GPL-2.0 (`userdiff.c`), so these are Pargit's, written for the `regex` crate.
//! Each pattern names the lines git's names and shows the same part of them;
//! the tests compare its names with those git writes.
//! Where git shows a line from its first character that is not a space or a tab to its end, as most of its patterns do,
//! the pattern here is a [`Name`] without groups; the others are a [`Part`] with git's groups.

use super::Pattern::{self, Name, Part, Skip};

/// A diff driver git builds in.
pub(super) struct Builtin {
    pub(super) name: &'static str,
    /// Whether its patterns match letters of either case, as git's `IPATTERN` drivers do.
    pub(super) ignore_case: bool,
    pub(super) patterns: &'static [Pattern],
}

/// A name in C#: letters, digits and `[]@_.`, each run of them optionally followed by generic parameters.
macro_rules! csharp_word {
    () => {
        r"(?:[\[\]0-9A-Za-z@_.](?:<[\[\]0-9A-Za-z@_, \t<>]+>)?)+"
    };
}

/// Two or more C# names separated by blanks.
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
            Skip(r"(?:^|[ \t])(?:is[ \t]+(?:new|separate)|renames)(?:[ \t]|$)"),
            Skip(r"^[ \t]*with[ \t]"),
            Name(r"^[ \t]*(?:procedure|function|package|protected|task)[ \t]"),
        ],
    },
    Builtin {
        name: "bash",
        ignore_case: false,
        patterns: &[Name(
            r"^[ \t]*(?:function[ \t]+[A-Za-z_]\w*(?:[ \t]*\([ \t]*\)|[ \t])|[A-Za-z_]\w*[ \t]*\([ \t]*\))",
        )],
    },
    Builtin {
        name: "bibtex",
        ignore_case: false,
        patterns: &[Part(r#"(@[A-Za-z]+[ \t]*\{?[ \t]*[^ \t"@',\\#{}~%]*)"#)],
    },
    Builtin {
        name: "cpp",
        ignore_case: false,
        patterns: &[
            // A label, or an access specifier such as `public:`.
            Skip(r"^[ \t]*[A-Za-z_]\w*:[[:space:]]*(?:$|//|/\*)"),
            Name(r"^(?:::[[:space:]]*)?[A-Za-z_]"),
        ],
    },
    Builtin {
        name: "csharp",
        ignore_case: false,
        patterns: &[
            // Keywords that a parenthesis can follow, as it follows a method's name.
            Skip(
                r"(?:^|[ \t])(?:do|while|for|foreach|if|else|new|default|return|switch|case|throw|catch|using|lock|fixed)(?:[ \t(]|$)",
            ),
            // A method or a constructor.
            Name(concat!(r"^[ \t]*", csharp_words!(), r"[ \t]*\([^;]*$")),
            // A property.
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
        patterns: &[
            // A property, which ends in `;`, or a selector's line that goes on in the next.
            Skip(r"[:;][[:space:]]*$"),
            Name(r"^[:\[@.#]?[_a-z0-9]"),
        ],
    },
    Builtin {
        name: "dts",
        ignore_case: false,
        patterns: &[Skip(r"[;=]"), Name(r"^[ \t]*(?:/[ \t]*\{|&?[A-Za-z_])")],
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
            // A comment: a line that starts with `C` or `*`, as fixed form writes it, or with `!`.
            Skip(r"^(?:[c*]|[ \t]*!)"),
            Skip(r"^[ \t]*module[ \t]+procedure[ \t]"),
            Name(
                r#"^[ \t]*(?:end[ \t]+)?(?:program|module|block[ \t]+data|(?:[^!'" \t]+[ \t]+)*(?:subroutine|function))[ \t]+[a-z]"#,
            ),
        ],
    },
    Builtin {
        name: "fountain",
        ignore_case: true,
        patterns: &[Name(r"^(?:\.[^.]|(?:int|ext|est|int\.?/ext|i/e)[. ])")],
    },
    Builtin {
        name: "golang",
        ignore_case: false,
        patterns: &[
            Name(r"^[ \t]*func"),
            // Shown up to the last `struct` or `interface`, and the `{` after it.
            Part(r"^[ \t]*(type[ \t].*(?:struct|interface)(?:[ \t]*\{)?)"),
        ],
    },
    Builtin {
        name: "html",
        ignore_case: false,
        patterns: &[Name(r"^[ \t]*<[Hh][1-6](?:[ \t].*)?>")],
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
            // Statements that look like methods; their words need not end there, so `double` is skipped too.
            Skip(r"^[ \t]*(?:catch|do|for|if|instanceof|new|return|switch|throw|while)"),
            Name(r"^[ \t]*(?:[a-z-]+[ \t]+)*(?:class|enum|interface|record)[ \t]"),
            Name(r"^[ \t]*(?:[A-Za-z_<>&][\[\]?&<>.,\w]*[ \t]+)+[A-Za-z_]\w*[ \t]*\([^;]*$"),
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
            Part(r"^[[:space:]]*((?:classdef|function)[[:space:]].*)"),
            // A code section, which Octave also starts with `%%%` or `##`.
            Part(r"^(?:%%%?|##)[[:space:]].*"),
        ],
    },
    Builtin {
        name: "objc",
        ignore_case: false,
        patterns: &[
            Skip(r"^[ \t]*(?:do|for|if|else|return|switch|while)"),
            Name(r"^[ \t]*[-+][ \t]*\([ \t]*[A-Za-z_][\w* \t]*\)[ \t]*[A-Za-z_]"),
            Name(r"^[ \t]*(?:[A-Za-z_]\w*[ \t]+)+[A-Za-z_]\w*[ \t]*\([^;]*$"),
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
            // Shown with its indentation.
            Part(r"^.*=[ \t]*(?:class|record).*"),
        ],
    },
    Builtin {
        name: "perl",
        ignore_case: false,
        patterns: &[
            Part(r"^package .*"),
            // Git shows only the prototype of a `sub` that has one.
            Part(r"^sub [[:alnum:]_':]+[ \t]*(\([^)]*\)[ \t]*)?(?::[^;#]*)?(?:\{[ \t]*)?(?:#.*)?$"),
            // Shown without the brace or the comment.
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
        // The first character is in git's range `A-z`, which also takes in ``[\]^_` ``.
        patterns: &[Name(
            r"^[ \t]*[\x41-\x7a][\w.]*[ \t]*(?:<-|=)[ \t]*function",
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
        // No `;` after the keyword, which would end a declaration without a body.
        patterns: &[Name(
            r#"^[ \t]*(?:pub(?:\([^\\)]+\))?[ \t]+)?(?:(?:async|const|unsafe|extern[ \t]+"[^"]+")[ \t]+)?(?:struct|enum|union|mod|trait|fn|impl|macro_rules!)[< \t][^;]*$"#,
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
            // A Lisp definition indented by one or two spaces inside another form.
            Name(r"^  ?\([Dd][Ee][Ff]"),
        ],
    },
    Builtin {
        name: "swift",
        ignore_case: false,
        patterns: &[Name(
            r"^[ \t]*(?:@[A-Za-z_]\w*(?:\([^()]*\))?[ \t]+)*(?:[a-z]+[ \t]+)*(?:func|init|deinit|subscript|class|struct|enum|protocol|extension|actor)[ \t(?!<]",
        )],
    },
    Builtin {
        name: "tex",
        ignore_case: false,
        patterns: &[Name(r"^\\(?:(?:sub)*section|chapter|part)\*?\{")],
    },
];
