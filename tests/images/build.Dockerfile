# Compiles the tests against real glibc headers.
FROM debian:trixie
RUN apt-get update && apt-get install -y --no-install-recommends gcc g++ libc6-dev zlib1g-dev && rm -rf /var/lib/apt/lists/*
