# DOX framework

- DOX is highly performant AGENTS.md hierarchy installed here
- Agent must follow DOX instructions across any edits

## Purpose

The bash implementation the Rust toolkit replaces, kept as the reference the
Rust code was checked against.

## Ownership

Everything in this folder is retired. The scripts are not wired into CI, are
not discovered by anything, and are not run by the toolkit. They stay here
because they explain the file formats and the reasoning behind them, and
because `test-e2e.sh` compares the Rust output with theirs byte for byte.

## Local Contracts

- **Do not extend these scripts.** A change here has nowhere to be exercised.
- **Do not delete them either.** They are the reference for the byte parity
  check, and they carry the reasoning that is not written down anywhere
  else.
- The shared helpers are in `lib/` (`common.sh` for logging, packages and
  the snapshot semantics; `discovery.sh` for the device detection).

## Work Guidance

- When the Rust code and a script here disagree about a file format, the
  script is the specification: the Rust code has to produce the same bytes.
- When a behaviour was a bug in the bash version, the Rust version may fix
  it, and the test that proves the fix belongs in the Rust test suite.

## Verification

- `../test-e2e.sh` runs these scripts side by side with the Rust toolkit
  and compares the results.
