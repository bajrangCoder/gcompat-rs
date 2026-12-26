# Adding a function

## When a new glibc comes out

1. Get its libraries (`libc.so.6`, `libm.so.6`, `libresolv.so.2`, `libanl.so.1`, `ld-linux-*.so.1`, ...; leave
   out `libcrypt`, which is a separate project), for example from `debian:sid`, and record the symbols:

   ```bash
   cargo xtask dump path/to/glibc/lib*.so.* > data/glibc-2.44-aarch64.txt
   ```

2. See what is new:

   ```bash
   cargo xtask gap data/glibc-2.44-aarch64.txt --since data/glibc-2.41-aarch64.txt
   ```

   Without `--since` it lists everything that musl and this library lack. `check` always uses the newest dump.

To see what one program needs instead:

```bash
cargo xtask inspect path/to/program --root path/to/alpine-root
```

It also lists missing *weak* symbols. The loader says nothing about those; the program just sees a null pointer.

## Per function

1. **Get the line for `symbols.toml`.**

   ```bash
   cargo xtask add openat2 --test glibc_2_44
   ```

   It fills in the first glibc version and picks the section. If musl has the same function under another name
   and `abi/differences-*.txt` shows no difference in its types, use `--forward NAME`; then no code is needed.
   `rust = ["x86_64"]` in a forward says that this architecture needs code all the same, as for `_Float128`.

2. **Write the test first**, in `tests/conformance/TEST.c`, with the macros from `check.h`. Several related
   functions can share a file. `CALL(type, name)` finds a function at run time, so the test compiles with older
   headers. `all_types.h` calls a function once per floating type. Extra compiler flags go in a line `// cflags: ...`.

3. **Run it on real glibc.** `tests/run.sh conformance TEST` shows all three setups. For functions newer than
   the reference image:

   ```bash
   GLIBC_BASE=debian:sid tests/run.sh conformance TEST
   ```

   Fix the test until glibc passes. What you learn there is the specification.

4. **Write the function** in the matching module of `crates/gcompat/src`:

   ```rust
   /// What is special about it.
   #[unsafe(no_mangle)]
   unsafe extern "C" fn name(p: *mut c_char, n: usize) -> c_int {
       // SAFETY: `p` has `n` writable bytes by contract.
       unsafe { ... }
   }
   ```

   A plain system call is one line in `syscalls.rs`, a `_chk` function one line in `fortify.rs`. Follow the rules
   on clean-room work, struct layouts and recursion in [AGENTS.md](../AGENTS.md).

5. **Build, check, run.**

   ```bash
   cargo xtask build && cargo xtask check && tests/run.sh
   ```

If it cannot be done correctly, add it to `[unsupported]` with the reason and stop there.
