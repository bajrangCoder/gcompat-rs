# Rules for gcompat-rs

gcompat-rs lets programs built for glibc run on musl (Alpine). It is a from-scratch Rust library plus a
loader. Read [docs/architecture.md](docs/architecture.md) before changing the loader or anything that runs at start.

These rules apply to people and coding agents. An `AGENTS.md` in a directory above this repository belongs to
another project and does **not** apply here.

## Commands

```bash
cargo xtask build        # library and loader into dist/ARCH (default aarch64)
cargo xtask check        # manifest, exports, tests and imports agree
tests/run.sh             # gcompat, gcompat-rs and real glibc side by side, in Docker
tests/run.sh conformance NAME   # one test, with its output
tests/addons/run.sh      # glibc add-ons in Alpine's own node and python; run tests/run.sh first
```

A change is done when `build` and `check` succeed, `tests/run.sh` reports no unexpected failures, and
`cargo fmt --check` and
`cargo clippy -p gcompat-rs -p gcompat-loader --release --target aarch64-unknown-linux-musl` are clean.

## Clean room

- Never copy, translate or paraphrase glibc source. It is LGPL, this project is MIT. Do not open it while
  working on this project, and do not give it to a coding agent.
- Allowed sources: man pages, the glibc manual, POSIX and ISO C, public headers (only for ABI facts: sizes,
  offsets, constants, prototypes), and behaviour observed by running a program on real glibc.
- The same goes for Alpine's `gcompat`, `libucontext` and `musl-obstack`: observe, do not copy.
- When a behaviour was found by observation, say so in the comment ("Observed on glibc: ...") and keep the
  observation as a test.
- Third-party code needs a licence compatible with MIT and an entry below: what, where from, version,
  licence.

Third-party code in the library and loader: none. `xtask` uses the crates `object` and `toml`; the build script
of the library uses `toml`.

## Symbols

- `symbols.toml` is the only list of what we export. One line per symbol; `cargo xtask check` fails when the
  built library, the tests and the list disagree. Steps: [docs/adding-a-function.md](docs/adding-a-function.md).
- Every exported function has a test in `tests/conformance` that names it. The test must pass on real glibc
  first and is then run against this library on Alpine. A test that fails on glibc is wrong, not strict.
- Never export a stub that pretends to succeed. Either leave the function out, or let it fail with an error the
  documentation allows. Functions left out on purpose go into `[unsupported]` with the reason. A name that has to
  exist for programs to start, but cannot work, goes into `[failing]`.
- What works only in part gets a `limits` text. `cargo xtask inspect` shows it to users.
- A failure we accept goes into `tests/expected-failures.txt` with its reason. Do not weaken a test to pass.

## ABI

- Struct sizes, offsets and constants come from `abi/glibc-ARCH.txt`, measured by `abi/probe.sh` on each
  architecture. Every `#[repr(C)]` struct that crosses the boundary is listed in an `abi::layout!` block, which
  compares it at compile time. Add missing facts to `abi/probe.c`; never type them in from memory.
- Bit fields cannot be checked that way. Cover each bit with a test.
- Look at `abi/differences-ARCH.txt` before forwarding to musl: a forward is right only when both sides agree on
  every type involved.
- `c_char`, `long double`, mutex sizes and system call numbers differ between architectures.

## Unsafe code and panics

- Every `unsafe` block has a `// SAFETY:` comment that says why it is sound here (clippy enforces the comment,
  review the reason). "The caller guarantees it" is fine for a C contract; name the contract.
- No panic may cross the C boundary. The crate is built with `panic = "abort"`, and the panic handler prints and
  aborts. That is the last resort: check lengths and arithmetic, and return an error code instead.
- No allocation before musl is initialised, in signal handlers, or in functions documented as async-signal-safe.
- Preserve `errno` when a function is documented not to change it.

## Recursion

Inside this library a call to a name we export binds to **our** version. That is how a wrapper ends up calling
itself.

- Declare C functions in `src/musl.rs` only, and never one that we export (`check` enforces both).
- To reach musl's version of an overridden function use `next!(name: fn type)`.
- Mind the indirect way: musl's `foo` may call `bar`, which we override. Compiler-generated calls to `memcpy`,
  `memset` and `strlen` are calls too.
- musl may export a function under a second name (`newlocale` and `__newlocale`). Override both.

## Overrides

An override replaces musl's function for the whole process, including musl libraries in it.

- Override only when the two libraries behave differently for the same call, and give the reason in `why`.
- Where a musl caller would be harmed by glibc's behaviour, look at the caller (`with_caller!`, `is_glibc`).
- The result for a musl caller must stay what musl documents.

## Loader

- It runs before relocation and without a libc: no static data before `relocate`, no allocation, no panics.
- Children must not see our `LD_PRELOAD` and `LD_LIBRARY_PATH` entries, and `/proc/self/exe` must stay the
  program. `tests/conformance/start_main.c` checks this.

## Style

- Tabs, `cargo fmt`. Comments say why, not what. One module per topic in `crates/gcompat/src`.
- No dependencies in the library or loader.
- Conventional commits (`feat:`, `fix:`, `test:` ...), one topic each.
- Pull requests say what was wrong, what changed and what was measured. If something was not run, say so.
- Coding agents commit, push or publish only when asked, and add no co-author lines for themselves.
