FROM docker.io/library/rust:1.93-bookworm AS builder
WORKDIR /work
COPY publish-provider/Cargo.toml publish-provider/Cargo.lock publish-provider/
COPY publish-provider/src publish-provider/src
COPY ram-ffi ram-ffi
COPY program-repository program-repository
COPY native-service native-service
RUN cargo build --locked --release --manifest-path publish-provider/Cargo.toml --bin skrynia-publish-provider
FROM docker.io/library/debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /work/publish-provider/target/release/skrynia-publish-provider /usr/local/bin/skrynia-publish-provider
USER 65532:65532
ENV PUBLICATION_PROVIDER_BIND=127.0.0.1:8787
ENV SKRYNIA_RAM_DIR=/srv/ram
ENV PATH_TO_SKRYNIA_DISK=/srv/publication/source
ENV PATH_TO_NGINX_SKRYNIA_ROOT=/srv/publication/public
ENV PATH_TO_PUBLICATION_STAGE=/srv/publication/stage
EXPOSE 8787
ENTRYPOINT ["/usr/local/bin/skrynia-publish-provider"]
