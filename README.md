# relblocks

Parts of a batch executor for any database, in Rust. A batch executor
runs a query over groups of rows kept by columns, rather than a row at
a time; these crates are the parts of one that do not depend on the
database around them. Each is released on crates.io on its own.

```
   relspill        relkernels
       \               /
        +---- relhash -+
```

- [`relhash`](crates/relhash): a hash table for the joins and the
  groupings, in memory its caller gives, that one process or several
  over shared memory can use, and that gives an error, never a crash,
  for bytes that are not a table.
- [`relspill`](crates/relspill): what a join, a grouping or a sort
  decides and writes when it outgrows its memory and spills to
  temporary files: the plan of each level, the bytes of the files and
  their checks when they come back. It reads and writes no file
  itself: its caller does.
- [`relkernels`](crates/relkernels): the inner loops over a batch of
  rows: integers, sets of constants, counts, casts, decimals and
  strings, with NEON and AVX2 where they pay.

`relspill` and `relkernels` build on `relhash` and name its types. The
crates were made for [Tessera](https://github.com/musivum/tessera),
batch execution for PostgreSQL, and depend on nothing of it.

## Using them

Once a crate is released on crates.io, as its changelog says, a
project takes it so:

```toml
[dependencies]
relhash = "0.1"
relspill = "0.1"
relkernels = "0.1"
```

Each crate's page on crates.io and docs.rs is its guide: what each
item is for, what it takes and gives, who owns what, its errors, and
examples. `openspec/specs/<crate>/` says what each crate promises and
how it is built.

## Versions

Each crate has a version of its own and follows SemVer: before 1.0 a
break raises the second number, any other change the third. A type of
one version of `relhash` is not that of another, so a break of
`relhash` is released with a new second number of the other two.

A host may mirror in its own code a layout that a crate's
documentation publishes, as Tessera's C headers mirror the words of a
spill's state and the offsets of a block. A change of such a layout is
a break, as a change of the API is.

## History

The crates were made in Tessera's repository, and this one keeps
their history: the commits of their code, of their specs, and of the
changes that made the specs. Those commits build only in Tessera's
workspace, and the hashes their messages cite are Tessera's; from the
commit that made this repository a workspace of its own, every commit
builds here.

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) holds the setup, the checks to run
and the rules of work, for people and coding agents alike.

## License

BSD-2-Clause: see [LICENSE](LICENSE).
