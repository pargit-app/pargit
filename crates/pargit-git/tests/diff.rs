//! A commit's diff, checked against `git diff --full-index` on repositories built by the tests.

mod common;

use common::Fixture;
use pargit_git::{CommitId, DiffOptions, FileChange, FileDiff, Repository};

/// Git's id of the empty tree, which a root commit is compared with.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// Writes `files`, removing those whose text is `None`, and commits them with `message`.
fn commit_files(repo: &Fixture, files: &[(&str, Option<&[u8]>)], message: &str) -> String {
    for (path, text) in files {
        let full = repo.path().join(path);
        match text {
            Some(text) => {
                if let Some(parent) = full.parent() {
                    std::fs::create_dir_all(parent).unwrap();
                }
                std::fs::write(&full, text).unwrap();
            }
            None => std::fs::remove_file(&full).unwrap(),
        }
    }
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "--allow-empty", "-m", message]);
    repo.git(&["rev-parse", "HEAD"])
}

fn diff(repo: &Fixture, commit: &str, options: &DiffOptions) -> Vec<FileDiff> {
    Repository::open(repo.path())
        .unwrap()
        .commit_diff(CommitId::from_hex(commit).unwrap(), options)
        .unwrap()
}

fn patch(files: &[FileDiff]) -> String {
    files.iter().map(|file| file.patch.as_str()).collect()
}

/// `git diff --full-index` from the commit's first parent, or from the empty tree for a root commit.
fn git_patch(repo: &Fixture, commit: &str, flags: &[&str]) -> String {
    let parent = repo.git(&["rev-list", "--parents", "-n", "1", commit]);
    let base = parent.split(' ').nth(1).unwrap_or(EMPTY_TREE).to_owned();
    let mut args = vec!["diff", "--full-index", "--no-color", "--no-ext-diff"];
    args.extend_from_slice(flags);
    args.push(&base);
    args.push(commit);
    repo.git_output(&args)
}

fn numbered_lines(count: usize) -> String {
    (1..=count).map(|n| format!("line {n}\n")).collect()
}

fn with_context(context_lines: u32) -> DiffOptions {
    DiffOptions {
        context_lines,
        ..DiffOptions::default()
    }
}

/// Three changes, two of them close enough to share a hunk at the default context and apart at less.
fn three_changes() -> (Fixture, String) {
    let repo = Fixture::new();
    commit_files(
        &repo,
        &[("a.txt", Some(numbered_lines(40).as_bytes()))],
        "first",
    );
    let changed = numbered_lines(40)
        .replace("line 5\n", "line five\n")
        .replace("line 11\n", "line eleven\nline eleven and a half\n")
        .replace("line 30\n", "");
    let commit = commit_files(&repo, &[("a.txt", Some(changed.as_bytes()))], "second");
    (repo, commit)
}

#[test]
fn writes_the_hunks_git_writes_at_each_context_size() {
    let (repo, commit) = three_changes();
    for context in [0, 1, 2, 3, 10] {
        assert_eq!(
            patch(&diff(&repo, &commit, &with_context(context))),
            git_patch(&repo, &commit, &[&format!("-U{context}")]),
            "with {context} lines of context"
        );
    }
}

#[test]
fn shows_the_entire_file() {
    let (repo, commit) = three_changes();
    let options = DiffOptions {
        entire_file: true,
        ..DiffOptions::default()
    };
    assert_eq!(
        patch(&diff(&repo, &commit, &options)),
        git_patch(&repo, &commit, &["-U1000"])
    );
}

#[test]
fn counts_the_lines_added_and_removed() {
    let (repo, commit) = three_changes();
    let files = diff(&repo, &commit, &DiffOptions::default());
    assert_eq!(files.len(), 1);
    assert_eq!((files[0].lines_added, files[0].lines_removed), (3, 3));
    assert_eq!(files[0].change, FileChange::Modified);
    assert_eq!(files[0].path, "a.txt");
}

#[test]
fn ends_a_name_with_a_space_with_a_tab_as_git_does() {
    let repo = Fixture::new();
    let long = numbered_lines(30);
    commit_files(
        &repo,
        &[
            ("my lib.rs", Some(b"one\n")),
            ("going away.txt", Some(b"gone\n")),
            ("old name.txt", Some(long.as_bytes())),
        ],
        "first",
    );
    let commit = commit_files(
        &repo,
        &[
            ("my lib.rs", Some(b"two\n")),
            ("going away.txt", None),
            ("brand new.txt", Some(b"new\n")),
            ("old name.txt", None),
            (
                "new_name.txt",
                Some(long.replace("line 9\n", "line nine\n").as_bytes()),
            ),
        ],
        "second",
    );
    assert_eq!(
        patch(&diff(&repo, &commit, &DiffOptions::default())),
        git_patch(&repo, &commit, &[])
    );
}

#[test]
fn adds_deletes_and_renames_files_as_git_does() {
    let repo = Fixture::new();
    let long = numbered_lines(30);
    commit_files(
        &repo,
        &[
            ("gone.txt", Some(b"going away\n")),
            ("moved.txt", Some(long.as_bytes())),
            ("edited-and-moved.txt", Some(numbered_lines(20).as_bytes())),
        ],
        "first",
    );
    std::fs::remove_file(repo.path().join("moved.txt")).unwrap();
    std::fs::remove_file(repo.path().join("edited-and-moved.txt")).unwrap();
    let edited = numbered_lines(20).replace("line 7\n", "line seven\n");
    let commit = commit_files(
        &repo,
        &[
            ("gone.txt", None),
            ("new/added.txt", Some(b"brand new\n")),
            ("dir/moved.txt", Some(long.as_bytes())),
            ("dir/edited-and-moved.txt", Some(edited.as_bytes())),
        ],
        "second",
    );

    let files = diff(&repo, &commit, &DiffOptions::default());
    assert_eq!(patch(&files), git_patch(&repo, &commit, &[]));
    let changes: Vec<_> = files
        .iter()
        .map(|file| {
            (
                file.path.as_str(),
                file.previous_path.as_deref(),
                file.change,
            )
        })
        .collect();
    assert_eq!(
        changes,
        [
            (
                "dir/edited-and-moved.txt",
                Some("edited-and-moved.txt"),
                FileChange::Renamed
            ),
            ("dir/moved.txt", Some("moved.txt"), FileChange::Renamed),
            ("gone.txt", None, FileChange::Deleted),
            ("new/added.txt", None, FileChange::Added),
        ]
    );
}

#[test]
fn shows_a_mode_change() {
    let repo = Fixture::new();
    commit_files(&repo, &[("run.sh", Some(b"echo hi\n"))], "first");
    repo.git(&["update-index", "--chmod=+x", "run.sh"]);
    repo.git(&["commit", "-q", "-m", "executable"]);
    let commit = repo.git(&["rev-parse", "HEAD"]);
    assert_eq!(
        patch(&diff(&repo, &commit, &DiffOptions::default())),
        git_patch(&repo, &commit, &[])
    );
}

#[test]
fn names_a_binary_file_without_its_lines() {
    let repo = Fixture::new();
    commit_files(&repo, &[("image.bin", Some(b"\x00\x01\x02 old"))], "first");
    let commit = commit_files(&repo, &[("image.bin", Some(b"\x00\x01\x02 new"))], "second");
    let files = diff(&repo, &commit, &DiffOptions::default());
    assert!(files[0].binary);
    assert_eq!(patch(&files), git_patch(&repo, &commit, &[]));
}

#[test]
fn marks_a_last_line_without_a_newline() {
    let repo = Fixture::new();
    commit_files(
        &repo,
        &[
            ("gains.txt", Some(b"one\ntwo")),
            ("loses.txt", Some(b"one\ntwo\n")),
        ],
        "first",
    );
    let commit = commit_files(
        &repo,
        &[
            ("gains.txt", Some(b"one\ntwo\n")),
            ("loses.txt", Some(b"one\ntwo")),
        ],
        "second",
    );
    assert_eq!(
        patch(&diff(&repo, &commit, &DiffOptions::default())),
        git_patch(&repo, &commit, &[])
    );
}

#[test]
fn ignores_whitespace_as_git_diff_w_does() {
    let repo = Fixture::new();
    let before = "fn main() {\n    let a = 1;\n    let b = 2;\n    call(a, b);\n}\n";
    commit_files(
        &repo,
        &[
            ("code.rs", Some(before.as_bytes())),
            ("spaces.txt", Some(b"a b\n")),
        ],
        "first",
    );
    let after = "fn main() {\n    unsafe {\n        let a = 1;\n        let b = 2;\n        call(a, b);\n    }\n}\n";
    let commit = commit_files(
        &repo,
        &[
            ("code.rs", Some(after.as_bytes())),
            ("spaces.txt", Some(b"a  b\n")),
        ],
        "second",
    );
    let options = DiffOptions {
        ignore_whitespace: true,
        ..DiffOptions::default()
    };
    let files = diff(&repo, &commit, &options);
    assert_eq!(patch(&files), git_patch(&repo, &commit, &["-w"]));
    assert_eq!((files[0].lines_added, files[0].lines_removed), (2, 0));
    assert_eq!(
        files.len(),
        1,
        "a file whose only change is in whitespace is left out"
    );
}

#[test]
fn compares_a_root_commit_with_an_empty_tree() {
    let repo = Fixture::new();
    let commit = commit_files(&repo, &[("first.txt", Some(b"hello\n"))], "root");
    assert_eq!(
        patch(&diff(&repo, &commit, &DiffOptions::default())),
        git_patch(&repo, &commit, &[])
    );
}

#[test]
fn compares_a_merge_with_its_first_parent() {
    let repo = Fixture::new();
    commit_files(&repo, &[("base.txt", Some(b"base\n"))], "base");
    repo.git(&["switch", "-q", "-c", "side"]);
    commit_files(&repo, &[("side.txt", Some(b"side\n"))], "side");
    repo.git(&["switch", "-q", "main"]);
    commit_files(&repo, &[("main.txt", Some(b"main\n"))], "main");
    repo.git(&["merge", "-q", "--no-ff", "-m", "merge", "side"]);
    let merge = repo.git(&["rev-parse", "HEAD"]);
    let files = diff(&repo, &merge, &DiffOptions::default());
    assert_eq!(patch(&files), git_patch(&repo, &merge, &[]));
    assert_eq!(
        files.len(),
        1,
        "only the side branch's file is new to the first parent"
    );
}

#[test]
fn shows_a_submodule_as_the_commit_it_points_at() {
    let repo = Fixture::new();
    let pointed_at = commit_files(&repo, &[("a.txt", Some(b"a\n"))], "first");
    repo.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("160000,{pointed_at},vendor/lib"),
    ]);
    repo.git(&["commit", "-q", "-m", "add a submodule"]);
    let commit = repo.git(&["rev-parse", "HEAD"]);
    assert_eq!(
        patch(&diff(&repo, &commit, &DiffOptions::default())),
        git_patch(&repo, &commit, &[])
    );
}

#[test]
fn names_the_enclosing_function_as_git_does_without_a_diff_driver() {
    let repo = Fixture::new();
    let long_name = format!("fn {}() {{", "a_very_long_function_name_".repeat(4));
    let before = format!(
        "{long_name}\n    one();\n    two();\n    three();\n    four();\n}}\n\nstruct Unchanged;\x0c\n\n  indented_is_skipped();\n    five();\n    six();\n    seven();\n    eight();\n"
    );
    let after = before
        .replace("four();", "four(4);")
        .replace("eight();", "eight(8);");
    commit_files(&repo, &[("code.rs", Some(before.as_bytes()))], "first");
    let commit = commit_files(&repo, &[("code.rs", Some(after.as_bytes()))], "second");
    assert_eq!(
        patch(&diff(&repo, &commit, &with_context(1))),
        git_patch(&repo, &commit, &["-U1"])
    );
}

#[test]
fn names_the_enclosing_rust_item_as_git_does_for_the_rust_diff_driver() {
    let repo = Fixture::new();
    std::fs::write(repo.path().join(".gitattributes"), "*.rs diff=rust\n").unwrap();
    // Each line is followed by a change, so that git names the nearest of them that starts an item;
    // the lines that git skips show which earlier line it names instead.
    let starts = [
        "pub(crate) fn walk(&self) {",
        "    fn indented() {",
        "impl<T> Drop for Guard<T> {",
        "\tunsafe impl Send for Handle {}",
        "pub extern \"C\" fn entry() {",
        "pub(in crate::graph) struct Lane {",
        "async fn fetch() {",
        "const fn size() -> usize {",
        "macro_rules! check {",
        "pub const unsafe fn two_qualifiers() {",
        "extern fn no_abi() {",
        "pub() fn empty_visibility() {",
        "mod tests;",
        "struct Unit;",
        "let fnord = 1;",
        "enum Shape {",
        "pub trait Draw: Sized {",
        "union Bits {",
        "mod tests {",
        "fn with_crlf() {\r",
        "fn form_feed() {\u{c}",
        "fn vertical_tab() {\u{b}",
    ];
    let long = format!("fn {}() {{", "long_name_".repeat(10));
    let mut before = String::new();
    for start in starts.iter().copied().chain([long.as_str()]) {
        before.push_str(start);
        before.push_str("\n    one();\n    two();\n    three();\n}\n");
    }
    let after = before.replace("two();", "two(2);");
    commit_files(&repo, &[("src/lib.rs", Some(before.as_bytes()))], "first");
    let commit = commit_files(&repo, &[("src/lib.rs", Some(after.as_bytes()))], "second");
    assert_eq!(
        patch(&diff(&repo, &commit, &with_context(0))),
        git_patch(&repo, &commit, &["-U0"])
    );
}

/// The installed git's version as major and minor numbers, such as `(2, 49)`.
fn git_version(repo: &Fixture) -> (u32, u32) {
    let version = repo.git(&["--version"]);
    let mut numbers = version
        .trim_start_matches("git version ")
        .split('.')
        .map(|part| part.parse().unwrap_or(0));
    (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0))
}

/// Lines to try with each built-in driver,
/// and the git version whose patterns for it Pargit's match, which later versions keep.
/// The lines include some that start no item, so that git names an earlier line instead.
const DRIVER_LINES: &[(&str, (u32, u32), &[&str])] = &[
    (
        "ada",
        (2, 40),
        &[
            "procedure Walk is",
            "   function Size return Natural is",
            "PACKAGE BODY Graph IS",
            "task type Worker is",
            "procedure Free is new Ada.Unchecked_Deallocation",
            "protected Counter is",
            "function Renamed return T renames Other;",
            "package Sub is separate;",
            "with Ada.Text_IO;",
            "   With Ada.Strings;",
            "procedureX is",
            "procedure",
        ],
    ),
    (
        "bash",
        (2, 50),
        &[
            "walk() {",
            "  walk_more ( ) {",
            "function named {",
            "function named_too() {",
            "function   () {",
            "function no_brace",
            "function trailing_blank ",
            "x () echo hello",
            "9bad() {",
            "if [ -f x ]; then",
        ],
    ),
    (
        "bibtex",
        (2, 40),
        &[
            "@article{key2020,",
            "@Book {knuth, title",
            "  @misc{indented,",
            "note = {see @online{x}}",
            "@@weird",
            "@string{ abbrev = \"x\" }",
            "title = {Title},",
        ],
    ),
    (
        "cpp",
        (2, 40),
        &[
            "int main(int argc, char **argv)",
            "::std::size_t count()",
            "public:",
            ":: spaced()",
            "  private:  // members",
            "label: /* jump */",
            "default:",
            "    indented_call();",
            "class Lane : public Base {",
            "#include <stdio.h>",
            "Foo::Foo() : x(1) {",
            "{",
        ],
    ),
    (
        "csharp",
        (2, 45),
        &[
            "public void Walk(int steps)",
            "    private static async Task<int> CountAsync(string path, CancellationToken token)",
            "public Dictionary<string, List<int>> Map { get; set; }",
            "public int Count",
            "if (x)",
            "public string Name { get",
            "    return Walk(x);",
            "public class Graph<T> : IGraph",
            "new Foo(bar)",
            "internal sealed partial record Point(int X, int Y);",
            "namespace Pargit.Graph",
            "Walk(x)",
            "namespace Pargit.Lanes;",
            "var x = Foo(1);",
            "[Test] public void Runs()",
            "case 1:",
            "foreach (var x in y)",
        ],
    ),
    (
        "css",
        (2, 40),
        &[
            "body {",
            "  color: red;",
            ".nav-item:hover,",
            "a:",
            "#main > p {",
            "  indented {",
            "@media screen and (max-width: 600px) {",
            "-moz-thing {",
            "H1 {",
            ":root {",
            "[data-x] {",
        ],
    ),
    (
        "dts",
        (2, 40),
        &[
            "/ {",
            "/dts-v1/;",
            "&uart0 {",
            "  #address-cells = <1>;",
            "\tcpus {",
            "compatible = \"x\";",
            "node@1000 {",
            "}",
            "/\t{",
        ],
    ),
    (
        "elixir",
        (2, 40),
        &[
            "defmodule Graph do",
            "  def walk(x) do",
            "  define x",
            "  defp helper, do: 1",
            "  defstruct [:a]",
            "  defmacro check(x) do",
            "  defimpl String.Chars, for: Lane do",
            "  defprotocol Size do",
            "describe \"x\" do",
            "  test \"walks\" do",
        ],
    ),
    (
        "fortran",
        (2, 40),
        &[
            "      PROGRAM MAIN",
            "      subroutine walk(n)",
            "      module procedure foo",
            "      INTEGER FUNCTION SIZE(X)",
            "C     COMMENT FUNCTION X",
            "      end subroutine walk",
            "c     lower comment",
            "      MODULE GRAPH",
            "* star comment",
            "      BLOCK DATA INIT",
            "      ! function comment",
            "      pure elemental function f(x)",
            "CHARACTER FUNCTION NAME(X)",
            "      function 1bad",
        ],
    ),
    (
        "fountain",
        (2, 40),
        &[
            "INT. KITCHEN - NIGHT",
            "INTERIOR",
            "EXT. STREET - DAY",
            "..not a heading",
            "int/ext car - moving",
            "John",
            "I/E. CAR",
            "EST. CITY",
            ".FORCED HEADING",
        ],
    ),
    (
        "golang",
        (2, 40),
        &[
            "func main() {",
            "var x = 1",
            "func (g *Graph) Walk(n int) error {",
            "type Alias = int",
            "\tfunc() {",
            "type Graph struct {",
            "type Walker interface {",
            "type X struct{ a int } // trailing",
            "funcs := 1",
            "type Pair struct { a, b interface{} }",
        ],
    ),
    (
        "html",
        (2, 40),
        &[
            "<h1>Title</h1>",
            "<h7>no</h7>",
            "  <H2 class=\"x\">Section</H2>",
            "<header>",
            "<h3>",
            "<h4class>",
            "<p>text</p>",
        ],
    ),
    (
        "ini",
        (2, 50),
        &[
            "[core]",
            "key = value",
            "  [remote \"origin\"]",
            "[]",
            "[section] trailing",
            "\t[tabbed]",
        ],
    ),
    (
        "java",
        (2, 40),
        &[
            "public class Graph {",
            "  public static void main(String[] args) {",
            "  double size() {",
            "  private Map<String, List<Integer>> index(final int x) {",
            "  return walk(x);",
            "  sealed interface Shape permits A, B {",
            "  new Thread(r).start();",
            "  record Point(int x, int y) {",
            "  Graph(int n) {",
            "  enum Color {",
            "  x = foo(1);",
            "  non-sealed class Branch {",
            "  @Override",
            "  int[] values() throws IOException {",
            "  instanceofThing x(",
        ],
    ),
    (
        "kotlin",
        (2, 40),
        &[
            "fun main() {",
            "  val x = 1",
            "  private fun walk(n: Int): Int {",
            "object Singleton {",
            "class Graph(val n: Int) {",
            "funny()",
            "data class Point(val x: Int)",
            "interface Shape {",
            "  suspend inline fun <T> run() {",
        ],
    ),
    (
        "markdown",
        (2, 40),
        &[
            "# Title",
            "text",
            "## Section",
            "    #### four spaces",
            "   ### Indented three",
            "####### seven",
            "#\ttab heading",
            "#hashtag",
        ],
    ),
    (
        "matlab",
        (2, 40),
        &[
            "function y = walk(x)",
            "x = 1;",
            "  function nested()",
            "functional = 2",
            "classdef Graph < handle",
            "  %% indented section",
            "%% Section one",
            "%%no space",
            "%%% Octave section",
            "## Octave hash",
        ],
    ),
    (
        "objc",
        (2, 40),
        &[
            "- (void)walk:(int)steps {",
            "  if (x) {",
            "+ (instancetype) graphWithSize:(NSUInteger)size",
            "  double size(void)",
            "static int helper(int x)",
            "  return foo(x);",
            "@implementation Graph",
            "  [self walk:1];",
            "@interface Graph : NSObject",
            "@end",
            "@protocol Walker <NSObject>",
            "int main(int argc, char *argv[])",
        ],
    ),
    (
        "pascal",
        (2, 40),
        &[
            "procedure Walk(N: Integer);",
            "  procedure Indented;",
            "function Size: Integer;",
            "x := 1;",
            "class procedure Create;",
            "constructor TGraph.Create;",
            "destructor TGraph.Destroy;",
            "interface",
            "implementation",
            "initialization",
            "finalization",
            "  TGraph = class(TObject)",
            "  TPoint = record",
            "functionality",
        ],
    ),
    (
        "perl",
        (2, 40),
        &[
            "package Graph::Lane;",
            "sub walk {",
            "sub declared;",
            "sub walk_proto($$) {",
            "sub one_line { return 1; }",
            "sub with_attr :lvalue {",
            "my $x = 1;",
            "sub proto_attr($) :method {",
            "sub comment # trailing",
            "  sub indented {",
            "BEGIN {",
            "=head1",
            "END",
            "DESTROY { # cleanup",
            "=head1 NAME",
            "=head2 Methods",
        ],
    ),
    (
        "php",
        (2, 40),
        &[
            "function walk($x) {",
            "  return 1;",
            "  public static function create(): self",
            "$x = function() {};",
            "  private function helper()",
            "class Graph extends Base",
            "final class Lane",
            "abstract class Shape",
            "enum Suit: string",
            "interface Walker",
            "trait Sized",
            "classify($x);",
        ],
    ),
    (
        "python",
        (2, 40),
        &[
            "def walk(n):",
            "define = 1",
            "    def nested(self):",
            "classes = []",
            "class Graph(Base):",
            "@decorator",
            "async def fetch():",
            "  async   def spaced():",
        ],
    ),
    (
        "r",
        (2, 51),
        &[
            "walk <- function(n) {",
            "x <- 1",
            "  size = function(x) x + 1",
            "9bad <- function()",
            "my.fun<-function()",
            "_hidden <- function()",
            "`quoted` <- function()",
            "`x <- function()",
            "f <- functional",
        ],
    ),
    (
        "ruby",
        (2, 40),
        &[
            "class Graph < Base",
            "define_method(:x)",
            "  def walk(n)",
            "  classify",
            "module Lanes",
            "  def self.create",
        ],
    ),
    (
        "rust",
        (2, 40),
        &[
            "fn walk() {",
            "pub(a\\b) fn escaped() {",
            "pub(super) fn visible() {",
        ],
    ),
    (
        "scheme",
        (2, 55),
        &[
            "(define (walk n)",
            "x",
            "  (define-syntax swap!",
            "  (let ((x 1))",
            "(library (graph)",
            "   (defun three-spaces)",
            "  (defun lisp-fn (x)",
            "(foo bar)",
            " (DEFMACRO upper)",
            "  (struct point (x y))",
        ],
    ),
    (
        "swift",
        (2, 56),
        &[
            "func walk(n: Int) -> Int {",
            "let x = 1",
            "  public static func create() {",
            "initialize()",
            "@objc func tapped() {",
            "@available(iOS 13, *) public func modern() {",
            "init(size: Int) {",
            "  convenience init?(name: String) {",
            "deinit {",
            "subscript(index: Int) -> Int {",
            "struct Point {",
            "enum Color<T> {",
            "extension Graph: Walkable {",
            "actor Counter {",
            "protocol Shape {",
            "final class Graph<T> {",
        ],
    ),
    (
        "tex",
        (2, 40),
        &[
            "\\section{Introduction}",
            "text",
            "\\subsection*{Details}",
            "\\paragraph{no}",
            "\\subsubsection{Deep}",
            "  \\section{indented}",
            "\\chapter{One}",
            "\\section [opt]{x}",
            "\\part{First}",
        ],
    ),
];

/// Each line of `lines` followed by a line that the next commit changes,
/// so that git names the nearest of them that starts an item.
fn lines_then_changes(lines: &[&str]) -> (String, String) {
    let before: String = lines.iter().map(|line| format!("{line}\n\n")).collect();
    let after = lines
        .iter()
        .map(|line| format!("{line}\nchanged\n"))
        .collect();
    (before, after)
}

#[test]
fn names_items_as_git_does_for_each_built_in_driver() {
    let repo = Fixture::new();
    let version = git_version(&repo);
    let drivers: Vec<_> = DRIVER_LINES
        .iter()
        .filter(|(_, since, _)| version >= *since)
        .collect();
    let attributes: String = drivers
        .iter()
        .map(|(driver, _, _)| format!("{driver}.txt diff={driver}\n"))
        .collect();
    std::fs::write(repo.path().join(".gitattributes"), attributes).unwrap();
    let texts: Vec<_> = drivers
        .iter()
        .map(|(driver, _, lines)| (format!("{driver}.txt"), lines_then_changes(lines)))
        .collect();
    let files = |after: bool| -> Vec<(&str, Option<&[u8]>)> {
        texts
            .iter()
            .map(|(path, (before, changed))| {
                let text = if after { changed } else { before };
                (path.as_str(), Some(text.as_bytes()))
            })
            .collect()
    };
    commit_files(&repo, &files(false), "first");
    let commit = commit_files(&repo, &files(true), "second");
    assert_eq!(
        file_and_hunk_lines(&patch(&diff(&repo, &commit, &with_context(0)))),
        file_and_hunk_lines(&git_patch(&repo, &commit, &["-U0"]))
    );
}

/// The `+++` and `@@` lines of `patch`, which a failed comparison lists one per line.
fn file_and_hunk_lines(patch: &str) -> Vec<&str> {
    patch
        .lines()
        .filter(|line| line.starts_with("+++") || line.starts_with("@@"))
        .collect()
}

#[test]
fn names_items_with_the_patterns_config_sets_as_git_does() {
    let repo = Fixture::new();
    // Each driver below is named once per file; `default` applies to files without a driver git knows.
    std::fs::write(
        repo.path().join(".gitattributes"),
        "mine.txt diff=mine\n\
         basic.txt diff=basic\n\
         overridden.c diff=cpp\n\
         unknown.txt diff=nosuchdriver\n\
         set.txt diff\n\
         empty.txt diff=empty\n\
         configured.txt diff=configured\n\
         renamed.py diff=python\n\
         renamed.rb diff=ruby\n",
    )
    .unwrap();
    for (key, value) in [
        // The first pattern skips what the second would name; the group picks the part shown.
        (
            "diff.mine.xfuncname",
            "!^item skipped\n^item (.*)$\n^section",
        ),
        // The last of funcname and xfuncname wins, here a basic pattern with GNU's \| and a literal ( and +.
        ("diff.basic.xfuncname", "^never"),
        ("diff.basic.funcname", r"^\(proc\|func\)+ \{1,\}(x"),
        ("diff.cpp.xfuncname", "^custom .*"),
        ("diff.default.xfuncname", "^DEFAULT(.*)"),
        // An empty name is shown as none, and still taken over the one above it.
        ("diff.empty.xfuncname", "^marker()\n^named.*"),
        // A driver that config names without patterns gets the default rule, not default's patterns.
        ("diff.configured.binary", "false"),
    ] {
        repo.git(&["config", key, value]);
    }
    let files = [
        (
            "mine.txt",
            "item shown here\nitem skipped\nsection one\nplain\n",
        ),
        (
            "basic.txt",
            "proc+  (x one\nnever\nfunc (x two\nfunc+ (x three\n",
        ),
        (
            "overridden.c",
            "int main(void)\ncustom name\nint other(void)\n",
        ),
        ("unknown.txt", "DEFAULT unknown\nplain\n"),
        ("set.txt", "DEFAULT set\nnamed by the default rule\n"),
        ("plain.txt", "DEFAULT none\nalso plain\n"),
        ("empty.txt", "named first\nmarker\nnot a marker\n"),
        (
            "configured.txt",
            "DEFAULT configured\nnamed by the default rule too\n",
        ),
        ("renamed.py", "def walk():\nclass Graph:\nmodule Lane\n"),
    ];
    let mut first = Vec::new();
    let mut second = Vec::new();
    for (path, lines) in files {
        let lines: Vec<&str> = lines.lines().collect();
        let (before, after) = lines_then_changes(&lines);
        first.push((path, Some(before)));
        // The rename keeps the old path's driver, python, over the new path's, ruby.
        if path == "renamed.py" {
            second.push((path, None));
            second.push(("renamed.rb", Some(after)));
        } else {
            second.push((path, Some(after)));
        }
    }
    commit_files(&repo, &borrowed(&first), "first");
    let commit = commit_files(&repo, &borrowed(&second), "second");
    let flags = ["-U0", "-M"];
    assert_eq!(
        file_and_hunk_lines(&patch(&diff(&repo, &commit, &with_context(0)))),
        file_and_hunk_lines(&git_patch(&repo, &commit, &flags))
    );
}

/// `files` as [`commit_files`] takes them.
fn borrowed<'a>(files: &'a [(&'a str, Option<String>)]) -> Vec<(&'a str, Option<&'a [u8]>)> {
    files
        .iter()
        .map(|(path, text)| (*path, text.as_ref().map(|text| text.as_bytes())))
        .collect()
}

#[test]
fn falls_back_from_a_pattern_config_sets_that_pargit_cannot_read() {
    // Git refuses the first, reads the second with a back-reference, refuses the third,
    // and gives every hunk an empty name with the fourth, which Pargit takes as unset.
    // Pargit then names with the built-in patterns when git has some for the driver, as for cpp,
    // or else with the default rule.
    let lines = "int main(void)\nlabel:\n";
    for (driver, pattern) in [
        ("cpp", "(unclosed"),
        ("backreference", r"^(a)\1"),
        ("negated", "^a\n!^b"),
        ("empty", ""),
    ] {
        let repo = Fixture::new();
        std::fs::write(
            repo.path().join(".gitattributes"),
            format!("*.txt diff={driver}\n"),
        )
        .unwrap();
        repo.git(&["config", &format!("diff.{driver}.xfuncname"), pattern]);
        let (before, after) = lines_then_changes(&lines.lines().collect::<Vec<_>>());
        commit_files(&repo, &[("a.txt", Some(before.as_bytes()))], "first");
        let commit = commit_files(&repo, &[("a.txt", Some(after.as_bytes()))], "second");
        let second_name = if driver == "cpp" {
            "int main(void)"
        } else {
            "label:"
        };
        assert_eq!(
            file_and_hunk_lines(&patch(&diff(&repo, &commit, &with_context(0)))),
            [
                "+++ b/a.txt",
                "@@ -2 +2 @@ int main(void)",
                &format!("@@ -4 +4 @@ {second_name}"),
            ],
            "{driver}"
        );
    }
}

/// Commits the index as it stands, for changes written with `git update-index`.
fn commit_index(repo: &Fixture, message: &str) -> String {
    repo.git(&["commit", "-q", "-m", message]);
    repo.git(&["rev-parse", "HEAD"])
}

/// Puts an entry with `mode` at `path` in the index, pointing at `id`.
fn set_index_entry(repo: &Fixture, mode: &str, id: &str, path: &str) {
    repo.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("{mode},{id},{path}"),
    ]);
}

/// Writes `text` as a blob and returns its id.
fn blob(repo: &Fixture, text: &[u8]) -> String {
    let file = repo.path().join(".git").join("blob");
    std::fs::write(&file, text).unwrap();
    repo.git(&["hash-object", "-w", file.to_str().unwrap()])
}

#[test]
fn quotes_unusual_paths_as_git_does() {
    let repo = Fixture::new();
    // Windows cannot make files with these names, so the entries go straight into the index,
    // past the check that keeps such names out of it.
    repo.git(&["config", "core.protectNTFS", "false"]);
    let names = [
        "tab\there.txt",
        "new\nline.txt",
        "say \"hi\".txt",
        "back\\slash.txt",
        "café.txt",
        "bell\x07 and space.txt",
    ];
    let long = numbered_lines(30);
    for (number, name) in names.iter().enumerate() {
        set_index_entry(
            &repo,
            "100644",
            &blob(&repo, format!("{number}\n").as_bytes()),
            name,
        );
    }
    set_index_entry(
        &repo,
        "100644",
        &blob(&repo, long.as_bytes()),
        "old\tname.txt",
    );
    set_index_entry(&repo, "100644", &blob(&repo, b"\0binary\0"), "binary\t.bin");
    set_index_entry(&repo, "100644", &blob(&repo, b"gone\n"), "gone\t.txt");
    commit_index(&repo, "first");
    for (number, name) in names.iter().enumerate() {
        let text = format!("{number} changed\n");
        set_index_entry(&repo, "100644", &blob(&repo, text.as_bytes()), name);
    }
    repo.git(&["update-index", "--force-remove", "old\tname.txt"]);
    let edited = long.replace("line 9\n", "line nine\n");
    set_index_entry(
        &repo,
        "100644",
        &blob(&repo, edited.as_bytes()),
        "new\"name.txt",
    );
    set_index_entry(
        &repo,
        "100644",
        &blob(&repo, b"\0binary 2\0"),
        "binary\t.bin",
    );
    repo.git(&["update-index", "--force-remove", "gone\t.txt"]);
    set_index_entry(&repo, "100755", &blob(&repo, b"added\n"), "added\t.sh");
    let commit = commit_index(&repo, "second");

    let quoted = patch(&diff(&repo, &commit, &DiffOptions::default()));
    for expected in [
        "rename from \"old\\tname.txt\"\n",
        "Binary files \"a/binary\\t.bin\" and \"b/binary\\t.bin\" differ\n",
        "--- \"a/bell\\a and space.txt\"\t\n",
        "\"b/caf\\303\\251.txt\"",
    ] {
        assert!(quoted.contains(expected), "{expected:?} in {quoted}");
    }
    assert_eq!(quoted, git_patch(&repo, &commit, &[]));
    repo.git(&["config", "core.quotePath", "false"]);
    assert_eq!(
        patch(&diff(&repo, &commit, &DiffOptions::default())),
        git_patch(&repo, &commit, &[]),
        "with core.quotePath false"
    );
    // Git stops on a value it cannot read as true or false, and so does Pargit.
    repo.git(&["config", "core.quotePath", "maybe"]);
    let error = Repository::open(repo.path())
        .unwrap()
        .commit_diff(
            CommitId::from_hex(&commit).unwrap(),
            &DiffOptions::default(),
        )
        .unwrap_err();
    assert!(format!("{error:#}").contains("core.quotePath"), "{error:#}");
}

#[test]
fn shows_a_file_that_becomes_a_symlink_or_a_submodule_as_deleted_and_added() {
    let repo = Fixture::new();
    let pointed_at = commit_files(
        &repo,
        &[
            ("becomes-link", Some(b"target\n")),
            ("becomes-submodule", Some(b"hello\n")),
        ],
        "first",
    );
    let target = {
        std::fs::write(repo.path().join("target-text"), "target").unwrap();
        repo.git(&["hash-object", "-w", "target-text"])
    };
    std::fs::remove_file(repo.path().join("target-text")).unwrap();
    repo.git(&["rm", "-q", "--cached", "becomes-link", "becomes-submodule"]);
    set_index_entry(&repo, "120000", &target, "becomes-link");
    set_index_entry(&repo, "160000", &pointed_at, "becomes-submodule");
    let commit = commit_index(&repo, "change types");

    let files = diff(&repo, &commit, &DiffOptions::default());
    assert_eq!(patch(&files), git_patch(&repo, &commit, &[]));
    let changes: Vec<_> = files
        .iter()
        .map(|file| (file.path.as_str(), file.change))
        .collect();
    assert_eq!(
        changes,
        [
            ("becomes-link", FileChange::Deleted),
            ("becomes-link", FileChange::Added),
            ("becomes-submodule", FileChange::Deleted),
            ("becomes-submodule", FileChange::Added),
        ]
    );
}

#[test]
fn leaves_the_contents_out_of_a_binary_file_that_is_only_renamed_or_made_executable() {
    let repo = Fixture::new();
    commit_files(
        &repo,
        &[
            ("logo.png", Some(b"\x89PNG\x00\x01")),
            ("tool.bin", Some(b"\x7fELF\x00\x02")),
        ],
        "first",
    );
    repo.git(&["mv", "logo.png", "logo-moved.png"]);
    repo.git(&["update-index", "--chmod=+x", "tool.bin"]);
    let commit = commit_index(&repo, "rename and chmod");
    let files = diff(&repo, &commit, &DiffOptions::default());
    assert_eq!(patch(&files), git_patch(&repo, &commit, &[]));
    assert!(files.iter().all(|file| !file.binary));
}

#[test]
fn joins_nearby_changes_under_a_context_too_large_to_double() {
    let (repo, commit) = three_changes();
    let files = diff(&repo, &commit, &with_context(u32::MAX));
    assert_eq!(files[0].patch.matches("\n@@ ").count(), 1);
    assert_eq!(patch(&files), git_patch(&repo, &commit, &["-U1000"]));
}

#[test]
fn converts_files_with_a_textconv_filter_as_git_diff_does() {
    let repo = Fixture::new();
    std::fs::write(repo.path().join(".gitattributes"), "*.up diff=upper\n").unwrap();
    repo.git(&["config", "diff.upper.textconv", "tr a-z A-Z <"]);
    // Text conversion reads the file as the working tree would hold it.
    // The tests' git skips the system configuration, where Git for Windows turns `core.autocrlf` on, but gix reads it.
    repo.git(&["config", "core.autocrlf", "false"]);
    commit_files(&repo, &[("note.up", Some(b"quiet\n"))], "first");
    let commit = commit_files(&repo, &[("note.up", Some(b"louder\n"))], "second");
    let files = diff(&repo, &commit, &DiffOptions::default());
    assert!(files[0].patch.contains("+LOUDER\n"), "{}", files[0].patch);
    assert_eq!(patch(&files), git_patch(&repo, &commit, &[]));
}

#[test]
fn counts_only_the_whitespace_git_counts_when_ignoring_it() {
    let repo = Fixture::new();
    commit_files(
        &repo,
        &[
            ("feed.txt", Some(b"a\nb\n")),
            ("vertical.txt", Some(b"a\nb\n")),
        ],
        "first",
    );
    let commit = commit_files(
        &repo,
        &[
            ("feed.txt", Some(b"a\x0c\nb\n")),
            ("vertical.txt", Some(b"a\x0b\nb\n")),
        ],
        "second",
    );
    let options = DiffOptions {
        ignore_whitespace: true,
        ..DiffOptions::default()
    };
    assert_eq!(
        patch(&diff(&repo, &commit, &options)),
        git_patch(&repo, &commit, &["-w"])
    );
}

/// The tree that `git apply` makes from the first parent of `commit` and `patch`.
fn tree_after_applying(repo: &Fixture, commit: &str, patch: &str) -> String {
    let patch_path = repo.path().join(".git").join("pargit.patch");
    std::fs::write(&patch_path, patch).unwrap();
    repo.git(&["read-tree", &format!("{commit}^")]);
    repo.git(&["apply", "--cached", patch_path.to_str().unwrap()]);
    repo.git(&["write-tree"])
}

/// A block of the kind that repeats through generated code, as in rust-lang/rust's `neon/generated.rs`.
fn generated_block(name: &str, body: &str) -> String {
    format!("#[inline]\n#[doc = \"## Safety\"]\npub unsafe fn {name}() {{\n    {body}\n}}\n\n")
}

#[test]
fn the_patch_rebuilds_the_commit_when_git_applies_it() {
    let repo = Fixture::new();
    let before: String = (0..400)
        .map(|n| generated_block(&format!("v{n}"), "call()"))
        .collect();
    // Blocks removed, changed, added and swapped, so that many lines can pair with many others.
    let mut after = String::new();
    for n in 0..400 {
        match n % 13 {
            0 => {}
            5 => after.push_str(&generated_block(&format!("v{n}"), "call(5)")),
            7 => {
                after.push_str(&generated_block(&format!("v{n}"), "call()"));
                after.push_str(&generated_block(&format!("w{n}"), "call()"));
            }
            11 => {
                after.push_str(&generated_block(&format!("v{}", n + 1), "call()"));
                after.push_str(&generated_block(&format!("v{n}"), "call()"));
            }
            12 => {}
            _ => after.push_str(&generated_block(&format!("v{n}"), "call()")),
        }
    }
    let moved = numbered_lines(40);
    commit_files(
        &repo,
        &[
            ("generated.rs", Some(before.as_bytes())),
            ("old_name.txt", Some(moved.as_bytes())),
            ("deleted.txt", Some(b"gone\n")),
            ("no_newline.txt", Some(b"one\ntwo")),
            ("made executable.sh", Some(b"run\n")),
        ],
        "first",
    );
    // Without this, `git add -A` on Linux would take the mode back from the file on disk.
    repo.git(&["config", "core.fileMode", "false"]);
    repo.git(&["update-index", "--chmod=+x", "made executable.sh"]);
    let commit = commit_files(
        &repo,
        &[
            ("made executable.sh", Some(b"run again\n")),
            ("generated.rs", Some(after.as_bytes())),
            ("old_name.txt", None),
            (
                "new_name.txt",
                Some(moved.replace("line 20\n", "line twenty\n").as_bytes()),
            ),
            ("deleted.txt", None),
            ("added.txt", Some(b"new\n")),
            ("no_newline.txt", Some(b"one\nthree")),
        ],
        "second",
    );
    let tree = repo.git(&["rev-parse", &format!("{commit}^{{tree}}")]);
    for options in [
        DiffOptions::default(),
        with_context(1),
        DiffOptions {
            entire_file: true,
            ..DiffOptions::default()
        },
    ] {
        let patch = patch(&diff(&repo, &commit, &options));
        assert!(patch.contains("new mode 100755"));
        assert_eq!(
            tree_after_applying(&repo, &commit, &patch),
            tree,
            "{options:?}"
        );
    }
}
