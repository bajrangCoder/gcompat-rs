//! Reading ELF symbol tables and the symbol lists kept in `data/`.

use crate::Result;
use object::read::elf::{ElfFile, ElfFile32, ElfFile64, FileHeader};
use object::{Endianness, elf};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Export {
	pub name: String,
	/// Version node such as `GLIBC_2.34`, or `-`.
	pub version: String,
	/// False for `name@OLD`, which only already-linked programs can use.
	pub default: bool,
	pub kind: char,
}

#[derive(Debug, Clone)]
pub struct Import {
	pub name: String,
	pub version: Option<String>,
	/// The library the version comes from, such as `libc.so.6`.
	pub from: Option<String>,
	pub weak: bool,
}

#[derive(Default)]
pub struct Elf {
	pub needed: Vec<String>,
	pub exports: Vec<Export>,
	pub imports: Vec<Import>,
	pub interp: Option<String>,
}

pub fn read(path: &Path) -> Result<Elf> {
	let at = |e: String| format!("{}: {e}", path.display());
	let data = std::fs::read(path).map_err(|e| at(e.to_string()))?;
	match data.get(..5) {
		Some(b"\x7fELF\x02") => parse(&ElfFile64::<Endianness>::parse(&*data).map_err(|e| at(e.to_string()))?).map_err(at),
		Some(b"\x7fELF\x01") => parse(&ElfFile32::<Endianness>::parse(&*data).map_err(|e| at(e.to_string()))?).map_err(at),
		_ => Err(at("not an ELF file".into())),
	}
}

fn parse<H: FileHeader<Endian = Endianness>>(f: &ElfFile<H>) -> std::result::Result<Elf, String> {
	use object::read::elf::{Dyn, ProgramHeader, Sym};
	let e = |e: object::Error| e.to_string();
	let (endian, data) = (f.endian(), f.data());
	let mut out = Elf::default();
	for p in f.elf_program_headers() {
		if let Some(i) = p.interpreter(endian, data).map_err(e)? {
			out.interp = Some(String::from_utf8_lossy(i).into());
		}
	}
	let sections = f.elf_section_table();
	let Some(syms) = Some(sections.symbols(endian, data, elf::SHT_DYNSYM).map_err(e)?).filter(|s| !s.is_empty()) else {
		return Ok(out);
	};
	if let Some((d, link)) = sections.dynamic(endian, data).map_err(e)? {
		let strings = sections.strings(endian, data, link).map_err(e)?;
		for d in d {
			if d.tag32(endian) == Some(elf::DT_NEEDED) {
				out.needed.push(String::from_utf8_lossy(d.string(endian, strings).map_err(e)?).into());
			}
		}
	}
	let versions = sections.versions(endian, data).map_err(e)?;
	for (i, s) in syms.enumerate() {
		let name = String::from_utf8_lossy(syms.symbol_name(endian, s).map_err(e)?).into_owned();
		if name.is_empty() || s.st_bind() == elf::STB_LOCAL {
			continue;
		}
		let index = versions.as_ref().map(|v| v.version_index(endian, i));
		let version = match (&versions, index) {
			(Some(v), Some(i)) => v.version(i).map_err(e)?,
			_ => None,
		};
		let vname = version.map(|v| String::from_utf8_lossy(v.name()).into_owned());
		if s.is_undefined(endian) {
			out.imports.push(Import {
				name,
				version: vname,
				from: version.and_then(|v| v.file()).map(|f| String::from_utf8_lossy(f).into()),
				weak: s.st_bind() == elf::STB_WEAK,
			});
		} else if !s.is_absolute(endian) && s.st_visibility() != elf::STV_HIDDEN {
			let kind = match s.st_type() {
				elf::STT_FUNC => 'F',
				elf::STT_GNU_IFUNC => 'F',
				elf::STT_TLS => 'T',
				_ => 'O',
			};
			let default = !index.is_some_and(|i| i.is_hidden());
			out.exports.push(Export { name, version: vname.unwrap_or("-".into()), default, kind });
		}
	}
	Ok(out)
}

/// `cargo xtask dump`: the format of the lists in `data/`, minus GLIBC_PRIVATE.
pub fn dump(args: &[String]) -> Result {
	if args.is_empty() {
		return Err("dump needs at least one ELF file".into());
	}
	let mut all = BTreeSet::new();
	for a in args {
		let p = Path::new(a);
		let lib = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
		for x in read(p)?.exports {
			if x.version != "GLIBC_PRIVATE" {
				all.insert(format!("{} {} {} {} {lib}", x.name, x.version, if x.default { "default" } else { "compat" }, x.kind));
			}
		}
	}
	println!("# name version default|compat F=function/O=object/T=tls library");
	for l in all {
		println!("{l}");
	}
	Ok(())
}

/// One symbol of a dump: every version it has, newest default first.
#[derive(Debug, Clone, Default)]
pub struct Listed {
	/// The version new programs link against; None if only old ones can.
	pub default: Option<String>,
	pub first: String,
	pub library: String,
}

pub fn load_dump(path: &Path) -> Result<BTreeMap<String, Listed>> {
	let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
	let mut out = BTreeMap::<String, Listed>::new();
	for l in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
		let f: Vec<&str> = l.split(' ').collect();
		let [name, version, kind, _, lib] = f[..] else {
			return Err(format!("{}: bad line: {l}", path.display()));
		};
		let version = version.trim_start_matches("GLIBC_");
		let e = out.entry(name.into()).or_default();
		// libpthread, libdl and others keep empty stubs since 2.34; libc wins.
		if e.library.is_empty() || lib == "libc.so.6" {
			e.library = lib.into();
		}
		if kind == "default" && e.default.as_deref().is_none_or(|d| key(d) < key(version)) {
			e.default = Some(version.into());
		}
		if e.first.is_empty() || key(version) < key(&e.first) {
			e.first = version.into();
		}
	}
	Ok(out)
}

/// Sort key for versions such as `2.3.4`.
pub fn key(v: &str) -> Vec<u32> {
	v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn names(path: &Path) -> Result<BTreeSet<String>> {
	Ok(load_dump(path)?.into_keys().collect())
}
