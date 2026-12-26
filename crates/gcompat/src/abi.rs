//! Types and numbers from glibc's and Linux's public interfaces.
//!
//! `layout!` checks every struct against `abi/glibc-ARCH.txt`, which
//! `abi/probe.sh` measures with glibc's own headers.

use core::ffi::{c_int, c_long, c_void};
use core::sync::atomic::AtomicI32;

const MEASURED: &str = match () {
	#[cfg(target_arch = "aarch64")]
	() => include_str!("../../../abi/glibc-aarch64.txt"),
	#[cfg(target_arch = "x86_64")]
	() => include_str!("../../../abi/glibc-x86_64.txt"),
};

/// The first number after `key ` in the measured list.
pub const fn measured(key: &str) -> usize {
	let (t, k) = (MEASURED.as_bytes(), key.as_bytes());
	let mut i = 0;
	while i < t.len() {
		let mut j = 0;
		while j < k.len() && i + j < t.len() && t[i + j] == k[j] {
			j += 1;
		}
		if j == k.len() && t[i + j] == b' ' {
			let mut p = i + j + 1;
			let mut v = 0;
			while t[p] >= b'0' && t[p] <= b'9' {
				v = v * 10 + (t[p] - b'0') as usize;
				p += 1;
			}
			return v;
		}
		while i < t.len() && t[i] != b'\n' {
			i += 1;
		}
		i += 1;
	}
	panic!("not in abi/glibc-ARCH.txt; add it to abi/probe.c")
}

/// The value of the constant `key`, which may be negative.
pub const fn measured_signed(key: &str) -> i64 {
	let (t, k, start) = (MEASURED.as_bytes(), key.as_bytes(), b"\nconst ");
	let mut i = 0;
	while i + start.len() + k.len() < t.len() {
		let mut j = 0;
		while j < start.len() + k.len() && t[i + j] == if j < start.len() { start[j] } else { k[j - start.len()] } {
			j += 1;
		}
		if j == start.len() + k.len() && t[i + j] == b' ' {
			let neg = t[i + j + 1] == b'-';
			let mut p = i + j + 1 + neg as usize;
			let mut v = 0i64;
			while p < t.len() && t[p] >= b'0' && t[p] <= b'9' {
				// Counts downwards, so that the smallest number fits.
				v = v * 10 - (t[p] - b'0') as i64;
				p += 1;
			}
			return if neg { v } else { -v };
		}
		i += 1;
	}
	panic!("not in abi/glibc-ARCH.txt; add it to abi/probe.c")
}

/// Fails the build when a type differs from what glibc programs were built with.
macro_rules! layout {
	($($t:ty = $c:literal { $($f:ident = $cf:literal),* };)*) => {$(
		const _: () = {
			assert!(size_of::<$t>() == $crate::abi::measured(concat!("size ", $c)));
			$(assert!(core::mem::offset_of!($t, $f) == $crate::abi::measured(concat!("field ", $c, ".", $cf)));)*
		};
	)*};
}
pub(crate) use layout;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Timespec {
	pub sec: i64,
	pub nsec: c_long,
}

#[repr(C, align(8))]
pub struct PthreadAttr([u8; measured("size pthread_attr_t")]);

impl PthreadAttr {
	pub const fn new() -> PthreadAttr {
		PthreadAttr([0; _])
	}
}

/// `pthread_mutex_t` as both libraries see the same bytes.
#[repr(C, align(8))]
pub struct PthreadMutex([AtomicI32; measured("size pthread_mutex_t") / 4]);

impl PthreadMutex {
	/// Word 4 on every 64-bit port: `__data.__kind` in glibc's public header.
	pub fn glibc_kind(&self) -> &AtomicI32 {
		&self.0[4]
	}
	/// musl's `_m_type`.
	pub fn musl_type(&self) -> &AtomicI32 {
		&self.0[0]
	}
}

#[repr(C, align(8))]
pub struct PthreadCond([c_int; measured("size pthread_cond_t") / 4]);

impl PthreadCond {
	/// musl's `_c_clock`: the clock chosen with pthread_condattr_setclock.
	pub fn musl_clock(&self) -> c_int {
		self.0[4]
	}
}

/// The register part of `jmp_buf`, `__jmp_buf` in glibc's headers.
#[cfg(target_arch = "aarch64")]
pub type JmpRegs = [u64; 22];
#[cfg(target_arch = "x86_64")]
pub type JmpRegs = [u64; 8];
// jmp_buf adds an int (padded to 8 bytes) and a 128-byte signal mask.
const _: () = assert!(size_of::<JmpRegs>() + 8 + 128 == measured("size jmp_buf"));

#[repr(C)]
pub struct DlPhdrInfo {
	pub addr: usize,
	pub name: *const core::ffi::c_char,
	pub phdr: *const Phdr,
	pub phnum: u16,
	pub adds: u64,
	pub subs: u64,
	pub tls_modid: usize,
	pub tls_data: *mut c_void,
}

#[repr(C)]
pub struct Phdr {
	pub kind: u32,
	pub flags: u32,
	pub offset: usize,
	pub vaddr: usize,
	pub paddr: usize,
	pub filesz: usize,
	pub memsz: usize,
	pub align: usize,
}

#[repr(C)]
pub struct Dirent {
	pub ino: u64,
	pub off: i64,
	pub reclen: u16,
	pub kind: u8,
	pub name: [u8; 256],
}

/// `siginfo_t` of a signal that a program sent with a value.
#[repr(C)]
pub struct Siginfo {
	signo: c_int,
	errno: c_int,
	code: c_int,
	pad: c_int,
	pid: c_int,
	uid: u32,
	value: *mut c_void,
	rest: [u64; 12],
}

impl Siginfo {
	pub fn queued(signo: c_int, code: c_int, pid: c_int, uid: u32, value: *mut c_void) -> Siginfo {
		Siginfo { signo, errno: 0, code, pad: 0, pid, uid, value, rest: [0; 12] }
	}
}

layout! {
	Siginfo = "siginfo_t" { code = "si_code", pid = "si_pid", value = "si_value" };
	Timespec = "struct timespec" {};
	PthreadAttr = "pthread_attr_t" {};
	PthreadMutex = "pthread_mutex_t" {};
	PthreadCond = "pthread_cond_t" {};
	DlPhdrInfo = "struct dl_phdr_info" {};
	Dirent = "struct dirent" { kind = "d_type", name = "d_name" };
}

/// System call numbers per architecture, then those shared by all new ports.
macro_rules! syscalls {
	($($n:ident = $arm:literal, $x86:literal;)*) => {$(
		#[cfg(target_arch = "aarch64")]
		pub const $n: c_long = $arm;
		#[cfg(target_arch = "x86_64")]
		pub const $n: c_long = $x86;
	)*};
}

syscalls! {
	SYS_FUTEX = 98, 202;
	SYS_SCHED_SETPARAM = 118, 142;
	SYS_SCHED_SETSCHEDULER = 119, 144;
	SYS_SCHED_GETSCHEDULER = 120, 145;
	SYS_SCHED_GETPARAM = 121, 143;
	SYS_TGKILL = 131, 234;
	SYS_RT_SIGQUEUEINFO = 138, 129;
	SYS_SETRESGID = 149, 119;
	SYS_SETRESUID = 147, 117;
	SYS_CLONE = 220, 56;
	SYS_RT_TGSIGQUEUEINFO = 240, 297;
	SYS_CLONE3 = 435, 435;
	SYS_GETCPU = 168, 309;
	SYS_SCHED_SETATTR = 274, 314;
	SYS_SCHED_GETATTR = 275, 315;
	SYS_RENAMEAT2 = 276, 316;
	SYS_EXECVEAT = 281, 322;
	SYS_PKEY_MPROTECT = 288, 329;
	SYS_PKEY_ALLOC = 289, 330;
	SYS_PKEY_FREE = 290, 331;
	SYS_PIDFD_SEND_SIGNAL = 424, 424;
	SYS_OPEN_TREE = 428, 428;
	SYS_MOVE_MOUNT = 429, 429;
	SYS_FSOPEN = 430, 430;
	SYS_FSCONFIG = 431, 431;
	SYS_FSMOUNT = 432, 432;
	SYS_FSPICK = 433, 433;
	SYS_PIDFD_OPEN = 434, 434;
	SYS_CLOSE_RANGE = 436, 436;
	SYS_OPENAT2 = 437, 437;
	SYS_MSEAL = 462, 462;
	SYS_PIDFD_GETFD = 438, 438;
	SYS_PROCESS_MADVISE = 440, 440;
	SYS_EPOLL_PWAIT2 = 441, 441;
	SYS_MOUNT_SETATTR = 442, 442;
	SYS_PROCESS_MRELEASE = 448, 448;
}
#[cfg(target_arch = "x86_64")]
pub const SYS_MODIFY_LDT: c_long = 154;

#[cfg(target_arch = "aarch64")]
pub type Nlink = u32;
#[cfg(target_arch = "x86_64")]
pub type Nlink = u64;

/// `struct stat`, as far as this library reads it.
#[cfg(target_arch = "aarch64")]
#[repr(C)]
pub struct Stat {
	pub dev: u64,
	pub ino: u64,
	pub mode: u32,
	pub nlink: Nlink,
	rest: [u64; 13],
}
#[cfg(target_arch = "x86_64")]
#[repr(C)]
pub struct Stat {
	pub dev: u64,
	pub ino: u64,
	pub nlink: Nlink,
	pub mode: u32,
	rest: [u32; 29],
}

layout! {
	Stat = "struct stat" { ino = "st_ino", mode = "st_mode" };
}
