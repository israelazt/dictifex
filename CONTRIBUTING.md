# Contributing to Dictifex

Thanks for wanting to help. Before opening a change:

1. `powershell -File tools/check.ps1` must pass (format, clippy with no warnings, tests and the
   architecture tests).
2. One change per commit, with the application working after each one. The message says what
   changes, as a person would read it.
3. Read `ARCHITECTURE.md`: where each thing goes. Logic goes in `dictifex-domain` (with tests),
   whatever touches the system goes behind a port, and the binary only wires.

Documentation is written in English.

## Design rules

- **KISS**: functions under 50 lines, with early returns; no generality nobody asked for.
- **DRY**: a piece of data, a rule or a format is written once. A type built in more than three
  places has `Default`.
- **SOLID**: modules with one reason to change, small ports, implementations that honour the whole
  contract, and dependencies (paths, time, registry) as parameters.
- No `unwrap()` outside tests; errors say what to do.
- `unsafe` only in `dictifex-platform`, each block with its `// SAFETY:` line.

## Refactoring

A refactor does not change behaviour: the existing tests pass untouched, and if it concerns drawing
or an output format, compare before and after.

## What touches the user's system

Propose from evidence, explain, show a preview, keep a copy and allow undoing. Tests that write
(registry, files) use a scratch branch or folder and leave it empty.

## The interface

Components, colours and typefaces come from [Fexarium Kit](https://github.com/israelazt/fexarium-kit).
What the kit lacks is fixed in the kit, not here. Own colours and measures go only in
`crates/dictifex-ui/src/tokens.rs`. Icons are always Lucide: they are named in `icons.rs` and the
font is cut again with the kit's script (the command is in `THIRD_PARTY.md`).
