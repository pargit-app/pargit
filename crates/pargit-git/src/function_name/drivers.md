# What Each Built-In Diff Driver Names

This describes, in words, which lines each of git's built-in diff drivers names after a hunk's `@@`, and which part of the line it shows.
It is the specification that `builtin.rs` implements.
It was written from git 2.98.0's behavior, which is the same as 2.56.1's,
and the patterns in `builtin.rs` were then written from this file alone, without git's source (ADR 0010).

## Terms

- A line is matched without its `\n` or `\r\n`.
- A **blank** is a space or a tab.
- A **space character** is a space, a tab, a newline, a vertical tab, a form feed or a carriage return.
- A **letter** is an ASCII letter, `A` to `Z` or `a` to `z`.
  A **word character** is a letter, a digit or `_`.
  An **identifier** is a letter or `_`, then any number of word characters.
- "Optional blanks" means zero or more blanks; "blanks" means one or more.
- A keyword that "starts" something is matched as a prefix: anything may follow it, letters included, unless the rule says what follows.
- Each driver lists its rules in order.
  The first rule that matches a line decides it:
  - **Skip:** the line starts no item.
  - **Name:** the line starts an item, shown from its first character that is not a blank to its end.
  - **Part:** the line starts an item, shown as the rule says.
- Unless a driver is marked case-insensitive, letters match only in the case written.
- Pargit cuts what is shown to 80 bytes and drops trailing blanks, newlines and carriage returns; the rules below need not.

## ada

Case-insensitive.

1. Skip: a line that contains, at its start or right after a blank,
   `renames`, or `is` followed by blanks and `new` or `separate`,
   and then a blank or the end of the line.
2. Skip: optional blanks, `with`, a blank.
3. Name: optional blanks, one of `procedure`, `function`, `package`, `protected`, `task`, then a blank.

## bash

Name: optional blanks, then either

- an identifier, optional blanks, `(`, optional blanks, `)`;
- or `function`, blanks, an identifier, then either optional blanks, `(`, optional blanks, `)`, or a blank.

Anything may follow.

## bibtex

Part: the first `@` in the line that is followed by a letter, anywhere in the line.
Shown: from that `@`, all the letters after it, any blanks, at most one `{`, any blanks,
then the longest run of characters that are none of:
a blank, `"`, `@`, `'`, `,`, `\`, `#`, `}`, `{`, `~`, `%`.
The rest of the line is not shown.

## cpp

1. Skip: optional blanks, an identifier, `:`, any number of space characters, then the end of the line, `//` or `/*`.
   This skips labels and access specifiers such as `public:`.
2. Name: a line that starts, without indentation, with a letter or `_`,
   or with `::`, any number of space characters, then a letter or `_`.

## csharp

A **unit** is one character out of letters, digits, `@`, `_`, `.`, `[` and `]`,
optionally followed by generic parameters: `<`, one or more characters out of letters, digits, `@`, `_`, `,`, `[`, `]`, blanks, `<` and `>`, then `>`.
A **word** is one or more units.
**Two or more words** means a word, then one or more times blanks and a word.

1. Skip: a line that contains a keyword at its start or right after a blank,
   the keyword being one of `do`, `while`, `for`, `foreach`, `if`, `else`, `new`, `default`, `return`, `switch`, `case`, `throw`, `catch`, `using`, `lock`, `fixed`,
   followed by a blank, `(`, or the end of the line.
2. Name (a method or a constructor): optional blanks, two or more words, optional blanks, `(`, then no `;` up to the end of the line.
3. Name (a property): optional blanks, two or more words, then none of `;`, `=`, `:`, `,`, `(`, `)` up to the end of the line.
4. Name: optional blanks, any number of modifiers each followed by blanks
   (`static`, `public`, `internal`, `private`, `protected`, `new`, `unsafe`, `sealed`, `abstract`, `partial`),
   then one of `class`, `enum`, `interface`, `struct`, `record`, then a blank.
5. Name: optional blanks, `namespace`, a blank.

## css

Case-insensitive.

1. Skip: a line that ends in `:` or `;` followed only by space characters.
2. Name: a line that starts with at most one of `:`, `[`, `@`, `.`, `#`, then a letter, a digit or `_`.

## dts

1. Skip: a line that contains `;`.
2. Skip: a line that contains `=`.
3. Name: optional blanks, then either `/`, optional blanks, `{`; or an optional `&`, then a letter or `_`.

## elixir

Name: optional blanks, then `test`, or `def` optionally followed by one of `p`, `macro`, `module`, `impl`, `protocol`, then a blank.

## fortran

Case-insensitive.

1. Skip: a line that starts with `C` or `*` in its first column, or whose first character that is not a blank is `!`.
2. Skip: optional blanks, `MODULE`, blanks, `PROCEDURE`, a blank.
3. Name: optional blanks, optionally `END` and blanks, then a unit, then blanks and a letter.
   The unit is `PROGRAM`, `MODULE`, or `BLOCK`, blanks and `DATA`,
   or else any number of words followed by `SUBROUTINE` or `FUNCTION`,
   each word a run of characters other than `!`, `'`, `"` and blanks, followed by blanks.

## fountain

Case-insensitive.

Name: a line that starts with `.` followed by a character other than `.`,
or starts with one of `INT`, `EXT`, `EST`, `INT/EXT`, `INT./EXT`, `I/E`, followed by `.` or a space.

## golang

1. Name: optional blanks, then `func` as a prefix: `funcs := 1` is named too.
2. Part: optional blanks, `type`, a blank, and later in the line `struct` or `interface`.
   Shown: from `type` up to the end of the last `struct` or `interface` in the line,
   and, when optional blanks and a `{` follow it, those blanks and the `{`.
   The rest of the line is not shown.

## html

Name: optional blanks, `<`, `h` or `H`, a digit from `1` to `6`, then either `>`, or a blank with a `>` somewhere after it.

## ini

Part: optional blanks, `[`, one or more characters other than `]`, then `]`.
Shown: from the start of the line, with its blanks, to the first `]`.

## java

1. Skip: optional blanks, then a prefix out of `catch`, `do`, `for`, `if`, `instanceof`, `new`, `return`, `switch`, `throw`, `while`,
   so that `double size() {` is skipped.
2. Name: optional blanks, any number of modifiers, each one or more lowercase letters or `-` followed by blanks,
   then one of `class`, `enum`, `interface`, `record`, then a blank.
3. Name (a method): optional blanks, one or more type words each followed by blanks,
   then an identifier, optional blanks, `(`, then no `;` up to the end of the line.
   A type word starts with a letter, `_`, `<`, `>` or `&`,
   and goes on with any of letters, digits, `_`, `[`, `]`, `?`, `&`, `<`, `>`, `.`, `,`.

## kotlin

Name: optional blanks, any number of words of lowercase letters each followed by blanks, then `fun`, `class` or `interface`, then a blank.

## markdown

Part: zero to three spaces (not tabs), one to six `#`, then a blank.
Shown: the whole line, with its leading spaces.

## matlab

1. Part: any number of space characters, `classdef` or `function`, then a space character.
   Shown: from the keyword to the end of the line.
2. Part: a line that starts with `%%`, `%%%` or `##`, followed by a space character.
   Shown: the whole line.

## objc

1. Skip: optional blanks, then a line that starts with one of `do`, `for`, `if`, `else`, `return`, `switch`, `while`, as a prefix.
2. Name (a method): optional blanks, `-` or `+`, optional blanks, `(`, optional blanks,
   a letter or `_`, any of word characters, `*` and blanks, `)`, optional blanks, then a letter or `_`.
3. Name (a function): optional blanks, one or more identifiers each followed by blanks,
   then an identifier, optional blanks, `(`, then no `;` up to the end of the line.
4. Name: a line that starts with `@`, then `implementation`, `interface` or `protocol`, then a blank.

## pascal

1. Name: a line that starts, without indentation, with a prefix:
   `procedure` or `function`, optionally after `class` and blanks,
   or `constructor`, `destructor`, `interface`, `implementation`, `initialization` or `finalization`.
   So `functionality` is named too.
2. Part: a line that contains `=`, optional blanks, then `class` or `record`.
   Shown: the whole line, with its indentation.

## perl

1. Part: a line that starts with `package` and a space.
   Shown: the whole line.
2. Part: a line that starts with `sub` and one space, then one or more characters out of letters, digits, `_`, `'` and `:`, optional blanks,
   then optionally a prototype: `(`, any characters other than `)`, `)`, optional blanks;
   then optionally attributes: `:` and any characters other than `;` and `#`;
   then optionally `{` and optional blanks;
   then optionally `#` and anything;
   then the end of the line.
   Shown: the prototype alone when there is one, as `($$)` for `sub walk($$) {`; otherwise the whole line.
3. Part: a line that starts with one of `BEGIN`, `END`, `INIT`, `CHECK`, `UNITCHECK`, `AUTOLOAD`, `DESTROY`,
   then optional blanks, optionally `{` and optional blanks, optionally `#` and anything, then the end of the line.
   Shown: the keyword alone.
4. Part: a line that starts with `=head`, one digit and a space.
   Shown: the whole line.

## php

1. Name: optional blanks, any number of modifiers each followed by blanks
   (`public`, `protected`, `private`, `static`, `abstract`, `final`),
   then `function` as a prefix.
2. Name: optional blanks, then `class`, optionally after `final` or `abstract` and blanks;
   or `enum`, `interface` or `trait`;
   each as a prefix: `classify($x);` is named too.

## python

Name: optional blanks, then `class`, or `def` optionally after `async` and blanks, then a blank.

## r

Name: optional blanks, a character from `A` (0x41) to `z` (0x7A),
which takes in `[`, `\`, `]`, `^`, `_` and the backquote besides the letters,
then any of word characters and `.`, optional blanks, `<-` or `=`, optional blanks, then `function` as a prefix.

## ruby

Name: optional blanks, `class`, `module` or `def`, then a blank.

## rust

Name: optional blanks;
optionally `pub`, optionally followed by `(`, one or more characters other than `)` and `\`, and `)`, then blanks;
optionally one of `async`, `const`, `unsafe`, or `extern`, blanks and a quoted ABI (`"`, one or more characters other than `"`, `"`), then blanks;
then one of `struct`, `enum`, `union`, `mod`, `trait`, `fn`, `impl`, `macro_rules!`;
then `<`, a space or a tab;
and no `;` anywhere after the keyword, which would end a declaration without a body.

## scheme

1. Name: a line that starts with `(` in its first column.
2. Name: optional blanks, `(`, and a keyword with what follows it:
   `define`, or `def` optionally followed by one of `struct`, `syntax`, `class`, `method`, `rules`, `record`, `proto`, `alias`,
   and then `-`, `*`, `/` or a blank;
   or `library`, `module`, `struct` or `class`, and then `*`, `+` or a blank.
3. Name: one or two spaces (not tabs), `(`, then `def` in any case.

## swift

Name: optional blanks;
any number of attributes, each `@`, an identifier, optionally `(`, any characters other than `(` and `)`, `)`, then blanks;
any number of words of lowercase letters each followed by blanks;
then one of `func`, `init`, `deinit`, `subscript`, `class`, `struct`, `enum`, `protocol`, `extension`, `actor`;
then a blank, `(`, `?`, `!` or `<`.

## tex

Name: a line that starts with `\`, then any number of `sub` and `section`, or `chapter`, or `part`,
then optionally `*`, then `{`.
