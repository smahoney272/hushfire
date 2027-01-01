# 0018. Packs script in Rhai

- Status: Accepted. [ADR 0105](0105-scripts-calculate.md) replaces its host calls: a script is a calculation, its limits are fixed for now, and the browser's engine leaves scripts out
- Date: 2026-12-16

## Context

Packs need a scripting language for mechanics that the ability language and the standard library
can't express: levels 2 and 3 in
[game-model section 3](../design/game-model.md#3-extending-four-levels-and-builders). Scripts come
from pack authors we don't control. They run inside the pure engine (invariant 2), on the server
and in the browser, so the language must be deterministic, must not reach the clock, randomness,
files or the network, must be stoppable without crashing the host, and must not make the app's
download much larger.

ADR 0001 named Rhai as the leading candidate. A trial, since
deleted, wrote three hard cases (a vote-order twist,
a bidding phase and a misinformation case) in Rhai and in Starlark, against the same toy engine,
along with hostile scripts and common beginner mistakes.

## Decision

- **Pack scripts are written in Rhai,** embedded through `Engine::new_raw` with only the packages
  we add back. Floats, the clock, modules, custom syntax and `eval` are compiled out or disabled.
- **Every script runs under limits** on operations, call depth, string length and collection size,
  set by the engine and adjustable by instance operators within a ceiling.
- **Scripts reach the game only through host calls** that mirror the ability language's parts.
  They read through the appearance and knowledge layers and ask for effects. They never change
  state directly.
- **We own the error messages.** Rhai's typed errors are mapped to our own translated messages
  with the line, a caret and "did you mean" suggestions, written for non-programmers.
- **Builds pin Rhai's hashing seed** (`RHAI_HASHING_SEED`), so builds are reproducible.

## Consequences

- About 255 KB (gzip) is added to the browser engine, and 42 crates, all under allowed licences.
- Rhai's syntax is brace-based, like JavaScript or Rust, which is less familiar to newcomers than
  Python's. The rule builder and block editor, which generate scripts, matter more as a result.
- The error layer is our work to build and maintain, and it needs tests in its own right.
- Rhai's limits count operations, not time, so limits are deterministic: the same script stops at
  the same point on every machine, and replays agree.
- A later switch of language would mean migrating every scripted pack, so the host API, not the
  language, is the stable surface packs rely on.

## Alternatives considered

- **Starlark (starlark-rust).** Python-like and familiar, with clearly better error messages and a
  language without `while`. But in the trial a three-line script that doubles a string panicked
  the host, its heap limit is checked only periodically, and its maintainers say it isn't
  designed to resist malicious code. It also added 906 KB (gzip) and 175 crates. We'd reconsider
  if those change.
- **No general scripting in version 1.** Only the ability language and Rust modules, with new
  mechanics arriving in releases. Safest and smallest, but every unusual game waits for a
  release, against ADR 0008's intent that packs can script what the library lacks.
- **WebAssembly modules as scripts.** Any source language and strong isolation, but authors would
  need a compiler toolchain, and reviewing a compiled module is much harder than reviewing a
  script.
- **Lua or JavaScript engines (not trialled).** Popular, but the mature engines are written in C,
  which complicates the pure-Rust WebAssembly build and deterministic limits. The pure-Rust
  engines, such as piccolo and Boa, are less mature than Rhai.
