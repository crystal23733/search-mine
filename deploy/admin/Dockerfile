# syntax=docker/dockerfile:1
# Operator images only. Dockerfile.dockerignore next to this file limits the build context.
FROM node:lts-trixie-slim AS web-build
WORKDIR /work
COPY . .
RUN npm install --global corepack && corepack yarn install --immutable
RUN corepack yarn tokens:check && corepack yarn workspace @liar/admin-web build

FROM rust:slim-trixie AS server-build
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates pkg-config libssl-dev cmake && rm -rf /var/lib/apt/lists/*
ENV CARGO_BUILD_JOBS=2
WORKDIR /work
COPY . .
# Its own caches: Cargo's lock is not visible to the game's build, so a shared registry breaks
# when both run at once.
RUN --mount=type=cache,id=liar-admin-registry,target=/usr/local/cargo/registry --mount=type=cache,id=liar-admin-target,target=/work/target \
    cargo build --release --locked -p liar-admin-server --bins && \
    mkdir /binaries && cp target/release/liar-admin-server target/release/bootstrap_owner /binaries/

FROM debian:trixie-slim AS admin-server
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* && \
    useradd --uid 10001 --no-create-home --shell /usr/sbin/nologin liar
COPY --from=server-build /binaries/ /app/bin/
ENV LIAR_ADMIN_BIND=0.0.0.0:3100
USER 10001:10001
STOPSIGNAL SIGTERM
HEALTHCHECK --interval=15s --timeout=3s --start-period=30s --retries=3 CMD ["curl", "--fail", "--silent", "--max-time", "2", "http://127.0.0.1:3100/health/live"]
ENTRYPOINT []
CMD ["/app/bin/liar-admin-server"]

FROM nginx/nginx-unprivileged:stable-alpine AS admin-web
COPY --from=web-build /work/apps/admin-web/dist/ /usr/share/nginx/html/
COPY deploy/admin/admin-nginx.conf /etc/nginx/nginx.conf
USER 101:101
STOPSIGNAL SIGQUIT
HEALTHCHECK --interval=15s --timeout=3s --retries=3 CMD ["wget", "-q", "-O", "/dev/null", "http://127.0.0.1:8080/"]
ENTRYPOINT ["nginx", "-c", "/etc/nginx/nginx.conf", "-g", "daemon off;"]
CMD []
