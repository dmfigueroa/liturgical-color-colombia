# Colombian Liturgical Calendar Service

A small HTTP service that fetches the Colombian Ordo from the Conferencia Episcopal de Colombia (CEC), converts its inconsistent payload into a stable client-facing model, and persists the last valid result. GNOME, Android, and macOS wallpaper clients consume this service; they must never call the CEC endpoint directly.

## Architecture

```text
CEC Ordo API → provider/DTO validation → normalization → atomic JSON cache
                                                        ↓
                                     versioned Fastify API → wallpaper clients
```

Transport, CEC DTO validation, normalization, domain types, persistence, refresh orchestration, scheduling, and HTTP routes are separate modules. The cache is accessed through `CalendarCacheRepository`, so a later SQLite implementation does not affect the domain or API.

## Development

Node.js 24.12 or later is required. Development commands use Node's native TypeScript type stripping; the production image runs compiled JavaScript.

```bash
npm install
cp .env.example .env
# Fill in ORDO_API_KEY and ORDO_API_TOKEN, then export the file's values.
set -a; source .env; set +a
npm test
npm run build
npm start
```

For source-mode development, use `npm run dev`. To perform a one-off authenticated refresh without exposing a public refresh endpoint, run `npm run refresh`.

## Configuration

| Variable          | Required | Default               |
| ----------------- | -------- | --------------------- |
| `ORDO_API_KEY`    | yes      | none                  |
| `ORDO_API_TOKEN`  | yes      | none                  |
| `ORDO_API_URL`    | no       | observed CEC endpoint |
| `ORDO_API_NAME`   | no       | `APP-ORDO`            |
| `ORDO_TIMEOUT_MS` | no       | `15000`               |
| `DATA_DIR`        | no       | `/data`               |
| `HOST`            | no       | `0.0.0.0`             |
| `PORT`            | no       | `3000`                |
| `LOG_LEVEL`       | no       | `info`                |

Secrets are sent only in the upstream request headers. They are not included in public responses or structured log fields. Keep `.env` out of version control.

## CEC provider and normalization

The provider uses native `fetch`, reads the response body as text despite the upstream content type, parses JSON, and validates the explicit CEC DTO with Zod. Non-2xx responses, timeout/network errors, unsuccessful envelopes, missing or empty data, bad dates, and unsafe normalized results all fail the refresh.

The normalizer removes HTML, converts Spanish colors into stable English enum values, treats the literal `"null"` as absent, safely parses serialized `celebracion_santo`, and detects reported “Primeras Vísperas” text. It does not calculate precedence or invent solemnity rules.

## Cache and refresh behavior

The normalized cache is stored at `$DATA_DIR/calendar.json`. Updates use a temporary file, file sync, rename, and directory sync. An invalid refresh never replaces the existing cache.

At startup the service loads the cache first and is immediately ready when it is usable. It refreshes asynchronously when no cache exists or the last successful fetch is over 24 hours old. A scheduler checks for the daily 03:00 hour in `America/Bogota`; only one refresh is attempted for that local date. Failed refreshes are logged and retried at the next scheduled opportunity, while the existing cache remains served. Responses become `stale: true` after 48 hours since the last successful fetch.

## HTTP API

```bash
curl http://localhost:3000/v1/calendar
curl http://localhost:3000/v1/calendar/2026-08-22
curl http://localhost:3000/v1/today
curl http://localhost:3000/health
curl http://localhost:3000/readiness
```

`GET /v1/calendar` returns the full cached window, `GET /v1/calendar/:date` returns one day, and `GET /v1/today` returns both today and tomorrow for wallpaper transition logic. Today is calculated in `America/Bogota`; the endpoint returns `404` if either day is outside the cached window. Invalid date syntax is `400`; a valid absent date is `404`. `/health` is liveness-only. `/readiness` returns `503` until a usable cache exists.

Calendar responses include `ETag` and `Cache-Control: public, max-age=3600, stale-if-error=604800`. The ETag excludes freshness metadata such as `fetchedAt` and `stale`, so unchanged normalized calendar content remains cacheable across refreshes.

```bash
curl \
  -H 'If-None-Match: "<etag>"' \
  http://localhost:3000/v1/calendar
```

## Tests and quality checks

```bash
npm test
npm run lint
npm run format:check
npm run build
```

Tests cover color and First Vespers normalization, malformed CEC values, calculated bounds and sorting, restart persistence, refresh failure/success behavior, and all public HTTP endpoints including conditional requests.

## Podman

```bash
podman build -t liturgical-calendar-colombia -f Containerfile .
podman volume create liturgical-calendar-data
podman run --rm -p 3000:3000 \
  --env-file .env \
  -v liturgical-calendar-data:/data:Z \
  liturgical-calendar-colombia
```

The production image is multi-stage, contains production dependencies only, runs as the non-root `node` user, and handles `SIGTERM`. `/data` must be mounted persistently; reusing that volume preserves service availability across container restarts and temporary CEC outages.
