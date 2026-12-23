# Proposal

## Why

A host that runs a long call of `relhash` cannot cancel it in the
middle: a regrowth of a table of 2 GB took 1.5 s in one call, and a
cancel waited for all of it. Tessera's change `bounded-rust-calls`
split the long passes of the crate into pieces: the regrowth, the
clearing of a key, and the filling and the shared build of a Bloom
filter now each have a resumable form over a cursor of the caller's. A
piece checks the headers of at most 4,096 chunks or takes at most 4,096
records of one chunk; only the clearing of a new index or of a filter
is one piece whatever its size. That code is in the crate, but the
requirement that promises it was written only in the change's delta in
Tessera, which the move of the crate to this repository left there.

One piece is still missing. Tessera's sort writes an item for every
record through a scan of the table, and its sort in pieces needs a scan
that stops at the end of a chunk: today's scan stops only when its
output is full or the table ends, so a piece of it can cross any number
of empty chunks.

This change takes up the requirement and the missing scan here, where
the crate is. It takes up no entry of `openspec/roadmap.md`.

## What Changes

- `relhash` gains the requirement "The passes over a whole table in
  pieces". Its scenarios name the tests and proofs of the passes
  already made. What no test shows yet stays pending in two scenarios of
  their own: the scan in pieces, and each pass in one call against the
  same pass in pieces.
- `relhash` gains `TableMut::scan_piece`, a scan that stops at the end
  of a chunk. `TableMut::scan` becomes that call repeated until its
  output is full or no record is left, over the same cursor. The new
  call has its documentation, its place in the snapshot of the public
  API, in the every-call checks and in the fuzz target, a test, and a
  proof by Kani against a model of a scan.
- The close writes the decisions of the passes and the scan into
  `relhash`'s design. The forecast of `relhash`'s contract did not
  foresee calls in pieces, so it gains them, and the roadmap's entry
  that asks whether the crate still holds one part,
  `relhash-counts-boundary`, gains this boundary beside its own.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `relhash`: the passes over a whole table in pieces, and the scan that
  stops at the end of a chunk.

## Impact

- Code: `crates/relhash/src/table/` (the scan, its proof, the tests),
  the overview in `crates/relhash/src/lib.rs`, `crates/relhash/fuzz/`,
  and `openspec/specs/relhash/public-api.txt`. None of it is written
  before Tessera takes the crates from crates.io.
- The public API of `relhash` grows by one call. That breaks no user, so
  the next version raises the third number. Its release is a pull
  request of its own after the close, which writes the call under
  "Added" in the crate's changelog.
- Tessera's `bounded-rust-calls` keeps the sort in pieces and its C
  part. Its sort waits for a release of `relhash` that holds the scan.
