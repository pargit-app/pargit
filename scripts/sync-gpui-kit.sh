#!/usr/bin/env bash
# Vendors GPUI Kit into vendor/gpui-kit at an upstream revision (ADR 0001).
#
#   scripts/sync-gpui-kit.sh <upstream-rev>
#   scripts/sync-gpui-kit.sh --tree-only <dir> <upstream-rev>
#
# <upstream-rev> is a full commit SHA or a branch or tag name such as `main`;
# GitHub does not serve abbreviated SHAs to `git fetch`.
#
# The vendored tree is upstream Kit filtered and rewritten for Pargit:
# only the crates Pargit builds, a workspace member list trimmed to match,
# no `gpui-fast` dependencies,
# and tests rewritten by scripts/port-gpui-kit-tests.sh to build on GPUI `main`.
# GPUI `main` declares `links = "gpui"`, and so does `gpui-fast`.
# Cargo puts an optional dependency named in a weak feature (`gpui-fast?/x11`) into the lockfile even when it is off,
# so the two collide unless every mention is gone.
#
# A sync is a three-way merge:
# the filtered tree of the revision in vendor/gpui-kit.upstream-rev is the base,
# vendor/gpui-kit as committed is ours, and the filtered tree of <upstream-rev> is theirs.
# Pargit's own edits under vendor/gpui-kit survive it.
# `git subtree` would do the same merge, but it finds the base through its own commits,
# which squash merges into `main` (ADR 0003) do not keep.
#
# The result is staged, with conflict markers in any file that conflicts; committing it is up to the caller.
# `--tree-only` writes the filtered tree to <dir> and changes nothing in this repository.
# The tree lacks crates/base/src/gpui_main_compat.rs, which is Pargit's own and lives only in vendor/gpui-kit.
#
# A change to the filter below does not reach vendor/gpui-kit through a sync,
# because the sync filters base and theirs alike; apply it to vendor/gpui-kit by hand as well.
#
# Needs bash 4.4 or newer and GNU sed, as in Git for Windows and on Linux.
# macOS ships bash 3.2 and BSD sed; install both from Homebrew there.

set -euo pipefail
if ((BASH_VERSINFO[0] < 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] < 4))); then
    echo "error: needs bash 4.4 or newer, found $BASH_VERSION" >&2
    exit 1
fi
if ! sed --version > /dev/null 2>&1; then
    echo "error: needs GNU sed" >&2
    exit 1
fi
# Makes a failure inside `$(...)` stop the script too.
shopt -s inherit_errexit

upstream=https://github.com/longbridge/gpui-kit
prefix=vendor/gpui-kit
rev_file=vendor/gpui-kit.upstream-rev
crates=(kit base component component-macros assets)
# Files outside the kept crates that their tests read with `include_str!`.
test_fixtures=(README.md examples/fixtures/test.md themes/aurora.json)
scripts=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

tree_only=
if [[ ${1:-} == --tree-only ]]; then
    tree_only=${2:?usage: $0 --tree-only <dir> <upstream-rev>}
    shift 2
fi
rev=${1:?usage: $0 [--tree-only <dir>] <upstream-rev>}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Writes upstream Kit at revision $1, filtered, to directory $2 and prints the full revision.
filtered_tree() {
    local rev=$1 out=$2 clone=$work/upstream-$1
    git init -q "$clone"
    # core.autocrlf=false keeps upstream's LF endings, which the sed patterns below expect.
    git -C "$clone" -c core.autocrlf=false fetch -q --depth 1 "$upstream" "$rev"
    git -C "$clone" -c core.autocrlf=false checkout -q FETCH_HEAD

    mkdir -p "$out/crates"
    cp "$clone/LICENSE-APACHE" "$out/"
    for crate in "${crates[@]}"; do
        cp -r "$clone/crates/$crate" "$out/crates/"
    done
    for fixture in "${test_fixtures[@]}"; do
        mkdir -p "$out/$(dirname "$fixture")"
        cp "$clone/$fixture" "$out/$fixture"
    done

    # Upstream lists all ~40 members in one `members = [ ... ]` block; replace it with the kept crates.
    # Workspace dependencies on dropped crates go too, so that no path points at a missing directory.
    local members
    members=$(printf '    "crates/%s",\n' "${crates[@]}")
    awk -v members="$members" '
        /^members = \[/ { print "members = ["; print members; skipping = 1; next }
        skipping && /^\]/ { print "]"; skipping = 0; next }
        skipping { next }
        /^default-members/ { next }
        /^(gpui-fps|gpui-webview) = / { next }
        { print }
    ' "$clone/Cargo.toml" > "$out/Cargo.toml"

    # Deletes `gpui-fast*` dependency and feature lines, then the `gpui-fast*` items of other features' lists.
    find "$out" -name Cargo.toml -print0 | xargs -0 sed -i -E \
        -e '/^gpui-fast[a-z-]* *=/d' \
        -e 's/\[ *"gpui-fast[^"]*" *\]/[]/g' \
        -e 's/, *"gpui-fast[^"]*"//g' \
        -e 's/"gpui-fast[^"]*", *//g'

    local leftover
    if leftover=$(grep -rn --include=Cargo.toml 'gpui-fast' "$out" | grep -vE ':[0-9]+: *#'); then
        echo "error: gpui-fast is still referenced after filtering:" >&2
        echo "$leftover" >&2
        exit 1
    fi

    # The source keeps its `cfg(feature = "gpui-fast")` blocks, which rustc would flag once the feature is gone.
    # GPUI deprecations in Kit are Kit's to fix; Pargit's own code still warns about its own.
    if grep -q '^\[workspace\.lints\.rust\]' "$out/Cargo.toml"; then
        echo "error: upstream Kit now has [workspace.lints.rust]; merge the lint entries this script appends into it by hand" >&2
        exit 1
    fi
    cat >> "$out/Cargo.toml" <<'TOML'

[workspace.lints.rust]
# Added by Pargit's scripts/sync-gpui-kit.sh, which removes the `gpui-fast` feature but not its cfg blocks.
unexpected_cfgs = { level = "warn", check-cfg = ['cfg(feature, values("gpui-fast"))'] }
deprecated = "allow"
TOML

    # Kit's tests ask for the `runtime_shaders` feature of GPUI's Apple platform crate, which `main` does not have.
    sed -i -E 's/^(gpui_apple = \{ workspace = true, features = \["font-kit"), "runtime_shaders"\]/\1]/' \
        "$out/crates/component/Cargo.toml"
    if grep -q runtime_shaders "$out/crates/component/Cargo.toml"; then
        echo "error: crates/component/Cargo.toml still asks for runtime_shaders; update the sed pattern above" >&2
        exit 1
    fi
    "$scripts/port-gpui-kit-tests.sh" "$out"

    git -C "$clone" rev-parse HEAD
}

# Stores directory $1 in this repository's object database and prints its tree id.
# `-f` keeps ignore rules (upstream's .gitignore files, a global excludes file) from leaving out files upstream tracks.
store_tree() {
    local index=$work/index-$RANDOM
    GIT_INDEX_FILE=$index git --git-dir="$git_dir" --work-tree="$1" -C "$1" -c core.autocrlf=false add -A -f .
    GIT_INDEX_FILE=$index git --git-dir="$git_dir" write-tree
}

# merge-tree takes commits, so each tree gets a throwaway parentless commit.
commit() { git commit-tree "$1" -m "$2"; }

new_rev=$(filtered_tree "$rev" "$work/new")

if [[ -n $tree_only ]]; then
    mkdir -p "$tree_only"
    cp -r "$work/new/." "$tree_only/"
    echo "Filtered GPUI Kit $new_rev written to $tree_only"
    exit 0
fi

cd "$(git rev-parse --show-toplevel)"
git_dir=$(git rev-parse --absolute-git-dir)
# Untracked files count too: the `rm -rf` below would delete them.
if [[ -n $(git status --porcelain --untracked-files=all -- "$prefix" "$rev_file") ]]; then
    echo "error: $prefix has uncommitted changes or untracked files; commit or stash them first" >&2
    exit 1
fi

theirs=$(store_tree "$work/new")
if [[ -f $rev_file ]]; then
    base_rev=$(cat "$rev_file")
    filtered_tree "$base_rev" "$work/base" > /dev/null
    base=$(store_tree "$work/base")
    ours=$(git rev-parse "HEAD:$prefix")
    status=0
    merged=$(git merge-tree --write-tree --name-only \
        --merge-base="$(commit "$base" base)" "$(commit "$ours" ours)" "$(commit "$theirs" theirs)") || status=$?
    if ((status > 1)); then
        exit "$status"
    fi
    tree=$(head -n 1 <<< "$merged")
    conflicts=$(tail -n +2 <<< "$merged" | sed '/^$/,$d')
else
    tree=$theirs
    conflicts=
fi

git rm -r -q --cached --ignore-unmatch "$prefix"
rm -rf "$prefix"
git read-tree --prefix="$prefix/" -u "$tree"
echo "$new_rev" > "$rev_file"
git add "$rev_file"

echo "Staged GPUI Kit ${new_rev:0:12} in $prefix."
if [[ -n $conflicts ]]; then
    echo "These files conflict; resolve the markers, then stage them:" >&2
    echo "$conflicts" >&2
    exit 1
fi
