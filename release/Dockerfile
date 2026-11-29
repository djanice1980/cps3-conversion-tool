# The build image for the Linux executable: Ubuntu 20.04, so the program is linked against glibc 2.31 and runs on
# distributions from 2020 on (Ubuntu 20.04, Debian 11, and anything newer). (Debian 11 has the same glibc, but
# since its long-term support ended its security repository lists packages whose files are gone.)
FROM ubuntu:20.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ca-certificates curl gcc libc6-dev \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable \
    && chmod -R a+rwX /opt/rustup /opt/cargo
WORKDIR /src
