# Changelog

What each version of the crate changes, and what a user must do to
move to it. Versions follow SemVer: before 1.0 a change that breaks
users raises the second number, and any other change the third.

## 0.1.0

The first version on crates.io.

### Added

- The machines that decide a spill of a hash join, a grouping and a
  sort, each in one process, and of the build of a hash join shared by
  several processes, with the plan of each level.
- The file of a set of spilled blocks, its writer and its reader, the
  packing of chunks of records and of columns, and the checks of the
  bytes that come back.
- The crate's errors, a wrong call or damaged bytes, each naming its
  rule.
- Without the feature `alloc` the crate's own code names nothing of
  `std` or `alloc`; `relhash`, which it builds on, still needs `std`.
