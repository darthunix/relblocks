# Design

## Context

`relhash` keeps the rows of a hash join, a grouping or a sort in a hash
table. Its records lie one after another in **chunks**, blocks of
memory that its host gives, and each chunk's header says how many of
its bytes are used. An **index** beside the chunks finds the records of
a key: it is an array of buckets, and each bucket starts a chain that
leads from record to record. A **Bloom filter** is a small array of bits
made from the records' hashes, which tells of most absent keys that they
are absent without a look into the table.

Some calls of the crate walk the whole table: the regrowth into a
larger index, the clearing of a key, the filling of a Bloom filter, the
shared build of one, and the scan of the records. A host such as
PostgreSQL answers a cancel only between calls, so a call that walks a
table of 2 GB keeps a cancel waiting for all of it, 1.5 s for a
regrowth.

The first four have a resumable form: one bounded piece a call, over a
**cursor**, a few words that say where the pass stands and that the
caller keeps between two calls. Their code and its tests are in the
crate, with proofs by Kani, a tool that checks a function for every
input within bounds, and models by loom, which runs a few threads in
every order of their steps. "The passes already made" below says what
was decided of them. The spec does not promise them yet.

The scan has no such form. `TableMut::scan` keeps its place in a cursor
too, but it stops only when its output is full or the table ends, and
one call of it can cross any number of chunks.

## Goals / Non-Goals

**Goals:**

- The promise of the passes in pieces, in `relhash`'s spec, with the
  tests and proofs that already show it.
- A scan that stops at the end of a chunk, with its proof, so that a
  host can sort a table's records in pieces.

**Non-Goals:**

- The sort in pieces and its entry points of C stay in Tessera.
- No change of the passes already made, of their bounds or of the
  format of a table.

## Decisions

### The scan in pieces

```rust
impl TableMut<'_> {
    pub fn scan_piece(
        &self,
        cursor: &mut Cursor,
        out: &mut [u32],
    ) -> Result<Option<usize>>;
}
```

A piece reads one chunk, and no header of another, from the cursor on.
It stops at the end of the chunk or when `out` is full. It answers

- `Some(count)`: it wrote `count` references, and the cursor says where
  the next piece starts. A chunk without records is a piece of its own,
  with a count of 0;
- `None`: no chunk is left, and the scan is over.

The count of `scan` could not serve here. Its 0 means the end, and a
piece gives 0 for an empty chunk, so a caller would stop before the
chunks behind it. Two of the passes in pieces, the clearing of a key
and the shared build of a filter, answer `None` before their end and a
result at it, and the other two answer false and then true. A piece of
the scan has a result every time, so its `None` is the end, as an
iterator's is. Its documentation says so first.

A piece that reads its chunk to the end, with room left in the output,
moves the cursor to the first record of the next chunk. When the output
fills with the last record of a chunk, the cursor stays at the end of
that chunk, as `scan` leaves it today; the next piece gives `Some(0)`
and moves on. The checks of the cursor and of the output are those of
`scan`, with the same errors. A cursor past the last chunk is still the
end at any place where a record could start, not only at the first. A
call that fails leaves the cursor as it was.

Between two pieces the caller keeps the cursor and appends no record,
since one appended behind the cursor would be missed. It may read the
records it got and change their payloads. A scan writes nothing into
the table, so it may be left at any piece.

A scan takes at most one piece for each chunk, one for each time its
records fill the output, and the last, which finds no chunk left.

### One cursor for both scans

`scan` becomes `scan_piece` over a copy of the same cursor, repeated
until the output is full or no chunk is left; then it stores the
cursor. Its count, its cursor and its errors stay as they are, and 0
still means the end. So the records the crate walks, and the order it
walks them in, are written once: a host that sorts in pieces gets the
records that a sort in one call gets. A scan with a cursor of its own
was refused: it would be a second walk of the same records to prove and
to keep in step.

### The proof and the model of a scan

The proofs of the passes run over a table that the proof itself holds:
a few small chunks whose stores it keeps, so that it can compare every
byte after a call with a model of the call. The scan's proof runs over
the same tables. The model is written apart from the code, and says:
every record of every chunk once and in order, no byte of more than one
chunk a call, the chunks' headers among them, a cursor from which the
next call goes on, a table left as it was, and no more pieces than the
count above.

Tessera's proof of the sort in pieces assumes this model of the scan.
`relhash` depends on no crate of Tessera, so the model is written in
the crate's proof and in Tessera's harness, and the two are compared by
reading in the review of the pull request that changes either. How the
two keep one model, from the published crate under `cfg(kani)` or as a
copy checked against it, is decided in Tessera's change
`bounded-rust-calls` before its sort's proof.

### The passes already made

This change adds no code to the regrowth, the clearing of a key, and
the filling and the shared build of a Bloom filter. What was decided of
them is kept here until the close writes it into `relhash`'s design.

A pass goes through these phases in this order, each pass through those
it needs:

1. **Check.** The headers of the chunks, at most 4,096 a piece, all
   before any change, so that a wrong chunk fails the pass with the
   table as it was.
2. **Claim**, for a shared filter. One participant builds it; one that
   comes later ends its pass, having built nothing.
3. **Zero**, for a new index and for a filter that is not shared. It is
   cleared in one piece whatever its size.
4. **Records.** At most 4,096 records of one chunk a piece, and a chunk
   without records is a piece of its own. A regrowth links each record
   into its bucket, and may walk the bucket's chain for it.
5. **Publish**, for a shared filter. A store with release makes it
   ready, once every record is in.

The two bounds come from counts on an Apple M5 Pro over a table of
2 GB, against 3 million cycles allowed to a piece. The longest piece of
records, a regrowth's, took 0.64 million, and the longest piece of the
check 1.05 million. The clearing of the new index took 11.9 million, or
3 ms, as a fill of as many words does. It is over the 3 million, and
accepted: PostgreSQL's own hash table clears the buckets it grows in one
go too. A cancel waits 3 ms there and not 1.5 s.

What may run between two pieces, and what a pass left half done leaves:

- A regrowth and a clearing of a key: no other call uses the table. A
  regrowth left half done leaves a table that no call may use, since
  some links already belong to the new index. A clearing left half done
  leaves the key cleared in the records of the pieces done.
- The filling of a filter: no call changes the table or the filter's
  words. A filter left half done is not probed.
- The shared build of a filter: no one changes the table, and the
  other participants may read it. They find the filter not ready and go
  on without it. A builder that stops leaves a filter that is never
  ready.

What shows it:

- Proofs by Kani, over small tables, compare the pieces with models,
  show that a piece from a cursor of any value stays inside its blocks,
  and show that a pass ends within its most pieces.
- The links of a regrowth's records are in no proof: the harnesses that
  took them ran past their limit of 25 minutes. Tests take them in
  whole regrowths and from cursors of random values. Both run under
  Miri too, which checks every access to memory, over a few cases.
- The results of whole passes are compared with models by tests, not
  by proofs: a proof of one whole pass ran past half an hour.

The loop of a cleared key kept its machine code. In the regrowth's loop
the walk down a chain is one instruction longer, 47 against 46, and the
link of a record into its bucket three shorter, 42 against 45. Four
forms of the code were tried, and the maintainer accepted this one.

### A boundary crossed

The forecast of `relhash`'s contract, which names the changes the crate
is likely to see, did not foresee calls in pieces. The public API grew
by the resumable forms and their cursor, and grows here by one call.
The close adds calls in pieces to the forecast. The roadmap already has
an entry that asks whether the crate still holds one part,
`relhash-counts-boundary`, opened when the filters of counts went past
the forecast. The close adds this boundary there, so that one look
weighs both.

## Risks / Trade-offs

- [The model of a scan is written twice, here and in Tessera] → the
  review of either compares them; Tessera's change decides how one
  model serves both.
- [The scan in one call takes a new path] → the rule "No cost to
  Tessera" of `relhash`'s contract asks its loop over a chunk's records
  to compile no longer than today. Its procedure compares two checkouts
  of this repository in `tessera-bench`, which can take them once
  Tessera has the crates from crates.io.

## Steps

1. `scan_piece`, with `scan` over it, its documentation, the snapshot of
   the public API, its test, the every-call checks and the fuzz target.
2. Its proof against the model of a scan, and of its most pieces.
3. The tests of the passes already made that are missing: each pass in
   one call against its pieces, and the count of the pieces of a cursor
   of any value.
4. The close.

## Files

- `crates/relhash/src/table/mod.rs`,
  `crates/relhash/src/table/writer.rs`: the scan.
- `crates/relhash/src/lib.rs`: the overview of the crate, which lists
  the scan and the calls in pieces.
- `crates/relhash/src/table/proofs.rs`: its proof.
- `crates/relhash/src/table/tests/records.rs`: its test.
- `crates/relhash/src/table/tests/pass.rs`: the tests of the passes.
- `crates/relhash/src/table/tests/world.rs`,
  `crates/relhash/src/table/tests/damage.rs`,
  `crates/relhash/src/table/tests/arguments.rs`,
  `crates/relhash/fuzz/src/lib.rs`: the every-call checks and the fuzz
  target.
- `openspec/specs/relhash/public-api.txt`: the snapshot.

## Tests

- `cargo test --locked -p relhash`: the scan in pieces against the
  references that the appends gave, over tables with empty chunks and
  without chunks; the passes in one call against their pieces.
- `cargo kani -p relhash`: the scan's proof and its most pieces.
- CI's job "relhash alone": the diff of the public API.
