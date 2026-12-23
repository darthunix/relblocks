#!/bin/sh
# The check of the rule "The masks of rows are the crate's" of the
# contract of relhash: no crate but relhash defines a mask of rows.
#   check-masks.sh
# A mask of rows is a Rust type whose name ends in Mask or MaskView, in
# the sources of every crate but relhash and its fuzz crate; the folders
# of tests beside the sources are not searched. Run from the root of the
# repository.
set -eu

found=$(git grep -n -E \
    '^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?(struct|enum|union|type)[[:space:]]+[A-Za-z0-9_]*Mask(View)?([^A-Za-z0-9_]|$)' \
    -- 'crates/*/src/*.rs' ':!crates/relhash/') ||
    test $? -eq 1 # 1 is no match, and more is a search that failed
if test -n "$found"; then
    echo "check-masks: no crate but relhash defines a mask of rows:" >&2
    echo "$found" >&2
    exit 1
fi
