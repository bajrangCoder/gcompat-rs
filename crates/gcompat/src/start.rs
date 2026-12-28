//! What has to happen before a glibc program's own code runs.
//!
//! A glibc program enters through `__libc_start_main`, which musl also exports.
//! Our version runs before any constructor. A musl program gets here too when
//! somebody preloads this library to load glibc add-ons; it keeps musl's
//! settings and its LD_PRELOAD.

use crate::caller::is_glibc;
use crate::next::next;
use crate::{abi, cxa, musl};
use core::ffi::{c_char, c_int, c_ulong, c_void};
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicUsize, Ordering::Relaxed};

type Main = unsafe extern "C" fn(c_int, *mut *mut c_char, *mut *mut c_char) -> c_int;
type Hook = Option<unsafe extern "C" fn()>;
type Start = unsafe extern "C" fn(Main, c_int, *mut *mut c_char, Hook, Hook, Hook) -> c_int;

static MAIN: AtomicUsize = AtomicUsize::new(0);

#[unsafe(no_mangle)]
static __libc_stack_end: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

/// The entries that the loader adds; must match its LIBRARY, ROOM and DIRECTORY.
const PRELOAD: &[u8] = b"LD_PRELOAD=/lib/libgcompat-rs.so.0";
const PATH: &[u8] = b"LD_LIBRARY_PATH=";
const DIRECTORY: &[u8] = b"/usr/lib/gcompat-rs";
pub const ROOM: usize = 1024;

/// The room at the front of the search path that musl uses, or null when our
/// loader did not start the program.
pub static SEARCH: AtomicPtr<u8> = AtomicPtr::new(core::ptr::null_mut());
/// The program's arguments, which lie in the main thread's stack.
pub static ARGUMENTS: AtomicUsize = AtomicUsize::new(0);

#[unsafe(no_mangle)]
unsafe extern "C" fn __libc_start_main(
	main: Main,
	argc: c_int,
	argv: *mut *mut c_char,
	init: Hook,
	fini: Hook,
	ldso: Hook,
	stack_end: *mut c_void,
) -> c_int {
	set_stack_end(stack_end);
	ARGUMENTS.store(argv as usize, Relaxed);
	let next = next!(__libc_start_main: Start);
	if !is_glibc(main as usize) {
		// SAFETY: the arguments are the program's own.
		unsafe { return next(main, argc, argv, init, fini, ldso) }
	}
	// SAFETY: still single-threaded, and the environment follows argv.
	unsafe { restore_environment(argv.add(argc as usize + 1)) };
	raise_thread_stack();
	MAIN.store(main as usize, Relaxed);
	// SAFETY: the arguments are the program's own. musl ignores the hooks and
	// runs the constructors itself.
	unsafe { next(run, argc, argv, init, fini, ldso) }
}

/// Programs that are not position-independent hold this variable themselves, in
/// the part of their data that musl has made read-only by now.
fn set_stack_end(v: *mut c_void) {
	const AT_PHDR: c_ulong = 3;
	const AT_PHNUM: c_ulong = 5;
	const AT_PAGESZ: c_ulong = 6;
	const PT_PHDR: u32 = 6;
	const PT_GNU_RELRO: u32 = 0x6474_e552;
	const READ: c_int = 1;
	const WRITE: c_int = 2;
	let at = &raw const __libc_stack_end as usize;
	// SAFETY: the kernel gives the address and number of the program's headers.
	// Only the page that holds the variable changes, and no other thread exists.
	unsafe {
		let page = musl::getauxval(AT_PAGESZ) as usize;
		let first = musl::getauxval(AT_PHDR) as *const abi::Phdr;
		let headers = if first.is_null() { &[] } else { core::slice::from_raw_parts(first, musl::getauxval(AT_PHNUM) as usize) };
		let find = |kind| headers.iter().find(|p| p.kind == kind);
		let base = find(PT_PHDR).map_or(0, |p| (first as usize).wrapping_sub(p.vaddr));
		// The same rounding as in the loader.
		let closed = find(PT_GNU_RELRO).is_some_and(|p| {
			let from = base.wrapping_add(p.vaddr);
			(from & !(page - 1)..(from + p.memsz) & !(page - 1)).contains(&at)
		});
		let start = (at & !(page - 1)) as *mut c_void;
		if closed && musl::mprotect(start, page, READ | WRITE) != 0 {
			return;
		}
		__libc_stack_end.store(v, Relaxed);
		if closed {
			musl::mprotect(start, page, READ);
		}
	}
}

unsafe extern "C" fn run(argc: c_int, argv: *mut *mut c_char, envp: *mut *mut c_char) -> c_int {
	// SAFETY: MAIN holds the program's main function, stored above.
	unsafe {
		let main = core::mem::transmute::<usize, Main>(MAIN.load(Relaxed));
		exit(main(argc, argv, envp))
	}
}

static STATUS: AtomicI32 = AtomicI32::new(0);

/// The status passed to `exit`, for `on_exit` handlers.
pub fn exit_status() -> c_int {
	STATUS.load(Relaxed)
}

/// glibc destroys the exiting thread's `thread_local` objects before it runs
/// `atexit` handlers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn exit(code: c_int) -> ! {
	STATUS.store(code, Relaxed);
	cxa::run_thread_destructors();
	// SAFETY: exit takes any status and does not return.
	unsafe { next!(exit: unsafe extern "C" fn(c_int) -> !)(code) }
}

/// Removes the two entries that the loader put in front of the environment, so
/// that child processes do not inherit them. A musl child must not get this
/// library or libraries built for glibc.
unsafe fn restore_environment(envp: *mut *mut c_char) {
	// SAFETY: envp is a null-terminated array of C strings on the stack, both
	// writable, and no other thread exists yet.
	unsafe {
		let begins = |s: *mut c_char, key: &[u8]| !s.is_null() && crate::util::bytes(s).starts_with(key);
		if begins(*envp, PRELOAD) && begins(*envp.add(1), PATH) && crate::util::bytes(*envp.add(1)).ends_with(DIRECTORY) {
			// musl keeps using the text of the entry after it is gone from the list.
			let path = (*envp.add(1)).cast::<u8>().add(PATH.len());
			if (0..ROOM).all(|i| *path.add(i) == b':') {
				SEARCH.store(path, Relaxed);
			}
			close_gap(envp);
			close_gap(envp);
		}
	}
}

/// Removes one environment entry. The auxiliary vector moves down with the rest:
/// musl and programs look for it right behind the environment.
unsafe fn close_gap(p: *mut *mut c_char) {
	// SAFETY: the kernel's layout is the environment, a null, then pairs of
	// words up to one that starts with AT_NULL. Every write lands one word
	// before something that was read.
	unsafe {
		let mut p = p.cast::<usize>();
		while *p != 0 {
			*p = *p.add(1);
			p = p.add(1);
		}
		loop {
			let [kind, value] = [*p.add(1), *p.add(2)];
			*p = kind;
			*p.add(1) = value;
			p = p.add(2);
			if kind == 0 {
				return;
			}
		}
	}
}

/// glibc gives threads the soft stack limit, usually 8 MB; musl gives them
/// about 128 KB. Programs built for glibc overflow that, and .NET, which checks
/// first, hangs.
fn raise_thread_stack() {
	const UNLIMITED_DEFAULT: u64 = 2 << 20;
	const MUSL_MAX: u64 = 8 << 20;
	const MIN: u64 = 128 << 10;
	let mut limit = [0u64; 2];
	let mut attr = abi::PthreadAttr::new();
	// SAFETY: RLIMIT_STACK is 3 and fills two 64-bit values; `attr` is larger
	// than musl's own type.
	unsafe {
		if musl::getrlimit(3, limit.as_mut_ptr().cast()) != 0 {
			return;
		}
		let size = if limit[0] == u64::MAX { UNLIMITED_DEFAULT } else { limit[0].clamp(MIN, MUSL_MAX) };
		musl::pthread_attr_init(&mut attr);
		musl::pthread_attr_setstacksize(&mut attr, size as usize & !0xffff);
		musl::pthread_setattr_default_np(&attr);
	}
}
