//! Turns the `[forward]` table of `symbols.toml` into one jump per symbol.
//!
//! A jump leaves every argument register alone, so it also works for variadic
//! functions and needs no signature.

use std::fmt::Write;

fn main() {
	let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../symbols.toml");
	println!("cargo::rerun-if-changed={manifest}");
	let text = std::fs::read_to_string(manifest).expect("symbols.toml");
	let doc: toml::Table = text.parse().expect("symbols.toml");
	let arch = std::env::var("CARGO_CFG_TARGET_ARCH").expect("cargo sets the target");
	let mut out = String::new();
	for (name, v) in doc["forward"].as_table().expect("[forward]") {
		let only = v.get("arch").and_then(|a| a.as_array());
		if only.is_some_and(|a| !a.iter().any(|a| a.as_str() == Some(&arch))) {
			continue;
		}
		// Written in Rust on this architecture.
		if v.get("rust").and_then(|a| a.as_array()).is_some_and(|a| a.iter().any(|a| a.as_str() == Some(&arch))) {
			continue;
		}
		let to = v["to"].as_str().expect("forward.to");
		let jump = match arch.as_str() {
			"x86_64" => format!("jmp {to}@PLT"),
			_ => format!("b {to}"),
		};
		writeln!(out, "#[unsafe(no_mangle)]\n#[unsafe(naked)]\nunsafe extern \"C\" fn {name}() {{ core::arch::naked_asm!(\"{jump}\") }}")
			.expect("writing to a string");
	}
	let path = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("forwards.rs");
	std::fs::write(path, out).expect("writing forwards.rs");
}
