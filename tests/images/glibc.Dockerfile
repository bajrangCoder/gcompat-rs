# The reference: Debian 13 has glibc 2.41. For functions that are newer, run
# with GLIBC_BASE=debian:sid.
ARG BASE=debian:trixie-slim
FROM $BASE
RUN apt-get update && apt-get install -y --no-install-recommends libstdc++6 libatomic1 $(apt-cache pkgnames libicu | grep -E "^libicu[0-9]+$" | sort -V | tail -1) ca-certificates python3 busybox && rm -rf /var/lib/apt/lists/*
