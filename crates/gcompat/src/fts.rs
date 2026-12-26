//! `fts`: walking file trees, as fts(3) describes it.
//!
//! We never change the working directory. Programs reach files through
//! `fts_accpath`, which here is always the same as `fts_path`.

use crate::util::{self, bytes};
use crate::{abi, musl};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_long, c_void};

const FTS_COMFOLLOW: c_int = 0x01;
const FTS_LOGICAL: c_int = 0x02;
const FTS_NOSTAT: c_int = 0x08;
const FTS_PHYSICAL: c_int = 0x10;
const FTS_SEEDOT: c_int = 0x20;
const FTS_XDEV: c_int = 0x40;
const FTS_OPTIONMASK: c_int = 0xff;
const FTS_NAMEONLY: c_int = 0x100;

const FTS_D: u16 = 1;
const FTS_DC: u16 = 2;
const FTS_DEFAULT: u16 = 3;
const FTS_DNR: u16 = 4;
const FTS_DOT: u16 = 5;
const FTS_DP: u16 = 6;
const FTS_ERR: u16 = 7;
const FTS_F: u16 = 8;
const FTS_NS: u16 = 10;
const FTS_NSOK: u16 = 11;
const FTS_SL: u16 = 12;
const FTS_SLNONE: u16 = 13;

const FTS_AGAIN: c_int = 1;
const FTS_FOLLOW: c_int = 2;
const FTS_NOINSTR: c_int = 3;
const FTS_SKIP: c_int = 4;

const EINVAL: c_int = 22;
const ENOENT: c_int = 2;

/// `FTSENT` from <fts.h>.
#[repr(C)]
pub struct Entry {
	cycle: *mut Entry,
	parent: *mut Entry,
	link: *mut Entry,
	number: c_long,
	pointer: *mut c_void,
	accpath: *mut c_char,
	path: *mut c_char,
	errno: c_int,
	symfd: c_int,
	pathlen: u16,
	namelen: u16,
	ino: u64,
	dev: u64,
	nlink: abi::Nlink,
	level: i16,
	info: u16,
	flags: u16,
	instr: u16,
	statp: *mut abi::Stat,
	name: [c_char; 8],
}

abi::layout! {
	Entry = "FTSENT" { ino = "fts_ino", info = "fts_info", statp = "fts_statp", name = "fts_name" };
}

type Compare = Option<unsafe extern "C" fn(*const *const Entry, *const *const Entry) -> c_int>;

pub struct Fts {
	options: c_int,
	compare: Compare,
	/// The entry returned last; null before the start and after the end.
	cur: *mut Entry,
	/// The command line's entries until the first read.
	roots: *mut Entry,
	/// Children of `cur` that fts_children has already listed.
	children: *mut Entry,
	have_children: bool,
	started: bool,
	root_dev: u64,
}

/// Entry, stat record, name and path in one block.
unsafe fn new_entry(parent: *mut Entry, dir: &[u8], name: &[u8]) -> *mut Entry {
	let slash = if dir.is_empty() || dir.ends_with(b"/") { 0 } else { 1 };
	let pathlen = dir.len() + slash + name.len();
	let stat_at = (core::mem::offset_of!(Entry, name) + name.len() + 1).next_multiple_of(16);
	let path_at = stat_at + size_of::<abi::Stat>();
	// SAFETY: the offsets lie inside a block of the computed size, which calloc
	// has cleared.
	unsafe {
		let b = musl::calloc(1, (path_at + pathlen + 1).max(size_of::<Entry>())).cast::<u8>();
		if b.is_null() {
			return core::ptr::null_mut();
		}
		let e = b.cast::<Entry>();
		let path = b.add(path_at);
		core::ptr::copy_nonoverlapping(dir.as_ptr(), path, dir.len());
		if slash == 1 {
			*path.add(dir.len()) = b'/';
		}
		core::ptr::copy_nonoverlapping(name.as_ptr(), path.add(dir.len() + slash), name.len());
		core::ptr::copy_nonoverlapping(name.as_ptr(), (&raw mut (*e).name).cast(), name.len());
		(*e).parent = parent;
		(*e).path = path.cast();
		(*e).accpath = path.cast();
		(*e).pathlen = pathlen as u16;
		(*e).namelen = name.len() as u16;
		(*e).statp = b.add(stat_at).cast();
		(*e).instr = FTS_NOINSTR as u16;
		(*e).symfd = -1;
		e
	}
}

unsafe fn free_list(mut e: *mut Entry) {
	while !e.is_null() {
		// SAFETY: entries are single malloc blocks, freed once.
		unsafe {
			let next = (*e).link;
			musl::free(e.cast());
			e = next;
		}
	}
}

/// Fills in the stat record and returns the entry's kind.
unsafe fn examine(e: *mut Entry, follow: bool) -> u16 {
	const S_IFMT: u32 = 0o170000;
	// SAFETY: `e` is a live entry with its own path and stat record.
	unsafe {
		let e = &mut *e;
		if !follow || musl::stat(e.path, e.statp) != 0 {
			let failed = follow.then(util::errno);
			if musl::lstat(e.path, e.statp) != 0 {
				e.errno = util::errno();
				e.statp.write_bytes(0, 1);
				return FTS_NS;
			}
			if let Some(errno) = failed {
				if (*e.statp).mode & S_IFMT == 0o120000 && errno == ENOENT {
					util::set_errno(0);
					return FTS_SLNONE;
				}
				e.errno = errno;
				e.statp.write_bytes(0, 1);
				return FTS_NS;
			}
		}
		let st = &*e.statp;
		(e.ino, e.dev, e.nlink) = (st.ino, st.dev, st.nlink);
		match st.mode & S_IFMT {
			0o040000 => {
				if e.level > 0 && matches!(bytes((&raw const e.name).cast()), b"." | b"..") {
					return FTS_DOT;
				}
				let mut up = e.parent;
				while !up.is_null() {
					if (*up).ino == e.ino && (*up).dev == e.dev {
						e.cycle = up;
						return FTS_DC;
					}
					up = (*up).parent;
				}
				FTS_D
			}
			0o120000 => FTS_SL,
			0o100000 => FTS_F,
			_ => FTS_DEFAULT,
		}
	}
}

impl Fts {
	/// Sorts entries and links them; returns the first.
	unsafe fn chain(&self, mut all: Vec<*mut Entry>) -> *mut Entry {
		if let Some(f) = self.compare {
			// SAFETY: the program's function gets pointers to two live entries,
			// both of the same level.
			all.sort_by(|a, b| unsafe { f((a as *const *mut Entry).cast(), (b as *const *mut Entry).cast()) }.cmp(&0));
		}
		let mut next = core::ptr::null_mut();
		for &e in all.iter().rev() {
			// SAFETY: a live entry.
			unsafe { (*e).link = next };
			next = e;
		}
		next
	}

	/// Lists a directory. `Err` holds the reason why it cannot be read.
	unsafe fn list(&self, dir: *mut Entry, names_only: bool) -> Result<*mut Entry, c_int> {
		const DT_UNKNOWN: u8 = 0;
		const DT_DIR: u8 = 4;
		// SAFETY: `dir` is a live entry; the stream is used here alone.
		unsafe {
			let d = musl::opendir((*dir).path);
			if d.is_null() {
				return Err(util::errno());
			}
			let mut all = Vec::new();
			let error;
			loop {
				util::set_errno(0);
				let r = musl::readdir(d);
				if r.is_null() {
					error = util::errno();
					break;
				}
				let name = bytes((&raw const (*r).name).cast());
				let dots = matches!(name, b"." | b"..");
				if dots && self.options & FTS_SEEDOT == 0 {
					continue;
				}
				let e = new_entry(dir, bytes((*dir).path), name);
				if e.is_null() {
					error = util::errno();
					break;
				}
				(*e).level = (*dir).level + 1;
				let known = !matches!((*r).kind, DT_UNKNOWN | DT_DIR);
				if names_only {
					(*e).info = FTS_NSOK;
				} else if self.options & FTS_NOSTAT != 0 && self.options & FTS_PHYSICAL != 0 && known {
					(*e).info = FTS_NSOK;
					(*e).ino = (*r).ino;
				} else {
					(*e).info = examine(e, self.options & FTS_LOGICAL != 0);
				}
				all.push(e);
			}
			musl::closedir(d);
			let first = self.chain(all);
			if error != 0 {
				free_list(first);
				return Err(error);
			}
			Ok(first)
		}
	}

	/// Obey what fts_set asked for; `None` skips the entry.
	unsafe fn arrive(&mut self, e: *mut Entry) -> *mut Entry {
		// SAFETY: `e` is a live entry.
		unsafe {
			if (*e).instr as c_int == FTS_FOLLOW {
				(*e).instr = FTS_NOINSTR as u16;
				(*e).info = examine(e, true);
			}
			if (*e).level == 0 {
				self.root_dev = (*e).dev;
			}
		}
		self.cur = e;
		e
	}

	unsafe fn read(&mut self) -> *mut Entry {
		// SAFETY: `cur` and the lists hold live entries that this walk owns.
		unsafe {
			if !self.started {
				self.started = true;
				let first = core::mem::replace(&mut self.roots, core::ptr::null_mut());
				if first.is_null() {
					util::set_errno(0);
					return first;
				}
				return self.next_wanted(first);
			}
			let e = self.cur;
			if e.is_null() {
				util::set_errno(0);
				return e;
			}
			let instr = (*e).instr as c_int;
			(*e).instr = FTS_NOINSTR as u16;
			if instr == FTS_AGAIN {
				(*e).info = examine(e, false);
				return e;
			}
			if instr == FTS_FOLLOW && matches!((*e).info, FTS_SL | FTS_SLNONE) {
				(*e).info = examine(e, true);
				return e;
			}
			if (*e).info == FTS_D {
				let other = self.options & FTS_XDEV != 0 && (*e).dev != self.root_dev;
				if instr == FTS_SKIP || other {
					self.drop_children();
					(*e).info = FTS_DP;
					return e;
				}
				let list = if self.have_children {
					self.have_children = false;
					// A list of names alone has no stat data yet.
					let l = core::mem::replace(&mut self.children, core::ptr::null_mut());
					let mut c = l;
					while !c.is_null() {
						if (*c).info == FTS_NSOK && self.options & FTS_NOSTAT == 0 {
							(*c).info = examine(c, self.options & FTS_LOGICAL != 0);
						}
						c = (*c).link;
					}
					Ok(l)
				} else {
					self.list(e, false)
				};
				match list {
					Err(errno) => {
						(*e).errno = errno;
						(*e).info = FTS_DNR;
						return e;
					}
					Ok(first) if !first.is_null() => return self.next_wanted(first),
					Ok(_) => {
						(*e).info = FTS_DP;
						return e;
					}
				}
			}
			self.leave(e)
		}
	}

	/// The first entry of `e`'s list that is not to be skipped.
	unsafe fn next_wanted(&mut self, e: *mut Entry) -> *mut Entry {
		// SAFETY: as in `read`.
		unsafe { if (*e).instr as c_int == FTS_SKIP { self.leave(e) } else { self.arrive(e) } }
	}

	/// Goes on to the sibling, or back up to the directory.
	unsafe fn leave(&mut self, e: *mut Entry) -> *mut Entry {
		// SAFETY: as in `read`; `e` is not used after it is freed.
		unsafe {
			let (mut next, parent) = ((*e).link, (*e).parent);
			musl::free(e.cast());
			while !next.is_null() && (*next).instr as c_int == FTS_SKIP {
				let skipped = next;
				next = (*next).link;
				musl::free(skipped.cast());
			}
			if !next.is_null() {
				return self.arrive(next);
			}
			self.cur = parent;
			if parent.is_null() {
				util::set_errno(0);
			} else {
				(*parent).info = if (*parent).errno != 0 { FTS_ERR } else { FTS_DP };
			}
			parent
		}
	}

	unsafe fn drop_children(&mut self) {
		// SAFETY: the list is owned and not referenced elsewhere.
		unsafe { free_list(core::mem::replace(&mut self.children, core::ptr::null_mut())) };
		self.have_children = false;
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fts_open(paths: *const *mut c_char, options: c_int, compare: Compare) -> *mut Fts {
	if options & !FTS_OPTIONMASK != 0 {
		util::set_errno(EINVAL);
		return core::ptr::null_mut();
	}
	let mut f = Box::new(Fts {
		options,
		compare,
		cur: core::ptr::null_mut(),
		roots: core::ptr::null_mut(),
		children: core::ptr::null_mut(),
		have_children: false,
		started: false,
		root_dev: 0,
	});
	// SAFETY: `paths` is a null-terminated array of C strings.
	unsafe {
		let mut all = Vec::new();
		let mut p = paths;
		while !(*p).is_null() {
			let path = bytes(*p);
			if path.is_empty() {
				util::set_errno(ENOENT);
				return core::ptr::null_mut();
			}
			let e = new_entry(core::ptr::null_mut(), b"", path);
			if e.is_null() {
				return core::ptr::null_mut();
			}
			(*e).info = examine(e, options & (FTS_COMFOLLOW | FTS_LOGICAL) != 0);
			all.push(e);
			p = p.add(1);
		}
		f.roots = f.chain(all);
	}
	Box::into_raw(f)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fts_read(f: *mut Fts) -> *mut Entry {
	// SAFETY: `f` came from fts_open.
	unsafe { (*f).read() }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fts_children(f: *mut Fts, instr: c_int) -> *mut Entry {
	if instr != 0 && instr != FTS_NAMEONLY {
		util::set_errno(EINVAL);
		return core::ptr::null_mut();
	}
	// SAFETY: `f` came from fts_open.
	unsafe {
		let f = &mut *f;
		util::set_errno(0);
		if !f.started {
			return f.roots;
		}
		if f.cur.is_null() || (*f.cur).info != FTS_D {
			return core::ptr::null_mut();
		}
		f.drop_children();
		match f.list(f.cur, instr == FTS_NAMEONLY) {
			Ok(l) => {
				f.children = l;
				f.have_children = true;
				l
			}
			Err(e) => {
				util::set_errno(e);
				core::ptr::null_mut()
			}
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fts_set(_: *mut Fts, e: *mut Entry, instr: c_int) -> c_int {
	if !(0..=FTS_SKIP).contains(&instr) {
		util::set_errno(EINVAL);
		return 1;
	}
	// SAFETY: `e` is an entry of this walk.
	unsafe { (*e).instr = instr as u16 };
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fts_close(f: *mut Fts) -> c_int {
	// SAFETY: `f` came from fts_open and is not used again. The current entry,
	// its later siblings and all parents with theirs are still allocated.
	unsafe {
		let mut f = Box::from_raw(f);
		f.drop_children();
		free_list(f.roots);
		let mut e = f.cur;
		while !e.is_null() {
			let parent = (*e).parent;
			free_list(e);
			e = parent;
		}
	}
	0
}
