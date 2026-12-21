# Roadmap

The queue of work: what is not built yet, in the order it is taken. An
entry is one piece of future work. When it is taken up it becomes a
change (`openspec new change <name>`, the entry's name), and when the
change is closed the entry leaves this file; what the change leaves
undone comes back here as a new entry. What the crates promise is in
`openspec/specs/`.

## The queue

### relhash-counts-boundary

The boundary of `relhash` past its tables. Opened by the change
`agg-count-floor` of Tessera, whose filters of counts crossed it beside
the forecast of `relhash`'s contract.

- **What:** Find whether the crate still holds one part: its tables,
  their Bloom filter and marks are keyed by the records of a table;
  the filters of counts take any caller's hashes and no table. Split
  them where they share nothing but the crate's masks of rows, its
  errors and its prefetch, before the next change of either adds to
  it.
- **Why:** The rules of contracts: a change that touches a part its
  forecast did not name opens an entry for simplifying that part,
  naming the boundary it crossed.
- **Known:** The forecast named a hint, keys of more kinds and the
  removal of records; the filters of counts are a module of their own,
  `table::counts`, whose public API grew by six calls, three constants
  and a rule of its errors. They share with the table the masks of
  rows, the asks of memory and the crate's errors, and with the Bloom
  filter the idea and the proofs. The forecast now names wider counters.
- **Depends on:** nothing.
- **Capabilities:** relhash
- **Size:** small.

### relkernels-for-tarantool

What the crate `relkernels` lacks for another engine. Left by the close
of `kernels-crate` in Tessera, 2026-12-17.

- **What:** Four additions, of which the prototype of batch execution in
  the SQL of Tarantool, a database in C, says which it wants:
  - An error in one word without memory, as `relhash`'s, in place of
    `anyhow`.
  - A public loop for a function of one row whose errors are not
    `anyhow`'s, and one that keeps the rows a function accepts.
  - The first among equal decimals as an extreme. Tarantool keeps the
    first, PostgreSQL the last.
  - A sum of int8 over a column of integers; a caller goes through
    `decimal::sum_terms` today.
- **Why:** Each is a gain for another engine alone, so none was made
  before one asked.
- **Known:** The error reaches the signatures of `ColumnReader`, both
  readers of `tessera-capi`, and the classes of errors in
  `tessera-kernels`, some of which meet `ArithmeticError` directly. The
  counters refuse two revisions whose manifests differ, so `anyhow`
  leaves the manifest in a commit of its own. `source::map_rows` is
  public and returns an `anyhow` error; with an error of the crate it
  needs two types, the function's and the call's, since with one the
  functions of `float` and `calendar` do not compile. The loop that
  keeps rows is private in `float` and turns its arguments into `f64`.
  The rule "No cost to Tessera" of the crate's contract holds for each.
- **Depends on:** the prototype in Tarantool, outside this repository.
- **Capabilities:** relkernels
- **Size:** small each; the error is the largest.

## Not placed: the maintainer decides

Findings of closed changes without a decision. Each becomes an entry,
joins one, or is dropped.

- **What Kani does not reach in `relkernels`** (the close of
  `kani-beyond-relhash` in Tessera, 2026-11-03). On Kani 0.68 and CBMC
  6.11 `Decimal::round` at scales 3 and 9 did not finish in 300 s; the
  tests keep them. Suggested: try them again on a later Kani or with a
  bit-vector solver such as bitwuzla.
- **Two rules of the bits a grouping's level below takes** (the close of
  `spill-crate` in Tessera, asked in its task 3.18 and merged without an
  answer). `group::Group` splits a partition into a level below only
  when the plan's `deeper` says a level of the shape's least partitions
  fits in the bits left and `shared_spill::splits` finds two bits left.
  At a least of 4 partitions, the node's, the two agree; at 8 the plan's
  is the stricter. Suggested: one rule, the plan's, with the split's
  check of bits kept for a join, which plans no shape; a change of the
  crate.
- **The append of rows by partition reads each row's chunk again** (the
  change `spill-crate` in Tessera, the counters of task 2.6).
  `append_partitioned` reads the header of a row's chunk, checks its
  magic and its width, for every row: at 4 words a row takes 249
  instructions against 170 of a plain loop of the same lanes, and some
  140 of them do not depend on the words. Suggested: keep the shape of
  each partition's chunk for a batch, or drop.
- **The filter of keys met twice asks memory for one line of its two**
  (`agg-count-floor` in Tessera). A unit is two blocks of 64 bytes; the
  asks of a batch fetch the line of the first block. An add of a hash
  already met reads the first and writes the second, and a probe reads
  the second first, which was not asked for, on a machine whose lines
  are 64 bytes. On the M5 Pro, whose lines are 128 bytes, the two blocks
  of a unit share a line where the filter is aligned to 128. The probe
  is a fifth of Q33's time. Suggested: count the probe with both lines
  asked, or the filter aligned to 128, on the Intel Mac and the M5 Pro.
- **The smallint multiply checks the int32 overflow too** (the counts of
  `int2-and-date-bounds-in-rust` in Tessera, 2026-11-02). The vector
  smallint multiply checks that the int32 product did not overflow and
  that it fits a smallint; the product of two smallints cannot overflow
  an int32, so the first check is spent. In the program `arith_int32` a
  row of a dense column times a constant takes 9.8 instructions as
  smallint against 5.0 as int4. The case `int2_arith` of `win` shows no
  loss against the C code. Suggested: drop the check where both operands
  are smallints, which Tessera's entry points promise, or leave it.
- **The exclusions of mutants by line go stale unseen** (the move of the
  crates, 2026-12-21). Twenty-two patterns of `.cargo/mutants.toml` and
  `.cargo/mutants-avx2.toml` name mutants by their line, and the lines
  had moved since they were written. Thirteen matched no mutant, so the
  mutants they meant ran and survived. Nine matched only some of theirs,
  or others on the lines they slid to, and thirteen mutants that no
  pattern meant were never judged. The patterns were set right by
  mapping each line from the commit that wrote it. A reason goes stale
  too: a check of the row counts put between the two `&&` of the int
  aggregates' guard made their mutants seen by the tests, and a pattern
  named by a function alone, `sum_terms`, also took relkernels' function
  of that name, whose mutant the tests catch; both were set right in
  the move. Suggested: a check in CI that every pattern matches at least
  one mutant, which finds the first kind; or a test that marks the code
  a pattern means, in place of its line, which finds all three.
