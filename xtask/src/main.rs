//! `cargo xtask <command>`: see `USAGE`.

mod build;
mod check;
mod gap;
mod inspect;
mod manifest;
mod symbols;

use std::process::ExitCode;

pub type Result<T = ()> = std::result::Result<T, String>;

const USAGE: &str = "usage: cargo xtask <command>

  build [--arch ARCH]            build the library and loader into dist/ARCH
  check [--arch ARCH]            verify manifest, exports, tests and imports agree
  dump FILE...                   print the symbols ELF files export (for data/)
  gap DUMP [--since OLD_DUMP]    what a glibc version has that musl and we lack
  add NAME... [--forward TARGET] [--test TEST]
                                 print ready-made symbols.toml lines
  inspect FILE... [--root DIR]   what glibc binaries would lack here

ARCH is aarch64 (default) or x86_64.";

fn main() -> ExitCode {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let result = match args.split_first() {
		Some((c, rest)) => match c.as_str() {
			"build" => build::run(rest),
			"check" => check::run(rest),
			"dump" => symbols::dump(rest),
			"gap" => gap::run(rest),
			"add" => gap::add(rest),
			"inspect" => inspect::run(rest),
			_ => Err(USAGE.into()),
		},
		None => Err(USAGE.into()),
	};
	match result {
		Ok(()) => ExitCode::SUCCESS,
		Err(e) => {
			eprintln!("{e}");
			ExitCode::FAILURE
		}
	}
}

pub fn root() -> std::path::PathBuf {
	std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask sits in the workspace").into()
}

/// Splits `--name value` options from positional arguments.
pub fn options<'a>(args: &'a [String], known: &[&str]) -> Result<(Vec<&'a str>, impl Fn(&str) -> Option<&'a str>)> {
	let mut plain = Vec::new();
	let mut named = Vec::new();
	let mut it = args.iter();
	while let Some(a) = it.next() {
		if !a.starts_with("--") {
			plain.push(a.as_str());
		} else if known.contains(&a.as_str()) {
			named.push((a.as_str(), it.next().ok_or(format!("{a} needs a value"))?.as_str()));
		} else {
			return Err(format!("unknown option {a}\n\n{USAGE}"));
		}
	}
	Ok((plain, move |n: &str| named.iter().find(|(k, _)| *k == n).map(|(_, v)| *v)))
}

pub fn arch<'a>(named: &impl Fn(&str) -> Option<&'a str>) -> Result<&'a str> {
	match named("--arch").unwrap_or("aarch64") {
		a @ ("aarch64" | "x86_64") => Ok(a),
		a => Err(format!("no port for {a}; see docs/porting.md")),
	}
}
