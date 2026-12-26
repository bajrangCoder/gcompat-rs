#!/bin/sh
# Loads add-ons that were built for glibc into Alpine's own node and python,
# once with Alpine's gcompat preloaded and once with gcompat-rs. Run
# tests/run.sh first; it builds the images. Add-ons land in .cache/addons.
set -eu
cd "$(dirname "$0")/../.."
arch=${ARCH:-$(uname -m | sed 's/arm64/aarch64/')}
[ "$arch" = aarch64 ] || { echo "the package list is for aarch64" >&2; exit 1; }
dir=$PWD/.cache/addons
mkdir -p "$dir"
# npm and pip check the packages' hashes themselves.
[ -f "$dir/done" ] || docker run --rm -v "$dir:/a" "gcompat-rs-test-ours:$arch" sh -euc '
	apk add -q npm py3-pip
	mkdir -p /a/npm /a/py; cd /a/npm
	npm pack --silent @swc/core-linux-arm64-gnu@1.16.32 @rollup/rollup-linux-arm64-gnu@5.2.1 \
		lightningcss-linux-arm64-gnu@1.33.0 @parcel/watcher-linux-arm64-glibc@2.6.0 @img/sharp-linux-arm64@0.35.6 \
		@img/sharp-libvips-linux-arm64@1.3.5 @napi-rs/canvas-linux-arm64-gnu@1.2.1 @node-rs/argon2-linux-arm64-gnu@2.2.2
	for f in *.tgz; do mkdir -p "${f%.tgz}"; tar xzf "$f" -C "${f%.tgz}"; done
	pip download -q --no-deps --only-binary=:all: -d /a/py --platform manylinux2014_aarch64 --platform manylinux_2_28_aarch64 \
		--platform manylinux_2_27_aarch64 numpy==2.5.5 pandas==3.1.2 orjson==3.13.0 pydantic-core==2.50.5 \
		cryptography==51.0.1 pillow==13.0.0 lxml==6.2.1 onnxruntime==1.32.0 scipy==1.18.1
	for f in /a/py/*.whl; do unzip -qo "$f" -d /a/site; done
	pip install -q --root-user-action=ignore --target /a/deps python-dateutil typing_extensions cffi packaging
	touch /a/done'
names="argon2 watcher lightningcss swc skia rollup sharp numpy pandas scipy orjson pydantic_core cryptography pillow lxml onnxruntime"
inside='
	export PYTHONDONTWRITEBYTECODE=1
	libs=$(ls -d /a/npm/img-sharp-libvips-*/package/lib)
	for n in '$names'; do
		case $n in
		argon2|watcher|lightningcss|swc|skia|rollup|sharp) set -- node /w/tests/addons/addons.js /a/npm $n; path=$libs ;;
		*) set -- python3 /w/tests/addons/wheels.py /a $n; path=$PYLIBS ;;
		esac
		(LD_LIBRARY_PATH=$path LD_PRELOAD=$LAYER timeout 60 "$@" >/tmp/$n 2>&1; r=$?
		if [ $r = 0 ]; then echo "$n PASS"; else echo "$n FAIL $r $(grep -E "rror|not found|what|fault" /tmp/$n | tail -1 | cut -c1-150)"; fi >/tmp/$n.r) &
	done
	wait
	for n in '$names'; do cat /tmp/$n.r; done'
cxx=$PWD/tests/out/aarch64/glibc-libstdc++
[ -f "$cxx/libstdc++.so.6" ] || { echo "run tests/run.sh first" >&2; exit 1; }
run() { # result name, image, layer, library path for python, setup
	docker run --rm -v "$PWD:/w:ro" -v "$dir:/a:ro" -e LAYER="$3" -e PYLIBS="$4" "gcompat-rs-test-$2:$arch" sh -c "$5$inside" >"tests/out/aarch64/addons-$1.txt" 2>&1 &
}
copy="cp -a /w/dist/$arch/lib/* /lib/;"
run gcompat gcompat /lib/libgcompat.so.0 "" ""
run ours ours /lib/libgcompat-rs.so.0 "" "$copy"
run glibcxx ours /lib/libgcompat-rs.so.0 /w/tests/out/aarch64/glibc-libstdc++ "$copy"
wait
printf '%-16s %-9s %-11s %s\n' add-on gcompat gcompat-rs "gcompat-rs, python with a glibc-built libstdc++"
awk 'FNR == 1 { f++ } { v[f, $1] = $2; c[f, $2]++; if (f == 1) o[++n] = $1 }
	END { for (i = 1; i <= n; i++) printf "%-16s %-9s %-11s %s\n", o[i], v[1, o[i]], v[2, o[i]], v[3, o[i]]
		printf "%-16s %-9s %-11s %s\n", "passed of " n, c[1, "PASS"] + 0, c[2, "PASS"] + 0, c[3, "PASS"] + 0 }' \
	tests/out/aarch64/addons-gcompat.txt tests/out/aarch64/addons-ours.txt tests/out/aarch64/addons-glibcxx.txt
grep FAIL tests/out/aarch64/addons-ours.txt tests/out/aarch64/addons-glibcxx.txt || true
