FROM rust:1.95.0-bookworm AS build
WORKDIR /workspace
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo test --locked && cargo build --locked --release

FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
COPY --from=build /workspace/target/release/neth-ai-core /usr/local/bin/neth-ai-core
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/neth-ai-core"]
