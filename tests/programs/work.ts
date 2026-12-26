const r = await fetch("https://registry.npmjs.org/left-pad/latest");
const o = await new Deno.Command("/bin/busybox", { args: ["echo", "musl-child"] }).output();
const w: number = (await Promise.all([1, 2, 3].map(async (n) => (await crypto.subtle.digest("SHA-256", new Uint8Array(n * 1e6))).byteLength))).length;
console.log("OK deno", Deno.version.deno, "tls=" + r.status, new TextDecoder().decode(o.stdout).trim(), w);
