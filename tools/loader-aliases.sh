#!/bin/sh
# Finds the glibc names that musl's loader resolves although musl does not
# export them: it links a library against every missing name and reads what the
# real loader complains about. Writes data/musl-1.2.5-loader-aliases.txt.
set -eu
cd "$(dirname "$0")/.."
names() { awk '!/^#/ && $3 == "default" && $4 == "F" { print $1 }' "$1" | LC_ALL=C sort -u; }
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
names data/glibc-2.41-aarch64.txt > "$t/glibc"
awk '!/^#/ { print $1 }' data/musl-1.2.5-aarch64.txt | LC_ALL=C sort -u > "$t/musl"
LC_ALL=C comm -23 "$t/glibc" "$t/musl" > "$t/missing"
{
	echo 'typedef void f(void);'
	sed 's/.*/extern f &;/' "$t/missing"
	echo 'f *table[] = {'; sed 's/$/,/' "$t/missing"; echo '};'
} | docker run --rm -i gcompat-rs-headers-glibc:aarch64 sh -c \
	'cat > /a.c && gcc -w -fno-builtin -shared -fPIC -nostdlib -o /a.so /a.c && cat /a.so' > "$t/a.so"
docker run --rm -i alpine:3.21 sh -c 'cat > /a.so; /lib/ld-musl-aarch64.so.1 --list /a.so 2>&1 || true' < "$t/a.so" |
	sed -n 's/.*Error relocating [^:]*: \(.*\): symbol not found/\1/p' | LC_ALL=C sort -u > "$t/unresolved"
{
	echo '# glibc names musl resolves in its loader without exporting them (measured)'
	LC_ALL=C comm -23 "$t/missing" "$t/unresolved"
} > data/musl-1.2.5-loader-aliases.txt
wc -l data/musl-1.2.5-loader-aliases.txt
