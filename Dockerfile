FROM rust:1.100.1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS toolchain

FROM ubuntu:24.04@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391 AS dependency-audit
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl git && rm -rf /var/lib/apt/lists/*
# RustSec uses the Cargo version to select the crates.io index for yanked packages.
COPY --from=toolchain /usr/local/rustup/toolchains/*/bin/cargo /usr/local/bin/cargo
RUN set -eu; case "$(dpkg --print-architecture)" in \
      amd64) triple=x86_64-unknown-linux-musl; digest=4f01c74ed84b2dffd0b1d37012a62cdf2a92c96e25bdf8eec7fcc0d4d3eb7811 ;; \
      arm64) triple=aarch64-unknown-linux-gnu; digest=00eff3158429b9629abe8748e971f29f99ee53d4cff54a25072cbb15167bdda8 ;; \
      *) exit 1 ;; esac; \
    archive="cargo-audit-$triple-v0.23.0"; \
    curl -fsSL "https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv0.23.0/$archive.tgz" -o /tmp/audit.tgz; \
    echo "$digest  /tmp/audit.tgz" | sha256sum --check; \
    tar -xzf /tmp/audit.tgz --strip-components=1 -C /usr/local/bin "$archive/cargo-audit"; \
    rm /tmp/audit.tgz
COPY Cargo.lock /input/Cargo.lock
WORKDIR /audit
RUN cargo-audit audit --file /input/Cargo.lock

FROM ubuntu:24.04@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391 AS build
RUN apt-get update && apt-get install -y --no-install-recommends build-essential ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=toolchain /usr/local/rustup/toolchains/ /opt/rust/
RUN ln -s "$(find /opt/rust -mindepth 1 -maxdepth 1 -type d)" /opt/toolchain
ENV PATH="/opt/toolchain/bin:${PATH}"
WORKDIR /workspace
COPY --from=dependency-audit /input/Cargo.lock ./Cargo.lock
COPY Cargo.toml ./
COPY src ./src
RUN cargo test --locked && cargo build --locked --release

FROM ubuntu:24.04@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
COPY --from=build /workspace/target/release/neth-ai-core /usr/local/bin/neth-ai-core
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/neth-ai-core"]
