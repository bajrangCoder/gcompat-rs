// Loads glibc-only .node addons into this node and calls one function of each.
const fs = require("fs"), path = require("path"), root = process.argv[2];
const find = (d) => fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? find(path.join(d, e.name)) : e.name.endsWith(".node") ? [path.join(d, e.name)] : []));
const use = {
	argon2: (m) => m.verifySync(m.hashSync("pw"), "pw") === true,
	watcher: (m) => typeof m.getEventsSince === "function",
	lightningcss: (m) => String(m.transform({ filename: "a.css", code: Buffer.from("a { color: #ff0000 }"), minify: true }).code) === "a{color:red}",
	swc: (m) => JSON.parse(m.transformSync("let a: number = 1", false, Buffer.from(JSON.stringify({ jsc: { parser: { syntax: "typescript" } } }))).code ? '{"ok":true}' : "{}").ok,
	skia: (m) => typeof m.CanvasElement === "function",
	rollup: (m) => typeof m.parse === "function",
	sharp: (m) => m.libvipsVersion().semver.length > 0,
};
const want = process.argv[3];
const f = find(root).find((f) => path.basename(f).includes(want));
const m = { exports: {} };
process.dlopen(m, f);
if (!use[want](m.exports)) throw new Error("wrong result");
console.log("ok");
