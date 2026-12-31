//! Names checked against those git 2.56.1 writes,
//! for the drivers and quirks that older versions of git, which the parity tests may run with, do not have.

use super::builtin::BUILTINS;
use super::{FunctionPatterns, FunctionRule};

fn name(driver: &str, line: &str) -> Option<String> {
    let patterns = FunctionPatterns::builtin(driver.into()).unwrap();
    FunctionRule::Patterns(patterns).name(line.as_bytes())
}

fn check(driver: &str, cases: &[(&str, Option<&str>)]) {
    for (line, expected) in cases {
        assert_eq!(
            name(driver, line).as_deref(),
            *expected,
            "{driver}: {line:?}"
        );
    }
}

#[test]
fn builds_in_each_driver_once_and_sorted() {
    for pair in BUILTINS.windows(2) {
        assert!(
            pair[0].name < pair[1].name,
            "{} before {}",
            pair[0].name,
            pair[1].name
        );
    }
    for builtin in BUILTINS {
        assert!(FunctionPatterns::builtin(builtin.name.into()).is_some());
    }
    assert!(FunctionPatterns::builtin("default".into()).is_none());
}

#[test]
fn names_rust_items_without_their_indentation() {
    check(
        "rust",
        &[
            (
                "    pub(crate) fn walk(&self) {\n",
                Some("pub(crate) fn walk(&self) {"),
            ),
            (
                "impl<T> Drop for Guard<T> {\r\n",
                Some("impl<T> Drop for Guard<T> {"),
            ),
            (
                "\tunsafe impl Send for Handle {}",
                Some("unsafe impl Send for Handle {}"),
            ),
            (
                "pub extern \"C\" fn entry() {",
                Some("pub extern \"C\" fn entry() {"),
            ),
            ("macro_rules! check {", Some("macro_rules! check {")),
            ("mod tests;", None),
            ("struct Unit;", None),
            ("implement() {", None),
            ("fn", None),
            ("    ", None),
            ("fn declared(&self) -> u32;", None),
            ("let fnord = 1;", None),
            ("pub const unsafe fn two_qualifiers() {", None),
            ("pub() fn empty_visibility() {", None),
            ("extern fn no_abi() {", None),
        ],
    );
}

#[test]
fn cuts_the_name_to_eighty_bytes_and_drops_trailing_whitespace() {
    let line = format!("fn {}() {{", "long_name_".repeat(10));
    assert_eq!(name("rust", &line).unwrap(), line[..80]);
    // Git's whitespace leaves out the form feed.
    assert_eq!(
        name("rust", "fn f() { \t\u{c}\n").as_deref(),
        Some("fn f() { \t\u{c}")
    );
}

#[test]
fn names_shell_functions_with_or_without_the_function_keyword() {
    check(
        "bash",
        &[
            ("walk() {", Some("walk() {")),
            ("  walk_more ( ) {", Some("walk_more ( ) {")),
            ("function named {", Some("function named {")),
            ("x () echo hello", Some("x () echo hello")),
            ("function trailing_blank ", Some("function trailing_blank")),
            ("function no_brace", None),
            ("9bad() {", None),
        ],
    );
}

#[test]
fn names_an_ini_section_with_its_indentation_and_without_what_follows() {
    check(
        "ini",
        &[
            ("[core]", Some("[core]")),
            ("\t[tabbed]", Some("\t[tabbed]")),
            ("[section] trailing", Some("[section]")),
            ("[]", None),
            ("key = value", None),
        ],
    );
}

#[test]
fn names_r_functions_starting_with_any_character_in_git_s_range_a_to_z() {
    check(
        "r",
        &[
            ("walk <- function(n) {", Some("walk <- function(n) {")),
            (
                "  size = function(x) x + 1",
                Some("size = function(x) x + 1"),
            ),
            ("_hidden <- function()", Some("_hidden <- function()")),
            ("`x <- function()", Some("`x <- function()")),
            ("`quoted` <- function()", None),
            ("9bad <- function()", None),
        ],
    );
}

#[test]
fn names_scheme_and_lisp_forms() {
    check(
        "scheme",
        &[
            ("(foo bar)", Some("(foo bar)")),
            ("  (define-syntax swap!", Some("(define-syntax swap!")),
            ("  (defun lisp-fn (x)", Some("(defun lisp-fn (x)")),
            (" (DEFMACRO upper)", Some("(DEFMACRO upper)")),
            ("   (defun three-spaces)", None),
            ("  (let ((x 1))", None),
        ],
    );
}

#[test]
fn names_swift_declarations_after_attributes_and_modifiers() {
    check(
        "swift",
        &[
            (
                "@available(iOS 13, *) public func modern() {",
                Some("@available(iOS 13, *) public func modern() {"),
            ),
            (
                "  convenience init?(name: String) {",
                Some("convenience init?(name: String) {"),
            ),
            ("enum Color<T> {", Some("enum Color<T> {")),
            ("initialize()", None),
        ],
    );
}

#[test]
fn shows_the_part_of_the_line_git_shows() {
    // Perl shows a sub's prototype, or the name of a special block.
    check(
        "perl",
        &[
            ("sub walk_proto($$) {", Some("($$)")),
            ("sub walk {", Some("sub walk {")),
            ("DESTROY { # cleanup", Some("DESTROY")),
            ("sub one_line { return 1; }", None),
        ],
    );
    // Go shows a type up to its last `struct` or `interface` and the brace after it.
    check(
        "golang",
        &[(
            "type Pair struct { a, b interface{} }",
            Some("type Pair struct { a, b interface{"),
        )],
    );
    // BibTeX shows an entry up to its key.
    check("bibtex", &[("note = {see @online{x}}", Some("@online{x"))]);
}

#[test]
fn ignores_case_only_for_drivers_git_matches_without_it() {
    check(
        "fortran",
        &[(
            "      INTEGER FUNCTION SIZE(X)",
            Some("INTEGER FUNCTION SIZE(X)"),
        )],
    );
    check("css", &[("H1 {", Some("H1 {"))]);
    check("python", &[("DEF walk():", None)]);
}

#[test]
fn reads_config_patterns_as_git_does() {
    let patterns =
        FunctionPatterns::from_config(b"!^item skipped\n^item (.*)$\n^section", true).unwrap();
    let rule = FunctionRule::Patterns(patterns.into());
    assert_eq!(rule.name(b"item shown\n").as_deref(), Some("shown"));
    assert_eq!(rule.name(b"item skipped\n"), None);
    assert_eq!(rule.name(b"section one\n").as_deref(), Some("section"));

    let basic = FunctionPatterns::from_config(br"^\(proc\|func\)+ (x", false).unwrap();
    let rule = FunctionRule::Patterns(basic.into());
    assert_eq!(rule.name(b"func+ (x y").as_deref(), Some("func"));
    assert_eq!(rule.name(b"func (x y"), None);

    let empty = FunctionPatterns::from_config(b"^marker()", true).unwrap();
    assert_eq!(
        FunctionRule::Patterns(empty.into())
            .name(b"marker")
            .as_deref(),
        Some("")
    );

    assert!(FunctionPatterns::from_config(b"^a\n!^b", true).is_err());
}
