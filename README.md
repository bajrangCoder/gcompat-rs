# gcompat-rs

Runs programs built for glibc on musl systems such as Alpine Linux. It consists of a small loader and a library,
written from scratch in Rust, and replaces Alpine's `gcompat`.

**Status: experimental.** arm64 is well tested in containers, x86_64 only under emulation, 32-bit ARM is not
supported. If you need full compatibility, install a real glibc next to musl instead.

## Install

On Alpine, as root (in Acode, simply in its terminal):

```bash
wget -qO- https://raw.githubusercontent.com/bajrangCoder/gcompat-rs/main/install.sh | sh
```

This downloads the latest [release](https://github.com/bajrangCoder/gcompat-rs/releases) for arm64 or x86_64, checks
its checksum and copies it to `/lib`. Alpine's `gcompat` is removed, because both use the same loader path. Run the
command again to update.

To remove it:

```bash
wget -qO- https://raw.githubusercontent.com/bajrangCoder/gcompat-rs/main/install.sh | sh -s -- --uninstall
```

In a Dockerfile:

```dockerfile
FROM alpine:3.21
RUN apk add --no-cache libstdc++ \
 && wget -qO- https://raw.githubusercontent.com/bajrangCoder/gcompat-rs/main/install.sh | sh
```

## Use

There is nothing to set up: programs built for glibc now start as usual. Download the `linux-gnu`, `linux-arm64` or
`linux-x64` build of a program and run it.

| Error | What to do |
| --- | --- |
| `Error loading shared library libstdc++.so.6` | `apk add libstdc++` |
| `Error loading shared library NAME` | install the Alpine package that has it: `apk search so:NAME` |
| `Error relocating ...: NAME: symbol not found` | a function is missing here; please open an issue with the message |
| a C++ program crashes in file streams | it needs a libstdc++ built for glibc, see [libstdc++](docs/architecture.md#libstdc) |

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
| Tests of our own functions (`tests/conformance`) | 4 of 91 | 84 of 91, 4 skipped | 85 of 91, 6 skipped |

Compare by the first two rows. The third set was written around what this library exports, so gcompat is bound to
do badly there. Skipped tests need x86_64, a newer glibc or a processor with protection keys.

The programs are luau-lsp, Marksman, rust-analyzer, lua-language-server, Node.js, npm, Deno and Dart. Tried by hand
in Acode on Android 13: PHPantom, the Temurin JDK 21 and 25, the Eclipse Java language server and Flutter. Marksman
hangs on gcompat in some runs and answers in others.

glibc-only add-ons loaded into Alpine's own node and python (`tests/addons`):

| | gcompat | gcompat-rs | gcompat-rs, python with a glibc-built libstdc++ |
| --- | --- | --- | --- |
| 7 `.node` add-ons, 9 Python wheels | 13 of 16 | 15 of 16 | 16 of 16 |

x86_64 passes 86 of the 91 conformance tests under emulation, real glibc 87. Real programs have not been
tried there. Details are in [docs/porting.md](docs/porting.md).

## Known limits

These come from musl and cannot be fixed in a layer on top of it:

- `dlclose` never unloads a library.
- `dlmopen` cannot create a new namespace and fails when asked to.
- Constructors do not receive `argc`, `argv` and `envp`.
- `pthread_cancel` does not run C++ destructors or `-fexceptions` cleanup handlers. `pthread_exit` does.
- There are 128 thread-specific keys instead of 1,024.
- Only the C and UTF-8 locales exist, and number parsing ignores the locale.
- `dlvsym` ignores the version.
- There is no NSS. Users, groups, netgroups, aliases and the like come from the files in `/etc`, not from LDAP.

Every public symbol of glibc 2.44 is in musl, in this library or on a list of names left out on purpose. Those are
184, about half of them internals of glibc's stdio; [symbols.toml](symbols.toml) gives the reason for each. A
further 243 only serve programs linked against very old versions of glibc. `cargo xtask gap` counts them.

These could be improved:

- The C23 maths functions, long double Bessel functions, on x86_64 everything for `_Float128` and, on arm64, `expl`, `logl`, `powl` and similar are
  accurate but slow: roughly 2 to 25 microseconds a call.
- Some functions work only in part, for example `getaddrinfo_a`, `register_printf_specifier` and `mallinfo2`. The
  `limits` texts in `symbols.toml` say how.

## Build from source

You need Rust 1.99 or newer, but no C compiler. Building works on Linux and macOS.

```bash
rustup target add aarch64-unknown-linux-musl
```

```bash
cargo xtask build && tools/package.sh
```

Copy `dist/gcompat-rs-aarch64.tar.gz` and `install.sh` to the Alpine system and run
`sh install.sh --archive gcompat-rs-aarch64.tar.gz`. For x86_64, add the target `x86_64-unknown-linux-musl`, build
with `--arch x86_64` and package with `tools/package.sh x86_64`.

A pushed tag `v*` builds both architectures and publishes them as a release.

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
