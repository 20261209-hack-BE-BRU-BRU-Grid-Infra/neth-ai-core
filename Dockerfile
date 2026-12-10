FROM rust:1.95.0-bookworm@sha256:6258907abe69656e41cd992e0b705cdcfabcbbe3db374f92ed2d47121282d4a1 AS toolchain

FROM ubuntu:26.04@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd AS dependency-audit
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

FROM ubuntu:26.04@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd AS build
RUN apt-get update && apt-get install -y --no-install-recommends build-essential ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=toolchain /usr/local/rustup/toolchains/ /opt/rust/
RUN ln -s "$(find /opt/rust -mindepth 1 -maxdepth 1 -type d)" /opt/toolchain
ENV PATH="/opt/toolchain/bin:${PATH}"
WORKDIR /workspace
COPY --from=dependency-audit /input/Cargo.lock ./Cargo.lock
COPY Cargo.toml ./
COPY src ./src
RUN cargo test --locked && cargo build --locked --release

FROM ubuntu:26.04@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
COPY --from=build /workspace/target/release/neth-ai-core /usr/local/bin/neth-ai-core
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/neth-ai-core"]
