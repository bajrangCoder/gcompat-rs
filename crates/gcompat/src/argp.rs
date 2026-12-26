//! `argp`: command line parsing with generated help, after the "Parsing
//! Program Options with Argp" chapter of the glibc manual and <argp.h>.

use crate::musl;
use crate::util::bytes;
use alloc::vec::Vec;
use core::ffi::{VaList, c_char, c_int, c_uint, c_void};

type File = c_void;
type Parser = unsafe extern "C" fn(c_int, *mut c_char, *mut State) -> c_int;
type Filter = unsafe extern "C" fn(c_int, *const c_char, *mut c_void) -> *mut c_char;

#[repr(C)]
struct Opt {
	name: *const c_char,
	key: c_int,
	arg: *const c_char,
	flags: c_int,
	doc: *const c_char,
	group: c_int,
}

#[repr(C)]
pub struct Argp {
	options: *const Opt,
	parser: Option<Parser>,
	args_doc: *const c_char,
	doc: *const c_char,
	children: *const Child,
	help_filter: Option<Filter>,
	domain: *const c_char,
}

#[repr(C)]
struct Child {
	argp: *const Argp,
	flags: c_int,
	header: *const c_char,
	group: c_int,
}

#[repr(C)]
pub struct State {
	root: *const Argp,
	argc: c_int,
	argv: *mut *mut c_char,
	next: c_int,
	flags: c_uint,
	arg_num: c_uint,
	quoted: c_int,
	input: *mut c_void,
	child_inputs: *mut *mut c_void,
	hook: *mut c_void,
	name: *mut c_char,
	err: *mut File,
	out: *mut File,
	pstate: *mut c_void,
}

crate::abi::layout! {
	Opt = "struct argp_option" {};
	Argp = "struct argp" {};
	Child = "struct argp_child" {};
	State = "struct argp_state" { name = "name", pstate = "pstate" };
}

const OPTION_ARG_OPTIONAL: c_int = 0x1;
const OPTION_HIDDEN: c_int = 0x2;
const OPTION_ALIAS: c_int = 0x4;
const OPTION_DOC: c_int = 0x8;
const OPTION_NO_USAGE: c_int = 0x10;

const ARGP_PARSE_ARGV0: c_uint = 0x01;
const ARGP_NO_ERRS: c_uint = 0x02;
const ARGP_NO_ARGS: c_uint = 0x04;
const ARGP_IN_ORDER: c_uint = 0x08;
const ARGP_NO_HELP: c_uint = 0x10;
const ARGP_NO_EXIT: c_uint = 0x20;
const ARGP_LONG_ONLY: c_uint = 0x40;

const HELP_USAGE: c_uint = 0x01;
const HELP_SHORT_USAGE: c_uint = 0x02;
const HELP_SEE: c_uint = 0x04;
const HELP_LONG: c_uint = 0x08;
const HELP_PRE_DOC: c_uint = 0x10;
const HELP_POST_DOC: c_uint = 0x20;
const HELP_BUG_ADDR: c_uint = 0x40;
const HELP_EXIT_ERR: c_uint = 0x100;
const HELP_EXIT_OK: c_uint = 0x200;
const HELP_STD_ERR: c_uint = HELP_SEE | HELP_EXIT_ERR;
const HELP_STD_USAGE: c_uint = HELP_SHORT_USAGE | HELP_SEE | HELP_EXIT_ERR;
const HELP_STD_HELP: c_uint = HELP_SHORT_USAGE | HELP_LONG | HELP_EXIT_OK | HELP_PRE_DOC | HELP_POST_DOC | HELP_BUG_ADDR;

const KEY_ARG: c_int = 0;
const KEY_END: c_int = 0x100_0001;
const KEY_NO_ARGS: c_int = 0x100_0002;
const KEY_INIT: c_int = 0x100_0003;
const KEY_SUCCESS: c_int = 0x100_0004;
const KEY_ERROR: c_int = 0x100_0005;
const KEY_ARGS: c_int = 0x100_0006;
const KEY_FINI: c_int = 0x100_0007;
const KEY_HELP_PRE_DOC: c_int = 0x200_0001;
const KEY_HELP_POST_DOC: c_int = 0x200_0002;
const KEY_HELP_EXTRA: c_int = 0x200_0004;
const KEY_HELP_ARGS_DOC: c_int = 0x200_0006;

/// "This parser does not know the key": E2BIG.
const UNKNOWN: c_int = 7;
const EINVAL: c_int = 22;

#[unsafe(no_mangle)]
static mut argp_program_version: *const c_char = core::ptr::null();
#[unsafe(no_mangle)]
static mut argp_program_version_hook: Option<unsafe extern "C" fn(*mut File, *mut State)> = None;
#[unsafe(no_mangle)]
static mut argp_program_bug_address: *const c_char = core::ptr::null();
/// EX_USAGE from <sysexits.h>.
#[unsafe(no_mangle)]
static mut argp_err_exit_status: c_int = 64;

/// An option that is only documentation or belongs to another can have no key.
unsafe fn is_end(o: &Opt) -> bool {
	o.key == 0 && o.name.is_null() && o.doc.is_null() && o.group == 0
}

fn is_short(o: &Opt) -> bool {
	o.flags & OPTION_DOC == 0 && (0x21..0x7f).contains(&o.key)
}

/// One argp of the tree, parents before children.
struct Node {
	argp: *const Argp,
	parent: Option<usize>,
	/// Position among the parent's children.
	index: usize,
	children: usize,
	header: *const c_char,
	group: c_int,
	input: *mut c_void,
	inputs: Vec<*mut c_void>,
	hook: *mut c_void,
}

unsafe fn collect(argp: *const Argp, parent: Option<usize>, index: usize, header: *const c_char, group: c_int, out: &mut Vec<Node>) {
	// SAFETY: the tree is the program's; lists end with a null or empty entry.
	unsafe {
		let mut n = 0;
		if !(*argp).children.is_null() {
			while !(*(*argp).children.add(n)).argp.is_null() {
				n += 1;
			}
		}
		let me = out.len();
		out.push(Node {
			argp,
			parent,
			index,
			children: n,
			header,
			group,
			input: core::ptr::null_mut(),
			inputs: alloc::vec![core::ptr::null_mut(); n],
			hook: core::ptr::null_mut(),
		});
		for i in 0..n {
			let c = &*(*argp).children.add(i);
			collect(c.argp, Some(me), i, c.header, c.group, out);
		}
	}
}

/// The options of an argp, without the end marker.
unsafe fn options<'a>(a: *const Argp) -> &'a [Opt] {
	// SAFETY: as above.
	unsafe {
		let o = (*a).options;
		if o.is_null() {
			return &[];
		}
		let mut n = 0;
		while !is_end(&*o.add(n)) {
			n += 1;
		}
		core::slice::from_raw_parts(o, n)
	}
}

/// The option whose argument and key an alias shares.
fn real(all: &[Opt], mut i: usize) -> &Opt {
	while i > 0 && all[i].flags & OPTION_ALIAS != 0 {
		i -= 1;
	}
	&all[i]
}

struct Run {
	nodes: Vec<Node>,
	state: State,
}

impl Run {
	/// Calls one parser with its own input and hook.
	unsafe fn call(&mut self, n: usize, key: c_int, arg: *mut c_char) -> c_int {
		let node = &mut self.nodes[n];
		// SAFETY: the parser belongs to a live argp.
		unsafe {
			let Some(p) = (*node.argp).parser else { return UNKNOWN };
			self.state.input = node.input;
			self.state.child_inputs = node.inputs.as_mut_ptr();
			self.state.hook = node.hook;
			let r = p(key, arg, &mut self.state);
			node.hook = self.state.hook;
			r
		}
	}

	/// Tells every parser about an event. Children come first at the end.
	unsafe fn all(&mut self, key: c_int, children_first: bool) -> c_int {
		let n = self.nodes.len();
		for i in 0..n {
			let i = if children_first { n - 1 - i } else { i };
			// SAFETY: as above.
			let r = unsafe { self.call(i, key, core::ptr::null_mut()) };
			if r != 0 && r != UNKNOWN {
				return r;
			}
		}
		0
	}

	unsafe fn init(&mut self, input: *mut c_void) -> c_int {
		self.nodes[0].input = input;
		for i in 0..self.nodes.len() {
			// A parent that has run may have chosen an input for this child. One
			// without a parser hands its own on.
			if let Some(p) = self.nodes[i].parent {
				let v = self.nodes[p].inputs[self.nodes[i].index];
				self.nodes[i].input = v;
			}
			// SAFETY: as above.
			unsafe {
				if (*self.nodes[i].argp).parser.is_none() && self.nodes[i].children > 0 {
					let v = self.nodes[i].input;
					self.nodes[i].inputs[0] = v;
				}
				let r = self.call(i, KEY_INIT, core::ptr::null_mut());
				if r != 0 && r != UNKNOWN {
					return r;
				}
			}
		}
		0
	}

	/// Gives an option to its parser.
	unsafe fn option(&mut self, n: usize, key: c_int, arg: *mut c_char) -> c_int {
		// SAFETY: as above.
		unsafe {
			let r = self.call(n, key, arg);
			if r == UNKNOWN {
				argp_error(&self.state, c"(PROGRAM ERROR) Option should have been recognized!?".as_ptr());
				return EINVAL;
			}
			r
		}
	}

	/// Offers a plain argument to each parser in turn.
	unsafe fn argument(&mut self) -> c_int {
		// SAFETY: `next` is below argc.
		unsafe {
			let at = self.state.next;
			let arg = *self.state.argv.add(at as usize);
			for i in 0..self.nodes.len() {
				self.state.next = at + 1;
				let r = self.call(i, KEY_ARG, arg);
				if r == UNKNOWN {
					// Next try: hand over everything that is left.
					self.state.next = at;
					let r = self.call(i, KEY_ARGS, core::ptr::null_mut());
					if r == UNKNOWN {
						continue;
					}
					if r == 0 && self.state.next == at {
						self.state.next = self.state.argc;
					}
					self.state.arg_num += (self.state.next - at) as c_uint;
					return r;
				}
				if r == 0 {
					self.state.arg_num += 1;
				}
				return r;
			}
			self.state.next = at;
		}
		UNKNOWN
	}
}

/// Whether `--version` has something to print.
unsafe fn has_version() -> bool {
	// SAFETY: plain reads of variables that the program sets before parsing.
	unsafe {
		let hook = argp_program_version_hook;
		!argp_program_version.is_null() || hook.is_some()
	}
}

/// What a word on the command line turned out to be.
enum Found {
	Option { node: usize, key: c_int, wants: c_int },
	Help,
	Usage,
	Version,
}

impl Run {
	fn builtin(&self, long: Option<&[u8]>, short: u8) -> Option<Found> {
		if self.state.flags & ARGP_NO_HELP != 0 {
			return None;
		}
		// SAFETY: plain reads of the program's settings.
		let version = unsafe { has_version() };
		match (long, short) {
			(Some(b"help"), _) | (None, b'?') => Some(Found::Help),
			(Some(b"usage"), _) => Some(Found::Usage),
			(Some(b"version"), _) | (None, b'V') if version => Some(Found::Version),
			_ => None,
		}
	}

	unsafe fn short(&self, c: u8) -> Option<Found> {
		for (n, node) in self.nodes.iter().enumerate() {
			// SAFETY: as above.
			let all = unsafe { options(node.argp) };
			for (i, o) in all.iter().enumerate() {
				if is_short(o) && o.key == c as c_int {
					let r = real(all, i);
					return Some(Found::Option { node: n, key: o.key, wants: wants(r) });
				}
			}
		}
		self.builtin(None, c)
	}

	/// Exact name, or the only one that starts with it. `Err` lists the choices.
	unsafe fn long(&self, name: &[u8]) -> Result<Option<Found>, Vec<&[u8]>> {
		let mut partial: Vec<(&[u8], usize, c_int, c_int)> = Vec::new();
		for (n, node) in self.nodes.iter().enumerate() {
			// SAFETY: as above.
			unsafe {
				let all = options(node.argp);
				for (i, o) in all.iter().enumerate() {
					if o.name.is_null() || o.flags & OPTION_DOC != 0 {
						continue;
					}
					let full = bytes(o.name);
					let r = real(all, i);
					// An alias without a key of its own stands for the real one.
					let key = if o.key != 0 { o.key } else { r.key };
					if full == name {
						return Ok(Some(Found::Option { node: n, key, wants: wants(r) }));
					}
					if full.starts_with(name) {
						partial.push((full, n, key, wants(r)));
					}
				}
			}
		}
		if let Some(b) = self.builtin(Some(name), 0) {
			return Ok(Some(b));
		}
		let builtins: Vec<&[u8]> = [&b"help"[..], b"usage", b"version"]
			.into_iter()
			.filter(|b| b.starts_with(name) && self.builtin(Some(b), 0).is_some())
			.collect();
		match (partial.as_slice(), builtins.as_slice()) {
			([], []) => Ok(None),
			([(_, node, key, wants)], []) => Ok(Some(Found::Option { node: *node, key: *key, wants: *wants })),
			([], [b]) => Ok(self.builtin(Some(b), 0)),
			_ => {
				let same = builtins.is_empty() && partial.iter().all(|p| (p.1, p.2, p.3) == (partial[0].1, partial[0].2, partial[0].3));
				if same {
					let (_, node, key, wants) = partial[0];
					return Ok(Some(Found::Option { node, key, wants }));
				}
				Err(partial.iter().map(|p| p.0).chain(builtins).collect())
			}
		}
	}
}

/// 0: no argument, 1: required, 2: optional.
fn wants(o: &Opt) -> c_int {
	if o.arg.is_null() {
		0
	} else if o.flags & OPTION_ARG_OPTIONAL != 0 {
		2
	} else {
		1
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argp_parse(
	argp: *const Argp,
	argc: c_int,
	argv: *mut *mut c_char,
	flags: c_uint,
	arg_index: *mut c_int,
	input: *mut c_void,
) -> c_int {
	// SAFETY: argv has argc strings; the argp tree is valid. This holds for the
	// whole function.
	unsafe {
		let mut nodes = Vec::new();
		collect(argp, None, 0, core::ptr::null(), 0, &mut nodes);
		let named = argc > 0 && flags & ARGP_PARSE_ARGV0 == 0 && !(*argv).is_null();
		let name = if named {
			let full = bytes(*argv);
			(*argv).add(full.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1))
		} else {
			musl::program_invocation_short_name
		};
		let mut run = Run {
			nodes,
			state: State {
				root: argp,
				argc,
				argv,
				next: if flags & ARGP_PARSE_ARGV0 == 0 { 1 } else { 0 },
				flags,
				arg_num: 0,
				quoted: 0,
				input,
				child_inputs: core::ptr::null_mut(),
				hook: core::ptr::null_mut(),
				name,
				err: musl::stderr,
				out: musl::stdout,
				pstate: core::ptr::null_mut(),
			},
		};
		let mut r = run.init(input);
		let mut plain = false;
		if r == 0 {
			r = parse(&mut run, &mut plain);
		}
		let left = run.state.next < argc;
		if !arg_index.is_null() {
			*arg_index = run.state.next;
		}
		if r == 0 && left && arg_index.is_null() {
			argp_error(&run.state, c"Too many arguments".as_ptr());
			r = EINVAL;
		}
		if r == 0 {
			if run.state.arg_num == 0 {
				r = run.all(KEY_NO_ARGS, false);
			}
			if r == 0 {
				r = run.all(KEY_END, true);
			}
		}
		if r == 0 {
			r = run.all(KEY_SUCCESS, true);
		}
		if r != 0 {
			run.all(KEY_ERROR, true);
		}
		run.all(KEY_FINI, true);
		if r == UNKNOWN { EINVAL } else { r }
	}
}

/// Options and arguments up to the end or to the first argument nobody takes.
unsafe fn parse(run: &mut Run, only_args: &mut bool) -> c_int {
	// SAFETY: every index into argv stays below argc.
	unsafe {
		let argv = run.state.argv;
		let ordered = run.state.flags & ARGP_IN_ORDER != 0;
		let strict = !musl::getenv(c"POSIXLY_CORRECT".as_ptr()).is_null();
		if !ordered && !strict {
			permute(run);
		}
		loop {
			if run.state.next >= run.state.argc {
				return 0;
			}
			let word = *argv.add(run.state.next as usize);
			let w = bytes(word);
			if *only_args || w.len() < 2 || w[0] != b'-' {
				if run.state.flags & ARGP_NO_ARGS != 0 {
					return 0;
				}
				match run.argument() {
					0 => {
						if strict {
							*only_args = true;
						}
						continue;
					}
					UNKNOWN => return 0,
					e => return e,
				}
			}
			run.state.next += 1;
			if w == b"--" {
				*only_args = true;
				run.state.quoted = run.state.next;
				continue;
			}
			let r = option(run, word, w);
			if r != 0 {
				return r;
			}
		}
	}
}

/// Moves options in front of plain arguments, each option with its argument.
unsafe fn permute(run: &mut Run) {
	// SAFETY: as in `parse`.
	unsafe {
		let (from, to) = (run.state.next as usize, run.state.argc.max(0) as usize);
		let (mut options, mut plain) = (Vec::new(), Vec::new());
		let mut i = from;
		while i < to {
			let word = *run.state.argv.add(i);
			let w = bytes(word);
			i += 1;
			if w == b"--" {
				options.push(word);
				while i < to {
					plain.push(*run.state.argv.add(i));
					i += 1;
				}
				break;
			}
			if w.len() < 2 || w[0] != b'-' {
				plain.push(word);
				continue;
			}
			options.push(word);
			let takes_next = if w[1] == b'-' || run.state.flags & ARGP_LONG_ONLY != 0 {
				let name = w.strip_prefix(b"--").unwrap_or(&w[1..]);
				!name.contains(&b'=') && matches!(run.long(name), Ok(Some(Found::Option { wants: 1, .. })))
			} else {
				let mut last = false;
				for (k, &c) in w[1..].iter().enumerate() {
					if let Some(Found::Option { wants, .. }) = run.short(c)
						&& wants != 0
					{
						last = wants == 1 && k + 2 == w.len();
						break;
					}
				}
				last
			};
			if takes_next && i < to {
				options.push(*run.state.argv.add(i));
				i += 1;
			}
		}
		for (k, w) in options.into_iter().chain(plain).enumerate() {
			*run.state.argv.add(from + k) = w;
		}
	}
}

/// One word that starts with a dash.
unsafe fn option(run: &mut Run, word: *mut c_char, w: &[u8]) -> c_int {
	// SAFETY: pointers into `word` stay inside it.
	unsafe {
		let long = w.starts_with(b"--");
		if long || (run.state.flags & ARGP_LONG_ONLY != 0 && (w.len() > 2 || run.short(w[1]).is_none())) {
			let dashes = if long { 2 } else { 1 };
			let eq = w.iter().position(|&c| c == b'=');
			let name = &w[dashes..eq.unwrap_or(w.len())];
			let given = eq.map_or(core::ptr::null_mut(), |i| word.add(i + 1));
			let shown = &w[..eq.unwrap_or(w.len())];
			let (n, s) = (shown.len() as c_int, shown.as_ptr());
			match run.long(name) {
				Err(_) => return bad(run, c"option '%.*s' is ambiguous".as_ptr(), n, s),
				Ok(None) => return bad(run, c"unrecognized option '%.*s'".as_ptr(), n, s),
				Ok(Some(f)) => {
					if let Found::Option { wants, .. } = f {
						if wants == 0 && !given.is_null() {
							return bad(run, c"option '%.*s' doesn't allow an argument".as_ptr(), n, s);
						}
						if wants == 1 && given.is_null() && run.state.next >= run.state.argc {
							return bad(run, c"option '%.*s' requires an argument".as_ptr(), n, s);
						}
					} else if !given.is_null() {
						return bad(run, c"option '%.*s' doesn't allow an argument".as_ptr(), n, s);
					}
					return apply(run, f, given);
				}
			}
		}
		for i in 1..w.len() {
			let c = w[i];
			let Some(f) = run.short(c) else {
				return bad(run, c"invalid option -- '%.*s'".as_ptr(), 1, &c);
			};
			let rest = if i + 1 < w.len() { word.add(i + 1) } else { core::ptr::null_mut() };
			if let Found::Option { wants: 1 | 2, .. } = f {
				if matches!(f, Found::Option { wants: 1, .. }) && rest.is_null() && run.state.next >= run.state.argc {
					return bad(run, c"option requires an argument -- '%.*s'".as_ptr(), 1, &c);
				}
				return apply(run, f, rest);
			}
			let r = apply(run, f, core::ptr::null_mut());
			if r != 0 {
				return r;
			}
		}
	}
	0
}

unsafe fn apply(run: &mut Run, f: Found, given: *mut c_char) -> c_int {
	// SAFETY: the caller has checked that a required argument exists.
	unsafe {
		match f {
			Found::Option { node, key, wants } => {
				let mut arg = given;
				if wants == 1 && arg.is_null() {
					arg = *run.state.argv.add(run.state.next as usize);
					run.state.next += 1;
				}
				run.option(node, key, arg)
			}
			Found::Help => {
				argp_state_help(&run.state, run.state.out, HELP_STD_HELP);
				0
			}
			Found::Usage => {
				argp_state_help(&run.state, run.state.out, HELP_USAGE | HELP_EXIT_OK);
				0
			}
			Found::Version => {
				match argp_program_version_hook {
					Some(h) => h(run.state.out, &mut run.state),
					None => {
						crate::printf::fprintf(run.state.out, c"%s\n".as_ptr(), argp_program_version);
					}
				}
				if run.state.flags & ARGP_NO_EXIT == 0 {
					crate::start::exit(0);
				}
				0
			}
		}
	}
}

/// A mistake on the command line, worded like getopt's messages.
unsafe fn bad(run: &Run, f: *const c_char, n: c_int, s: *const u8) -> c_int {
	// SAFETY: the format takes a length and a string of that length.
	unsafe {
		if run.state.flags & ARGP_NO_ERRS == 0 {
			crate::printf::fprintf(run.state.err, c"%s: ".as_ptr(), *run.state.argv);
			crate::printf::fprintf(run.state.err, f, n, s);
			musl::fputs(c"\n".as_ptr(), run.state.err);
		}
		argp_state_help(&run.state, run.state.err, HELP_STD_ERR);
	}
	EINVAL
}

// ---- Messages ---------------------------------------------------------------

unsafe fn message(s: *const State, status: c_int, errnum: c_int, f: *const c_char, ap: VaList, see: bool) {
	// SAFETY: `s` is null or a live state.
	unsafe {
		let silent = !s.is_null() && (*s).flags & ARGP_NO_ERRS != 0;
		if !silent {
			let (err, name) = if s.is_null() { (musl::stderr, musl::program_invocation_short_name) } else { ((*s).err, (*s).name) };
			if err.is_null() {
				return;
			}
			musl::fputs(name, err);
			if !f.is_null() {
				musl::fputs(c": ".as_ptr(), err);
				crate::printf::vfprintf(err, f, ap);
			}
			if errnum != 0 {
				crate::printf::fprintf(err, c": %s".as_ptr(), musl::strerror(errnum));
			}
			musl::fputs(c"\n".as_ptr(), err);
			if see {
				argp_state_help(s, err, HELP_STD_ERR);
			}
		}
		if !see && status != 0 && (s.is_null() || (*s).flags & ARGP_NO_EXIT == 0) {
			crate::start::exit(status);
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argp_error(s: *const State, f: *const c_char, ap: ...) {
	// SAFETY: passed on to the caller.
	unsafe { message(s, 0, 0, f, ap, true) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argp_failure(s: *const State, status: c_int, errnum: c_int, f: *const c_char, ap: ...) {
	// SAFETY: passed on to the caller.
	unsafe { message(s, status, errnum, f, ap, false) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argp_usage(s: *const State) {
	// SAFETY: passed on to the caller.
	unsafe { argp_state_help(s, musl::stderr, HELP_STD_USAGE) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argp_state_help(s: *const State, out: *mut File, flags: c_uint) {
	// SAFETY: `s` is null or a live state.
	unsafe {
		let quiet = !s.is_null() && (*s).flags & ARGP_NO_ERRS != 0;
		if quiet || out.is_null() {
			return;
		}
		let (root, name, no_help) = if s.is_null() {
			(core::ptr::null(), musl::program_invocation_short_name, false)
		} else {
			((*s).root, (*s).name, (*s).flags & ARGP_NO_HELP != 0)
		};
		help(root, s, out, flags, name, !no_help);
		if s.is_null() || (*s).flags & ARGP_NO_EXIT == 0 {
			if flags & HELP_EXIT_ERR != 0 {
				crate::start::exit(argp_err_exit_status);
			}
			if flags & HELP_EXIT_OK != 0 {
				crate::start::exit(0);
			}
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn argp_help(argp: *const Argp, out: *mut File, flags: c_uint, name: *mut c_char) {
	// SAFETY: passed on to the caller.
	unsafe { help(argp, core::ptr::null(), out, flags, name, false) }
}

// ---- Help text --------------------------------------------------------------

const MARGIN: usize = 79;
const SHORT_COLUMN: usize = 2;
const LONG_COLUMN: usize = 6;
const DOC_COLUMN: usize = 29;
const HEADER_COLUMN: usize = 1;
const USAGE_INDENT: usize = 12;

/// Collects text and breaks it at the right margin.
#[derive(Default)]
struct Page {
	text: Vec<u8>,
	column: usize,
}

impl Page {
	fn put(&mut self, s: &[u8]) {
		for &c in s {
			self.text.push(c);
			// Count characters, not UTF-8 continuation bytes.
			if c == b'\n' {
				self.column = 0;
			} else if c & 0xc0 != 0x80 {
				self.column += 1;
			}
		}
	}
	fn pad(&mut self, column: usize) {
		while self.column < column {
			self.put(b" ");
		}
	}
	/// Text that may break at spaces; new lines start at `indent`.
	fn fill(&mut self, s: &[u8], indent: usize) {
		for (n, line) in s.split(|&c| c == b'\n').enumerate() {
			if n > 0 {
				self.put(b"\n");
			}
			let mut gap = 0;
			for word in line.split(|&c| c == b' ') {
				if word.is_empty() {
					gap += 1;
					continue;
				}
				if self.column == 0 {
					self.pad(indent);
				}
				let len = word.iter().filter(|&&c| c & 0xc0 != 0x80).count();
				if self.column > indent && self.column + gap + len > MARGIN - 1 {
					self.put(b"\n");
					self.pad(indent);
				} else {
					for _ in 0..gap {
						self.put(b" ");
					}
				}
				self.put(word);
				gap = 1;
			}
		}
	}
	/// One bracketed piece of a usage line.
	fn piece(&mut self, s: &[u8]) {
		if self.column + 1 + s.len() >= MARGIN {
			self.put(b"\n");
			self.pad(USAGE_INDENT);
		} else {
			self.put(b" ");
		}
		self.put(s);
	}
}

/// Where an entry goes: a group of its parser, and in there the parser's own
/// options (0) before its child parsers (from 1). Groups run 0, 1, 2 ... and
/// then ... -2, -1.
type Place = (bool, c_int, usize);

/// An option with its aliases, ready to print and sort.
struct Item {
	place: Vec<Place>,
	/// The child parser asked for a cluster without a gap above it.
	quiet: bool,
	short: Vec<u8>,
	long: Vec<Vec<u8>>,
	arg: Option<(Vec<u8>, bool)>,
	doc: Vec<u8>,
	doc_name: Option<Vec<u8>>,
	header: bool,
	usage: bool,
	hidden: bool,
}

impl Item {
	fn new(cluster: &[Place], group: c_int) -> Item {
		let mut place = cluster.to_vec();
		place.push((group < 0, group, 0));
		Item {
			place,
			quiet: false,
			short: Vec::new(),
			long: Vec::new(),
			arg: None,
			doc: Vec::new(),
			doc_name: None,
			header: false,
			usage: true,
			hidden: false,
		}
	}
	/// The child parser whose options this one sits among.
	fn cluster(&self) -> &[Place] {
		&self.place[..self.place.len() - 1]
	}
	/// Within a group: the header, options by letter with small letters and
	/// entries without a short name first, then documentation entries. Those
	/// that look like an option sort with the options.
	fn key(&self) -> (bool, bool, u8, bool, bool, Vec<u8>) {
		let doc = self.doc_name.as_deref().map(<[u8]>::trim_ascii_start);
		let name = doc
			.map(|d| &d[d.iter().take_while(|c| !c.is_ascii_alphanumeric()).count()..])
			.or(self.long.first().map(Vec::as_slice))
			.unwrap_or_default();
		let c = self.short.first().or(name.first()).copied().unwrap_or(0);
		let words = doc.is_some_and(|d| !d.starts_with(b"-"));
		(!self.header, words, c.to_ascii_lowercase(), c.is_ascii_uppercase(), !self.short.is_empty(), name.to_ascii_lowercase())
	}
}

unsafe fn text(s: *const c_char) -> Vec<u8> {
	// SAFETY: null or a C string.
	unsafe { if s.is_null() { Vec::new() } else { bytes(s).to_vec() } }
}

/// Runs text through the argp's help filter.
unsafe fn filtered(a: *const Argp, s: *const State, key: c_int, doc: *const c_char) -> Vec<u8> {
	// SAFETY: a filter returns its argument, null, or a malloc'ed string.
	unsafe {
		let Some(f) = (*a).help_filter else { return text(doc) };
		let input = if s.is_null() { core::ptr::null_mut() } else { (*s).input };
		let r = f(key, doc, input);
		let v = text(r);
		if !r.is_null() && r.cast_const() != doc {
			musl::free(r.cast());
		}
		v
	}
}

unsafe fn items(nodes: &[Node], s: *const State, builtins: bool) -> Vec<Item> {
	let mut out: Vec<Item> = Vec::new();
	let mut clusters: Vec<Vec<Place>> = Vec::new();
	// SAFETY: the tree is valid; parents come before their children.
	unsafe {
		for (n, node) in nodes.iter().enumerate() {
			let mut cluster = node.parent.map_or(Vec::new(), |p| clusters[p].clone());
			// Without a header or a group, a child's options join the parent's.
			if node.parent.is_some() && (!node.header.is_null() || node.group != 0) {
				cluster.push((node.group < 0, node.group, n));
			}
			let header = text(node.header);
			let quiet = !node.header.is_null() && header.is_empty();
			if !header.is_empty() {
				let mut i = Item::new(&cluster, 0);
				(i.doc, i.header) = (header, true);
				out.push(i);
			}
			clusters.push(cluster.clone());
			let mut group = 0;
			for o in options(node.argp) {
				if o.flags & OPTION_ALIAS != 0
					&& let Some(i) = out.last_mut()
				{
					if o.flags & OPTION_HIDDEN == 0 {
						if is_short(o) {
							i.short.push(o.key as u8);
						}
						if !o.name.is_null() {
							i.long.push(text(o.name));
						}
					}
					continue;
				}
				let header = o.name.is_null() && o.key == 0;
				group = if o.group != 0 {
					o.group
				} else if header {
					// A header without a number starts the next group.
					group + 1
				} else {
					group
				};
				let mut i = Item::new(&cluster, group);
				i.quiet = quiet;
				i.header = header;
				i.hidden = o.flags & OPTION_HIDDEN != 0;
				i.usage = o.flags & (OPTION_NO_USAGE | OPTION_HIDDEN) == 0;
				i.doc = if header { text(o.doc) } else { filtered(node.argp, s, o.key, o.doc) };
				if o.flags & OPTION_DOC != 0 {
					i.doc_name = Some(text(o.name));
				} else {
					if is_short(o) {
						i.short.push(o.key as u8);
					}
					if !o.name.is_null() {
						i.long.push(text(o.name));
					}
					if !o.arg.is_null() {
						i.arg = Some((text(o.arg), o.flags & OPTION_ARG_OPTIONAL != 0));
					}
				}
				out.push(i);
			}
		}
		if builtins {
			let version = has_version();
			let all = [
				("?", "help", "Give this help list", true),
				("", "usage", "Give a short usage message", true),
				("V", "version", "Print program version", version),
			];
			for (short, long, doc, _) in all.into_iter().filter(|a| a.3) {
				let mut i = Item::new(&[], -1);
				(i.short, i.long, i.doc) = (short.into(), alloc::vec![long.into()], doc.into());
				out.push(i);
			}
		}
	}
	out.sort_by_cached_key(|i| (i.place.clone(), i.key()));
	out
}

unsafe fn help(argp: *const Argp, s: *const State, out: *mut File, flags: c_uint, name: *const c_char, builtins: bool) {
	let mut p = Page::default();
	// SAFETY: the tree is valid and `name` a C string.
	unsafe {
		musl::flockfile(out);
		let mut nodes = Vec::new();
		if !argp.is_null() {
			collect(argp, None, 0, core::ptr::null(), 0, &mut nodes);
		}
		let list = items(&nodes, s, builtins && flags & (HELP_LONG | HELP_USAGE | HELP_SHORT_USAGE) != 0);
		let name = bytes(name);
		if flags & (HELP_USAGE | HELP_SHORT_USAGE) != 0 {
			usage(&mut p, &nodes, s, &list, name, flags & HELP_USAGE != 0);
		}
		if flags & HELP_PRE_DOC != 0 {
			docs(&mut p, &nodes, s, false, false);
		}
		if flags & HELP_SEE != 0 {
			let see = [b"Try `", name, b" --help' or `", name, b" --usage' for more information.\n"].concat();
			p.put(&see);
		}
		if flags & HELP_LONG != 0 && list.iter().any(|i| !i.hidden) {
			if !p.text.is_empty() {
				p.put(b"\n");
			}
			long_help(&mut p, &list);
		}
		if flags & HELP_POST_DOC != 0 {
			let blank = !p.text.is_empty();
			docs(&mut p, &nodes, s, true, blank);
		}
		if flags & HELP_BUG_ADDR != 0 && !argp_program_bug_address.is_null() {
			if !p.text.is_empty() {
				p.put(b"\n");
			}
			let line = [b"Report bugs to ", bytes(argp_program_bug_address), b".\n"].concat();
			p.put(&line);
		}
		musl::fwrite(p.text.as_ptr().cast(), 1, p.text.len(), out);
		musl::funlockfile(out);
	}
}

unsafe fn usage(p: &mut Page, nodes: &[Node], s: *const State, list: &[Item], name: &[u8], full: bool) {
	// Several lines in args_doc mean alternative forms.
	// SAFETY: the tree is valid.
	let forms: Vec<Vec<Vec<u8>>> = unsafe {
		nodes
			.iter()
			.map(|n| filtered(n.argp, s, KEY_HELP_ARGS_DOC, (*n.argp).args_doc).split(|&c| c == b'\n').map(<[u8]>::to_vec).collect())
			.collect()
	};
	let count = forms.iter().map(Vec::len).max().unwrap_or(1);
	for i in 0..count {
		p.put(if i == 0 { b"Usage: " } else { b"  or:  " });
		p.put(name);
		if !full || i > 0 {
			if list.iter().any(|i| !i.header) {
				p.piece(b"[OPTION...]");
			}
		} else {
			usage_options(p, list);
		}
		for f in &forms {
			let form = f.get(i).unwrap_or(&f[0]);
			if !form.is_empty() {
				p.piece(form);
			}
		}
		p.put(b"\n");
	}
}

fn usage_options(p: &mut Page, list: &[Item]) {
	let shown = || list.iter().filter(|i| i.usage && !i.header);
	let mut flags: Vec<u8> = shown().filter(|i| i.arg.is_none()).flat_map(|i| i.short.iter().copied()).collect();
	if !flags.is_empty() {
		flags.splice(0..0, *b"[-");
		flags.push(b']');
		p.piece(&flags);
	}
	for i in shown() {
		if let Some((arg, optional)) = &i.arg {
			for &c in &i.short {
				let v = if *optional { [b"[-", &[c][..], b"[", arg, b"]]"].concat() } else { [b"[-", &[c][..], b" ", arg, b"]"].concat() };
				p.piece(&v);
			}
		}
	}
	for i in shown() {
		// glibc lists documentation entries as if they were options.
		if let Some(n) = &i.doc_name {
			p.piece(&[b"[--", &n[..], b"]"].concat());
		}
		for l in &i.long {
			let v = match &i.arg {
				None => [b"[--", &l[..], b"]"].concat(),
				Some((a, true)) => [b"[--", &l[..], b"[=", a, b"]]"].concat(),
				Some((a, false)) => [b"[--", &l[..], b"=", a, b"]"].concat(),
			};
			p.piece(&v);
		}
	}
}

/// The part of each argp's doc before or after its vertical tab. In front of
/// the options glibc prints only the first one it finds.
unsafe fn docs(p: &mut Page, nodes: &[Node], s: *const State, post: bool, mut blank: bool) {
	for node in nodes {
		// SAFETY: the tree is valid.
		let (doc, extra) = unsafe {
			let a = &*node.argp;
			let doc = text(a.doc);
			let mut parts = doc.splitn(2, |&c| c == b'\x0b');
			let mut part = parts.next().unwrap_or_default().to_vec();
			if post {
				part = parts.next().unwrap_or_default().to_vec();
			}
			if a.help_filter.is_some() {
				let key = if post { KEY_HELP_POST_DOC } else { KEY_HELP_PRE_DOC };
				part.push(0);
				let given = if part.len() == 1 { core::ptr::null() } else { part.as_ptr().cast() };
				let doc = filtered(a, s, key, given);
				let extra = if post { filtered(a, s, KEY_HELP_EXTRA, core::ptr::null()) } else { Vec::new() };
				(doc, extra)
			} else {
				(part, Vec::new())
			}
		};
		for t in [doc, extra] {
			if t.is_empty() {
				continue;
			}
			if blank {
				p.put(b"\n");
			}
			p.fill(&t, 0);
			if p.column > 0 {
				p.put(b"\n");
			}
			if !post {
				return;
			}
			blank = true;
		}
	}
}

fn long_help(p: &mut Page, list: &[Item]) {
	// The entry above, and whether its group has a header.
	let mut last: Option<(&Item, bool)> = None;
	let mut note = false;
	for i in list.iter().filter(|i| !i.hidden) {
		if i.header {
			if !i.doc.is_empty() {
				if last.is_some() {
					p.put(b"\n");
				}
				p.pad(HEADER_COLUMN);
				p.fill(&i.doc, HEADER_COLUMN);
				p.put(b"\n");
				last = Some((i, true));
			}
			continue;
		}
		let mut headed = false;
		if let Some((above, under_header)) = last {
			let gap = if above.cluster() == i.cluster() { under_header && above.place != i.place } else { !i.quiet };
			if gap && !(above.header && above.cluster() == i.cluster() && above.place.last() < i.place.last()) {
				p.put(b"\n");
			}
			headed = under_header && above.place == i.place;
		}
		last = Some((i, headed));
		p.pad(SHORT_COLUMN);
		let mut first = true;
		let mut comma = |p: &mut Page, column: usize| {
			if !first {
				p.put(b", ");
			}
			first = false;
			p.pad(column);
		};
		let arg = |p: &mut Page, long: bool| match &i.arg {
			None => {}
			Some((a, true)) => {
				p.put(if long { b"[=" } else { b"[" });
				p.put(a);
				p.put(b"]");
			}
			Some((a, false)) => {
				p.put(if long { b"=" } else { b" " });
				p.put(a);
			}
		};
		if let Some(n) = &i.doc_name {
			p.put(n);
		}
		for &c in &i.short {
			comma(p, SHORT_COLUMN);
			p.put(b"-");
			p.put(&[c]);
			// With a long name too, the argument is shown there only.
			if i.long.is_empty() {
				arg(p, false);
			} else {
				note |= i.arg.is_some();
			}
		}
		for l in &i.long {
			comma(p, LONG_COLUMN);
			p.put(b"--");
			p.put(l);
			arg(p, true);
		}
		if !i.doc.is_empty() {
			if p.column > DOC_COLUMN - 1 + 3 || p.column + 1 > DOC_COLUMN + 3 {
				p.put(b"\n");
			}
			if p.column >= DOC_COLUMN {
				p.put(b"   ");
			}
			p.pad(DOC_COLUMN);
			p.fill(&i.doc, DOC_COLUMN);
		}
		p.put(b"\n");
	}
	if note {
		p.put(b"\n");
		p.fill(b"Mandatory or optional arguments to long options are also mandatory or optional for any corresponding short options.", 0);
		p.put(b"\n");
	}
}
