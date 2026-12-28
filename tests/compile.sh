#!/bin/sh
# Runs in the build image: compiles every test into tests/out/$arch/bin. A file can
# name extra flags in a line that starts with "// cflags:", and libraries to build
# from itself, which go to tests/out/$arch/lib, in lines "// library: FILE FLAGS".
# There @ stands for that directory.
cd "$(dirname "$0")/.." || exit 1
arch=$(uname -m)
one() {
	f=$1 dir=$(basename "$(dirname "$1")") name=$(basename "${1%.*}")
	out=tests/out/$arch/bin/$dir/$name
	[ "$out" -nt "$f" ] && [ "$out" -nt tests/conformance/check.h ] && [ "$out" -nt tests/conformance/all_types.h ] && return
	case $f in *.cc) cc=g++ ;; *) cc=gcc ;; esac
	lib=tests/out/$arch/lib
	sed -n "s|^// library: ||; t found; d; :found; s|@|$lib|g; p" "$f" | while read -r file flags; do
		mkdir -p "$lib/$(dirname "$file")"
		# shellcheck disable=SC2086
		$cc -O1 -w -shared -fPIC "$f" -o "$lib/$file" $flags || echo "$f: $file does not compile"
	done
	# shellcheck disable=SC2046
	$cc -O1 -w "$f" -o "$out" $(sed -n 's|^// cflags: ||p' "$f") || echo "$f: does not compile"
}
mkdir -p tests/out/$arch/bin/baseline tests/out/$arch/bin/conformance
n=0
for f in tests/baseline/*.c tests/baseline/*.cc tests/conformance/*.c tests/conformance/*.cc; do
	one "$f" &
	n=$((n + 1))
	[ $((n % 8)) -eq 0 ] && wait
done
wait
