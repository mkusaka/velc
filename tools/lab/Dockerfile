# The x86-64 build environment. Build: docker build --platform linux/amd64 -t velc-x86:base .
FROM debian:trixie@sha256:db311a288aef4e4e0a3c2c1de9a948150774c7a16ac449fc117c899faff8902c
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential git curl unzip ca-certificates python3 python3-mpmath file strace procps \
    && rm -rf /var/lib/apt/lists/*
