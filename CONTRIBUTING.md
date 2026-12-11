# Contributing to opentank

opentank is a modern engine for Tanktics (DMA Design, 1999), written in Rust. All game data comes
from the player's own copy of the retail CD.

## Rules

- **No game data in the repository.** Not in tests, fixtures, snapshots, docs or screenshots. Tests
  use synthetic data, or read the real disc only when `OPENTANK_IMAGE` points at a copy, and assert
  counts, sizes and hashes.
- **No decompiler output.** What a disassembler or decompiler prints never goes in the repository.
  Write the behaviour taken from `tanktics.exe` in words, in the doc block of the code that
  reproduces it. Addresses of the executable stay out of the source; `docs/differences.md` is the
  one place that cites them.
- **Bad data is an error.** The readers reject malformed input and check magic values, versions
  and sizes even where the original never did. Every place opentank differs from the original goes
  in [docs/differences.md](docs/differences.md).
- **Docs stand on their own.** Nothing committed points at paths on your machine. Say what was
  observed in the game data or `tanktics.exe` and name the file.

## Code

- **Enums for closed sets.** Eras, chunk numbers, part kinds, object classes and the like are
  enums with a `TryFrom` from the raw value. Bare integers do not stand in for them.
- **No magic numbers.** Sizes, offsets, counts, limits, masks and sentinels are named constants.
  Group them: associated constants on the type they describe, or one named block per module, with
  a record's field offsets together.
- **Traits where types share a shape.** A fixed-size record read from a table, a format parsed
  from bytes and a disc source are each one trait with several implementors. A trait with one
  implementor needs a reason.
- **Bit manipulation goes through names.** Flag bytes are `bitflags` types and packed fields are
  read through named accessors. A bare shift or mask, such as `>> 2` standing in for a divide by
  4, causes headaches, bugs and slow work. Write the arithmetic, or name the shift.
- **Independent work runs in parallel.** Loading, parsing, hashing and encoding use `rayon` where
  the items do not depend on each other. Output order and error reporting stay the same whichever
  thread finishes first.
- **The original's float arithmetic lives in `tt-maths`.** Its helpers keep the order of the
  original's roundings, and the simulation's floats stay to the IEEE basic operations, which
  `clippy.toml` holds it to: `sqrt`, `powi`, `sin` and the like are refused outside the code that
  allows them with a reason. Those operations give the same bits on x86-64 and AArch64; a 32-bit
  x87 build is not supported.
- **The simulation is closed.** A step reads and writes the simulation's state (`Sim`) alone
  and takes its input as a value: the step's `Inputs`, the frame's `FrameReport` and what the
  frame `Observed`. Nothing under `tt_world::local`, the local seat's keys, steering, chosen
  tanks, speech, panel calls and view test, is read by a step.
- **Files stay under 1,000 lines.** Split a module before it gets there. CI fails on a longer
  `.rs` file.
- **Large test sets live beside the code.** A module with more than a screenful of tests keeps
  them in a sibling file, `foo/tests.rs` for `foo.rs` or `foo/mod.rs`, behind
  `#[cfg(test)] mod tests;`.
- **Snapshots for structured output.** Tests on synthetic data use `insta` snapshots in place of
  long field-by-field assertions. Snapshots never hold game data.
- **Real data is pinned by hash.** Parsed tables, levels and, later, sim state have a stable hash,
  and tests against the real disc assert that hash and a few counts.
- The workspace enables `clippy::pedantic` and CI denies warnings. Fix the lint; a scoped
  `#[allow]` needs a one-line reason.
- Rust 1.100, pinned in `rust-toolchain.toml` and used by CI.

## Comments

- Public functions, methods and types get a doc block saying what a caller needs to know, and it
  stops there.
- Comments go only where the code's structure does not already say it: bit fields and
  `tanktics.exe` quirks. Leave out comments that restate the code or record what changed.
- Ids, sizes, counts and offsets into data files are decimal inside a named constant. A number
  the original game gives a thing goes in the doc of its name, as in "Move (id 7)".
- British English everywhere. Identifiers from American-spelled APIs stay as they are.

## Tests against the real game

Most tests use synthetic data. The rest are `#[ignore]`d and need `OPENTANK_IMAGE` set to an MDS
or CUE image of your own disc:

```sh
OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test --workspace -- --ignored
```

## Development commands

The `dev` feature, off by default, adds two commands the player's build leaves out: `model`, which
draws one of the game's 3D models to a PNG file, and `play`, which takes a level to start at once
and `--steps`, `--view` and `--tough`:

```sh
cargo run --features dev -- play 12 --steps 500 --view 2704,1365
cargo run --features dev -- model modern 3 --output tank.png
```

## Commits

Conventional commits (`feat(formats): ...`, `fix(assets): ...`, `docs: ...`), brief, one concern
each. Before handing work back, run both builds, with and without the `dev` feature, and the docs:

```sh
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
```
