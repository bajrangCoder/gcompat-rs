//! Builds both files for one architecture and lays out what gets installed.

use crate::{Result, arch, options, root};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Names glibc programs list as dependencies that this library stands in for.
/// musl's loader answers the first group itself; the links are for tools that
/// look on disk, and for `libresolv`, `libanl` and `libcrypt`, which it opens.
pub const LIBRARIES: &[&str] = &[
	"libc.so.6",
	"libm.so.6",
	"libpthread.so.0",
	"libdl.so.2",
	"librt.so.1",
	"libutil.so.1",
	"libresolv.so.2",
	"libanl.so.1",
	"libcrypt.so.1",
];

pub fn interpreter(arch: &str) -> &'static str {
	match arch {
		"x86_64" => "ld-linux-x86-64.so.2",
		_ => "ld-linux-aarch64.so.1",
	}
}

pub fn dist(arch: &str) -> PathBuf {
	root().join("dist").join(arch)
}

fn sh(c: &mut Command) -> Result {
	let s = c.status().map_err(|e| format!("{:?}: {e}", c.get_program()))?;
	if s.success() { Ok(()) } else { Err(format!("failed: {c:?}")) }
}

fn cargo(package: &str, arch: &str, stub: &Path, link: &[String]) -> Result<PathBuf> {
	let target = format!("{arch}-unknown-linux-musl");
	let mut c = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
	c.current_dir(root()).args(["rustc", "--release", "--quiet", "--package", package, "--target", &target, "--"]);
	// As a library of the crate itself, libc comes before Rust's builtins, which
	// also define fmod and other names that must come from musl.
	c.arg("-ldylib=c").arg(format!("-Lnative={}", stub.display()));
	// Panic messages name source files. The builder's own folders stay out, which
	// also makes builds on different machines comparable.
	let sysroot = Command::new("rustc").current_dir(root()).args(["--print", "sysroot"]).output().map_err(|e| e.to_string())?;
	c.arg(format!("--remap-path-prefix={}=/rust", String::from_utf8_lossy(&sysroot.stdout).trim()));
	c.arg(format!("--remap-path-prefix={}=.", root().display()));
	for l in link {
		c.arg(format!("-Clink-arg={l}"));
	}
	sh(&mut c)?;
	Ok(root().join("target").join(target).join("release"))
}

/// A libc.so to link against: musl's exported names with empty bodies. It gives
/// us the dependency entry and makes lld reject calls to functions musl lacks.
fn stub_libc(arch: &str) -> Result<PathBuf> {
	let dir = root().join("target/stub").join(arch);
	std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
	let mut src =
		String::from("#![no_std]\n#[panic_handler] fn p(_: &core::panic::PanicInfo) -> ! { loop {} }\ncore::arch::global_asm!(\n");
	for n in crate::symbols::names(&root().join(format!("data/musl-1.2.5-{arch}.txt")))? {
		src += &format!("\".globl {n}\", \"{n}:\",\n");
	}
	src += "\".byte 0\");\n";
	let file = dir.join("stub.rs");
	let out = dir.join("libc.so");
	if std::fs::read_to_string(&file).is_ok_and(|s| s == src) && out.exists() {
		return Ok(dir);
	}
	let obj = dir.join("stub.o");
	std::fs::write(&file, &src).map_err(|e| e.to_string())?;
	sh(Command::new("rustc")
		.args(["--edition=2024", "--crate-type=lib", "--emit=obj", "-Cpanic=abort", "--target"])
		.arg(format!("{arch}-unknown-linux-musl"))
		.arg("-o")
		.arg(&obj)
		.arg(&file))?;
	sh(Command::new(lld()?).args(["-flavor", "gnu", "-shared", "-soname", &format!("libc.musl-{arch}.so.1"), "-o"]).arg(&out).arg(&obj))?;
	Ok(dir)
}

fn lld() -> Result<PathBuf> {
	let get = |a: &[&str]| -> Result<String> {
		let o = Command::new("rustc").args(a).output().map_err(|e| e.to_string())?;
		Ok(String::from_utf8_lossy(&o.stdout).into_owned())
	};
	let sysroot = get(&["--print", "sysroot"])?;
	let v = get(&["-vV"])?;
	let host = v.lines().find_map(|l| l.strip_prefix("host: ")).ok_or("rustc -vV names no host")?;
	Ok(Path::new(sysroot.trim()).join("lib/rustlib").join(host).join("bin/rust-lld"))
}

pub fn run(args: &[String]) -> Result {
	let (_, named) = options(args, &["--arch"])?;
	let arch = arch(&named)?;
	let stub = stub_libc(arch)?;
	let common = ["-z", "now", "-z", "defs", "-z", "relro", "--gc-sections", "--hash-style=gnu"].map(String::from);
	let with = |extra: &[&str]| -> Vec<String> { common.iter().cloned().chain(extra.iter().map(|s| s.to_string())).collect() };
	// Our calls to our functions stay inside. Variables must not: a program that
	// is not position-independent holds the only valid copy of each it uses.
	let out = cargo("gcompat-rs", arch, &stub, &with(&["-Bsymbolic-functions", "-soname", "libgcompat-rs.so.0"]))?;
	let lib = out.join("libgcompat_rs.so");
	let libs = lib.to_string_lossy().into_owned();
	let out = cargo(
		"gcompat-loader",
		arch,
		&stub,
		&with(&["-e", "_start", "-soname", interpreter(arch), "--no-as-needed", &libs, "--allow-shlib-undefined"]),
	)?;
	let loader = out.join("libgcompat_loader.so");

	let d = dist(arch);
	let e = |e: std::io::Error| e.to_string();
	if d.exists() {
		std::fs::remove_dir_all(&d).map_err(e)?;
	}
	std::fs::create_dir_all(d.join("lib")).map_err(e)?;
	std::fs::create_dir_all(d.join("lib64")).map_err(e)?;
	std::fs::copy(&lib, d.join("lib/libgcompat-rs.so.0")).map_err(e)?;
	std::fs::copy(&loader, d.join("lib").join(interpreter(arch))).map_err(e)?;
	for l in LIBRARIES {
		std::os::unix::fs::symlink("libgcompat-rs.so.0", d.join("lib").join(l)).map_err(e)?;
	}
	std::os::unix::fs::symlink(format!("../lib/{}", interpreter(arch)), d.join("lib64").join(interpreter(arch))).map_err(e)?;
	let size = |p: &Path| std::fs::metadata(p).map(|m| m.len() / 1024).unwrap_or(0);
	println!("dist/{arch}: library {} KB, loader {} KB", size(&lib), size(&loader));
	Ok(())
}
