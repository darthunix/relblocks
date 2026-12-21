# Changelog

What each version of the crate changes, and what a user must do to
move to it. Versions follow SemVer: before 1.0 a change that breaks
users raises the second number, and any other change the third.

## 0.1.0

The first version on crates.io.

### Added

- Kernels over batches of rows kept by columns: integers of 2, 4 and
  8 bytes, sets of constants, counts, casts, decimals and strings,
  their filters, arithmetic, comparisons, hashes and aggregates.
- The columns a kernel reads, `ColumnView` and `ColumnReader`, the
  loop over a function of one row, and NEON and AVX2 where they pay.
