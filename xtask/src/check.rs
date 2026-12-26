//! Keeps the manifest, the built library, the tests and the sources in step.

use crate::manifest::{self, Kind};
use crate::symbols::{key, load_dump, names, read};
use crate::{Result, arch, build, gap, options, root};
use std::collections::BTreeSet;
use std::path::Path;

pub fn run(args: &[String]) -> Result {
	let (_, named) = options(args, &["--arch"])?;
	let arch = arch(&named)?;
	let manifest = manifest::load()?;
	let (version, dump) = gap::newest(arch)?;
	let glibc = load_dump(&dump)?;
	let musl = names(&root().join(format!("data/musl-1.2.5-{arch}.txt")))?;
	let mut bad = Vec::new();

	// 1. The library exports exactly what the manifest lists.
	let lib = build::dist(arch).join("lib/libgcompat-rs.so.0");
	let elf = read(&lib).map_err(|e| format!("{e}\nrun `cargo xtask build --arch {arch}` first"))?;
	let exports: BTreeSet<String> = elf.exports.into_iter().map(|e| e.name).collect();
	for n in &exports {
		if !manifest.get(n).is_some_and(|s| s.exported() && s.on(arch)) {
			bad.push(format!("{n} is exported but not in symbols.toml"));
		}
	}
	let sources = sources(&root().join("crates/gcompat/src"))?;
	for (n, s) in &manifest {
		if !s.on(arch) {
			continue;
		}
		if s.exported() && !exports.contains(n) {
			bad.push(format!("{n} is in symbols.toml but the library does not export it"));
		}
		// 2. Facts about glibc. Baseline versions differ per architecture, so
		// `since` states aarch64's.
		match glibc.get(n) {
			Some(l) if arch == "aarch64" && l.first != s.since => {
				bad.push(format!("{n}: since = {}, but glibc has it from {}", s.since, l.first))
			}
			None if arch == "aarch64" && key(&s.since) <= key(&version) => bad.push(format!("{n}: glibc {version} has no such symbol")),
			_ => {}
		}
		// 3. Facts about musl.
		match (&s.kind, musl.contains(n)) {
			(Kind::Override(_), false) => bad.push(format!("{n}: listed as override, but musl lacks it")),
			(Kind::Implemented | Kind::Forward(_) | Kind::Failing(_), true) => {
				bad.push(format!("{n}: musl has it; list it under [override]"))
			}
			(Kind::Override(_), true) => {
				// musl's own second name would lead callers past our version.
				let twin = format!("__{n}");
				if musl.contains(&twin) && glibc.contains_key(&twin) && !manifest.contains_key(&twin) {
					bad.push(format!("{twin}: musl exports it beside {n}; override it too"));
				}
			}
			(Kind::Unsupported(_), true) => bad.push(format!("{n}: musl has it, so it is not ours to leave out")),
			_ => {}
		}
		if let Kind::Forward(to) = &s.kind
			&& !s.rust.iter().any(|a| a == arch)
			&& !musl.contains(to)
			&& !manifest.get(to).is_some_and(|t| t.exported())
		{
			bad.push(format!("{n}: forward target {to} does not exist"));
		}
		// 4. A test that names it.
		if s.exported() {
			match test_source(&s.test) {
				Some(t) if mentions(&t, n) => {}
				Some(_) => bad.push(format!("{n}: tests/conformance/{} never mentions it", s.test)),
				None => bad.push(format!("{n}: no test tests/conformance/{}.c", s.test)),
			}
		}
	}
	// 5. Imports live in musl.rs only, and never name something we override:
	// such a call would bind to ourselves and recurse.
	for (file, text) in &sources {
		let is_musl = file == "musl.rs";
		for block in text.split("unsafe extern \"C\" {").skip(1) {
			if !is_musl {
				bad.push(format!("src/{file}: declare C functions in src/musl.rs only"));
				break;
			}
			let body = block.split("\n}").next().unwrap_or(block);
			for l in body.lines() {
				let Some(n) = l.split("fn ").nth(1).and_then(|r| r.split('(').next()) else { continue };
				if manifest.get(n).is_some_and(|s| s.exported()) {
					bad.push(format!("src/musl.rs imports {n}, which this library exports itself: use next!()"));
				}
			}
		}
	}
	let count = |f: fn(&Kind) -> bool| manifest.values().filter(|s| f(&s.kind)).count();
	println!(
		"symbols.toml: {} implemented, {} overrides, {} forwards, {} failing, {} unsupported; glibc {version} {arch}",
		count(|k| matches!(k, Kind::Implemented)),
		count(|k| matches!(k, Kind::Override(_))),
		count(|k| matches!(k, Kind::Forward(_))),
		count(|k| matches!(k, Kind::Failing(_))),
		count(|k| matches!(k, Kind::Unsupported(_))),
	);
	if bad.is_empty() {
		println!("check: ok");
		Ok(())
	} else {
		Err(format!("{}\ncheck: {} problems", bad.join("\n"), bad.len()))
	}
}

fn test_source(name: &str) -> Option<String> {
	["c", "cc"].iter().find_map(|x| std::fs::read_to_string(root().join(format!("tests/conformance/{name}.{x}"))).ok())
}

fn mentions(text: &str, name: &str) -> bool {
	let word = |name: &str| text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|w| w == name);
	// That header derives the names for the other types from the one for double.
	let suffixes = ["f", "l", "f32", "f32x", "f64", "f64x", "f128"];
	word(name) || text.contains("#include \"all_types.h\"") && suffixes.iter().any(|x| name.strip_suffix(x).is_some_and(word))
}

fn sources(dir: &Path) -> Result<Vec<(String, String)>> {
	let mut out = Vec::new();
	for e in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
		let p = e.map_err(|e| e.to_string())?.path();
		if p.is_dir() {
			out.extend(sources(&p)?);
		} else if p.extension().is_some_and(|x| x == "rs") {
			let name = p.strip_prefix(root().join("crates/gcompat/src")).unwrap_or(&p).display().to_string();
			out.push((name, std::fs::read_to_string(&p).map_err(|e| e.to_string())?));
		}
	}
	Ok(out)
}
