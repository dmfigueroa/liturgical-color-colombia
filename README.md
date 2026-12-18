# Colombian Liturgical Calendar Service

A small Rust HTTP service that fetches the Colombian Ordo from the Conferencia Episcopal de Colombia (CEC), converts its inconsistent payload into a stable client-facing model, and persists the last valid result. GNOME, Android, and macOS wallpaper clients consume this service; they must never call the CEC endpoint directly.

## Architecture

```text
CEC Ordo API -> provider/DTO validation -> normalization -> atomic JSON cache
                                                                  |
                                              versioned Axum API -> wallpaper clients
```

Transport, CEC DTO validation, normalization, domain types, persistence, refresh orchestration, scheduling, and HTTP routes are separate modules under `src/`. The cache sits behind the `CalendarCacheRepository` trait so a later SQLite implementation does not affect the domain or HTTP API. The server runs on a single-threaded Tokio runtime to keep resident memory small.

## Development

Rust 1.85 or later is required (CI builds with 1.94.0).

```bash
cargo test --locked
cargo build --release --locked
cp .env.example .env
# Fill in ORDO_API_KEY and ORDO_API_TOKEN before starting the server.
cargo run -- serve
```

`ORDO_API_KEY` and `ORDO_API_TOKEN` are runtime secrets. `cargo test`, `cargo build`, and the container image build succeed without them. `serve` and `refresh` exit immediately if either value is missing or empty.

The binary reads `.env` if present without overriding existing environment variables. Subcommands:

- `serve` (default): run the HTTP server and daily refresh scheduler.
- `refresh`: run a one-off authenticated refresh and exit with code 0 on success or 1 on failure.
- `healthcheck`: probe `http://127.0.0.1:$PORT/health` and exit with code 0 on HTTP 200 or 1 otherwise.

## Configuration

| Variable          | Required at runtime | Default               |
| ----------------- | ------------------- | --------------------- |
| `ORDO_API_KEY`    | yes                 | none                  |
| `ORDO_API_TOKEN`  | yes                 | none                  |
| `ORDO_API_URL`    | no                  | observed CEC endpoint |
| `ORDO_API_NAME`   | no                  | `APP-ORDO`            |
| `ORDO_TIMEOUT_MS` | no                  | `15000`               |
| `DATA_DIR`        | no                  | `/data`               |
| `HOST`            | no                  | `::`                  |
| `PORT`            | no                  | `3000`                |
| `LOG_LEVEL`       | no                  | `info`                |

Secrets are read when the process starts and sent only in upstream request headers. They are never included in public responses or structured log fields. Keep `.env` out of version control. Pass these values as container runtime environment variables.

## CEC provider and normalization

The provider uses `reqwest` with `rustls` and `webpki-roots`, reads the response body as text regardless of upstream content type, parses JSON, and validates the CEC DTO with `serde`. Non-2xx responses, timeout or network errors, unsuccessful envelopes, empty data, bad dates, and invalid normalized results fail the refresh.

The normalizer strips HTML, converts Spanish color labels into English enum values, treats the literal `"null"` as absent, safely parses serialized `celebracion_santo`, and detects reported "Primeras Vísperas" text. It does not calculate precedence or invent solemnity rules.

## Cache and refresh behavior

The normalized cache is stored at `$DATA_DIR/calendar.json`. Updates write to a temporary file with mode `0600`, fsync the file, rename it over `calendar.json`, and fsync the parent directory. An invalid refresh never replaces the existing cache.

At startup the service loads the cache first and is immediately ready when it is usable. It refreshes asynchronously when no cache exists or the last successful fetch is over 24 hours old. A scheduler checks every 15 minutes for the 03:00 hour in `America/Bogota` and attempts one refresh per local date. Failed refreshes are logged and retried at the next scheduled opportunity while the existing cache continues serving. Responses set `stale: true` after 48 hours since the last successful fetch.

## HTTP API

```bash
curl http://localhost:3000/v1/calendar
curl http://localhost:3000/v1/calendar/2026-08-22
curl http://localhost:3000/v1/today
curl http://localhost:3000/health
curl http://localhost:3000/readiness
```

`GET /v1/calendar` returns the full cached window, `GET /v1/calendar/:date` returns one day, and `GET /v1/today` returns today and tomorrow for wallpaper transition logic. Today is calculated in `America/Bogota`; the endpoint returns `404` if either day is outside the cached window. Invalid date syntax returns `400`; a valid absent date returns `404`. `/health` is liveness-only. `/readiness` returns `503` until a usable cache exists.

Calendar responses include `ETag` and `Cache-Control: public, max-age=3600, stale-if-error=604800`. The ETag excludes `fetchedAt` and `stale`, so unchanged normalized calendar content stays cacheable across refreshes.

```bash
curl \
  -H 'If-None-Match: "<etag>"' \
  http://localhost:3000/v1/calendar
```

## Tests and quality checks

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
cargo build --release --locked
```

These commands do not need `ORDO_API_KEY` or `ORDO_API_TOKEN`.

Tests cover color and First Vespers normalization, malformed CEC values, calculated bounds and sorting, restart persistence, refresh failure and coalescing behavior, configuration and scheduler behavior, and all public HTTP endpoints including conditional requests.

## Podman

```bash
podman build -t liturgical-calendar-colombia -f Containerfile .
podman volume create liturgical-calendar-data
podman run --rm -p 3000:3000 \
  --env-file .env \
  -v liturgical-calendar-data:/data:Z \
  liturgical-calendar-colombia
```

The image build does not take `ORDO_API_KEY` or `ORDO_API_TOKEN`. Supply them when the container starts.

The production image is multi-stage, copies only the stripped release binary into `alpine:3.21`, installs `curl` for platform HTTP healthchecks, runs as the non-root `app` user, probes health with the binary's `healthcheck` subcommand, and handles `SIGTERM`. The default listen address is `::`, so probes to `localhost` reach the process over IPv6 or IPv4. Mount `/data` persistently to preserve availability across restarts and temporary CEC outages.
