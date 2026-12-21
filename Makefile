CARGO ?= cargo

.PHONY: rust-check rust-loom rust-mutants

# Format, Clippy, the tests in debug and in release, relhash without its
# feature alloc, and its documentation so.
rust-check:
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace --all-targets --locked -- -D warnings
	$(CARGO) test --workspace --locked
	$(CARGO) test --workspace --locked --release
	$(CARGO) test --locked -p relhash --no-default-features
	RUSTDOCFLAGS="-D warnings" $(CARGO) doc --locked -p relhash --no-default-features --no-deps

# Every mutant of the crates (.cargo/mutants.toml): hours; CI runs the
# mutants of a pull request's changed lines, and all of them on request.
rust-mutants:
	$(CARGO) mutants --workspace --jobs 4

# The loom models of the hash table's concurrent protocol, in relhash,
# and of the phases, rounds and words of a spill over it, in relspill; a
# target directory of its own, since --cfg loom rebuilds every crate.
rust-loom:
	RUSTFLAGS="--cfg loom" LOOM_MAX_PREEMPTIONS=3 CARGO_TARGET_DIR=target/loom \
		$(CARGO) test -p relhash -p relspill --lib --release --locked loom::
