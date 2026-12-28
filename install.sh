#!/bin/sh
# Installs gcompat-rs on Alpine Linux or another musl system. Run as root:
#
#   wget -qO- https://raw.githubusercontent.com/bajrangCoder/gcompat-rs/main/install.sh | sh
#
# Options, after "sh -s --" when piped:
#   --version TAG   a certain release instead of the latest
#   --archive FILE  an archive that is already here, for example from tools/package.sh
#   --uninstall     remove gcompat-rs again
#
# It replaces Alpine's gcompat, because both own the same loader path.
set -eu
umask 022

repo=https://github.com/bajrangCoder/gcompat-rs
library=libgcompat-rs.so.0
version=latest archive='' action=install

say() { echo "gcompat-rs: $*"; }
die() { echo "gcompat-rs: $*" >&2; exit 1; }

fetch() { # url file
	if command -v curl >/dev/null 2>&1; then
		curl -fsSL -o "$2" "$1"
	else
		wget -qO "$2" "$1"
	fi || die "cannot download $1"
}

uninstall() {
	[ -e "/lib/$library" ] || die "is not installed"
	for f in /lib/lib*.so.*; do
		if [ -L "$f" ] && [ "$(readlink "$f")" = "$library" ]; then rm "$f"; fi
	done
	rm -f "/lib/$library" "/lib/$loader"
	if [ "$arch" = x86_64 ]; then
		rm -f "/lib64/$loader"
		rmdir /lib64 2>/dev/null || true
	fi
	say "removed"
}

install() {
	tmp=$(mktemp -d)
	trap 'rm -rf "$tmp"' EXIT
	trap 'exit 1' INT TERM
	if [ -z "$archive" ]; then
		name=gcompat-rs-$arch.tar.gz
		case $version in
		latest) from=$repo/releases/latest/download ;;
		*) from=$repo/releases/download/$version ;;
		esac
		say "downloading $name ($version)"
		fetch "$from/$name" "$tmp/$name"
		fetch "$from/$name.sha256" "$tmp/$name.sha256"
		(cd "$tmp" && sha256sum -c "$name.sha256" >/dev/null 2>&1) || die "the checksum of $name is wrong"
		archive=$tmp/$name
	fi
	mkdir "$tmp/files"
	tar xzf "$archive" -C "$tmp/files" || die "cannot unpack $archive"
	[ -f "$tmp/files/lib/$library" ] && [ -f "$tmp/files/lib/$loader" ] || die "$archive is not for $arch"

	# Everything that can fail easily is done; only now touch the system.
	if apk info -e gcompat >/dev/null 2>&1; then
		say "removing Alpine's gcompat"
		apk del gcompat >/dev/null || die "cannot remove gcompat"
		! apk info -e gcompat >/dev/null 2>&1 || die "an installed package needs Alpine's gcompat; remove that package first: $(apk info -qr gcompat | tr '\n' ' ')"
	fi
	if [ -e "/lib/$loader" ] && [ ! -e "/lib/$library" ]; then
		die "/lib/$loader belongs to another glibc or compatibility layer; remove that first"
	fi
	# Move each file into place, so that running programs keep the old one.
	for dir in lib lib64; do
		[ -d "$tmp/files/$dir" ] || continue
		mkdir -p "/$dir"
		for f in "$tmp/files/$dir"/*; do
			new=/$dir/.${f##*/}.new
			cp -P "$f" "$new"
			mv -f "$new" "/$dir/${f##*/}"
		done
	done
	say "installed; programs built for glibc now start as usual"
	[ -e /usr/lib/libstdc++.so.6 ] || say "many of them also need: apk add libstdc++"
}

while [ $# -gt 0 ]; do
	case $1 in
	--version) version=${2:?--version needs a tag}; shift ;;
	--archive) archive=${2:?--archive needs a file}; shift ;;
	--uninstall) action=uninstall ;;
	*) die "unknown option $1" ;;
	esac
	shift
done

case $(uname -m) in
aarch64 | arm64) arch=aarch64 loader=ld-linux-aarch64.so.1 ;;
x86_64) arch=x86_64 loader=ld-linux-x86-64.so.2 ;;
*) die "$(uname -m) is not supported, only aarch64 and x86_64" ;;
esac
[ -e "/lib/ld-musl-$arch.so.1" ] || die "this is not a musl system; glibc programs should run here already"
[ "$(id -u)" = 0 ] || die "run this as root"
$action
