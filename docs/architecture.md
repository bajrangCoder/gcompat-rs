# How it works

## Two files

- `/lib/ld-linux-ARCH.so.1`, the **loader**. It is the interpreter named inside every glibc program, so the
  kernel starts it.
- `/lib/libgcompat-rs.so.0`, the **library**: the functions musl lacks and those it does differently.

Everything else (`libc.so.6`, `libm.so.6`, ...) is a symbolic link to the library, mostly for tools that look on
disk. musl's own loader answers those names itself.

## Starting a program

1. The kernel maps the program and our loader and jumps to our `_start`.
2. The loader relocates itself, maps `/lib/ld-musl-ARCH.so.1` as the kernel would, and copies the start block
   (arguments, environment, auxiliary vector) with two entries put in front of the environment:
   `LD_PRELOAD=/lib/libgcompat-rs.so.0` and `LD_LIBRARY_PATH=:::...:/usr/lib/gcompat-rs`. The original entries stay
   behind them; musl takes the first of each.
3. It jumps to musl's loader, which loads the program with our library in front of libc, so our symbols win.
4. The program calls `__libc_start_main`, which is ours. It takes the two entries out again, so children start
   clean, raises the default thread stack, and calls musl's version.

There is no second `execve`. `/proc/self/exe`, `argv[0]` and the process name are the program's from the start.

`/usr/lib/gcompat-rs` is for glibc builds of libraries whose layout depends on the C library. See "libstdc++".

Started by hand (`ld-linux-aarch64.so.1 program`), the loader runs musl's loader as a command, with the same
options.

## Why replace Alpine's gcompat and not build on it

gcompat 1.1.0 was measured against glibc 2.41 on aarch64:

- glibc has 3,825 public symbols and musl 1,644 of its own; 2,228 glibc names are missing from musl. gcompat
  exports 264 symbols, 228 of which are among those. Most are aliases that take one line in our manifest.
- Its loader calls `execve` again on musl's loader. After that `/proc/self/exe` points at musl's loader, and
  gcompat wraps `readlink`, `realpath` and the `exec` family to hide it. Programs that make the system call
  themselves still see the wrong path. On top of gcompat we would inherit this; the main gain of our loader
  would be lost.
- Some of its functions are wrong rather than missing (`__gamma_r_finite` runs `lgamma`; default thread stacks
  stay at musl's 128 KB, which hangs .NET). To fix them we would have to load in front of it anyway.
- It brings `libucontext` and `musl-obstack` with it, the latter under the GPL.

With all of gcompat's glibc names covered except two long double functions, depending on it would add a second
loader and a second set of overrides for no function we need. So gcompat-rs is a full replacement. Do not install
both: they own the same loader path.

## The Marksman hang

Marksman (a .NET program) started but never answered under gcompat. .NET asks before deep work whether enough
stack is left. With musl's 128 KB default thread stacks the answer is always no, so it moves the work to another
pool thread and waits, which answers no again. glibc sizes thread stacks by `ulimit -s`, normally 8 MB.

`__libc_start_main` now does the same through `pthread_setattr_default_np`: the soft limit, at most 8 MB (the
most musl allows), 2 MB when unlimited. This is address space, not memory; pages count when touched.

## Stacks

Two more differences stop programs, both found with Acode on Android:

- musl reports only the mapped part of the main thread's stack, about 130 KB at first. Dart's overflow check
  uses that, so every Flutter widget test failed. `pthread_getattr_np` reports the soft limit, as glibc does.
- The JVM starts its threads without a guard page. The kernel then merges musl's stack with a mapping next to it,
  and SELinux does not let anybody make a part of a stack executable. `pthread_create` keeps one guard page.

## Libraries loaded by path

The JVM loads `libjvm.so` by its full path, and other libraries then depend on `libjvm.so`. glibc finds the loaded
one by its SONAME. musl does so only after a search has led it to the same file. The loader therefore puts 1,024
colons, which musl skips, in front of the search path. After loading a library by path, `dlopen` writes its
directory there, looks the SONAME up without loading anything, and restores the colons.

## Forwards, overrides and the caller

`symbols.toml` drives everything. `[forward]` entries become a single jump in `build.rs`, which works for any
signature. The library links against a generated stand-in for musl's libc that has exactly musl's exported names,
so a call to something musl lacks fails at link time.

An override applies to the whole process. Where glibc and musl programs need different answers from the same
function (`regexec`, `strerror_r`, `ftw`, ...), it looks at the return address: `caller::is_glibc` finds the
object it lies in and checks whether that object asks for `GLIBC_` symbol versions.

## Loading glibc add-ons into musl programs

Alpine's own `node` or `python` can load an add-on that was built for glibc when our library is preloaded:

```bash
LD_PRELOAD=/lib/libgcompat-rs.so.0 node app.js
```

Preloading is needed because musl treats a dependency on `libc.so.6` as itself and never looks at our file. The
start code sees that the main program is a musl one and leaves its settings and environment alone.

## libstdc++

A glibc program that links to `libstdc++.so.6` gets Alpine's, which was built for musl's types. Most of it works,
but not all of it can:

- On arm64 `pthread_mutex_t` is 48 bytes in glibc and 40 in musl, so `std::filebuf` is 248 bytes in the program
  and 240 in Alpine's library. File streams can overwrite their neighbours.
- `std::ctype` reads character tables whose layout differs. Inlined code in the program reads the wrong ones.

This is the same under gcompat. The cure is a `libstdc++.so.6` (and `libgcc_s.so.1`) built for glibc, for example
from Debian's packages, in `/usr/lib/gcompat-rs`. Only programs started by our loader look there. Many
programs link libstdc++ statically and are not affected.
