# Measured ABI facts

`probe.c` prints the size and field offsets of structs and the values of constants that cross the libc boundary.
`probe.sh [aarch64|x86_64|armv7]` compiles it against glibc (Debian 13) and musl (Alpine 3.21) in Docker and writes

- `glibc-ARCH.txt`: what the library is compiled against (`abi::layout!` in `crates/gcompat/src/abi.rs`),
- `musl-ARCH.txt`: the same for musl,
- `differences-ARCH.txt`: the lines that disagree. Read it before forwarding a function to musl.

Only public headers are used. To add a fact, add a line to `probe.c` and run the script for each architecture.
