# Spec Delta

## ADDED Requirements

### Requirement: The passes over a whole table in pieces
The regrowth, the clearing of a key, and the filling and the shared
build of a Bloom filter SHALL each have a resumable form, one bounded
piece a call over a cursor its caller holds, which takes no memory; the
pass in one call SHALL be that form run to its end. The scan of a
table's records SHALL also have a form that stops at the end of a
chunk; the scan in one call SHALL be that form, over the same cursor,
repeated until its output is full or no record is left. The
documentation of [`Pass`](../../../crates/relhash/src/table/pass.rs),
[`TableMut`](../../../crates/relhash/src/table/mod.rs),
[`Table`](../../../crates/relhash/src/table/mod.rs) and
[`SharedFilter`](../../../crates/relhash/src/table/bloom.rs) SHALL hold
the rules of each form: its cursor, its pieces and their bounds, what
may run between two pieces, and what a pass left half done leaves.

#### Scenario: A pass in pieces gives the result its model says
- **WHEN** a resumable pass runs over any table within the bounds of
  its tests or its proofs, one piece a call
- **THEN** the pieces are no more than the bound of the pass; a
  participant that finds a shared filter claimed by another ends its
  pass there, having built nothing; and any other pass that ends without
  an error visits every record of every chunk once and in order, and
  leaves what a model written apart from the code says. A cleared key is
  0 in every record, and every other byte of the chunks is as it was.
  After a regrowth the new index finds every record by its keys, those
  of equal keys next to each other in their chain, and the chunks are as
  they were but for the links of the chains. A filter holds the bits of
  every record's hash and no others
- **Verified by:**
  `crates/relhash/src/table/tests/pass.rs::a_key_cleared_in_pieces_is_the_model`;
  `crates/relhash/src/table/tests/pass.rs::a_regrowth_in_pieces_is_the_model`;
  `crates/relhash/src/table/tests/pass.rs::a_filter_filled_in_pieces_is_the_model`;
  `crates/relhash/src/table/tests/pass.rs::a_shared_filter_built_in_pieces_is_the_model`;
  `crates/relhash/src/table/tests/filter.rs::a_hash_sets_the_bits_the_rule_gives`;
  `crates/relhash/src/table/proofs.rs::a_piece_of_the_walk_is_the_model`;
  `crates/relhash/src/table/proofs.rs::a_shared_filter_is_claimed_and_published_in_one_piece_each`;
  `crates/relhash/src/table/proofs.rs::a_pass_ends_within_the_most_pieces`

#### Scenario: A pass in one call is its pieces
- **WHEN** equal tables, and for a shared build equal filters, claimed
  by another participant or not, are given to a pass in one call and to
  its resumable form, one piece a call
- **THEN** both leave the same chunks, the same index and the same
  filter, and give the same result: the count of records of a cleared
  key, and whether a shared filter was built; the clearing of a key
  leaves the index as it was, and the build of a filter the index and
  the chunks
- **Verified by:** pending

#### Scenario: A scan in pieces gives the scan's records
- **WHEN** the scan that stops at the end of a chunk runs over any
  table within the bounds of its test or its proof, one piece a call
- **THEN** it visits every record of every chunk once and in order, as
  a model of a scan says, written apart from the code, and as the scan
  in one call does; a call reads no byte of more than one chunk, its
  header among them, tells a chunk without records from the end of the
  scan, and leaves a cursor from which the next call goes on; and the
  table stays as it was
- **Verified by:** pending

#### Scenario: A cursor no pass wrote
- **WHEN** a resumable pass is given a cursor of any value
- **THEN** it fails, as a wrong call when the check of the cursor
  refuses it; or it ends after a count of pieces bounded by the table's
  chunks and bytes; and it reads and writes no memory but the table's
  blocks, the cursor and the outputs its caller gives
- **Verified by:**
  `crates/relhash/src/table/tests/arguments.rs::each_wrong_argument_names_its_rule`;
  `crates/relhash/src/table/tests/pass.rs::a_cursor_of_any_value_ends_or_fails`;
  `crates/relhash/src/table/proofs.rs::a_cursor_that_passes_its_check_lies_in_its_phase`;
  `crates/relhash/src/table/proofs.rs::a_pass_ends_within_the_most_pieces`;
  `crates/relhash/src/table/proofs.rs::a_cleared_key_from_any_cursor_stays_in_its_blocks`;
  `crates/relhash/src/table/proofs.rs::a_regrowth_from_any_cursor_stays_in_its_blocks`;
  `crates/relhash/src/table/proofs.rs::a_filter_from_any_cursor_stays_in_its_blocks`;
  `crates/relhash/src/table/proofs.rs::a_shared_filter_from_any_cursor_stays_in_its_blocks`

#### Scenario: A shared filter built in pieces in the model
- **WHEN** the participant that claimed a shared filter adds, in two
  pieces, records whose hashes set different bits, while another
  participant probes; and when the claimant stops after the first piece
- **THEN** the other never finds the filter ready before the second
  piece, and both hashes pass once it is; and a filter whose claimant
  stopped is never ready
- **Verified by:**
  `crates/relhash/src/table/loom/filter.rs::a_filter_built_in_pieces_is_ready_only_whole`;
  `crates/relhash/src/table/loom/filter.rs::a_build_left_half_done_is_never_ready`
