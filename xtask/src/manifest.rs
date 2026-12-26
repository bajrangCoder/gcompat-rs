//! Reads `symbols.toml`, the single source of truth for what we export.

use crate::Result;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
	/// Written in Rust; musl has no such symbol.
	Implemented,
	/// Written in Rust and replaces musl's own version. Holds the reason.
	Override(String),
	/// A jump to another function.
	Forward(String),
	/// Exported so that programs start, but every call fails. Holds how.
	Failing(String),
	/// Deliberately not exported. Holds the reason.
	Unsupported(String),
}

#[derive(Debug, Clone)]
pub struct Symbol {
	pub kind: Kind,
	pub since: String,
	pub test: String,
	pub arch: Option<Vec<String>>,
	pub limits: Option<String>,
	/// Architectures where a forward is written in Rust instead.
	pub rust: Vec<String>,
}

pub type Manifest = BTreeMap<String, Symbol>;

impl Symbol {
	pub fn on(&self, arch: &str) -> bool {
		self.arch.as_ref().is_none_or(|a| a.iter().any(|a| a == arch))
	}
	pub fn exported(&self) -> bool {
		!matches!(self.kind, Kind::Unsupported(_))
	}
}

pub fn load() -> Result<Manifest> {
	let path = crate::root().join("symbols.toml");
	let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
	let doc: toml::Table = text.parse().map_err(|e| format!("symbols.toml: {e}"))?;
	let mut out = Manifest::new();
	for (section, entries) in &doc {
		let entries = entries.as_table().ok_or(format!("[{section}] is not a table"))?;
		for (name, v) in entries {
			let at = |m: &str| format!("symbols.toml: {section}.{name}: {m}");
			let t = v.as_table().ok_or(at("expected { ... }"))?;
			let allowed: &[&str] = match section.as_str() {
				"implemented" => &["since", "test", "arch", "limits"],
				"override" => &["since", "test", "arch", "limits", "why"],
				"forward" => &["since", "test", "arch", "limits", "to", "rust"],
				"failing" => &["since", "test", "arch", "why"],
				"unsupported" => &["since", "arch", "why"],
				_ => return Err(format!("symbols.toml: unknown section [{section}]")),
			};
			if let Some(k) = t.keys().find(|k| !allowed.contains(&k.as_str())) {
				return Err(at(&format!("unknown key {k}")));
			}
			let get = |k: &str| t.get(k).and_then(|v| v.as_str()).map(String::from);
			let need = |k: &str| get(k).ok_or(at(&format!("missing {k}")));
			let kind = match section.as_str() {
				"implemented" => Kind::Implemented,
				"override" => Kind::Override(need("why")?),
				"forward" => Kind::Forward(need("to")?),
				"failing" => Kind::Failing(need("why")?),
				_ => Kind::Unsupported(need("why")?),
			};
			let test = if matches!(kind, Kind::Unsupported(_)) { String::new() } else { need("test")? };
			let list =
				|k: &str| t.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str()).map(String::from).collect());
			let (arch, rust) = (list("arch"), list("rust").unwrap_or_default());
			let s = Symbol { kind, since: need("since")?, test, arch, limits: get("limits"), rust };
			if out.insert(name.clone(), s).is_some() {
				return Err(at("listed twice"));
			}
		}
	}
	Ok(out)
}
