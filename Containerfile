FROM docker.io/library/rust:1.94-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /app
COPY Cargo.toml Cargo.lock clippy.toml ./
COPY src ./src
RUN cargo build --release --locked

FROM docker.io/library/alpine:3.21 AS runtime
ENV HOST=0.0.0.0 PORT=3000 DATA_DIR=/data LOG_LEVEL=info
WORKDIR /app
RUN addgroup -S app && adduser -S -G app app \
  && mkdir /data && chown app:app /data
COPY --from=build /app/target/release/liturgical-color-colombia /usr/local/bin/liturgical-color-colombia
USER app
EXPOSE 3000
VOLUME ["/data"]
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD ["/usr/local/bin/liturgical-color-colombia", "healthcheck"]
STOPSIGNAL SIGTERM
CMD ["/usr/local/bin/liturgical-color-colombia"]
