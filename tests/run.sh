#!/bin/sh
# Compares Alpine's gcompat, gcompat-rs and real glibc in containers.
#
#   tests/run.sh                   everything, results in tests/out/ARCH
#   tests/run.sh conformance       only the C tests
#   tests/run.sh conformance NAME  one test, with its output on gcompat-rs
#   tests/run.sh programs          only the real programs
#
# Fails when gcompat-rs fails a test that expected-failures.txt does not list.
#
# Needs Docker and `cargo xtask build`. ALPINE_IMAGE replaces the Alpine image
# of the gcompat-rs setup, for example with an application's own root filesystem.
# GLIBC_BASE replaces the Debian image of the reference, for example by debian:sid.
set -eu
cd "$(dirname "$0")/.."
arch=${ARCH:-$(uname -m | sed 's/arm64/aarch64/')}
what=${1:-all} only=${2:-}
out=$PWD/tests/out/$arch
mkdir -p "$out"
[ -f "dist/$arch/lib/libgcompat-rs.so.0" ] || { echo "run 'cargo xtask build' first" >&2; exit 1; }
case $arch in x86_64) platform=linux/amd64 ;; *) platform=linux/arm64 ;; esac

image() { # tag dockerfile [build args]
	tag=$1 file=$2
	shift 2
	docker build -q --platform "$platform" -t "$tag:$arch" "$@" - <"tests/images/$file" >/dev/null
}
echo "preparing images and tests"
image gcompat-rs-test-build build.Dockerfile & a=$!
image gcompat-rs-test-gcompat alpine.Dockerfile --build-arg EXTRA=gcompat & b=$!
image gcompat-rs-test-ours alpine.Dockerfile & c=$!
image gcompat-rs-test-glibc glibc.Dockerfile --build-arg "BASE=${GLIBC_BASE:-debian:trixie-slim}" & d=$!
for p in $a $b $c $d; do wait "$p"; done
docker run --rm --platform "$platform" -v "$PWD:/w" -e "arch=$arch" "gcompat-rs-test-build:$arch" sh -c '/w/tests/compile.sh
	mkdir -p /w/tests/out/$arch/glibc-libstdc++ && cp -L /usr/lib/*-linux-gnu/libstdc++.so.6 /usr/lib/*-linux-gnu/libgcc_s.so.1 /w/tests/out/$arch/glibc-libstdc++/'

names="gcompat ours glibc"
id=$$
trap 'for n in $names; do docker rm -f "gcrs-$id-$n" >/dev/null 2>&1 || true; done' EXIT INT TERM
for n in $names; do
	i=gcompat-rs-test-$n:$arch
	[ "$n" = ours ] && i=${ALPINE_IMAGE:-$i}
	docker run -d --init --platform "$platform" --name "gcrs-$id-$n" \
		-v "$PWD:/w:ro" -v "$PWD/.cache/programs:/p:ro" "$i" sleep 3600 >/dev/null
done
# gcompat-rs is installed the way a package would: its files go to /lib.
docker exec "gcrs-$id-ours" sh -c "cp -a /w/dist/$arch/lib/* /lib/; [ $arch != x86_64 ] || { mkdir -p /lib64; cp -a /w/dist/$arch/lib64/* /lib64/; }"

each() { # result name, command...
	r=$1
	shift
	for n in $names; do docker exec "gcrs-$id-$n" "$@" >"$out/$r-$n.txt" 2>&1 & done
	wait
}
table() { # result name, title
	printf '\n%-20s %-10s %-10s %-10s\n' "$2" gcompat gcompat-rs glibc
	awk 'FNR == 1 { f++ } { v[f, $1] = $2; if (!($1 in s)) { s[$1] = 1; o[++n] = $1 } c[f, $2]++ }
		END { for (i = 1; i <= n; i++) printf "%-20s %-10s %-10s %-10s\n", o[i], v[1, o[i]], v[2, o[i]], v[3, o[i]]
			printf "%-20s %-10s %-10s %-10s\n", "passed of " n, c[1, "PASS"] + 0, c[2, "PASS"] + 0, c[3, "PASS"] + 0 }' \
		"$out/$1-gcompat.txt" "$out/$1-ours.txt" "$out/$1-glibc.txt"
}

if [ -n "$only" ]; then
	for d in baseline conformance; do
		[ -f "tests/out/$arch/bin/$d/$only" ] || continue
		each one sh /w/tests/suite.sh "/w/tests/out/$arch/bin/$d" "$only"
		table one "$d"
		docker exec "gcrs-$id-ours" "/w/tests/out/$arch/bin/$d/$only" || echo "exit status $?"
	done
	exit
fi
status=0
# Failures on gcompat-rs that expected-failures.txt does not list, and listed
# tests that pass. On real glibc every test has to pass.
judge() { # result name
	awk -v set="$1" '
		FNR == 1 { f++ }
		f == 1 { if ($1 ~ "^" set "/") { sub("^" set "/", "", $1); known[$1] = 1 } next }
		f == 2 && $2 == "FAIL" && !($1 in known) { print "gcompat-rs: " $0; bad = 1 }
		f == 2 && $2 == "PASS" && ($1 in known) { print "gcompat-rs: " $1 " passes now; remove it from expected-failures.txt"; bad = 1 }
		f == 3 && $2 == "FAIL" { print "glibc: " $0; bad = 1 }
		END { exit bad }' tests/expected-failures.txt "$out/$1-ours.txt" "$out/$1-glibc.txt" || status=1
}
if [ "$what" = all ] || [ "$what" = conformance ]; then
	for d in baseline conformance; do
		each "$d" sh /w/tests/suite.sh "/w/tests/out/$arch/bin/$d"
		table "$d" "$d"
	done
	echo
	judge baseline
	judge conformance
	# The one C++ test that needs a libstdc++ built for glibc. On x86_64 that
	# library does not load yet, see docs/porting.md.
	[ "$arch" = x86_64 ] || { docker exec "gcrs-$id-ours" sh -c "mkdir -p /usr/lib/gcompat-rs; cp /w/tests/out/$arch/glibc-libstdc++/* /usr/lib/gcompat-rs/
		/w/tests/out/$arch/bin/conformance/cxx_streams >/dev/null 2>&1; r=\$?; rm -r /usr/lib/gcompat-rs; exit \$r" &&
		echo "gcompat-rs: cxx_streams passes with a glibc-built libstdc++" ||
		{ echo "gcompat-rs: cxx_streams fails even with a glibc-built libstdc++"; status=1; }; }
fi
if [ "$what" = all ] || [ "$what" = programs ]; then
	tests/programs/fetch.sh
	each programs python3 /w/tests/programs/check.py
	table programs programs
	echo
	judge programs
fi
[ $status = 0 ] && echo "no unexpected failures"
exit $status
