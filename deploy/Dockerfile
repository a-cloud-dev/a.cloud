# syntax=docker/dockerfile:1.7

ARG RUST_VERSION=1.99
ARG NODE_VERSION=24
ARG PNPM_VERSION=10.6.3
ARG CARGO_CHEF_VERSION=0.1.78
ARG WASM_BINDGEN_VERSION=0.2.130
ARG PROFILE=release
ARG JOBS=4

FROM --platform=$BUILDPLATFORM rust:${RUST_VERSION}-bookworm@sha256:e6f2cff35d0f309acf8433b4f05878ed77092602c5065cc81801177da0bb3a9c AS glue
ARG WASM_BINDGEN_VERSION
ARG JOBS
ENV CARGO_BUILD_JOBS=${JOBS}
RUN rustup target add wasm32-unknown-unknown \
    && case "$(uname -m)" in \
        x86_64) arch=x86_64-linux; sum=2dc9c7813f5375db93d96ead4b78222fcc3e2677bbb832297af4797782a37489 ;; \
        aarch64) arch=aarch64-linux; sum=89c07ea56faf38d0fbecf36ca8ec0721756716185f265b568e133d427f299bf8 ;; \
        *) echo "no binaryen release for $(uname -m)" >&2; exit 1 ;; \
       esac \
    && curl --fail --silent --show-error --location --output /tmp/binaryen.tar.gz \
        "https://github.com/WebAssembly/binaryen/releases/download/version_133/binaryen-version_133-$arch.tar.gz" \
    && echo "$sum  /tmp/binaryen.tar.gz" | sha256sum --check \
    && tar --extract --gzip --file /tmp/binaryen.tar.gz --directory /opt \
    && ln -s /opt/binaryen-version_133/bin/wasm-opt /usr/local/bin/wasm-opt \
    && rm /tmp/binaryen.tar.gz
RUN --mount=type=cache,id=acloud-cargo-registry,target=/usr/local/cargo/registry \
    cargo install wasm-bindgen-cli --locked --version ${WASM_BINDGEN_VERSION}
WORKDIR /src
COPY Cargo.toml ./
COPY crates/sandbox crates/sandbox
COPY crates/editor crates/editor
RUN --mount=type=cache,id=acloud-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=acloud-cargo-git,target=/usr/local/cargo/git \
    --mount=type=cache,id=acloud-glue-target,target=/src/crates/editor/target \
    mkdir -p /out/glue \
    && for kind in document spreadsheet presentation pdf; do KIND=$kind sh crates/editor/wasm/build.sh /out/glue; done

FROM rust:${RUST_VERSION}-bookworm@sha256:e6f2cff35d0f309acf8433b4f05878ed77092602c5065cc81801177da0bb3a9c AS editor
ARG JOBS
ENV CARGO_BUILD_JOBS=${JOBS} \
    CARGO_PROFILE_RELEASE_LTO=thin \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
WORKDIR /src
COPY Cargo.toml ./
COPY crates/sandbox crates/sandbox
COPY crates/editor crates/editor
RUN --mount=type=cache,id=acloud-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=acloud-cargo-git,target=/usr/local/cargo/git \
    --mount=type=cache,id=acloud-editor-target,target=/src/crates/editor/target \
    cargo build --release --locked --manifest-path crates/editor/Cargo.toml --bin acloud-editor \
    && mkdir -p /out && cp crates/editor/target/release/acloud-editor /out/acloud-editor

FROM --platform=$BUILDPLATFORM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e AS fonts
RUN apt-get update \
    && apt-get install -y --no-install-recommends fonts-liberation fonts-crosextra-carlito \
    && mkdir -p /out/engine-fonts \
    && for f in crosextra/Carlito-Regular crosextra/Carlito-Bold crosextra/Carlito-Italic crosextra/Carlito-BoldItalic \
        liberation/LiberationSerif-Regular liberation/LiberationSerif-Bold liberation/LiberationSerif-Italic liberation/LiberationSerif-BoldItalic \
        liberation/LiberationSans-Regular liberation/LiberationSans-Bold liberation/LiberationSans-Italic liberation/LiberationSans-BoldItalic; do \
        cp /usr/share/fonts/truetype/$f.ttf /out/engine-fonts/; done

FROM --platform=$BUILDPLATFORM node:${NODE_VERSION}-bookworm-slim@sha256:115c0283a4266dd3efe6c0cd3841738842d8fd66fb8b4fd2eebbaee2ff7d27b8 AS web
ARG PNPM_VERSION
ENV PNPM_HOME=/pnpm
ENV PATH=${PNPM_HOME}:${PATH}
RUN corepack enable && corepack prepare pnpm@${PNPM_VERSION} --activate
WORKDIR /src/server
COPY server/package.json server/pnpm-lock.yaml ./
COPY server/vendor ./vendor
RUN --mount=type=cache,id=acloud-pnpm,target=/pnpm/store \
    pnpm install --frozen-lockfile
COPY server/ ./
COPY --from=glue /out/glue resources/js/generated/editor
COPY --from=fonts /out/engine-fonts public/engine-fonts
RUN pnpm run build

FROM rust:${RUST_VERSION}-bookworm@sha256:e6f2cff35d0f309acf8433b4f05878ed77092602c5065cc81801177da0bb3a9c AS chef
ARG CARGO_CHEF_VERSION
RUN --mount=type=cache,id=acloud-cargo-registry,target=/usr/local/cargo/registry \
    cargo install cargo-chef --locked --version ${CARGO_CHEF_VERSION}
WORKDIR /src

FROM chef AS planner
COPY Cargo.toml Cargo.lock clippy.toml ./
COPY crates crates
COPY server server
COPY xtask xtask
COPY vendor vendor
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
ARG PROFILE
ARG JOBS
ENV CARGO_BUILD_JOBS=${JOBS}
COPY --from=planner /src/recipe.json recipe.json
COPY crates/editor crates/editor
RUN --mount=type=cache,id=acloud-cargo-registry,target=/usr/local/cargo/registry \
    cargo chef cook --profile ${PROFILE} --locked --package acloud --package acloud-render --package acloud-office --package acloud-extract --recipe-path recipe.json
COPY Cargo.toml Cargo.lock clippy.toml ./
COPY crates crates
COPY server server
COPY xtask xtask
COPY vendor vendor
RUN --mount=type=cache,id=acloud-cargo-registry,target=/usr/local/cargo/registry \
    cargo build --profile ${PROFILE} --locked --package acloud --package acloud-render --package acloud-office --package acloud-extract

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e AS layout
RUN mkdir -p /layout/app/storage /layout/data \
    && chown -R 65532:65532 /layout/app/storage /layout/data

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f AS runtime
ARG VERSION=dev
ARG PROFILE
LABEL org.opencontainers.image.title="a.cloud" \
      org.opencontainers.image.description="A fast, self-hosted cloud that Nextcloud clients can sync with" \
      org.opencontainers.image.licenses="AGPL-3.0-or-later" \
      org.opencontainers.image.version="${VERSION}"
WORKDIR /app
COPY --from=builder /src/target/${PROFILE}/acloud /app/acloud
COPY --from=builder /src/target/${PROFILE}/acloud-render /app/acloud-render
COPY --from=builder /src/target/${PROFILE}/acloud-office /app/acloud-office
COPY --from=builder /src/target/${PROFILE}/acloud-extract /app/acloud-extract
COPY --from=editor /out/acloud-editor /app/acloud-editor
COPY --from=web /src/server/public /app/public
COPY server/resources/views /app/resources/views
COPY --from=layout --chown=65532:65532 /layout/app/storage /app/storage
COPY --from=layout --chown=65532:65532 /layout/data /data
ENV APP_BASE_PATH=/app \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8080 \
    DATA_DIR=/data \
    LOG_CHANNEL=stderr
USER 65532:65532
EXPOSE 8080
VOLUME ["/data"]
HEALTHCHECK --interval=15s --timeout=5s --start-period=30s --retries=3 \
    CMD ["/app/acloud", "healthcheck"]
ENTRYPOINT ["/app/acloud"]
