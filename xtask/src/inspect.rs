//! What glibc binaries would lack on musl with this library.

use crate::build::LIBRARIES;
use crate::manifest::{self, Kind};
use crate::{Result, gap, options, symbols};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn run(args: &[String]) -> Result {
	let (files, named) = options(args, &["--arch", "--root"])?;
	if files.is_empty() {
		return Err("inspect needs at least one binary or shared library".into());
	}
	let arch = crate::arch(&named)?;
	let manifest = manifest::load()?;
	let musl = gap::musl(arch)?;
	let mut broken = 0;
	for f in &files {
		broken += one(Path::new(f), named("--root").map(Path::new), arch, &manifest, &musl)? as usize;
	}
	if broken > 0 { Err(format!("\n{broken} of {} would fail to start", files.len())) } else { Ok(()) }
}

fn one(f: &Path, root: Option<&Path>, arch: &str, manifest: &manifest::Manifest, musl: &BTreeSet<String>) -> Result<bool> {
	let elf = symbols::read(f)?;
	println!("{}", f.display());
	match &elf.interp {
		Some(i) if i.contains("ld-musl") => println!("  this is a musl program; it needs no compatibility layer"),
		Some(i) => println!("  loader: {i}"),
		None if elf.needed.is_empty() => println!("  statically linked, or needs no libraries"),
		None => {}
	}
	// Libraries: ours, musl's own, or a file under --root.
	let dirs = ["lib", "usr/lib", "usr/local/lib"];
	let mut others = BTreeSet::new();
	for n in &elf.needed {
		if LIBRARIES.contains(&n.as_str()) || n.starts_with("ld-linux") || n.starts_with("libc.musl-") {
			continue;
		}
		let near = f.parent().map(|d| d.join(n)).into_iter();
		let hit: Option<PathBuf> = near.chain(root.iter().flat_map(|r| dirs.iter().map(|d| r.join(d).join(n)))).find(|p| p.exists());
		match hit {
			Some(p) => others.extend(symbols::read(&p)?.exports.into_iter().map(|e| e.name)),
			None => println!("  library not checked: {n}{}", if root.is_some() { " (not found)" } else { " (pass --root to look for it)" }),
		}
	}
	let mut strong = Vec::new();
	let mut weak = Vec::new();
	let mut limits = Vec::new();
	for i in &elf.imports {
		// libgcc has versions called GLIBC_ too, so the library counts as well.
		let glibc = i.version.as_deref().is_some_and(|v| v.starts_with("GLIBC_"))
			&& i.from.as_deref().is_none_or(|f| LIBRARIES.contains(&f) || f.starts_with("ld-linux"));
		if let Some(s) = manifest.get(&i.name).filter(|s| s.on(arch) && s.exported()) {
			if let Some(l) = &s.limits {
				limits.push(format!("{}: {l}", i.name));
			}
			if let Kind::Failing(w) = &s.kind {
				limits.push(format!("{} always fails: {w}", i.name));
			}
			continue;
		}
		if musl.contains(&i.name) || others.contains(&i.name) {
			continue;
		}
		// Without a glibc version the name belongs to some other library or is
		// an optional hook. Only names glibc really has are ours to report.
		if !glibc {
			continue;
		}
		let why = match manifest.get(&i.name).map(|s| &s.kind) {
			Some(Kind::Unsupported(w)) => format!(" (unsupported: {w})"),
			_ => String::new(),
		};
		let from = i.from.as_deref().unwrap_or("?");
		let line = format!("{} {} from {from}{why}", i.name, i.version.as_deref().unwrap_or(""));
		if i.weak { weak.push(line) } else { strong.push(line) }
	}
	let show = |title: &str, v: &[String]| {
		if !v.is_empty() {
			println!("  {title} ({}):", v.len());
			for l in v {
				println!("    {l}");
			}
		}
	};
	show("missing, the program will not start", &strong);
	show("missing but weak: the loader stays silent and the program sees a null pointer", &weak);
	show("provided with limits", &limits);
	if strong.is_empty() && weak.is_empty() {
		println!("  no missing glibc symbols");
	}
	Ok(!strong.is_empty())
}
