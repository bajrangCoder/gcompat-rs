"""Runs the glibc-only programs from /p in this container, all at once.

Prints "name PASS detail" or "name FAIL reason" for each. A language server has
to answer the LSP initialize request; luau-lsp also has to find a type error.
"""
import json, os, re, subprocess, sys, tempfile, threading

HERE = os.path.dirname(os.path.abspath(__file__))
TMP = tempfile.mkdtemp()
ENV = {**os.environ, "HOME": TMP, "DENO_DIR": TMP + "/deno", "DENO_NO_UPDATE_CHECK": "1"}
NODE = "/p/node/" + next(iter(d for d in os.listdir("/p/node") if d.startswith("node-"))) + "/bin"
ENV["PATH"] = NODE + ":" + os.environ["PATH"]
DART = "/p/dart-sdk/dart-sdk/bin/dart"
LIMIT = 40


def last_line(b):
    lines = [l.strip() for l in b.decode(errors="replace").splitlines() if l.strip()]
    useful = [l for l in lines if re.search("rror|not found|panic|fault|fatal", l)]
    return re.sub(r"\s+", " ", (useful or lines or [""])[0])[:150]


def run(*cmd, want=b"OK"):
    r = subprocess.run(cmd, env=ENV, cwd=TMP, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=LIMIT)
    if r.returncode or want not in r.stdout:
        raise RuntimeError("exit %d: %s" % (r.returncode, last_line(r.stdout)))
    return next(l for l in r.stdout.decode().splitlines() if want.decode() in l)


class Server:
    def __init__(self, *cmd):
        self.err = tempfile.TemporaryFile()
        self.p = subprocess.Popen(cmd, env=ENV, cwd=TMP, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.err)
        self.late = threading.Timer(LIMIT, self.p.kill)
        self.late.start()
        self.id = 0

    def send(self, **m):
        b = json.dumps({"jsonrpc": "2.0", **m}).encode()
        self.p.stdin.write(b"Content-Length: %d\r\n\r\n" % len(b) + b)
        self.p.stdin.flush()

    def read(self):
        size = 0
        while line := self.p.stdout.readline().strip():
            if line.lower().startswith(b"content-length"):
                size = int(line.split(b":")[1])
        if not size:
            code = self.p.wait()
            self.err.seek(0)
            raise RuntimeError("no answer in %d s" % LIMIT if code == -9 else "exit %d: %s" % (code, last_line(self.err.read())))
        return json.loads(self.p.stdout.read(size))

    def ask(self, method, params):
        self.id += 1
        self.send(id=self.id, method=method, params=params)
        while True:
            m = self.read()
            if "method" in m and "id" in m:
                items = m["params"].get("items") if m["method"] == "workspace/configuration" else None
                self.send(id=m["id"], result=items and [None] * len(items))
            elif m.get("id") == self.id:
                if "error" in m:
                    raise RuntimeError(m["error"]["message"][:120])
                return m["result"]

    def start(self):
        c = self.ask("initialize", {"processId": None, "rootUri": "file://" + TMP, "capabilities": {}})["capabilities"]
        self.send(method="initialized", params={})
        return "%d capabilities" % len(c)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.late.cancel()
        self.p.kill()


def lsp(*cmd):
    with Server(*cmd) as s:
        return s.start()


def luau():
    text = "--!strict\nlocal function add(a: number, b: number): number\n\treturn a + b\nend\nlocal s: string = add(1, 2)\nprint(s)\n"
    uri = "file://%s/bad.luau" % TMP
    with Server("/p/luau-lsp/luau-lsp", "lsp") as s:
        s.start()
        s.send(method="textDocument/didOpen", params={"textDocument": {"uri": uri, "languageId": "luau", "version": 1, "text": text}})
        items = s.ask("textDocument/diagnostic", {"textDocument": {"uri": uri}})["items"]
        if not any("string" in i["message"] and "number" in i["message"] for i in items):
            raise RuntimeError("the type error was not reported")
        return "found the type error"


def npm():
    d = tempfile.mkdtemp(dir=TMP)
    return run("sh", "-c", "cd %s && npm init -y >/dev/null && npm i --no-audit --no-fund left-pad && node -p 'require(\"left-pad\")(\"OK\", 4)'" % d)


def dart_compile():
    return run("sh", "-c", "%s compile exe %s/hello.dart -o %s/hello && %s/hello" % (DART, HERE, TMP, TMP))


CHECKS = {
    "luau-lsp": luau,
    "marksman": lambda: lsp("/p/marksman/marksman", "server"),
    "rust-analyzer": lambda: lsp("/p/rust-analyzer/rust-analyzer"),
    "lua-language-server": lambda: lsp("/p/lua-language-server/bin/lua-language-server", "--logpath=%s/ll" % TMP, "--metapath=%s/lm" % TMP),
    "node": lambda: run(NODE + "/node", HERE + "/work.js"),
    "npm-install": npm,
    "deno-run": lambda: run("/p/deno/deno", "run", "-A", HERE + "/work.ts"),
    "deno-lsp": lambda: lsp("/p/deno/deno", "lsp"),
    "dart-run": lambda: run(DART, "run", HERE + "/hello.dart"),
    "dart-compile": dart_compile,
    "dart-lsp": lambda: lsp(DART, "language-server"),
}
results = {}


def check(name):
    try:
        results[name] = "PASS " + CHECKS[name]().strip()
    except Exception as e:
        results[name] = "FAIL " + (str(e) if isinstance(e, RuntimeError) else "%s: %s" % (type(e).__name__, str(e)[:120]))


names = [n for n in CHECKS if not sys.argv[1:] or n in sys.argv[1:]]
threads = [threading.Thread(target=check, args=(n,)) for n in names]
for t in threads:
    t.start()
for t in threads:
    t.join()
for n in names:
    print(n, results[n])
sys.stdout.flush()
os._exit(0)
