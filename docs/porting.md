# Other architectures

| | build | tests |
| --- | --- | --- |
| aarch64 | yes | all, on real hardware |
| x86_64 | yes | `tests/run.sh conformance` under emulation on arm64; real programs and add-ons not tried |
| armv7 (32-bit) | no | |

`cargo xtask build --arch x86_64` needs the Rust target `x86_64-unknown-linux-musl`. `ARCH=x86_64 tests/run.sh
conformance` runs its tests.

## State of x86_64

67 of 74 conformance tests pass; real glibc passes 68 in the same place, and skips do not count. Of the failures

- 4 (`close_range`, `mount_api`, `pidfd_spawn`, `syscalls`) fail with real glibc too: the emulator lacks the system
  calls. They have to be repeated on a real x86_64 machine. One baseline test, `close_range`, fails for the same
  reason, and `dlvsym` names an arm64 version, so it fails on glibc.
- 3 (`cancel_unwind`, `constructor_args`, `cxx_streams`) are the accepted ones from arm64.

A `libstdc++.so.6` built for glibc does **not** load yet, so the cure for `cxx_streams` is missing here:

- It needs `strtof128`. (`strfromf128` and the `_Float128` maths exist.) On arm64 `long double` has 128 bits and musl's functions do. On x86_64 it
  has 80, so the two need code of their own.
- Debian's `libgcc_s.so.1` refers to its own `__cpu_model` and `__cpu_indicator_init` under a hidden symbol version,
  which musl does not resolve.

## What a new architecture needs

1. `abi/probe.sh ARCH`: sizes, offsets and constants. The build compares every struct with them.
2. `data/musl-1.2.5-ARCH.txt` and `data/glibc-2.41-ARCH.txt` from `cargo xtask dump`.
3. `crates/loader/src/arch.rs`: `_start`, system calls, relocation type, the musl loader's path.
4. Assembly in the library: `ucontext.rs`, `classify.rs` (long double), `fenv.rs`, `caller.rs`, and the jumps in
   `build.rs`.
5. System call numbers in `abi.rs`, and names in `xtask/src/build.rs` and `main.rs`.

The compiler lists most of the missing places.

## 32-bit ARM in particular

- The loader reads 64-bit ELF headers and `RELA` tables; ARM has 32-bit headers and `REL`.
- `time_t` is 32 bits in glibc's default ABI and 64 bits in musl since 1.2. Every function with a time in a
  struct (`stat`, `timespec`, `timeval`, ...) needs a converting version, next to glibc's own `*64` and `*_time64`
  names. This is most of the work.
- `off_t` is 32 bits without `_FILE_OFFSET_BITS=64`, so `lseek` and `lseek64` are different functions.
- C++ unwinding uses ARM's own tables and `__aeabi_*` helpers.
- `long double` is `double`, which makes that part simpler.
