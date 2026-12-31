# 0010: Pargit's Own Function-Name Patterns, on the `regex` Crate

- Status: Accepted
- Date: 2026-12-31
- Decided by: the user, 2026-12-30 (Pargit writes its own rules) and 2026-12-31 (the `regex` crate, from three options, and a clean-room rewrite after the review of #59)

## Context

After each hunk's `@@`, git names the nearest line above it that starts a function or another item.
It picks that line with the patterns of the diff driver that the file's `diff` attribute names, such as `*.rs diff=rust`.
Git 2.98.0 builds in 28 drivers, and config can set any driver's patterns with `diff.<driver>.xfuncname` or `funcname`, which are POSIX regular expressions.

Git's built-in patterns are in `userdiff.c`, which is GPL-2.0, and Pargit is MIT OR Apache-2.0 (ADR 0005).
Pargit named items for one driver, `rust`, with a matcher written by hand.
Writing the other 27 the same way would take an estimated 2,000 lines or more,
and config patterns need a regex engine whatever the built-in drivers use.
The `regex` crate already ships in Pargit through GPUI Kit and tree-sitter.

## Decision

1. Pargit has its own patterns for git's built-in drivers, written for the `regex` crate in a clean room,
   and tests compare the names they give with those git writes.
   An agent that had read git's patterns described each driver's behavior in words in `crates/pargit-git/src/function_name/drivers.md`,
   and an agent that never saw git's source wrote the patterns from that file alone, checking them against git's output.
   They follow git's latest release; a change to a driver goes into `drivers.md` first, in the same way.
2. Config patterns are rewritten from POSIX syntax into the `regex` crate's and run on the same engine.
3. Patterns match bytes, as Git for Windows does:
   classes such as `[[:alpha:]]` hold only ASCII.
4. A config pattern that Pargit cannot read counts as unset, so a hunk's name never stops a diff from showing.
   An empty pattern counts as unset too, where git would give every hunk an empty name.

## Consequences

- The 28 drivers fit in about 260 lines, and the `regex` crate adds nothing to the app's size.
- Patterns that show a whole line from its indentation need only `is_match`, so naming hunks costs no more than the hand-written Rust matcher did.
- When git changes a driver, Pargit's pattern must follow.
  The parity test lists the git version since which each driver's patterns are the current ones,
  and compares only the drivers that the installed git has in their current form.
- In a UTF-8 locale, git on Linux also puts letters beyond ASCII in classes such as `[[:alnum:]]`, so its names can differ from Pargit's on such lines.
- Git's POSIX engine takes the longest match where the `regex` crate takes the first alternative that matches,
  so a config pattern whose alternatives match different lengths at one place can show a different part of a line.
- Git refuses to diff with an invalid config pattern, and Pargit shows the diff with the built-in patterns or the default rule instead.

## Alternatives Considered

- **Matchers written by hand for every built-in driver, and the `regex` crate for config.** No regex runs for the built-in drivers, but the gain is too small to measure, at several times the code.
- **Matchers written by hand, and no config patterns.** No dependency added, the same amount of code, and `xfuncname` left unsupported.
- **The git CLI for each file's names.** A process per file, against ADR 0002's in-process reads.
- **Patterns written with git's in view.** The first version of #59 did this, and its patterns came out close to git's GPL-2.0 text.
  The user chose the clean room over keeping them.

## Open Questions

None.
