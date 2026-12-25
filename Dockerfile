# syntax=docker/dockerfile:1

FROM oven/bun:1.4.5-slim@sha256:b780593f3e10918cbdaec3d5a08d52224b9198069a65eb47812085c2ec007643 AS web
WORKDIR /src/web
COPY web/package.json web/bun.lock ./
RUN bun install --frozen-lockfile
COPY web ./
RUN bun run build

FROM rust:1.100-slim-trixie@sha256:ad7ede69a91f2774ba938f9beeb7971568f056854f269b7be7b27cfb4d72062e AS server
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
