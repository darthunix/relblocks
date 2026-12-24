# Contributing

The rules of work on `relhash`, `relspill` and `relkernels`, for people
and coding agents alike. They are written here and nowhere else:
[AGENTS.md](AGENTS.md), the file coding agents load by themselves, only
points to this one.

## Getting started

The crates build with the toolchain that `rust-toolchain.toml` pins.
Any change beyond a small fix goes through
[OpenSpec](https://github.com/Fission-AI/OpenSpec): what a crate
promises is a spec, and a piece of work is a change with its proposal,
design and tasks. Install the CLI and let it write the skills of your
coding agent, once in every clone:

```sh
npm install -g @fission-ai/openspec@1.13.2
openspec init --tools claude,codex
```

`openspec/` is already here, so `init` only writes the skills, which
git ignores. CI checks the specs with the version of OpenSpec named in
[ci.yml](.github/workflows/ci.yml).

## Where the knowledge is

1. [README.md](README.md): what each crate is for.
2. Each crate's documentation, `cargo doc --open`: every public item,
   what it takes and gives, who owns what and for how long, its errors,
   and the rules, layouts and limits of the API.
3. `openspec/specs/<crate>/`: `spec.md` says what the crate promises,
   and every scenario names the test that shows it. `design.md` says
   how the crate is built and why. `contract.md` holds the rules of its
   build. `public-api.txt` is the listing of its public API.
4. `openspec/changes/`: work in progress.
5. [openspec/roadmap.md](openspec/roadmap.md): work not done yet, and
   findings that wait for a decision.

The crates were made in Tessera's repository, and git keeps that
history here. Commits before the one that made this repository a
workspace of its own build only in Tessera's workspace, and the hashes
their messages cite are Tessera's.

Where a spec and another text disagree, the spec is right. Where a
spec and the code or a test disagree, do not choose silently: see
"Stop and ask".

## Building and checking

Before pushing, run what CI runs on your machine:

```sh
make rust-check                  # format, Clippy, debug and release tests
make rust-loom                   # the loom models
.github/scripts/check-specs.sh   # the specs against the repository
```

CI also runs each crate alone with its documentation, its packing and
its public API, the versions against crates.io, the proofs by Kani,
Miri, AddressSanitizer, a big-endian target, the latest stable Rust,
the fuzz targets of `relhash` and `relspill`
([fuzz.yml](.github/workflows/fuzz.yml)), the mutants of a pull
request's changed lines
([mutants.yml](.github/workflows/mutants.yml)), and an audit of the
dependencies ([audit.yml](.github/workflows/audit.yml)). Every night
it runs each fuzz target for twenty minutes
([nightly.yml](.github/workflows/nightly.yml)). The jobs that test the
vector code set `TESSERA_REQUIRE_SIMD=1`, so that a runner without the
vector set of its target fails rather than tests the row paths alone.

## When work needs an OpenSpec change

A change (`/opsx:propose` in Claude Code, `$openspec-propose` in Codex)
is required when the public API, a published layout or a promise of a
spec changes, when work on speed needs a measurement plan, or when the
work is larger than one pull request. Anything else is an ordinary
pull request. The maintainer approves twice: the proposal before any
code, and the outcome before the change is closed.

A finished change is not kept in the tree. The commit that closes it
runs `openspec archive <name>`, deletes the folder that makes under
`openspec/changes/archive/`, writes what was decided into the designs,
and puts what is left into the roadmap.

## Specs

- A spec names the public API of its crate. The rules, the layouts and
  the limits of the API are written once, in the crate's
  documentation; a requirement says what is promised in a sentence or
  two and links to the item that holds the rest,
  ``[`Item`](../../../crates/<crate>/src/<file>.rs)``. The check fails
  when the file does not declare the item.
- Every scenario ends with the test that shows it:
  ``- **Verified by:** `path::text` ``, where the text occurs in the
  file, such as a test's name. `review only — <reason>` when no test
  can show it; `pending` only in an open change.
- A spec, a design and a contract are written for a reader who knows
  nothing about the crate, in simple English: short sentences, common
  words, one thought in a sentence, every term explained where it first
  appears. They are self-contained: they cite no change, no pull
  request and no date.

## Architecture contracts

A spec says what a crate promises from outside. `contract.md` holds the
rules of its build that no test of its behavior shows, such as staying
free of any host, or one way to its memory. Each rule says what it
protects and why, and ends with how it is checked: a check in CI, a
probe, an agent's review with a procedure, or the maintainer's
question. A contract also names the changes its crate is likely to
see, and the parts each would touch.

`check-specs.sh` checks the contracts with `check-contracts.sh`, and in
a pull request against the contracts of its base: a rule keeps its
words, and its check its kind and its items, or grows. A pull request
that changes nothing but contracts and designs may change a rule; CI
warns of it, and the maintainer decides by the merge.

## Versions and releases

Each crate has a version of its own in its manifest, and follows
[SemVer](https://semver.org), as Cargo reads every version:

- Before 1.0, a change that breaks users raises the second number
  (0.1.0 to 0.2.0), and any other change the third.
- After 1.0, a break raises the first number, a new feature the second,
  and a fix the third.
- A higher least Rust version is not a break.
- 1.0 comes once users outside Tessera rely on a crate's API, and the
  maintainer decides to hold it.

`relhash`'s types are in the API of the other two, and a type of one
version of `relhash` is not that of another. So a break of `relhash`
is a break of both: they are released with it, each with its second
number raised. A crate that starts to use a new item of `relhash`
raises the lowest version of `relhash` its manifest names.

A layout that a crate's documentation publishes, such as the words of
a spill's state, the size of a record or the offsets of a block, may
be mirrored by a host in its own code, as Tessera's C headers do. A
change of such a layout is a break, as a change of the API is. The
checks of the API do not see the value of a constant, so the
changelog and the review say it.

Each crate keeps a `CHANGELOG.md` by hand, in the sections Added,
Changed, Fixed, Deprecated and Breaking, with what a user must do to
move. CI compares each crate's public API with its last version on
crates.io by `cargo-semver-checks`, and fails when it finds a change
the manifest's version is too low for, so a pull request that breaks
the API raises the numbers itself. The tool does not see every break,
such as a parameter of another type, or a new `relhash` under the other
two: the review finds those in the changes of `public-api.txt` and of
the manifests. CI also packs `relspill` and `relkernels` and builds
each with the lowest `relhash` it accepts, once crates.io has that
version.

A release is a pull request of the versions and the changelogs. Once
it is merged and CI has passed on `main`, the maintainer runs
`fuzz.yml` by hand on the commit, an hour a target, if `relhash` or
`relspill` is released. Then the maintainer tags that commit, once for
each crate, and pushes the tags, `relhash`'s first, and the others'
once crates.io lists it:

```sh
gh workflow run fuzz.yml --ref main -f seconds=3600
git tag -s relhash-v0.1.1 -m "relhash 0.1.1" <the commit>
git push origin relhash-v0.1.1
```

[release.yml](.github/workflows/release.yml) checks that the tag names
a crate and its manifest's version, that the commit is on `main`, and
that CI and the fuzzing passed on it, builds the crate from its packed
files, and publishes it through crates.io's trusted publishing, in the
environment `release`; no token of crates.io is kept. If CI or the
fuzzing has not passed yet, rerun the workflow once it has. Only the
maintainers may push, move or delete a tag `*-v*`, and the environment
admits only such tags. The trusted publisher of each crate on
crates.io names this repository, `release.yml` and `release`.

## Working with Tessera

A change of a crate alone is a pull request here, released when a user
needs it. A change that needs a crate and its caller in Tessera, such
as a kernel and the node that calls it, is made so:

1. A branch here holds the crate's half.
2. A branch of Tessera builds over it by a `[patch.crates-io]` of the
   crates, a path on the machine, or this repository by git at the
   branch's commit for Tessera's CI. Cargo reads a patch only at the
   root of a workspace, so the patch goes into the `Cargo.toml` of
   every workspace of Tessera whose lock holds a crate of this
   repository: the root's, and that of the fuzz crate of
   `tessera-parquet`, which is a workspace of its own. In each, the
   lock is updated for those crates, and `cargo metadata --locked`
   shows where each comes from. For a break, Tessera's branch names the new
   version in its manifests first: a patch of a version the manifest
   does not accept goes unused, and Cargo only warns of it. The patch
   is never merged.
3. The crate's half is reviewed, merged and released.
4. Tessera's branch drops the patch from every workspace, takes the
   release by `cargo update -p <crate>` in each, and is merged against
   it.

```toml
[patch.crates-io]
relhash = { path = "../relblocks/crates/relhash" }
relspill = { path = "../relblocks/crates/relspill" }
relkernels = { path = "../relblocks/crates/relkernels" }
```

## Documents and commits

Everything in the repository is written in English. Markdown is
wrapped at 72 columns and never runs past 80; a code block, a link or a
path that cannot be broken may run longer.

- Work reaches `main` through a pull request: CI green, the
  maintainer's review, the maintainer's merge by rebase.
- A commit is one change that builds and passes the checks by itself.
- Its message says why the change is made and reads on its own, in
  lines of 72 characters; a `Validation:` paragraph lists the checks
  run, as commands. No attribution lines of tools or agents.
- The description of a pull request is an index of evidence: the tests
  that show the behavior, the checks of unsafe code, what the change
  did to the API and the contracts, the machine code or the counts
  when a hot path changes, the risks left, and what the maintainer
  must decide.

## Stop and ask

An agent decides alone what the specs, the contracts and these rules
settle. It stops and asks, with the evidence and the ways it weighed,
when a fix changes a public API, a published layout or a rule of a
contract, when ways differ by a trade-off that no rule settles, when a
spec, a design, the code and a test disagree, and before anything that
cannot be undone: a publish, a tag, a deleted branch, rewritten
history.
