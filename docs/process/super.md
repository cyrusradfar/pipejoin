# SUPER Principles — Functional Design

SUPER is the set of code-quality principles every change to Pipejoin follows. It comes from
`~/code/super-spiral/` and is shared in spirit with `~/code/unfudged`, `~/code/intraview`,
and `~/code/rsf`.

## S — Side Effects at the Edge

I/O, `mmap`, process spawning, OS pipes, filesystem cache reads/writes, and timing live at
the runtime boundary. Core parsing, IR construction, optimization passes, and operator
logic are pure and unit-testable.

- `pipejoin-runtime` owns `mmap`, buffers, process spawning, and OS-pipe fallback.
- `pipejoin-ir` and optimization passes never touch the filesystem or environment.
- `pipejoin-jit` does file cache I/O only in its cache adapter, not in lowering logic.

## U — Uncoupled Logic

Small, focused functions and traits. Operators depend on IR and runtime traits, not on each
other. A new command implements a parser adapter and an operator/lowering trait without
editing the fusion loop or unrelated commands.

## P — Pure & Total Functions

Same input, same output. Handle every accepted input: empty streams, missing trailing
newlines, binary bytes, and malformed flags. Functions that can fail return `Result`, not
panics. No `.unwrap()` or `.expect()` in production paths.

## E — Explicit Data Flow

A pipeline is transformed through explicit typed stages:
`source -> lexer -> parser -> IR -> passes -> backend plan -> execution`.
No hidden global mutable state, no implicit format assumptions, no side channels between
operators.

## R — Replaceable by Value

Any expression can be replaced by what it computes. Pure IR transformations, deterministic
operator behavior, and content-addressed JIT cache keys derived from the normalized AST make
caching, testing, and refactoring safe.

## Applying SUPER

When reviewing a change, ask:

1. Are side effects at the edges?
2. Can each function be understood in isolation?
3. Are all inputs handled (empty, binary, missing newline, unsupported flag)?
4. Can you trace data flow linearly through the IR?
5. Could you replace any call with its return value?

See `spirals.md` for the process that uses SUPER.
