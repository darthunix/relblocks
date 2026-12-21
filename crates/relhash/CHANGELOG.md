# Changelog

What each version of the crate changes, and what a user must do to
move to it. Versions follow SemVer: before 1.0 a change that breaks
users raises the second number, and any other change the third.

## 0.1.0

The first version on crates.io.

### Added

- The hash table of the joins and the groupings, in memory its caller
  gives: `Table` over blocks the caller owns, `OwnedTable` that owns
  its memory (feature `alloc`), its batches of rows put in and looked
  up at once, and its records, chains and payloads.
- Shared tables that several processes build and probe at once, a
  Bloom filter of the keys, the marks of a RIGHT or FULL join, the
  partitions of a table that spills, and the filters of counts.
- The masks of rows, `RowMask` and `RowMaskView`, and the crate's
  errors, `Error` and `Kind`.
