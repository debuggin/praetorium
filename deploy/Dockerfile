# syntax=docker/dockerfile:1
FROM node:24-trixie-slim@sha256:fc3d17e5f2086c620cceb5410af6a7b1e44e6e3079865fbd991101784c896fe6 AS node
FROM rust:1-trixie@sha256:df62ac7989cb1de3fe91497ed50fdb5148534baafcb75bdabef0a5f7b965f7a2 AS test
COPY --from=node /usr/local/ /usr/local/
RUN nice -n 5 apt-get update && nice -n 5 apt-get install -y --no-install-recommends chromium fonts-liberation \
 && mkdir -p /opt/google/chrome && ln -s /usr/bin/chromium /opt/google/chrome/chrome
WORKDIR /src/ui
COPY ui/package*.json ./
RUN --mount=type=cache,id=praetorium-npm,target=/root/.npm nice -n 5 npm ci
ENV RAYON_NUM_THREADS=4 CARGO_BUILD_JOBS=4 RUST_TEST_THREADS=4
COPY ui/ .
RUN nice -n 5 npm run check && nice -n 5 node --test --test-concurrency=4 src/lib/*.test.ts && nice -n 5 npm run build
WORKDIR /src
RUN nice -n 5 rustup toolchain install 1.101.0 --profile minimal --no-self-update && rustup default 1.101.0
COPY Cargo.* build.rs ./
COPY src/ src/
COPY examples/ examples/
COPY tests/ tests/
# A test holds the documentation against the program.
COPY README.md LICENSE NOTICE ./
COPY docs/ docs/
COPY deploy/ deploy/
RUN bash tests/docker.sh
COPY before/ before/
# Keep test databases out of the cache. A new container can reuse the same pid and hence the same test folder.
# Clean Praetorium itself each time so Cargo never takes an executable from a newer commit in the cache.
RUN --mount=type=cache,id=praetorium-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=praetorium-target,target=/src/target,sharing=locked \
    --mount=type=tmpfs,target=/src/target/tmp \
    nice -n 5 cargo clean --locked -p praetorium && nice -n 5 timeout 10m cargo test --locked \
 && PRAETORIUM_CONTAINER=linux nice -n 5 cargo test --locked --test setups -- --include-ignored --skip holds_a_file_open \
 && nice -n 5 cargo build --locked --bin praetorium --example harbour \
 && git init -q && git --work-tree=before add -f ui && export PRAETORIUM_BEFORE=$(git write-tree) \
 && cd ui && RAYON_NUM_THREADS=1 nice -n 5 timeout 15m node --test --test-concurrency=4 --test-reporter=tap tests/*.test.ts

FROM test AS build
RUN --mount=type=cache,id=praetorium-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=praetorium-target,target=/src/target,sharing=locked \
    nice -n 5 cargo clean --locked --release -p praetorium && nice -n 5 cargo build --release --locked \
 && cp target/release/praetorium /praetorium

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
RUN install -d /records && install -d -m 1777 /data /apps
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=build /praetorium /usr/local/bin/
ENV HOME=/records PRAETORIUM_DATA=/data/praetorium PRAETORIUM_CONTAINER=linux
USER 1000:1000
WORKDIR /data
STOPSIGNAL SIGINT
HEALTHCHECK --interval=5s --start-period=30s CMD ["praetorium", "docker-health"]
ENTRYPOINT ["/usr/local/bin/praetorium"]
ARG PRAETORIUM_COMMIT
LABEL org.opencontainers.image.title="praetorium" org.opencontainers.image.revision="${PRAETORIUM_COMMIT}"
