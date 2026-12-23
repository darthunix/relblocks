#!/bin/sh
# The cases of check-masks.sh, over a copy of the crates' sources in a
# repository made in a temporary folder: the copy as it is passes, a
# mask of rows defined in relspill fails the check with its message, and
# so does a search that cannot run, for want of a repository.
#   test-check-masks.sh
# Run from the root of the repository.
set -eu

script=$(pwd)/.github/scripts/check-masks.sh
root=$(mktemp -d)
trap 'rm -rf "$root" "$root.out"' EXIT

git ls-files -- crates | grep '^crates/[^/]*/src/' |
    tar -cf - -T - | tar -xf - -C "$root"
(cd "$root" && git init -q && git add -A)

check() {
    (cd "$root" && sh "$script" > "$root.out" 2>&1)
}

if ! check; then
    echo "test-check-masks: the copy as it is fails:"
    cat "$root.out"
    exit 1
fi

printf '\npub struct WordMask(pub u64);\n' >> "$root/crates/relspill/src/lib.rs"
(cd "$root" && git add -A)
if check; then
    echo "test-check-masks: a mask defined in relspill passed"
    exit 1
fi
if ! grep -q 'no crate but relhash defines a mask of rows' "$root.out"; then
    echo "test-check-masks: no message of the rule in:"
    cat "$root.out"
    exit 1
fi

export GIT_DIR="$root/none"
if check; then
    echo "test-check-masks: a search that failed passed"
    exit 1
fi
echo "test-check-masks: all passed"
