FROM rust:1.101.0-bookworm AS build
WORKDIR /build
COPY . .
RUN cargo build --locked --release -p notify-light-server

FROM debian:bookworm-slim
LABEL org.opencontainers.image.title="notify-light-server"
COPY --from=build /build/target/release/notify-light-server /usr/local/bin/notify-light-server
COPY LICENSE THIRD_PARTY_LICENSES.txt /usr/share/doc/notify-light/
COPY crates/server/THIRD_PARTY_LICENSES.txt crates/server/HTTP_THIRD_PARTY_LICENSES.txt /usr/share/doc/notify-light/server/
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/notify-light-server"]
CMD ["--config", "/config/server.toml"]
