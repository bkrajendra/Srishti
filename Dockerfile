# syntax=docker/dockerfile:1.7
# One image: the Rust host, the built browser observer and the landing page.
# Locally:   docker run -p 8080:8080 -e SRISHTI_ADMIN_TOKEN=... <image>   -> observer at /
# Cluster:   SRISHTI_BASE_PATH=/live puts the observer under /live/ and the landing page at /

FROM node:22-bookworm-slim AS web
WORKDIR /src
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/web/package.json apps/web/
RUN --mount=type=cache,target=/root/.local/share/pnpm/store \
    pnpm install --frozen-lockfile --filter @srishti/web
COPY apps/web apps/web
COPY site site
# Brotli and gzip siblings are served as-is by the host (no per-request compression).
RUN pnpm --filter @srishti/web build \
    && node apps/web/scripts/precompress.mjs apps/web/dist site

FROM rust:1.97.1-bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p srishti-host && cp target/release/srishti-host /srishti-host

FROM gcr.io/distroless/cc-debian12:nonroot
LABEL org.opencontainers.image.source="https://github.com/bkrajendra/Srishti" \
      org.opencontainers.image.description="Srishti host with browser observer and landing page"
COPY --from=build /srishti-host /usr/local/bin/srishti-host
COPY --from=web /src/apps/web/dist /usr/share/srishti/web
COPY --from=web /src/site /usr/share/srishti/site
WORKDIR /var/lib/srishti
ENV SRISHTI_BIND=0.0.0.0:8080 \
    SRISHTI_WEB_DIR=/usr/share/srishti/web \
    SRISHTI_SITE_DIR=/usr/share/srishti/site
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/usr/local/bin/srishti-host"]
CMD ["run"]
