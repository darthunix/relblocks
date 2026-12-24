#!/bin/sh
# A crate, packed as for crates.io, builds with the lowest relhash its
# manifest accepts, from crates.io: a crate that uses a newer item of
# relhash without raising that version fails here, and not for a user
# who holds the older one.
#   check-lowest-relhash.sh <crate> [--skip-unpublished]
# While crates.io does not have that version, the check fails. With
# --skip-unpublished it passes and says so, as a pull request that
# raises relhash too comes before its release. Run from the root of the
# repository.
set -eu

crate=$1
lowest=$(cargo metadata --locked --no-deps --format-version 1 |
    jq -er --arg crate "$crate" '.packages[] | select(.name == $crate)
        | .dependencies[] | select(.name == "relhash" and .kind == null)
        | .req | capture("^\\^(?<lowest>[0-9]+\\.[0-9]+\\.[0-9]+)$").lowest') || {
    echo "check-lowest-relhash: $crate names no relhash by a version of three numbers" >&2
    exit 1
}

index=$(curl -sSf --retry 3 https://index.crates.io/re/lh/relhash)
published=$(printf '%s\n' "$index" | jq -rs '.[] | .vers // error("no version")')
if ! printf '%s\n' "$published" | grep -qxF "$lowest"; then
    echo "check-lowest-relhash: $crate accepts relhash $lowest, which crates.io does not have" >&2
    test "${2-}" = --skip-unpublished
    exit
fi

# Under target, so that rust-toolchain.toml still holds there.
mkdir -p target
dir=$(mktemp -d "$PWD/target/lowest.XXXXXX")
trap 'rm -rf "$dir"' EXIT
cargo package --locked --no-verify -p "$crate" --target-dir "$dir/target"
tar -xzf "$dir/target/package/$crate-"*.crate -C "$dir"
cd "$dir/$crate-"*/
printf '\n[workspace]\n' >> Cargo.toml
cargo update relhash --precise "$lowest"
# Both architectures with vector code, which may use relhash too.
for target in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu; do
    rustup target add "$target"
    for features in --all-features --no-default-features; do
        cargo build --locked --target "$target" $features --target-dir "$dir/target"
    done
done
echo "check-lowest-relhash: $crate builds with relhash $lowest"
