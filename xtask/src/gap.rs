//! What a glibc version exports that musl and this library do not.

use crate::manifest::{self, Kind};
use crate::symbols::{Listed, key, load_dump, names};
use crate::{Result, options, root};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// `data/glibc-2.41-aarch64.txt` -> (2.41, aarch64)
fn parse_name(p: &Path) -> Option<(String, String)> {
	let s = p.file_stem()?.to_str()?.strip_prefix("glibc-")?;
	let (v, a) = s.split_once('-')?;
	Some((v.into(), a.into()))
}

/// The newest glibc list we keep for an architecture.
pub fn newest(arch: &str) -> Result<(String, PathBuf)> {
	let dir = std::fs::read_dir(root().join("data")).map_err(|e| e.to_string())?;
	dir.filter_map(|e| Some(e.ok()?.path()))
		.filter_map(|p| parse_name(&p).filter(|(_, a)| a == arch).map(|(v, _)| (v, p)))
		.max_by_key(|(v, _)| key(v))
		.ok_or(format!("data/ has no glibc list for {arch}"))
}

/// Everything musl resolves for a program: its exports, plus the `*64` names
/// its loader maps itself (measured by tools/loader-aliases.sh).
pub fn musl(arch: &str) -> Result<BTreeSet<String>> {
	let mut s = names(&root().join(format!("data/musl-1.2.5-{arch}.txt")))?;
	let f = root().join("data/musl-1.2.5-loader-aliases.txt");
	let t = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
	s.extend(t.lines().filter(|l| !l.starts_with('#')).map(String::from));
	Ok(s)
}

fn family(name: &str, l: &Listed) -> &'static str {
	let n = name;
	if l.library == "libm.so.6" {
		"math"
	} else if n.starts_with("_IO_") {
		"stdio internals"
	} else if n.ends_with("_chk") {
		"fortify"
	} else if [
		"xdr",
		"svc",
		"clnt",
		"auth",
		"key_",
		"pmap",
		"rpc",
		"xprt",
		"_seterr",
		"_null",
		"callrpc",
		"registerrpc",
		"get_myaddress",
		"des_",
		"cbc_",
		"ecb_",
		"rexec",
		"rcmd",
	]
	.iter()
	.any(|p| n.starts_with(p))
	{
		"sun rpc and rsh"
	} else if n.starts_with("ns_") || n.starts_with("res_") || n.starts_with("__res") || n.starts_with("__p_") || n.starts_with("inet") {
		"resolver"
	} else if n.starts_with("__") {
		"internal names"
	} else {
		"public"
	}
}

pub fn run(args: &[String]) -> Result {
	let (plain, named) = options(args, &["--since"])?;
	let path = match plain[..] {
		[p] => PathBuf::from(p),
		[] => newest("aarch64")?.1,
		_ => return Err("gap takes one symbol list".into()),
	};
	let (version, arch) = parse_name(&path).ok_or("name the list glibc-VERSION-ARCH.txt")?;
	let glibc = load_dump(&path)?;
	let old = named("--since").map(|p| load_dump(Path::new(p))).transpose()?;
	let manifest = manifest::load()?;
	let musl = musl(&arch)?;

	let (mut have, mut ours, mut failing, mut compat) = (0, 0, 0, 0);
	let mut unsupported = Vec::new();
	let mut missing = BTreeMap::<&str, Vec<String>>::new();
	let mut fresh = Vec::new();
	for (n, l) in &glibc {
		let m = manifest.get(n).filter(|m| m.on(&arch));
		let state = if m.is_some_and(|m| matches!(m.kind, Kind::Failing(_))) {
			failing += 1;
			"exported but always fails"
		} else if m.is_some_and(|m| m.exported()) {
			ours += 1;
			"provided here"
		} else if musl.contains(n) {
			have += 1;
			"in musl"
		} else if let Some(Kind::Unsupported(w)) = m.map(|m| &m.kind) {
			unsupported.push(format!("{n}: {w}"));
			"unsupported"
		} else if l.default.is_none() {
			compat += 1;
			"only for old binaries"
		} else {
			missing.entry(family(n, l)).or_default().push(n.clone());
			"MISSING"
		};
		if old.as_ref().is_some_and(|o| !o.contains_key(n)) {
			fresh.push(format!("{n} ({}, {}): {state}", l.first, l.library));
		}
	}
	println!("glibc {version} {arch}: {} public symbols", glibc.len());
	println!("  in musl                 {have}\n  provided here           {ours}\n  here, but always fail   {failing}");
	println!("  listed as unsupported   {}", unsupported.len());
	println!("  only for old binaries   {compat}");
	println!("  missing                 {}", missing.values().map(Vec::len).sum::<usize>());
	if old.is_some() {
		println!("\nnew since {}:", named("--since").unwrap_or_default());
		for f in &fresh {
			println!("  {f}");
		}
		return Ok(());
	}
	for (f, v) in &missing {
		println!("\nmissing, {f} ({}):\n  {}", v.len(), v.join(" "));
	}
	Ok(())
}

pub fn add(args: &[String]) -> Result {
	let (names, named) = options(args, &["--forward", "--test"])?;
	let (version, path) = newest("aarch64")?;
	let glibc = load_dump(&path)?;
	let musl = musl("aarch64")?;
	for n in names {
		let since = glibc.get(n).map(|l| l.first.clone()).unwrap_or_else(|| {
			eprintln!("{n} is not in glibc {version}; fill in `since` by hand");
			"?".into()
		});
		let test = named("--test").unwrap_or(n);
		match named("--forward") {
			Some(to) => println!("[forward]\n{n} = {{ since = \"{since}\", to = \"{to}\", test = \"{test}\" }}"),
			None if musl.contains(n) => println!("[override]\n{n} = {{ since = \"{since}\", test = \"{test}\", why = \"?\" }}"),
			None => println!("[implemented]\n{n} = {{ since = \"{since}\", test = \"{test}\" }}"),
		}
	}
	Ok(())
}
