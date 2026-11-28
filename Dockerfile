FROM --platform=$BUILDPLATFORM rust:1-slim-bookworm AS builder

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates libssl-dev pkg-config make perl && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /usr/src/tado-exporter

COPY Cargo.toml Cargo.lock ./

FROM builder AS builder-amd64
ENV TARGET=x86_64-unknown-linux-gnu

FROM builder AS builder-arm64
ENV TARGET=aarch64-unknown-linux-gnu
RUN if [ "$(uname -m)" != "aarch64" ]; then \
      apt-get update && apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu && rm -rf /var/lib/apt/lists/*; \
    fi
ENV CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
    CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc

FROM builder AS builder-armv7
ENV TARGET=armv7-unknown-linux-gnueabihf
RUN apt-get update && \
    apt-get install -y --no-install-recommends libc6-dev-armhf-cross gcc-arm-linux-gnueabihf && \
    rm -rf /var/lib/apt/lists/*
ENV CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc \
    CC_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-gcc \
    CXX_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-g++

FROM builder-$TARGETARCH$TARGETVARIANT AS final-builder
RUN rustup target add ${TARGET}

# Cache compiled dependencies before copying application source
RUN mkdir -p src && echo "fn main() {}" > src/main.rs && \
    cargo build --target ${TARGET} --release --target-dir /build && \
    rm -rf src

COPY src/ ./src
RUN touch src/main.rs && \
    cargo build --target ${TARGET} --release --target-dir /build && \
    cp /build/${TARGET}/release/tado-exporter /tado-exporter && \
    rm -rf /build

FROM --platform=$TARGETPLATFORM debian:bookworm-slim
LABEL name="tado-exporter"

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates && \
    rm -rf /var/lib/apt/lists/*

COPY --from=final-builder /tado-exporter /usr/bin/tado-exporter

EXPOSE 9898
CMD ["tado-exporter"]
