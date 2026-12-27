# Multi-stage: build with the Rust toolchain, run on slim Debian as a
# non-root user. The web binary reads PORT (default 8080).
FROM rust:slim-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked --bin web

FROM debian:bookworm-slim
RUN useradd --system --no-create-home appuser
COPY --from=build /app/target/release/web /usr/local/bin/web
USER appuser
ENV PORT=8080
EXPOSE 8080
CMD ["web"]
