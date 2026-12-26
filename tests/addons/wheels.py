"""Imports one glibc-only wheel into this Python and uses it. argv: directory, name."""
import importlib.machinery, sys, sysconfig

# musl's Python only looks for files that end in ...-linux-musl.so.
for finder in (importlib.machinery.EXTENSION_SUFFIXES,):
    finder.insert(0, sysconfig.get_config_var("EXT_SUFFIX").replace("-musl", "-gnu"))
sys.path_hooks[:] = [sys.path_hooks[0], importlib.machinery.FileFinder.path_hook(
    (importlib.machinery.ExtensionFileLoader, importlib.machinery.EXTENSION_SUFFIXES),
    (importlib.machinery.SourceFileLoader, [".py"]))]
sys.path_importer_cache.clear()
sys.path[:0] = [sys.argv[1] + "/site", sys.argv[1] + "/deps"]


def numpy():
    import numpy as np
    a = np.random.default_rng(1).random((200, 200))
    return np.allclose(np.linalg.inv(a) @ a, np.eye(200)) and np.fft.fft(a).shape == a.shape


def pandas():
    import pandas as pd
    return pd.DataFrame({"k": [1, 1, 2], "v": [1.5, 2.5, 3]}).groupby("k").v.sum().tolist() == [4, 3]


def scipy():
    from scipy import integrate, special
    return abs(integrate.quad(special.j0, 0, 1)[0] - 0.9197304100897602) < 1e-9


def orjson():
    import orjson
    return orjson.loads(orjson.dumps({"a": [1, 2.5, None]})) == {"a": [1, 2.5, None]}


def pydantic_core():
    import pydantic_core as p
    return p.SchemaValidator({"type": "int"}).validate_python("5") == 5


def cryptography():
    from cryptography.hazmat.bindings._rust import openssl
    return "OpenSSL" in openssl.openssl_version_text()


def pillow():
    import io
    from PIL import Image
    b = io.BytesIO()
    Image.new("RGB", (32, 32), "red").save(b, "PNG")
    return Image.open(b).resize((8, 8)).getpixel((0, 0)) == (255, 0, 0)


def lxml():
    from lxml import etree
    return etree.fromstring("<a><b>x</b></a>").xpath("string(//b)") == "x"


def onnxruntime():
    import onnxruntime as o
    return o.get_available_providers()[-1] == "CPUExecutionProvider" and o.SessionOptions() is not None


assert globals()[sys.argv[2]](), "wrong result"
print("ok")
