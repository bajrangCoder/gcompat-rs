//! GNU's `re_*` interface with its own small regular expression engine, and
//! `regcomp`/`regexec` for programs that use glibc's `regex_t` and `regmatch_t`.
//!
//! regcomp and regexec keep using musl's engine. The `re_*` functions need one
//! that knows the syntax bits of <regex.h>, so they get this one. As in
//! glibc, a match is the leftmost and the longest from there; subexpressions
//! then follow the order in which alternatives are written.
//!
//! Without back-references a pattern is matched on sets of positions, which
//! takes time in proportion to pattern and text. Back-references need plain
//! backtracking, which gives up (-2) after a bounded amount of work.

use crate::caller::{is_glibc, with_caller};
use crate::next::next;
use crate::{musl, util};
use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

// Syntax bits from <regex.h>.
const BACKSLASH_ESCAPE_IN_LISTS: c_ulong = 1;
const BK_PLUS_QM: c_ulong = 1 << 1;
const CHAR_CLASSES: c_ulong = 1 << 2;
const CONTEXT_INDEP_ANCHORS: c_ulong = 1 << 3;
const CONTEXT_INDEP_OPS: c_ulong = 1 << 4;
const CONTEXT_INVALID_OPS: c_ulong = 1 << 5;
const DOT_NEWLINE: c_ulong = 1 << 6;
const DOT_NOT_NULL: c_ulong = 1 << 7;
const HAT_LISTS_NOT_NEWLINE: c_ulong = 1 << 8;
const INTERVALS: c_ulong = 1 << 9;
const LIMITED_OPS: c_ulong = 1 << 10;
const NEWLINE_ALT: c_ulong = 1 << 11;
const NO_BK_BRACES: c_ulong = 1 << 12;
const NO_BK_PARENS: c_ulong = 1 << 13;
const NO_BK_REFS: c_ulong = 1 << 14;
const NO_BK_VBAR: c_ulong = 1 << 15;
const NO_EMPTY_RANGES: c_ulong = 1 << 16;
const UNMATCHED_RIGHT_PAREN_ORD: c_ulong = 1 << 17;
const NO_GNU_OPS: c_ulong = 1 << 19;
const INVALID_INTERVAL_ORD: c_ulong = 1 << 21;
const ICASE: c_ulong = 1 << 22;
const CARET_ANCHORS_HERE: c_ulong = 1 << 23;
const CONTEXT_INVALID_DUP: c_ulong = 1 << 24;
const NO_SUB: c_ulong = 1 << 25;

const DUP_MAX: u32 = 0x7fff;

/// `struct re_pattern_buffer`, which is also `regex_t`.
#[repr(C)]
pub struct Pattern {
	/// Our `Program`. After musl's regcomp: the number of subexpressions.
	program: *mut Program,
	/// Always 0 for our programs. After regcomp: musl's data, never null.
	allocated: usize,
	used: c_ulong,
	syntax: c_ulong,
	fastmap: *mut u8,
	translate: *const u8,
	nsub: usize,
	/// can_be_null:1, regs_allocated:2, fastmap_accurate, no_sub, not_bol,
	/// not_eol, newline_anchor.
	bits: u32,
}

const REGS_SHIFT: u32 = 1;
const REGS_MASK: u32 = 3 << REGS_SHIFT;
const REGS_REALLOCATE: u32 = 1 << REGS_SHIFT;
const REGS_FIXED: u32 = 2 << REGS_SHIFT;
const FASTMAP_ACCURATE: u32 = 1 << 3;
const NO_SUB_BIT: u32 = 1 << 4;
const NOT_BOL: u32 = 1 << 5;
const NOT_EOL: u32 = 1 << 6;
const NEWLINE_ANCHOR: u32 = 1 << 7;

/// `struct re_registers`
#[repr(C)]
pub struct Registers {
	num: c_uint,
	start: *mut c_int,
	end: *mut c_int,
}

crate::abi::layout! {
	Pattern = "struct re_pattern_buffer" { nsub = "re_nsub", fastmap = "fastmap", translate = "translate" };
	Registers = "struct re_registers" {};
}

// ---- Pattern ----------------------------------------------------------------

struct Set {
	ranges: Vec<(u32, u32)>,
	classes: Vec<c_ulong>,
	negated: bool,
}

enum Node {
	Empty,
	Char(u32),
	Any,
	Set(Set),
	/// `\w`, or `\W` when false.
	Word(bool),
	/// `\s`, or `\S` when false.
	Space(bool),
	LineStart,
	LineEnd,
	TextStart,
	TextEnd,
	/// `\b`, or `\B` when false.
	Boundary(bool),
	WordStart,
	WordEnd,
	Group(usize, Box<Node>),
	Cat(Vec<Node>),
	Alt(Vec<Node>),
	Repeat(Box<Node>, u32, u32),
	Back(usize),
}

struct Program {
	root: Node,
	groups: usize,
	syntax: c_ulong,
	/// Characters are UTF-8 sequences, not bytes.
	utf8: bool,
	backrefs: bool,
	translate: Option<Box<[u8; 256]>>,
	/// Bytes a match can start with; all set when it can be empty.
	first: [bool; 256],
	can_be_empty: bool,
}

type Error = &'static core::ffi::CStr;

struct Parser<'a> {
	p: &'a [u32],
	i: usize,
	syntax: c_ulong,
	groups: usize,
	closed: Vec<bool>,
	backrefs: bool,
	depth: usize,
}

#[derive(PartialEq, Clone, Copy)]
enum Token {
	End,
	Char(u32),
	/// A backslash and this character, without special meaning.
	Star,
	Plus,
	Question,
	OpenBrace,
	Bar,
	Open,
	Close,
	Caret,
	Dollar,
	Dot,
	Bracket,
	Escape(u32),
	Trailing,
}

fn is_word(c: u32) -> bool {
	// SAFETY: takes any value.
	c == b'_' as u32 || unsafe { musl::iswalnum(c) } != 0
}

fn fold(c: u32) -> u32 {
	// SAFETY: takes any value.
	unsafe { musl::towlower(c) }
}

impl Parser<'_> {
	fn has(&self, bit: c_ulong) -> bool {
		self.syntax & bit != 0
	}

	/// The token at `i` and its length.
	fn token_at(&self, i: usize) -> (Token, usize) {
		let Some(&c) = self.p.get(i) else { return (Token::End, 0) };
		let ascii = u8::try_from(c).unwrap_or(0);
		if ascii == b'\\' {
			let Some(&e) = self.p.get(i + 1) else { return (Token::Trailing, 1) };
			let limited = self.has(LIMITED_OPS);
			let t = match u8::try_from(e).unwrap_or(0) {
				b'|' if !limited && !self.has(NO_BK_VBAR) => Token::Bar,
				b'(' if !self.has(NO_BK_PARENS) => Token::Open,
				b')' if !self.has(NO_BK_PARENS) => Token::Close,
				b'{' if self.has(INTERVALS) && !self.has(NO_BK_BRACES) => Token::OpenBrace,
				b'+' if !limited && self.has(BK_PLUS_QM) => Token::Plus,
				b'?' if !limited && self.has(BK_PLUS_QM) => Token::Question,
				_ => Token::Escape(e),
			};
			return (t, 2);
		}
		let limited = self.has(LIMITED_OPS);
		let t = match ascii {
			b'*' => Token::Star,
			b'+' if !limited && !self.has(BK_PLUS_QM) => Token::Plus,
			b'?' if !limited && !self.has(BK_PLUS_QM) => Token::Question,
			b'{' if self.has(INTERVALS) && self.has(NO_BK_BRACES) => Token::OpenBrace,
			b'|' if !limited && self.has(NO_BK_VBAR) => Token::Bar,
			b'\n' if self.has(NEWLINE_ALT) => Token::Bar,
			b'(' if self.has(NO_BK_PARENS) => Token::Open,
			b')' if self.has(NO_BK_PARENS) => Token::Close,
			b'^' => Token::Caret,
			b'$' => Token::Dollar,
			b'.' => Token::Dot,
			b'[' => Token::Bracket,
			_ => Token::Char(c),
		};
		(t, 1)
	}

	fn alternatives(&mut self) -> Result<Node, Error> {
		if self.depth > 250 {
			return Err(c"Pattern is nested too deeply");
		}
		let mut all = Vec::new();
		loop {
			all.push(self.sequence()?);
			let (t, n) = self.token_at(self.i);
			if t != Token::Bar {
				break;
			}
			self.i += n;
		}
		Ok(if all.len() == 1 { all.remove(0) } else { Node::Alt(all) })
	}

	fn sequence(&mut self) -> Result<Node, Error> {
		let mut all: Vec<Node> = Vec::new();
		let begin = self.i;
		loop {
			let at = self.i;
			let (t, n) = self.token_at(at);
			// Nothing that an operator could apply to yet.
			let start = at == begin || matches!(all.last(), Some(Node::LineStart)) && !self.has(CONTEXT_INDEP_ANCHORS);
			let node = match t {
				Token::End | Token::Bar => break,
				Token::Close => {
					if self.depth > 0 {
						break;
					}
					if !self.has(UNMATCHED_RIGHT_PAREN_ORD) {
						return Err(c"Closing parenthesis without an opening one");
					}
					self.i += n;
					Node::Char(b')' as u32)
				}
				Token::Trailing => return Err(c"Backslash at the end"),
				Token::Open => {
					self.i += n;
					let number = self.groups + 1;
					self.groups = number;
					self.closed.push(false);
					self.depth += 1;
					let inner = self.alternatives()?;
					self.depth -= 1;
					let (t, n) = self.token_at(self.i);
					if t != Token::Close {
						return Err(c"Opening parenthesis without a closing one");
					}
					self.i += n;
					self.closed[number - 1] = true;
					Node::Group(number, Box::new(inner))
				}
				Token::Star | Token::Plus | Token::Question | Token::OpenBrace if start => {
					if self.has(CONTEXT_INVALID_OPS) || t == Token::OpenBrace && self.has(CONTEXT_INVALID_DUP) {
						return Err(c"Nothing before a repetition");
					}
					self.i += n;
					if self.has(CONTEXT_INDEP_OPS) && t != Token::OpenBrace {
						continue;
					}
					Node::Char(self.p[self.i - 1])
				}
				Token::Star | Token::Plus | Token::Question | Token::OpenBrace => {
					let node = all.pop().unwrap_or(Node::Empty);
					let (node, plain) = self.repeat(node, t, n)?;
					all.push(node);
					if plain {
						self.i = at + n;
						all.push(Node::Char(b'{' as u32));
					}
					continue;
				}
				Token::Caret => {
					self.i += n;
					if at == begin || self.has(CONTEXT_INDEP_ANCHORS) || (self.has(CARET_ANCHORS_HERE) && at == 0) {
						Node::LineStart
					} else {
						Node::Char(b'^' as u32)
					}
				}
				Token::Dollar => {
					self.i += n;
					let next = self.token_at(self.i).0;
					if self.has(CONTEXT_INDEP_ANCHORS) || matches!(next, Token::End | Token::Bar) || next == Token::Close && self.depth > 0
					{
						Node::LineEnd
					} else {
						Node::Char(b'$' as u32)
					}
				}
				Token::Dot => {
					self.i += n;
					Node::Any
				}
				Token::Bracket => {
					self.i += n;
					Node::Set(self.set()?)
				}
				Token::Char(c) => {
					self.i += n;
					Node::Char(if self.has(ICASE) { fold(c) } else { c })
				}
				Token::Escape(c) => {
					self.i += n;
					self.escape(c)?
				}
			};
			all.push(node);
		}
		Ok(match all.len() {
			0 => Node::Empty,
			1 => all.remove(0),
			_ => Node::Cat(all),
		})
	}

	fn escape(&mut self, c: u32) -> Result<Node, Error> {
		let ascii = u8::try_from(c).unwrap_or(0);
		if let b'1'..=b'9' = ascii
			&& !self.has(NO_BK_REFS)
		{
			let n = (ascii - b'0') as usize;
			if self.closed.get(n - 1) != Some(&true) {
				return Err(c"Reference to a group that does not exist");
			}
			self.backrefs = true;
			return Ok(Node::Back(n));
		}
		if !self.has(NO_GNU_OPS) {
			let node = match ascii {
				b'w' => Some(Node::Word(true)),
				b'W' => Some(Node::Word(false)),
				b's' => Some(Node::Space(true)),
				b'S' => Some(Node::Space(false)),
				b'b' => Some(Node::Boundary(true)),
				b'B' => Some(Node::Boundary(false)),
				b'<' => Some(Node::WordStart),
				b'>' => Some(Node::WordEnd),
				b'`' => Some(Node::TextStart),
				b'\'' => Some(Node::TextEnd),
				_ => None,
			};
			if let Some(n) = node {
				return Ok(n);
			}
		}
		Ok(Node::Char(if self.has(ICASE) { fold(c) } else { c }))
	}

	/// Applies one operator. The flag is true for a `{` that starts no interval
	/// and is to be taken literally.
	fn repeat(&mut self, node: Node, t: Token, n: usize) -> Result<(Node, bool), Error> {
		self.i += n;
		let (min, max) = match t {
			Token::Star => (0, u32::MAX),
			Token::Plus => (1, u32::MAX),
			Token::Question => (0, 1),
			_ => match self.interval() {
				Some((min, max)) if min <= max && min <= DUP_MAX && (max == u32::MAX || max <= DUP_MAX) => (min, max),
				Some(_) => return Err(c"Invalid repetition count"),
				None if self.has(INVALID_INTERVAL_ORD) => return Ok((node, true)),
				None => return Err(c"Invalid or unfinished repetition count"),
			},
		};
		// Anchors match nothing, so once is as good as many times.
		Ok((Node::Repeat(Box::new(node), min, max), false))
	}

	fn number(&mut self) -> Option<u32> {
		let mut v: Option<u32> = None;
		while let Some(d) = self.p.get(self.i).and_then(|&c| char::from_u32(c)).and_then(|c| c.to_digit(10)) {
			v = Some((v.unwrap_or(0) * 10 + d).min(DUP_MAX + 1));
			self.i += 1;
		}
		v
	}

	fn interval(&mut self) -> Option<(u32, u32)> {
		let min = self.number();
		let mut max = min;
		if self.p.get(self.i) == Some(&(b',' as u32)) {
			self.i += 1;
			max = Some(self.number().unwrap_or(u32::MAX));
		}
		let range = (min.unwrap_or(0), max?);
		let close: &[u32] = if self.has(NO_BK_BRACES) { &[b'}' as u32] } else { &[b'\\' as u32, b'}' as u32] };
		if !self.p[self.i..].starts_with(close) {
			return None;
		}
		self.i += close.len();
		Some(range)
	}

	/// `[...]`, after the opening bracket.
	fn set(&mut self) -> Result<Set, Error> {
		const UNFINISHED: Error = c"Opening bracket without a closing one";
		let mut s = Set { ranges: Vec::new(), classes: Vec::new(), negated: false };
		if self.p.get(self.i) == Some(&(b'^' as u32)) {
			s.negated = true;
			self.i += 1;
			if self.has(HAT_LISTS_NOT_NEWLINE) {
				s.ranges.push((b'\n' as u32, b'\n' as u32));
			}
		}
		let first = self.i;
		loop {
			let &c = self.p.get(self.i).ok_or(UNFINISHED)?;
			if c == b']' as u32 && self.i > first {
				self.i += 1;
				break;
			}
			if c == b'[' as u32 && self.p.get(self.i + 1) == Some(&(b':' as u32)) && self.has(CHAR_CLASSES) {
				let name = self.named(b':').ok_or(UNFINISHED)?;
				let mut name: Vec<u8> = name.iter().map(|&c| c as u8).collect();
				if self.has(ICASE) && matches!(&name[..], b"upper" | b"lower") {
					name = b"alpha".to_vec();
				}
				name.push(0);
				// SAFETY: a C string.
				match unsafe { musl::wctype(name.as_ptr().cast()) } {
					0 => return Err(c"Unknown character class"),
					t => s.classes.push(t),
				}
				continue;
			}
			let from = self.member().ok_or(UNFINISHED)??;
			let dash = self.p.get(self.i) == Some(&(b'-' as u32));
			if !dash || self.p.get(self.i + 1).is_none_or(|&c| c == b']' as u32) {
				s.add(from, from, self.has(ICASE));
				continue;
			}
			self.i += 1;
			let to = self.member().ok_or(UNFINISHED)??;
			if from <= to {
				s.add(from, to, self.has(ICASE));
			} else if self.has(NO_EMPTY_RANGES) {
				return Err(c"Range ends before it starts");
			}
		}
		Ok(s)
	}

	/// One character of a set: plain, escaped, `[.x.]` or `[=x=]`.
	fn member(&mut self) -> Option<Result<u32, Error>> {
		let &c = self.p.get(self.i)?;
		let next = self.p.get(self.i + 1).copied().unwrap_or(0);
		if c == b'[' as u32 && (next == b'.' as u32 || next == b'=' as u32) {
			let name = self.named(next as u8)?;
			return Some(match name {
				[one] => Ok(*one),
				_ => Err(c"Unknown collating element"),
			});
		}
		self.i += 1;
		if c == b'\\' as u32 && self.has(BACKSLASH_ESCAPE_IN_LISTS) {
			self.i += 1;
			return self.p.get(self.i - 1).map(|&c| Ok(c));
		}
		Some(Ok(c))
	}

	/// The text between `[:` and `:]`.
	fn named(&mut self, mark: u8) -> Option<&[u32]> {
		let from = self.i + 2;
		let len = self.p.get(from..)?.windows(2).position(|w| w == [mark as u32, b']' as u32])?;
		self.i = from + len + 2;
		Some(&self.p[from..from + len])
	}
}

impl Set {
	fn add(&mut self, from: u32, to: u32, fold_case: bool) {
		self.ranges.push((from, to));
		if fold_case {
			// Text is folded to lower case before it is compared.
			for c in from.max(b'A' as u32)..=to.min(0x24f) {
				let l = fold(c);
				if l != c {
					self.ranges.push((l, l));
				}
			}
			for c in from..=to.min(from.saturating_add(0x200)) {
				let l = fold(c);
				self.ranges.push((l, l));
			}
		}
	}
	fn has(&self, c: u32) -> bool {
		let hit = self.ranges.iter().any(|&(a, b)| (a..=b).contains(&c))
			// SAFETY: takes any value and a class from wctype.
			|| self.classes.iter().any(|&t| unsafe { musl::iswctype(c, t) } != 0);
		hit != self.negated
	}
}

/// One character at the start of `s` and its length. Bytes that are not valid
/// UTF-8 stand for themselves, outside the range of characters.
fn decode(s: &[u8], utf8: bool) -> (u32, usize) {
	const RAW: u32 = 0x8000_0000;
	let b = s[0];
	if b < 0x80 {
		return (b as u32, 1);
	}
	if utf8 {
		let len = match b {
			0xc2..=0xdf => 2,
			0xe0..=0xef => 3,
			0xf0..=0xf4 => 4,
			_ => 1,
		};
		if let Some(c) = s.get(..len).and_then(|s| core::str::from_utf8(s).ok()).and_then(|s| s.chars().next()) {
			return (c as u32, len);
		}
	}
	(RAW | b as u32, 1)
}

fn compile(pattern: &[u8], syntax: c_ulong, translate: *const u8) -> Result<Program, Error> {
	// SAFETY: no arguments.
	let utf8 = unsafe { musl::__ctype_get_mb_cur_max() } > 1;
	// SAFETY: a translation table has 256 entries.
	let table = unsafe { translate.cast::<[u8; 256]>().as_ref() }.map(|t| Box::new(*t));
	let mut chars = Vec::with_capacity(pattern.len());
	let mut i = 0;
	while i < pattern.len() {
		let (mut c, n) = decode(&pattern[i..], utf8);
		if let (Some(t), 1) = (&table, n) {
			c = decode(&[t[pattern[i] as usize]], false).0;
		}
		chars.push(c);
		i += n;
	}
	let mut p = Parser { p: &chars, i: 0, syntax, groups: 0, closed: Vec::new(), backrefs: false, depth: 0 };
	let root = p.alternatives()?;
	let (groups, backrefs) = (p.groups, p.backrefs);
	let mut out = Program { root, groups, syntax, utf8, backrefs, translate: table, first: [false; 256], can_be_empty: false };
	let mut first = [false; 256];
	out.can_be_empty = out.first_of(&out.root, &mut first);
	out.first = if out.can_be_empty { [true; 256] } else { first };
	Ok(out)
}

impl Program {
	/// Marks the bytes `n` can start with. True when it can match nothing.
	fn first_of(&self, n: &Node, out: &mut [bool; 256]) -> bool {
		match n {
			Node::Empty | Node::LineStart | Node::LineEnd | Node::TextStart | Node::TextEnd => true,
			Node::Boundary(_) | Node::WordStart | Node::WordEnd | Node::Back(_) => true,
			Node::Group(_, n) => self.first_of(n, out),
			Node::Cat(all) => all.iter().all(|n| self.first_of(n, out)),
			Node::Alt(all) => all.iter().fold(false, |e, n| self.first_of(n, out) | e),
			Node::Repeat(n, min, max) => *max == 0 || self.first_of(n, out) || *min == 0,
			_ => {
				for b in 0..=255u8 {
					// Any lead byte may begin a character that fits.
					let c = self.at(&[b], 0).0;
					out[b as usize] |= if b < 0x80 || !self.utf8 { self.one(n, c) } else { true };
				}
				false
			}
		}
	}

	/// The character at `i`, translated and folded, and its length.
	fn at(&self, text: &[u8], i: usize) -> (u32, usize) {
		let (mut c, n) = decode(&text[i..], self.utf8);
		if let (Some(t), 1) = (&self.translate, n) {
			c = decode(&[t[text[i] as usize]], false).0;
		}
		(if self.syntax & ICASE != 0 { fold(c) } else { c }, n)
	}

	/// Whether a node that takes exactly one character takes `c`.
	fn one(&self, n: &Node, c: u32) -> bool {
		match n {
			Node::Char(p) => *p == c,
			Node::Any => (c != b'\n' as u32 || self.syntax & DOT_NEWLINE != 0) && (c != 0 || self.syntax & DOT_NOT_NULL == 0),
			Node::Set(s) => s.has(c),
			Node::Word(yes) => is_word(c) == *yes,
			// SAFETY: takes any value.
			Node::Space(yes) => (unsafe { musl::iswspace(c) } != 0) == *yes,
			_ => false,
		}
	}
}

// ---- Matching ---------------------------------------------------------------

struct Text<'a> {
	program: &'a Program,
	text: &'a [u8],
	/// Matches must not go beyond this.
	stop: usize,
	not_bol: bool,
	not_eol: bool,
	newline: bool,
}

type Span = Option<(usize, usize)>;

impl Text<'_> {
	fn word_at(&self, i: usize) -> bool {
		i < self.text.len() && is_word(self.program.at(self.text, i).0)
	}
	fn word_before(&self, i: usize) -> bool {
		if i == 0 {
			return false;
		}
		let mut s = i - 1;
		while self.program.utf8 && s > 0 && i - s < 4 && self.text[s] & 0xc0 == 0x80 {
			s -= 1;
		}
		is_word(self.program.at(self.text, s).0)
	}

	/// Whether a node that matches nothing holds at `i`.
	fn holds(&self, n: &Node, i: usize) -> bool {
		let (before, after) = (|| self.word_before(i), || self.word_at(i));
		match n {
			Node::LineStart => i == 0 && !self.not_bol || self.newline && i > 0 && self.text[i - 1] == b'\n',
			Node::LineEnd => i == self.text.len() && !self.not_eol || self.newline && self.text.get(i) == Some(&b'\n'),
			Node::TextStart => i == 0,
			Node::TextEnd => i == self.text.len(),
			Node::Boundary(yes) => (before() != after()) == *yes,
			Node::WordStart => !before() && after(),
			Node::WordEnd => before() && !after(),
			_ => true,
		}
	}

	/// The position after one character that `n` takes at `i`.
	fn take(&self, n: &Node, i: usize) -> Option<usize> {
		if i >= self.stop {
			return None;
		}
		let (c, len) = self.program.at(self.text, i);
		(i + len <= self.stop && self.program.one(n, c)).then_some(i + len)
	}

	/// All positions `n` can end at when it starts at one of `from`. Both lists
	/// are sorted and free of duplicates.
	fn step(&self, n: &Node, from: &[usize]) -> Vec<usize> {
		match n {
			Node::Empty => from.to_vec(),
			Node::Group(_, n) => self.step(n, from),
			Node::Cat(all) => {
				let mut set = from.to_vec();
				for n in all {
					if set.is_empty() {
						break;
					}
					set = self.step(n, &set);
				}
				set
			}
			Node::Alt(all) => {
				let mut set = Vec::new();
				for n in all {
					set.extend(self.step(n, from));
				}
				tidy(set)
			}
			Node::Repeat(n, min, max) => {
				let mut set = from.to_vec();
				for _ in 0..*min {
					let next = self.step(n, &set);
					// A fixed point: more rounds change nothing.
					if next == set || next.is_empty() {
						set = next;
						break;
					}
					set = next;
				}
				let mut fresh = set.clone();
				let mut left = max - min;
				while left > 0 && !fresh.is_empty() {
					let next = self.step(n, &fresh);
					fresh = next.into_iter().filter(|p| set.binary_search(p).is_err()).collect();
					// Usually everything new lies behind what is there.
					let sorted = fresh.first() > set.last();
					set.extend_from_slice(&fresh);
					if !sorted {
						set.sort_unstable();
					}
					if left != u32::MAX {
						left -= 1;
					}
				}
				set
			}
			Node::Char(_) | Node::Any | Node::Set(_) | Node::Word(_) | Node::Space(_) => {
				tidy(from.iter().filter_map(|&i| self.take(n, i)).collect())
			}
			_ => from.iter().copied().filter(|&i| self.holds(n, i)).collect(),
		}
	}

	fn reaches(&self, all: &[Node], from: usize, to: usize) -> bool {
		let mut set = alloc::vec![from];
		for n in all {
			set = self.step(n, &set);
			set.retain(|&p| p <= to);
			if set.is_empty() {
				return false;
			}
		}
		set.binary_search(&to).is_ok()
	}

	/// Notes the groups of a match of `n` that is known to span `i..j`.
	fn assign(&self, n: &Node, i: usize, j: usize, out: &mut [Span]) {
		match n {
			Node::Group(g, n) => {
				out[*g] = Some((i, j));
				self.assign(n, i, j, out);
			}
			Node::Cat(all) => {
				let mut at = i;
				for (k, n) in all.iter().enumerate() {
					let rest = &all[k + 1..];
					let end = if rest.is_empty() {
						j
					} else {
						self.order(n, at).into_iter().find(|&e| e <= j && self.reaches(rest, e, j)).unwrap_or(j)
					};
					self.assign(n, at, end, out);
					at = end;
				}
			}
			Node::Alt(all) => {
				if let Some(n) = all.iter().find(|n| self.reaches(core::slice::from_ref(n), i, j)) {
					self.assign(n, i, j, out);
				}
			}
			Node::Repeat(n, min, max) if has_group(n) => {
				let (mut at, mut min, mut max) = (i, *min, *max);
				while max > 0 && (at < j || min > 0) {
					min = min.saturating_sub(1);
					if max != u32::MAX {
						max -= 1;
					}
					// Once at the end only empty rounds are left; one will do.
					let done = at == j;
					let rest = |e: usize| e == j && min == 0 || self.repeats(n, min, max, e, j);
					let end = self.order(n, at).into_iter().find(|&e| e <= j && (e > at || done || min > 0) && rest(e));
					let Some(end) = end else { break };
					self.assign(n, at, end, out);
					at = end;
					if done {
						break;
					}
				}
			}
			_ => {}
		}
	}

	/// The places where `n` can end when it starts at `i`, best first. glibc
	/// takes alternatives in the order they are written and repeats as often as
	/// possible, as long as the whole match keeps its length.
	fn order(&self, n: &Node, i: usize) -> Vec<usize> {
		let mut out = Vec::new();
		let mut seen = BTreeSet::new();
		match n {
			Node::Group(_, n) => return self.order(n, i),
			Node::Cat(all) => {
				out.push(i);
				for n in all {
					seen.clear();
					out = out.iter().flat_map(|&e| self.order(n, e)).filter(|&e| seen.insert(e)).collect();
				}
			}
			Node::Alt(all) => out.extend(all.iter().flat_map(|n| self.order(n, i)).filter(|&e| seen.insert(e))),
			Node::Repeat(n, min, max) if has_group(n) => {
				// Depth first without recursion: the text can be long. Beyond
				// `min`, rounds only need counting when there is a limit.
				let cap = if *max == u32::MAX { *min } else { *max };
				let more = |done: u32, at: usize| if done < *max { self.order(n, at).into_iter() } else { Vec::new().into_iter() };
				let mut visited = BTreeSet::new();
				let mut open = Vec::new();
				open.push((0, i, more(0, i)));
				while let Some((done, at, ends)) = open.last_mut() {
					let (done, at) = (*done, *at);
					if let Some(e) = ends.next() {
						let count = (done + 1).min(cap);
						if (e > at || done < *min) && visited.insert((count, e)) {
							open.push((count, e, more(count, e)));
						}
						continue;
					}
					open.pop();
					if done >= *min && seen.insert(at) {
						out.push(at);
					}
				}
			}
			_ => {
				out = self.step(n, &[i]);
				out.reverse();
			}
		}
		out
	}

	fn repeats(&self, n: &Node, min: u32, max: u32, from: usize, to: usize) -> bool {
		let mut set = alloc::vec![from];
		for _ in 0..min {
			set = self.step(n, &set);
		}
		let mut left = max - min;
		let mut fresh = set.clone();
		loop {
			if fresh.binary_search(&to).is_ok() {
				return true;
			}
			if left == 0 || fresh.is_empty() {
				return false;
			}
			fresh = self.step(n, &fresh);
			fresh.retain(|p| *p <= to && set.binary_search(p).is_err());
			set.extend_from_slice(&fresh);
			set.sort_unstable();
			if left != u32::MAX {
				left -= 1;
			}
		}
	}

	/// The match that starts at `i`. `Err` when it takes too much work.
	fn matches(&self, i: usize, want_groups: bool) -> Result<Option<Vec<Span>>, ()> {
		let p = self.program;
		if !p.can_be_empty && (i >= self.stop || !p.first[self.text[i] as usize]) {
			return Ok(None);
		}
		let mut groups = alloc::vec![None; p.groups + 1];
		if p.backrefs {
			let mut b = Backtrack { text: self, steps: 0, depth: 0, best: None };
			b.run(&Todo { node: &p.root, then: None }, i, &mut groups)?;
			return Ok(b.best.map(|(end, mut g)| {
				g[0] = Some((i, end));
				g
			}));
		}
		let Some(&end) = self.step(&p.root, &[i]).last() else { return Ok(None) };
		groups[0] = Some((i, end));
		if want_groups && p.groups > 0 {
			self.assign(&p.root, i, end, &mut groups);
		}
		Ok(Some(groups))
	}
}

fn tidy(mut v: Vec<usize>) -> Vec<usize> {
	v.sort_unstable();
	v.dedup();
	v
}

fn has_group(n: &Node) -> bool {
	match n {
		Node::Group(..) => true,
		Node::Cat(all) | Node::Alt(all) => all.iter().any(has_group),
		Node::Repeat(n, ..) => has_group(n),
		_ => false,
	}
}

/// What is left to match, as a list that grows on the stack.
struct Todo<'a> {
	node: &'a Node,
	then: Option<&'a Todo<'a>>,
}

/// Tries all ways to match and keeps the longest.
struct Backtrack<'a> {
	text: &'a Text<'a>,
	steps: usize,
	depth: usize,
	best: Option<(usize, Vec<Span>)>,
}

impl Backtrack<'_> {
	const STEPS: usize = 20_000_000;
	const DEPTH: usize = 4000;

	fn next(&mut self, then: Option<&Todo>, i: usize, g: &mut Vec<Span>) -> Result<(), ()> {
		match then {
			Some(t) => self.run(t, i, g),
			None => {
				if self.best.as_ref().is_none_or(|b| i > b.0) {
					self.best = Some((i, g.clone()));
				}
				Ok(())
			}
		}
	}

	fn run(&mut self, t: &Todo, i: usize, g: &mut Vec<Span>) -> Result<(), ()> {
		self.steps += 1;
		self.depth += 1;
		if self.steps > Self::STEPS || self.depth > Self::DEPTH {
			return Err(());
		}
		let x = self.text;
		match t.node {
			Node::Empty => self.next(t.then, i, g)?,
			Node::Cat(all) => self.cat(all, t.then, i, g)?,
			Node::Alt(all) => {
				for node in all {
					self.run(&Todo { node, then: t.then }, i, g)?;
				}
			}
			Node::Group(n, node) => {
				// The end is noted by a marker that runs after the content.
				let old = g[*n];
				self.group(*n, node, t.then, i, g)?;
				g[*n] = old;
			}
			Node::Repeat(node, min, max) => self.repeat(node, *min, *max, t.then, i, g)?,
			Node::Back(n) => {
				if let Some((a, b)) = g[*n]
					&& i + (b - a) <= x.stop
					&& self.same(a, i, b - a)
				{
					self.next(t.then, i + (b - a), g)?;
				}
			}
			n @ (Node::Char(_) | Node::Any | Node::Set(_) | Node::Word(_) | Node::Space(_)) => {
				if let Some(j) = x.take(n, i) {
					self.next(t.then, j, g)?;
				}
			}
			n => {
				if x.holds(n, i) {
					self.next(t.then, i, g)?;
				}
			}
		}
		self.depth -= 1;
		Ok(())
	}

	fn same(&self, a: usize, b: usize, len: usize) -> bool {
		let (x, p) = (self.text.text, self.text.program);
		let mut k = 0;
		while k < len {
			let (c, n) = p.at(x, a + k);
			if p.at(x, b + k).0 != c {
				return false;
			}
			k += n;
		}
		true
	}

	fn cat(&mut self, all: &[Node], then: Option<&Todo>, i: usize, g: &mut Vec<Span>) -> Result<(), ()> {
		// Ends of the first node come from a run of their own, so that the
		// rest can be a slice instead of a linked list.
		let Some((node, rest)) = all.split_first() else { return self.next(then, i, g) };
		if rest.is_empty() {
			return self.run(&Todo { node, then }, i, g);
		}
		for (j, mut inner) in self.ends(node, i, g)? {
			self.cat(rest, then, j, &mut inner)?;
		}
		Ok(())
	}

	fn group(&mut self, n: usize, node: &Node, then: Option<&Todo>, i: usize, g: &[Span]) -> Result<(), ()> {
		for (j, mut inner) in self.ends(node, i, g)? {
			inner[n] = Some((i, j));
			self.next(then, j, &mut inner)?;
		}
		Ok(())
	}

	fn repeat(&mut self, node: &Node, min: u32, max: u32, then: Option<&Todo>, i: usize, g: &[Span]) -> Result<(), ()> {
		for (j, mut inner) in self.rounds(node, min, max, i, g)? {
			self.next(then, j, &mut inner)?;
		}
		Ok(())
	}

	/// All ends of `node` from `i` with the groups set on the way, longest
	/// first. Of two ways to the same end with the same groups one is kept.
	fn ends(&mut self, node: &Node, i: usize, g: &[Span]) -> Result<Vec<(usize, Vec<Span>)>, ()> {
		self.steps += 1;
		if self.steps > Self::STEPS {
			return Err(());
		}
		let mut out: Vec<(usize, Vec<Span>)> = Vec::new();
		match node {
			Node::Cat(all) => {
				out.push((i, g.to_vec()));
				for n in all {
					let mut next = Vec::new();
					for (j, g) in out {
						next.extend(self.ends(n, j, &g)?);
					}
					out = self.unique(next)?;
				}
			}
			Node::Alt(all) => {
				for n in all {
					out.extend(self.ends(n, i, g)?);
				}
			}
			Node::Group(n, inner) => {
				out = self.ends(inner, i, g)?;
				for (j, g) in &mut out {
					g[*n] = Some((i, *j));
				}
			}
			Node::Repeat(n, min, max) => out = self.rounds(n, *min, *max, i, g)?,
			Node::Back(n) => {
				if let Some((a, b)) = g[*n]
					&& i + (b - a) <= self.text.stop
					&& self.same(a, i, b - a)
				{
					out.push((i + (b - a), g.to_vec()));
				}
			}
			n => {
				for j in self.text.step(n, &[i]) {
					out.push((j, g.to_vec()));
				}
			}
		}
		self.unique(out)
	}

	fn rounds(&mut self, node: &Node, min: u32, max: u32, i: usize, g: &[Span]) -> Result<Vec<(usize, Vec<Span>)>, ()> {
		let mut fresh = alloc::vec![(i, g.to_vec())];
		let mut all = if min == 0 { fresh.clone() } else { Vec::new() };
		let mut round = 0;
		while round < max && !fresh.is_empty() {
			round += 1;
			let mut next = Vec::new();
			for (j, g) in &fresh {
				for (k, h) in self.ends(node, *j, g)? {
					// An empty round only counts while rounds are still required.
					if k > *j || round <= min {
						next.push((k, h));
					}
				}
			}
			fresh = self.unique(next)?;
			if round >= min {
				all.extend(fresh.iter().cloned());
			}
		}
		self.unique(all)
	}

	fn unique(&mut self, mut v: Vec<(usize, Vec<Span>)>) -> Result<Vec<(usize, Vec<Span>)>, ()> {
		self.steps += v.len();
		if self.steps > Self::STEPS {
			return Err(());
		}
		v.sort_by(|a, b| b.cmp(a));
		v.dedup();
		Ok(v)
	}
}

// ---- C interface --------------------------------------------------------------

#[unsafe(no_mangle)]
static mut re_syntax_options: c_ulong = 0;

#[unsafe(no_mangle)]
unsafe extern "C" fn re_set_syntax(s: c_ulong) -> c_ulong {
	// SAFETY: a plain variable; glibc does not guard it either.
	unsafe { core::ptr::replace(&raw mut re_syntax_options, s) }
}

unsafe fn drop_program(b: *mut Pattern) {
	// SAFETY: a live buffer; `program` is ours exactly when this test holds.
	unsafe {
		if let Some(p) = program(b) {
			drop(Box::from_raw(core::ptr::from_ref(p).cast_mut()));
			(*b).program = core::ptr::null_mut();
		}
	}
}

/// The program of a pattern that came from re_compile_pattern. After regcomp
/// the first field is a small count and the second is not null.
unsafe fn program<'a>(b: *const Pattern) -> Option<&'a Program> {
	// SAFETY: passed on to the caller.
	unsafe {
		let p = (*b).program;
		((*b).allocated == 0 && p as usize > 0xffff).then(|| &*p)
	}
}

/// `buffer` must be zeroed or hold an earlier result, as the manual asks.
#[unsafe(no_mangle)]
unsafe extern "C" fn re_compile_pattern(pattern: *const c_char, len: usize, buffer: *mut Pattern) -> *const c_char {
	// SAFETY: `pattern` has `len` bytes and `buffer` is live.
	unsafe {
		let b = &mut *buffer;
		let syntax = re_syntax_options;
		let p = if len == 0 { &[] } else { core::slice::from_raw_parts(pattern.cast::<u8>(), len) };
		b.bits = b.bits & !(NO_SUB_BIT | FASTMAP_ACCURATE) | NEWLINE_ANCHOR;
		if syntax & NO_SUB != 0 {
			b.bits |= NO_SUB_BIT;
		}
		match compile(p, syntax, b.translate) {
			Ok(new) => {
				// Programs may hand in memory of their own as a start buffer.
				if b.allocated != 0 {
					musl::free(b.program.cast());
				} else {
					drop_program(b);
				}
				(b.allocated, b.used, b.syntax) = (0, 0, syntax);
				b.nsub = new.groups;
				b.program = Box::into_raw(Box::new(new));
				re_compile_fastmap(b);
				core::ptr::null()
			}
			Err(e) => e.as_ptr(),
		}
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn re_compile_fastmap(buffer: *mut Pattern) -> c_int {
	// SAFETY: a live buffer; the program provides 256 bytes for the map.
	unsafe {
		let Some(p) = program(buffer) else { return -2 };
		if !(*buffer).fastmap.is_null() {
			(*buffer).fastmap.cast::<[bool; 256]>().write(p.first);
			(*buffer).bits |= FASTMAP_ACCURATE;
		}
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn regcomp(b: *mut Pattern, pattern: *const c_char, flags: c_int) -> c_int {
	// SAFETY: passed on to the caller; musl's regex_t has the size of ours and
	// begins with the number of subexpressions. It leaves glibc's place for that
	// number, `re_nsub`, unused.
	unsafe {
		let r = next!(regcomp: unsafe extern "C" fn(*mut Pattern, *const c_char, c_int) -> c_int)(b, pattern, flags);
		if r == 0 {
			(&raw mut (*b).nsub).write(b.cast::<usize>().read());
		}
		r
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn regfree(b: *mut Pattern) {
	// SAFETY: a live pattern of either kind.
	unsafe {
		if program(b).is_none() {
			return next!(regfree: unsafe extern "C" fn(*mut Pattern))(b);
		}
		drop_program(b);
		musl::free((*b).fastmap.cast());
		musl::free((*b).translate.cast_mut().cast());
		(*b).fastmap = core::ptr::null_mut();
		(*b).translate = core::ptr::null();
	}
}

/// Stores the groups as glibc describes for `regs_allocated`.
unsafe fn store(b: &mut Pattern, regs: *mut Registers, g: &[Span]) -> Result<(), ()> {
	// SAFETY: `regs` is valid; its arrays are as `regs_allocated` says.
	unsafe {
		let r = &mut *regs;
		let need = g.len() + 1;
		match b.bits & REGS_MASK {
			REGS_FIXED => {}
			state => {
				let fresh = state == 0;
				if fresh || need > r.num as usize {
					let old = |p: *mut c_int| if fresh { core::ptr::null_mut() } else { p.cast::<c_void>() };
					let start = musl::realloc(old(r.start), need * 4).cast::<c_int>();
					if start.is_null() {
						return Err(());
					}
					r.start = start;
					let end = musl::realloc(old(r.end), need * 4).cast::<c_int>();
					if end.is_null() {
						if fresh {
							musl::free(start.cast());
						}
						return Err(());
					}
					r.end = end;
					r.num = need as c_uint;
				}
				b.bits = b.bits & !REGS_MASK | REGS_REALLOCATE;
			}
		}
		for i in 0..r.num as usize {
			let (s, e) = g.get(i).copied().flatten().map_or((-1, -1), |(s, e)| (s as c_int, e as c_int));
			*r.start.add(i) = s;
			*r.end.add(i) = e;
		}
	}
	Ok(())
}

/// Searches from `start` over `range` further starting points, which may be
/// negative. Returns position and length.
unsafe fn search(
	b: *mut Pattern,
	text: &[u8],
	start: c_int,
	range: c_int,
	regs: *mut Registers,
	stop: c_int,
) -> Result<(c_int, c_int), c_int> {
	// SAFETY: passed on to the caller.
	unsafe {
		let b = &mut *b;
		let p = program(b).ok_or(-2)?;
		let len = text.len() as c_int;
		if start < 0 || start > len {
			return Err(-1);
		}
		let last = start.saturating_add(range).clamp(0, len);
		let regs = if b.bits & NO_SUB_BIT != 0 { core::ptr::null_mut() } else { regs };
		let t = Text {
			program: p,
			text,
			stop: stop.clamp(0, len) as usize,
			not_bol: b.bits & NOT_BOL != 0,
			not_eol: b.bits & NOT_EOL != 0,
			newline: b.bits & NEWLINE_ANCHOR != 0,
		};
		let mut i = start;
		loop {
			// Never start inside a character.
			let inside = p.utf8 && i != start && i < len && text[i as usize] & 0xc0 == 0x80 && {
				let from = (1..=3.min(i as usize)).find(|k| text[i as usize - k] & 0xc0 != 0x80);
				from.is_some_and(|k| decode(&text[i as usize - k..], true).1 > k)
			};
			if !inside
				&& i as usize <= t.stop
				&& let Some(g) = t.matches(i as usize, !regs.is_null()).map_err(|()| -2)?
			{
				if !regs.is_null() {
					store(b, regs, &g).map_err(|()| -2)?;
				}
				let end = g[0].map_or(0, |g| g.1);
				return Ok((i, end as c_int - i));
			}
			if i == last {
				return Err(-1);
			}
			i += if last > start { 1 } else { -1 };
		}
	}
}

unsafe fn text<'a>(s: *const c_char, len: c_int) -> &'a [u8] {
	if len <= 0 {
		return &[];
	}
	// SAFETY: the caller states the length.
	unsafe { core::slice::from_raw_parts(s.cast(), len as usize) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn re_search(b: *mut Pattern, s: *const c_char, len: c_int, start: c_int, range: c_int, regs: *mut Registers) -> c_int {
	// SAFETY: passed on to the caller, here and in the next three functions.
	unsafe { search(b, text(s, len), start, range, regs, len) }.map_or_else(|e| e, |m| m.0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn re_match(b: *mut Pattern, s: *const c_char, len: c_int, start: c_int, regs: *mut Registers) -> c_int {
	// SAFETY: as above.
	unsafe { search(b, text(s, len), start, 0, regs, len) }.map_or_else(|e| e, |m| m.1)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn re_search_2(
	b: *mut Pattern,
	s1: *const c_char,
	l1: c_int,
	s2: *const c_char,
	l2: c_int,
	start: c_int,
	range: c_int,
	regs: *mut Registers,
	stop: c_int,
) -> c_int {
	// SAFETY: as above.
	unsafe { search(b, &[text(s1, l1), text(s2, l2)].concat(), start, range, regs, stop) }.map_or_else(|e| e, |m| m.0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn re_match_2(
	b: *mut Pattern,
	s1: *const c_char,
	l1: c_int,
	s2: *const c_char,
	l2: c_int,
	start: c_int,
	regs: *mut Registers,
	stop: c_int,
) -> c_int {
	// SAFETY: as above.
	unsafe { search(b, &[text(s1, l1), text(s2, l2)].concat(), start, 0, regs, stop) }.map_or_else(|e| e, |m| m.1)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn re_set_registers(b: *mut Pattern, regs: *mut Registers, num: c_uint, start: *mut c_int, end: *mut c_int) {
	// SAFETY: both structs are live.
	unsafe {
		(*b).bits = (*b).bits & !REGS_MASK | if num != 0 { REGS_REALLOCATE } else { 0 };
		let none = core::ptr::null_mut();
		*regs = if num != 0 { Registers { num, start, end } } else { Registers { num: 0, start: none, end: none } };
	}
}

/// The one pattern that re_comp and re_exec share.
static mut BSD: Pattern = Pattern {
	program: core::ptr::null_mut(),
	allocated: 0,
	used: 0,
	syntax: 0,
	fastmap: core::ptr::null_mut(),
	translate: core::ptr::null(),
	nsub: 0,
	bits: 0,
};

#[unsafe(no_mangle)]
unsafe extern "C" fn re_comp(s: *const c_char) -> *const c_char {
	// SAFETY: documented as unsafe with threads; `s` is null or a C string.
	unsafe {
		let b = &raw mut BSD;
		if s.is_null() {
			return if (*b).program.is_null() { c"No previous regular expression".as_ptr() } else { core::ptr::null() };
		}
		re_compile_pattern(s, util::bytes(s).len(), b)
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn re_exec(s: *const c_char) -> c_int {
	// SAFETY: as above.
	unsafe {
		let t = util::bytes(s);
		search(&raw mut BSD, t, 0, t.len() as c_int, core::ptr::null_mut(), t.len() as c_int).is_ok() as c_int
	}
}

/// musl's regmatch_t has two 8-byte offsets, glibc's two 4-byte ones.
#[repr(C)]
#[derive(Clone, Copy)]
struct Wide {
	so: isize,
	eo: isize,
}

type RegexecFn = unsafe extern "C" fn(*const Pattern, *const c_char, usize, *mut Wide, c_int) -> c_int;

unsafe extern "C" fn regexec_for(re: *const Pattern, s: *const c_char, n: usize, out: *mut c_void, flags: c_int, caller: usize) -> c_int {
	const REG_NOTBOL: c_int = 1;
	const REG_STARTEND: c_int = 4;
	const UNTOUCHED: Wide = Wide { so: isize::MIN, eo: 0 };
	let regexec = next!(regexec: RegexecFn);
	// SAFETY: a compiled pattern, a C string and `n` records in the caller's
	// format.
	unsafe {
		if !is_glibc(caller) {
			return regexec(re, s, n, out.cast(), flags);
		}
		let out = out.cast::<[c_int; 2]>();
		let (mut s, mut flags, mut from) = (s, flags, 0);
		let copy;
		if flags & REG_STARTEND != 0 {
			let [a, b] = *out;
			from = a as isize;
			copy = [core::slice::from_raw_parts(s.offset(from).cast::<u8>(), (b - a) as usize), b"\0"].concat();
			// The text before the start still decides what is a line start.
			if a > 0 {
				flags |= REG_NOTBOL;
			}
			s = copy.as_ptr().cast();
			flags &= !REG_STARTEND;
		}
		let mut few = [UNTOUCHED; 16];
		let mut many = Vec::new();
		let wide = if n <= few.len() {
			&mut few[..n]
		} else {
			many.resize(n, UNTOUCHED);
			&mut many[..]
		};
		let r = regexec(re, s, n, wide.as_mut_ptr(), flags);
		if r == 0 {
			for (i, m) in wide.iter().enumerate().filter(|m| m.1.so != isize::MIN) {
				let shift = |v: isize| if v < 0 { -1 } else { (v + from) as c_int };
				*out.add(i) = [shift(m.so), shift(m.eo)];
			}
		}
		r
	}
}
with_caller!(regexec, 5, crate::regex::regexec_for);
