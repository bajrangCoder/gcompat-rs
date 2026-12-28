#!/bin/sh
# Packs dist/ARCH, which `cargo xtask build` made, into dist/gcompat-rs-ARCH.tar.gz
# with its checksum, in the form that install.sh expects.
set -eu
cd "$(dirname "$0")/.."
export COPYFILE_DISABLE=1
for arch in "${@:-aarch64}"; do
	name=gcompat-rs-$arch.tar.gz
	dirs=lib
	[ "$arch" != x86_64 ] || dirs="lib lib64"
	# shellcheck disable=SC2086
	tar --no-xattrs -czf "dist/$name" -C "dist/$arch" $dirs -C ../.. LICENSE
	(cd dist && if command -v sha256sum >/dev/null; then sha256sum "$name"; else shasum -a 256 "$name"; fi >"$name.sha256")
	echo "dist/$name"
done
