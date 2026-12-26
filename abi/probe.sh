#!/bin/sh
# Regenerates abi/{glibc,musl}-ARCH.txt and abi/differences-ARCH.txt.
# usage: abi/probe.sh [aarch64|x86_64|armv7]
set -eu
cd "$(dirname "$0")"
arch=${1:-aarch64}
case $arch in
aarch64) platform=linux/arm64 ;;
x86_64) platform=linux/amd64 ;;
armv7) platform=linux/arm/v7 ;;
*) echo "unknown architecture $arch" >&2; exit 1 ;;
esac
image() { # name, base, install command
	docker build -q --platform "$platform" -t "gcompat-rs-$1:$arch" - >/dev/null <<D
FROM $2
RUN $3
D
}
run() { docker run --rm -i --platform "$platform" "gcompat-rs-$1:$arch" sh -c 'cat > /p.c; gcc -w -o /p /p.c && /p' < probe.c; }
{
	image headers-glibc debian:trixie-slim 'apt-get update -qq && apt-get install -y -qq --no-install-recommends gcc g++ libc6-dev zlib1g-dev'
	run headers-glibc > "glibc-$arch.txt"
} &
{
	image headers-musl alpine:3.21 'apk add -q --no-cache gcc musl-dev linux-headers'
	run headers-musl > "musl-$arch.txt"
} &
wait
diff "glibc-$arch.txt" "musl-$arch.txt" | grep '^[<>]' | sed 's/^</glibc/; s/^>/musl /' | sort -k3,3 -k1,1 > "differences-$arch.txt" || true
wc -l "glibc-$arch.txt" "musl-$arch.txt" "differences-$arch.txt"
