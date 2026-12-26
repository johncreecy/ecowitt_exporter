# syntax=docker/dockerfile:1
# Everything (checks, binaries, image) builds in containers, so Docker is the only tool needed.
#   docker build --target test .                       fmt, clippy, tests and the dependency check
#   docker build --target binaries --output out .      binary for this machine's platform
#   docker build -t ecowitt_exporter .                 runtime image

# Rust and distroless are pinned by tag and digest; Dependabot (.github/dependabot.yml) bumps both.
# runs on the build machine's own architecture and cross-compiles, so no emulation is needed
FROM --platform=$BUILDPLATFORM rust:1.99-bookworm@sha256:e6f2cff35d0f309acf8433b4f05878ed77092602c5065cc81801177da0bb3a9c AS toolchain
# mingw links the Windows binary; rust-lld, which comes with Rust, links the static Linux ones
RUN apt-get update -qq \
    && apt-get install -y -qq gcc-mingw-w64-x86-64 \
    && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl \
      armv7-unknown-linux-musleabihf x86_64-pc-windows-gnu \
    && rustup component add rustfmt clippy
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
    CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld
WORKDIR /src

# checks the dependencies; built apart from the source so it is cached
FROM toolchain AS cargo-deny
RUN cargo install --locked cargo-deny@0.22.3

FROM toolchain AS base
COPY . .

# sharing=locked: the image's platforms build in parallel, and cargo can't share a registry being filled
FROM base AS test
COPY --from=cargo-deny /usr/local/cargo/bin/cargo-deny /usr/local/cargo/bin/
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=ecowitt-target,target=/cache/target \
    export CARGO_TARGET_DIR=/cache/target \
    && cargo fmt --check \
    && cargo clippy --locked --all-targets -- -D warnings \
    && cargo test --locked \
    && cargo deny --locked check

FROM base AS build
ARG TARGETOS
ARG TARGETARCH
ARG TARGETVARIANT
ARG VERSION=dev
ARG COMMIT=unknown
# shown by --version
ENV ECOWITT_EXPORTER_VERSION="${VERSION} (${COMMIT})"
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=ecowitt-target,target=/cache/target \
    ext=""; \
    case "${TARGETOS}/${TARGETARCH}${TARGETVARIANT}" in \
      linux/amd64)   triple=x86_64-unknown-linux-musl ;; \
      linux/arm64*)  triple=aarch64-unknown-linux-musl ;; \
      linux/armv7)   triple=armv7-unknown-linux-musleabihf ;; \
      windows/amd64) triple=x86_64-pc-windows-gnu; ext=.exe ;; \
      *) echo "no build for ${TARGETOS}/${TARGETARCH}${TARGETVARIANT}" >&2; exit 2 ;; \
    esac \
    && export CARGO_TARGET_DIR=/cache/target \
    && cargo build --locked --release --target "$triple" \
    && mkdir -p /out \
    && cp "/cache/target/$triple/release/ecowitt_exporter$ext" /out/ecowitt_exporter

# only the binary, for --output
FROM scratch AS binaries
COPY --from=build /out/ /

FROM gcr.io/distroless/static:nonroot@sha256:8ce6dd87e9823c5b48dcfb2c8604714ccb351ce59607327bcc4957448da279b5
COPY --from=build /out/ecowitt_exporter /ecowitt_exporter
EXPOSE 9877
# As PID 1 it would ignore SIGTERM and stop only after a timeout; it has no state to save.
STOPSIGNAL SIGKILL
ENTRYPOINT ["/ecowitt_exporter"]
