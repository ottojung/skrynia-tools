FROM docker.io/library/rust:1.93-bookworm AS build
WORKDIR /work
COPY grant-service/ grant-service/
RUN cargo build --locked --release --manifest-path grant-service/database-host/Cargo.toml
FROM docker.io/library/debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /work/grant-service/database-host/target/release/skrynia-grant-database-host /usr/local/bin/skrynia-grant-database-host
USER 1000:1000
ENTRYPOINT ["/usr/local/bin/skrynia-grant-database-host"]
CMD ["serve"]
