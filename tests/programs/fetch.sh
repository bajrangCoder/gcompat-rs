#!/bin/sh
# Download the glibc-only programs listed in programs.lock into .cache/programs,
# checking each SHA-256. Files already present and matching are kept.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
dl=$root/.cache/downloads
out=$root/.cache/programs
mkdir -p "$dl" "$out"

sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }

get() {
	name=$1 sha=$2 url=$3 file=$dl/$name-${2%"${2#????????}"}
	[ -f "$out/$name/.sha" ] && [ "$(cat "$out/$name/.sha")" = "$sha" ] && return 0
	[ -f "$file" ] && [ "$(sum "$file")" = "$sha" ] || curl -fsSL --retry 3 -o "$file" "$url"
	[ "$(sum "$file")" = "$sha" ] || { echo "$name: checksum mismatch" >&2; return 1; }
	rm -rf "$out/$name"; mkdir -p "$out/$name"
	case $url in
	*.zip) unzip -q "$file" -d "$out/$name" ;;
	*.tar.gz) tar xzf "$file" -C "$out/$name" ;;
	*.gz) gzip -dc "$file" > "$out/$name/$name"; chmod +x "$out/$name/$name" ;;
	*) cp "$file" "$out/$name/$name"; chmod +x "$out/$name/$name" ;;
	esac
	echo "$sha" > "$out/$name/.sha"
	echo "fetched $name"
}

pids=
while read -r name sha url; do
	case $name in ''|\#*) continue ;; esac
	get "$name" "$sha" "$url" & pids="$pids $!"
done < "$here/programs.lock"
rc=0; for p in $pids; do wait "$p" || rc=1; done
exit $rc
