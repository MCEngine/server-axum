# syntax=docker/dockerfile:1

# The MCEngine central server: one binary on a small Debian.

# ---------------------------------------------------------------------------
# Build.
# ---------------------------------------------------------------------------
FROM rust:1.100.1-slim-trixie AS build
WORKDIR /src

# The dependencies alone first, so an edit to the source does not build them again. The
# stand-in sources are older than the real ones, or cargo would keep them.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && touch src/lib.rs \
 && cargo build --release --locked \
 && rm -r src

COPY src ./src
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

# ---------------------------------------------------------------------------
# Runtime.
# ---------------------------------------------------------------------------
FROM debian:trixie-slim AS runtime
WORKDIR /app

# Every writable default points into the volume below: /app belongs to root, and the server
# runs as another user. DATABASE_URL is here for that reason, since its default outside a
# container is the relative `file:./dev.sqlite`. tests/server/repository.rs checks this.
ENV NODE_ENV=production \
    PORT=3000 \
    STORAGE_DIR=/data/storage \
    DATABASE_URL=file:/data/app.sqlite

# The certificates are for the HTTPS requests the server sends. Uid 1000 is the user of the
# earlier Node image, so an existing volume stays writable.
RUN apt-get update \
 && apt-get install --yes --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 1000 --user-group --no-create-home --shell /usr/sbin/nologin server \
 && mkdir -p "${STORAGE_DIR}" && chown -R server:server /data

COPY --from=build /src/target/release/server-axum /usr/local/bin/server-axum

USER server
EXPOSE 3000

# Declared, so a volume nobody mounted is an obvious anonymous one and not data that is
# gone with the container.
VOLUME ["/data"]

# Readiness and not liveness: Docker restarts nothing here, it only publishes the status
# that `depends_on` and load balancers wait for. The binary asks itself, so the image needs
# no curl.
HEALTHCHECK --interval=30s --timeout=6s --start-period=20s --retries=3 \
  CMD ["server-axum", "healthcheck"]

# The binary is PID 1 and gets SIGTERM itself. It applies migrations when it starts.
CMD ["server-axum"]
