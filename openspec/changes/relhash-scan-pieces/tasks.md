The code waits until Tessera takes the crates from crates.io: before
that, this repository changes the code of a crate only by what comes
from Tessera, and `tessera-bench` cannot compare two checkouts of it.

## 1. The scan in pieces

- [ ] 1.1 `relhash`: `TableMut::scan_piece` as the design says, and
      `TableMut::scan` as that call repeated over a copy of the same
      cursor; its documentation, and its place in the overview of
      `crates/relhash/src/lib.rs`; the snapshot of the public API; the
      every-call checks of `tests/world.rs`, `tests/damage.rs` and
      `tests/arguments.rs`, and the fuzz target; a test in
      `tests/records.rs` of both scans against the references the
      appends gave: a table without chunks, an empty chunk between two
      full ones, outputs that fill at the end of a chunk and before it,
      each piece from the words of the cursor before it, a cursor past
      the last chunk at a later place, and an error in a later chunk,
      which leaves the caller's cursor as it was. Check: `cargo test
      --locked -p relhash`; CI's diff of
      `openspec/specs/relhash/public-api.txt`; the review of the rule
      "No cost to Tessera" of `relhash`'s contract, all its runs, with
      its list of every loop longer than the base's
- [ ] 1.2 `relhash`: the scan's proof against the model of a scan, and
      of its most pieces, with a cover for a chunk without records, a
      full output and the end; the scenario "A scan in pieces gives the
      scan's records" names the proof and the test of 1.1. Check: the
      command of CI's job `kani` for `relhash`, with its limit of a
      harness and its check that every cover is met;
      `.github/scripts/check-specs.sh`
- [ ] 1.3 `relhash`: a test that gives equal tables to each pass in one
      call and to its pieces, and for the shared build equal filters,
      one not claimed and one claimed by another, and finds the same
      chunks, index, filter and result, and, in both, the index as it
      was after a cleared key, and the index and the chunks after a
      filter; the scenario "A pass in one call is its pieces" names it.
      The test of a cursor of any value fails at the first piece past
      the most, where it now lets one more end the pass. Two comments
      set right: that of the proof
      `a_regrowth_from_any_cursor_stays_in_its_blocks`, since tests take
      the links of the records, not a harness below it; and that of
      `Pass`, since a piece checks the cursor's phase and chunk before
      it reads that chunk, but may read the count of records in the
      index's header first, and holds the place against the chunk's used
      mark after. Check: `cargo test --locked -p relhash`;
      `.github/scripts/check-specs.sh`
- [ ] 1.4 Open the pull request. Check: CI

## 2. The close

- [ ] 2.1 `openspec archive relhash-scan-pieces`; what this design says
      of the passes and the scan written into `relhash`'s design, with
      `table/pass.rs` and `tests/pass.rs` in its lists of files and
      tests; the forecast of `relhash`'s contract gains calls in pieces;
      the roadmap's entry `relhash-counts-boundary` gains the boundary
      they crossed; the folder that `archive` makes under
      `openspec/changes/archive/` deleted. Check:
      `.github/scripts/check-specs.sh`; no folder of the change left
- [ ] 2.2 Open the pull request that closes the change. Check: CI
