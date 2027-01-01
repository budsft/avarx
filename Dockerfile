# syntax=docker/dockerfile:1

FROM oven/bun:1.5.0-slim@sha256:87bb0c95059d336a4f0eeb75385e4035a6027e7323ac0d91587c2fa83e44123d AS web
WORKDIR /src/web
COPY web/package.json web/bun.lock ./
RUN bun install --frozen-lockfile
COPY web ./
RUN bun run build

FROM rust:1.101-slim-trixie@sha256:80ef3a39857119e38e07dec5b547e64e0834a0454a94786fd3b4addf82d18f97 AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY migrations ./migrations
COPY skills ./skills
COPY src ./src
# The web app becomes part of the binary.
COPY --from=web /src/web/dist ./web/dist
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    cargo build --release --locked --bin avarx && cp target/release/avarx /avarx
RUN mkdir /data

# No shell and no package manager; only the C library and CA certificates.
FROM gcr.io/distroless/cc-debian13@sha256:d3060f1f46d2e4b2e11b5dfc1244df4402ec9f3e3cc2ecca5eae6bd1ee76890a
COPY --from=server /avarx /usr/local/bin/avarx
# A new named volume takes over this folder's owner.
COPY --from=server --chown=1000:1000 /data /data
ENV AVARX_BIND=0.0.0.0:8900 AVARX_DATA_DIR=/data
USER 1000:1000
WORKDIR /data
EXPOSE 8900
HEALTHCHECK --interval=30s --timeout=6s --start-period=20s CMD ["/usr/local/bin/avarx", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/avarx"]
