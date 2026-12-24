# The x86-64 build environment. Build: docker build --platform linux/amd64 -t velc-x86:base .
FROM debian:trixie
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential git curl unzip ca-certificates python3 python3-mpmath file strace procps \
    && rm -rf /var/lib/apt/lists/*
