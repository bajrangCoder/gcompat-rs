# gcompat-rs

Runs programs built for glibc on musl systems such as Alpine Linux. It consists of a small loader and a library,
written from scratch in Rust, and replaces Alpine's `gcompat`.

**Status: experimental.** arm64 is well tested in containers, x86_64 only under emulation, 32-bit ARM is not
supported. If you need full compatibility, install a real glibc next to musl instead.

## Install

You need Rust 1.99 or newer, but no C compiler. Building works on Linux and macOS.

```bash
rustup target add aarch64-unknown-linux-musl
```

```bash
cargo xtask build
```

On the Alpine system, remove `gcompat` if it is installed (both use the same loader path), then copy the files:

```bash
cp -a dist/aarch64/lib/* /lib/
```

For x86_64, add the target `x86_64-unknown-linux-musl`, build with `--arch x86_64`, and copy
`dist/x86_64/lib/` to `/lib/` and `dist/x86_64/lib64/` to `/lib64/`.

## Use

glibc programs now start as usual. C++ programs that use the system's `libstdc++` may also need one built for
glibc, see [libstdc++](docs/architecture.md#libstdc).

To load a glibc-only add-on into a musl program, such as a `.node` file into Alpine's own node:

```bash
LD_PRELOAD=/lib/libgcompat-rs.so.0 node app.js
```

To see beforehand which glibc functions a program would lack:

```bash
cargo xtask inspect path/to/program
```

## Results

Measured in December 2026 on arm64 with Alpine 3.21 (musl 1.2.5) in Docker. The reference is Debian 13 with
glibc 2.41.

| | gcompat 1.1.0 | gcompat-rs | real glibc |
| --- | --- | --- | --- |
| Behaviour tests (`tests/baseline`) | 15 of 28 | 26 of 28 | 28 of 28 |
| Real-program checks (`tests/programs`) | 3 to 4 of 11 | 11 of 11 | 11 of 11 |
| Tests of our own functions (`tests/conformance`) | 4 of 74 | 70 of 74, 1 skipped | 71 of 74, 3 skipped |

Compare by the first two rows. The third set was written around what this library exports, so gcompat is bound to
do badly there. The skipped test needs a newer glibc.

The programs are luau-lsp, Marksman, rust-analyzer, lua-language-server, Node.js, npm, Deno and Dart. Marksman
hangs on gcompat in some runs and answers in others.

glibc-only add-ons loaded into Alpine's own node and python (`tests/addons`):

| | gcompat | gcompat-rs | gcompat-rs, python with a glibc-built libstdc++ |
| --- | --- | --- | --- |
| 7 `.node` add-ons, 9 Python wheels | 13 of 16 | 15 of 16 | 16 of 16 |

x86_64 passes 67 of the 74 conformance tests under emulation, where real glibc passes 68. Real programs have not
been tried there. Details are in [docs/porting.md](docs/porting.md).

## Known limits

These come from musl and cannot be fixed in a layer on top of it:

- `dlclose` never unloads a library.
- `dlmopen` cannot create a new namespace and fails when asked to.
- Constructors do not receive `argc`, `argv` and `envp`.
- `pthread_cancel` does not run C++ destructors or `-fexceptions` cleanup handlers. `pthread_exit` does.
- There are 128 thread-specific keys instead of 1,024.
- Only the C and UTF-8 locales exist, and number parsing ignores the locale.
- `dlvsym` ignores the version.
- There is no NSS, so no LDAP or netgroups.

These could be improved:

- Of glibc 2.41's 3,825 public symbols, 273 are in neither musl nor this library: parts of the
  resolver, databases such as `/etc/aliases`, stdio internals and rarely used functions.
  `cargo xtask gap data/glibc-2.41-aarch64.txt` lists them. 87 more are left out on purpose, with the reason in
  [symbols.toml](symbols.toml).
- The C23 maths functions, long double Bessel functions and, on arm64, `expl`, `logl`, `powl` and similar are
  accurate but slow: roughly 2 to 25 microseconds a call.
- Some functions work only in part, for example `getaddrinfo_a`, `register_printf_specifier` and `mallinfo2`. The
  `limits` texts in `symbols.toml` say how.

## Contributing

Read [AGENTS.md](AGENTS.md) first. It holds the rules for people and coding agents alike. The most important one:
**never copy or translate glibc source code**, and do not consult it while working on this project.

- [Adding a function](docs/adding-a-function.md)
- [How it works](docs/architecture.md), and why it replaces gcompat instead of building on it
- [Other architectures](docs/porting.md)

The tests need Docker:

```bash
tests/run.sh
```

## Licence

[MIT](LICENSE)
