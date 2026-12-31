#!/usr/bin/env bash
# Rewrites GPUI Kit's tests, which upstream writes against GPUI 0.3.0, to build on GPUI `main` (ADR 0011).
#
#   scripts/port-gpui-kit-tests.sh <kit-dir>
#
# scripts/sync-gpui-kit.sh runs it on every filtered tree.
# Most of the port is Pargit's shim module, crates/base/src/gpui_main_compat.rs under vendor/gpui-kit;
# this script rewrites only what the shims cannot reach by name:
#
# - `add_window_view` and `add_empty_window` exist in `main` too, returning the window context by value,
#   and an inherent method always wins over a trait's, so the calls are renamed to the shims that return a reference.
# - `run_until_parked` exists in `main` too, and draws nothing there,
#   while 0.3.0 drew each window as soon as an update made it dirty.
#   The calls are renamed to a shim that also delivers frames until no window asks for one.
# - `background_executor` was a public field of the 0.3.0 test context and is a method in `main`.
# - `TestApp` and `TestDispatcher` are gone from `gpui`, so their paths point at the shims instead.
# - `#[gpui_kit::test]` comes from Kit's `gpui-pre-macros`, whose expansion calls the 0.3.0 test harness,
#   so tests take `main`'s `#[gpui::test]` instead.
# - `main` draws a window as it opens, which 0.3.0's `skip_drawing` prevented,
#   so a component test that skips drawing loads the theme its views read as they draw.
#
# It also imports the shim module into every module of a file that uses a test context.
# The import is behind `cfg(test)` or the `test-support` feature, so the crates build as before outside tests.
# The script changes nothing in a file that already imports the shims, so running it twice is harmless.

set -euo pipefail
kit=${1:?usage: $0 <kit-dir>}

lib=$kit/crates/base/src/lib.rs
if ! grep -q '^pub mod gpui_main_compat;' "$lib"; then
    printf '\n#[cfg(any(test, feature = "test-support"))]\npub mod gpui_main_compat;\n' >> "$lib"
fi

grep -rlE --include='*.rs' '\b(TestAppContext|VisualTestContext|TestApp|gpui::test)\b|^[[:space:]]*#\[gpui_kit::test\b' "$kit/crates" |
    grep -v '/gpui_main_compat\.rs$' |
    while IFS= read -r file; do
        if grep -q 'gpui_main_compat::\*' "$file"; then
            continue
        fi
        case $file in
            "$kit"/crates/base/src/*) path=crate ;;
            *) path=gpui_base ;;
        esac
        case $file in
            "$kit"/crates/component/src/*) component=crate ;;
            "$kit"/crates/component/*) component=gpui_component ;;
            *) component= ;;
        esac
        PATH_PREFIX=$path COMPONENT=$component perl -0pi -e '
            s/^([ \t]*)cx\.skip_drawing\(\);\n/$1cx.skip_drawing();\n$1cx.update($ENV{COMPONENT}::theme::init);\n/mg if $ENV{COMPONENT};
            s/\.add_window_view\(/.add_window_view_leaked(/g;
            s/\.add_empty_window\(\)/.add_empty_window_leaked()/g;
            s/\.run_until_parked\(\)/.run_until_parked_and_draw()/g;
            s/\bcx\.background_executor\b(?!\s*\()/cx.background_executor()/g;
            s/\b(?:gpui|gpui_kit)::TestDispatcher\b/TestDispatcher/g;
            s/^[ \t]*use gpui::TestApp;\n//mg;
            s{(use gpui::\{)([^{}]*)(\})}{
                my ($open, $items, $close) = ($1, $2, $3);
                $items =~ s/\bTestApp,\s*//;
                $items =~ s/,\s*TestApp\b//;
                "$open$items$close"
            }ge;
            s/\b(?:gpui|gpui_kit)::TestApp\b/TestApp/g;
            s/^([ \t]*)#\[gpui_kit::test\b/$1#[gpui::test/mg;

            sub import {
                my $indent = shift;
                "$indent#[cfg(any(test, feature = \"test-support\"))]\n$indent#[allow(unused_imports)]\n${indent}use $ENV{PATH_PREFIX}::gpui_main_compat::*;\n";
            }
            # After each inline `mod name {` line, indented one level deeper.
            s/^([ \t]*)((?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{[ \t]*\n)/$1 . $2 . import("$1    ")/mge;
            # At the top of the file, after its inner doc comments and attributes, an attribute over several lines included,
            # and after a blank line only when more of them follow it.
            s/\A((?:[ \t]*\n(?=(?:[ \t]*\n)*[ \t]*(?:\/\/!|#!\[))|[ \t]*\/\/![^\n]*\n|[ \t]*#!\[[^\n]*\][ \t]*\n|[ \t]*#!\[[^\n]*\n(?:[^\n]*\n)*?[ \t]*\)?\][ \t]*\n)*)/$1 . import("")/e;
        ' "$file"
    done
