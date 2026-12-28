#!/bin/sh
# Installs and removes an archive from tools/package.sh in fresh Alpine containers.
# PROGRAM may name a glibc program to start, as a path under tests/out.
set -eu
cd "$(dirname "$0")/.."
arch=${ARCH:-$(uname -m | sed 's/arm64/aarch64/')}
case $arch in x86_64) platform=linux/amd64 ;; *) platform=linux/arm64 ;; esac
docker run --rm --platform "$platform" -v "$PWD:/w:ro" -e "arch=$arch" alpine:3.21 sh -euc '
	fail() { echo "FAIL $*"; exit 1; }
	i="sh /w/install.sh" a=/w/dist/gcompat-rs-$arch.tar.gz
	ls -A /lib /lib64 >/tmp/before 2>/dev/null || true
	$i --archive $a
	(cd /lib && ls -l libgcompat-rs.so.0 libc.so.6 ld-linux-*) >/dev/null
	/lib/ld-linux-*.so.[12] --list /bin/busybox >/dev/null || fail "the loader does not run"
	if [ -f /w/tests/out/$arch/bin/conformance/start_main ]; then
		/w/tests/out/$arch/bin/conformance/start_main || fail "a glibc program does not run"
		echo "a glibc program runs"
	fi
	$i --archive $a >/dev/null || fail "installing again"
	$i --uninstall
	ls -A /lib /lib64 >/tmp/after 2>/dev/null || true
	diff /tmp/before /tmp/after || fail "files are left over"
	! $i --uninstall 2>/dev/null || fail "removed twice"
	apk add -q gcompat
	$i --archive $a
	! apk info -e gcompat >/dev/null || fail "gcompat is still there"
	[ -e /lib/libgcompat-rs.so.0 ]
	$i --uninstall >/dev/null
	touch /lib/$(basename $(tar tzf $a | grep "^lib/ld-linux"))
	! $i --archive $a 2>/dev/null || fail "overwrote another loader"
	[ ! -e /lib/libgcompat-rs.so.0 ] || fail "half installed"
	echo "PASS install on $arch"'
