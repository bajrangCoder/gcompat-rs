//! Names and descriptions of signals and errors.

use core::ffi::{CStr, c_char, c_int};

macro_rules! table {
	($($n:literal = $name:literal, $text:literal;)*) => {
		|n: c_int| -> Option<(&'static CStr, &'static CStr)> {
			Some(match n { $($n => ($name, $text),)* _ => return None })
		}
	};
}

/// Linux signals 1 to 31 on every architecture but MIPS, Alpha and SPARC.
const SIGNALS: fn(c_int) -> Option<(&'static CStr, &'static CStr)> = table! {
	1 = c"HUP", c"Hangup"; 2 = c"INT", c"Interrupt"; 3 = c"QUIT", c"Quit";
	4 = c"ILL", c"Illegal instruction"; 5 = c"TRAP", c"Trace/breakpoint trap";
	6 = c"ABRT", c"Aborted"; 7 = c"BUS", c"Bus error"; 8 = c"FPE", c"Floating point exception";
	9 = c"KILL", c"Killed"; 10 = c"USR1", c"User defined signal 1"; 11 = c"SEGV", c"Segmentation fault";
	12 = c"USR2", c"User defined signal 2"; 13 = c"PIPE", c"Broken pipe"; 14 = c"ALRM", c"Alarm clock";
	15 = c"TERM", c"Terminated"; 16 = c"STKFLT", c"Stack fault"; 17 = c"CHLD", c"Child exited";
	18 = c"CONT", c"Continued"; 19 = c"STOP", c"Stopped (signal)"; 20 = c"TSTP", c"Stopped";
	21 = c"TTIN", c"Stopped (tty input)"; 22 = c"TTOU", c"Stopped (tty output)";
	23 = c"URG", c"Urgent I/O condition"; 24 = c"XCPU", c"CPU time limit exceeded";
	25 = c"XFSZ", c"File size limit exceeded"; 26 = c"VTALRM", c"Virtual timer expired";
	27 = c"PROF", c"Profiling timer expired"; 28 = c"WINCH", c"Window changed";
	29 = c"POLL", c"I/O possible"; 30 = c"PWR", c"Power failure"; 31 = c"SYS", c"Bad system call";
};

/// Without the SIG prefix; null for unknown and real-time signals.
#[unsafe(no_mangle)]
extern "C" fn sigabbrev_np(n: c_int) -> *const c_char {
	SIGNALS(n).map_or(core::ptr::null(), |s| s.0.as_ptr())
}

#[unsafe(no_mangle)]
extern "C" fn sigdescr_np(n: c_int) -> *const c_char {
	SIGNALS(n).map_or(core::ptr::null(), |s| s.1.as_ptr())
}

/// Linux error numbers in the generic layout that all our ports share.
const ERRORS: &[(c_int, &CStr)] = &[
	(0, c"0"),
	(1, c"EPERM"),
	(2, c"ENOENT"),
	(3, c"ESRCH"),
	(4, c"EINTR"),
	(5, c"EIO"),
	(6, c"ENXIO"),
	(7, c"E2BIG"),
	(8, c"ENOEXEC"),
	(9, c"EBADF"),
	(10, c"ECHILD"),
	(11, c"EAGAIN"),
	(12, c"ENOMEM"),
	(13, c"EACCES"),
	(14, c"EFAULT"),
	(15, c"ENOTBLK"),
	(16, c"EBUSY"),
	(17, c"EEXIST"),
	(18, c"EXDEV"),
	(19, c"ENODEV"),
	(20, c"ENOTDIR"),
	(21, c"EISDIR"),
	(22, c"EINVAL"),
	(23, c"ENFILE"),
	(24, c"EMFILE"),
	(25, c"ENOTTY"),
	(26, c"ETXTBSY"),
	(27, c"EFBIG"),
	(28, c"ENOSPC"),
	(29, c"ESPIPE"),
	(30, c"EROFS"),
	(31, c"EMLINK"),
	(32, c"EPIPE"),
	(33, c"EDOM"),
	(34, c"ERANGE"),
	(35, c"EDEADLK"),
	(36, c"ENAMETOOLONG"),
	(37, c"ENOLCK"),
	(38, c"ENOSYS"),
	(39, c"ENOTEMPTY"),
	(40, c"ELOOP"),
	(42, c"ENOMSG"),
	(43, c"EIDRM"),
	(44, c"ECHRNG"),
	(45, c"EL2NSYNC"),
	(46, c"EL3HLT"),
	(47, c"EL3RST"),
	(48, c"ELNRNG"),
	(49, c"EUNATCH"),
	(50, c"ENOCSI"),
	(51, c"EL2HLT"),
	(52, c"EBADE"),
	(53, c"EBADR"),
	(54, c"EXFULL"),
	(55, c"ENOANO"),
	(56, c"EBADRQC"),
	(57, c"EBADSLT"),
	(59, c"EBFONT"),
	(60, c"ENOSTR"),
	(61, c"ENODATA"),
	(62, c"ETIME"),
	(63, c"ENOSR"),
	(64, c"ENONET"),
	(65, c"ENOPKG"),
	(66, c"EREMOTE"),
	(67, c"ENOLINK"),
	(68, c"EADV"),
	(69, c"ESRMNT"),
	(70, c"ECOMM"),
	(71, c"EPROTO"),
	(72, c"EMULTIHOP"),
	(73, c"EDOTDOT"),
	(74, c"EBADMSG"),
	(75, c"EOVERFLOW"),
	(76, c"ENOTUNIQ"),
	(77, c"EBADFD"),
	(78, c"EREMCHG"),
	(79, c"ELIBACC"),
	(80, c"ELIBBAD"),
	(81, c"ELIBSCN"),
	(82, c"ELIBMAX"),
	(83, c"ELIBEXEC"),
	(84, c"EILSEQ"),
	(85, c"ERESTART"),
	(86, c"ESTRPIPE"),
	(87, c"EUSERS"),
	(88, c"ENOTSOCK"),
	(89, c"EDESTADDRREQ"),
	(90, c"EMSGSIZE"),
	(91, c"EPROTOTYPE"),
	(92, c"ENOPROTOOPT"),
	(93, c"EPROTONOSUPPORT"),
	(94, c"ESOCKTNOSUPPORT"),
	(95, c"ENOTSUP"),
	(96, c"EPFNOSUPPORT"),
	(97, c"EAFNOSUPPORT"),
	(98, c"EADDRINUSE"),
	(99, c"EADDRNOTAVAIL"),
	(100, c"ENETDOWN"),
	(101, c"ENETUNREACH"),
	(102, c"ENETRESET"),
	(103, c"ECONNABORTED"),
	(104, c"ECONNRESET"),
	(105, c"ENOBUFS"),
	(106, c"EISCONN"),
	(107, c"ENOTCONN"),
	(108, c"ESHUTDOWN"),
	(109, c"ETOOMANYREFS"),
	(110, c"ETIMEDOUT"),
	(111, c"ECONNREFUSED"),
	(112, c"EHOSTDOWN"),
	(113, c"EHOSTUNREACH"),
	(114, c"EALREADY"),
	(115, c"EINPROGRESS"),
	(116, c"ESTALE"),
	(117, c"EUCLEAN"),
	(118, c"ENOTNAM"),
	(119, c"ENAVAIL"),
	(120, c"EISNAM"),
	(121, c"EREMOTEIO"),
	(122, c"EDQUOT"),
	(123, c"ENOMEDIUM"),
	(124, c"EMEDIUMTYPE"),
	(125, c"ECANCELED"),
	(126, c"ENOKEY"),
	(127, c"EKEYEXPIRED"),
	(128, c"EKEYREVOKED"),
	(129, c"EKEYREJECTED"),
	(130, c"EOWNERDEAD"),
	(131, c"ENOTRECOVERABLE"),
	(132, c"ERFKILL"),
	(133, c"EHWPOISON"),
];

#[unsafe(no_mangle)]
extern "C" fn strerrorname_np(n: c_int) -> *const c_char {
	ERRORS.iter().find(|e| e.0 == n).map_or(core::ptr::null(), |e| e.1.as_ptr())
}

/// The untranslated message. musl has no translations, so its text is that.
#[unsafe(no_mangle)]
extern "C" fn strerrordesc_np(n: c_int) -> *const c_char {
	if n == 0 {
		return c"Success".as_ptr();
	}
	if !ERRORS.iter().any(|e| e.0 == n) {
		return core::ptr::null();
	}
	// SAFETY: strerror accepts any number and returns a static string.
	unsafe { crate::musl::strerror(n) }
}
