#!/bin/sh
# The cases of check-lowest-relhash.sh, over a workspace made in a
# temporary folder: a crate, and an empty relhash of a version that will
# never be published, so that what the crate uses of relhash can come
# from crates.io alone. An item of relhash 0.1.0 passes. One it does not
# have fails, with the crate's default feature alone, without it alone,
# and on either architecture alone. A lowest version
# that crates.io does not have fails, but passes with --skip-unpublished,
# which skips no published one.
#   test-check-lowest-relhash.sh
# Run from the root of the repository.
set -eu

script=$(pwd)/.github/scripts/check-lowest-relhash.sh
root=$(mktemp -d)
trap 'rm -rf "$root" "$root.out"' EXIT

never=0.1.4294967295
mkdir -p "$root/relhash/src" "$root/user/src"
cp rust-toolchain.toml "$root"
printf '[workspace]\nmembers = ["relhash", "user"]\nresolver = "3"\n' > "$root/Cargo.toml"
printf '[package]\nname = "relhash"\nversion = "%s"\nedition = "2024"\n' \
    $never > "$root/relhash/Cargo.toml"
: > "$root/relhash/src/lib.rs"

# case_of <lowest relhash> <the crate's code> <passes|fails> <a line of the output> [option]
case_of() {
    printf '[package]\nname = "user"\nversion = "0.1.0"\nedition = "2024"\n\n[features]\ndefault = ["extra"]\nextra = []\n\n[dependencies]\nrelhash = { path = "../relhash", version = "%s" }\n' \
        "$1" > "$root/user/Cargo.toml"
    printf '%s\n' "$2" > "$root/user/src/lib.rs"
    (cd "$root" && cargo generate-lockfile --quiet)
    if (cd "$root" && sh "$script" user ${5+"$5"} > "$root.out" 2>&1); then
        result=passes
    else
        result=fails
    fi
    if test "$result" != "$3" || ! grep -q "$4" "$root.out"; then
        echo "test-check-lowest-relhash: relhash $1, $2 ${5-}: $result, not $3 with '$4':"
        cat "$root.out"
        exit 1
    fi
}

old='pub use relhash::RowMask;'
new='pub use relhash::NotInTheFirstVersion;'
case_of 0.1.0 "$old" passes 'Compiling relhash v0.1.0$'
case_of 0.1.0 "#[cfg(feature = \"extra\")] $new" fails 'no `NotInTheFirstVersion` in the root'
case_of 0.1.0 "#[cfg(not(feature = \"extra\"))] $new" fails \
    'no `NotInTheFirstVersion` in the root' --skip-unpublished
for arch in x86_64 aarch64; do
    case_of 0.1.0 "#[cfg(target_arch = \"$arch\")] $new" fails \
        'no `NotInTheFirstVersion` in the root'
done
case_of $never "$old" fails "relhash $never, which crates.io does not have"
case_of $never "$old" passes "relhash $never, which crates.io does not have" --skip-unpublished
echo "test-check-lowest-relhash: all passed"
