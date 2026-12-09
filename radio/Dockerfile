# syntax=docker/dockerfile:1
# The radio container beside Breezone, each stack built from a pinned commit:
# - zigbee2mqtt-rs (https://github.com/founek2/zigbee2mqtt-rs, MIT). The web interface and settings
#   schema it fetches are Zigbee2MQTT's (GPL-3.0).
# - zwave-bridge (https://github.com/pulzar-net/zwave-bridge, MIT), tag v0.2.2.
# - thread-routes (this folder): routes to Thread networks, run as a service of its own.
# The entrypoint waits for their configurations: until then nothing but a shell runs.
ARG Z2MRS_COMMIT=36124a94a82895afee612aff2a54b9f3ecef559b
ARG ZWAVE_BRIDGE_COMMIT=45d2513fa1252813358ead947c0837f6e70f4895

FROM rust:1.96-alpine AS zigbee
ARG Z2MRS_COMMIT
RUN apk add --no-cache bash curl git musl-dev tar
WORKDIR /src
RUN git init -q . \
    && git fetch -q --depth 1 https://github.com/founek2/zigbee2mqtt-rs "$Z2MRS_COMMIT" \
    && git checkout -q FETCH_HEAD
ENV CARGO_PROFILE_RELEASE_LTO=true \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_STRIP=true
RUN cargo build --release --locked && ./scripts/fetch-assets.sh

FROM rust:1.96-alpine AS zwave
ARG ZWAVE_BRIDGE_COMMIT
RUN apk add --no-cache git musl-dev
WORKDIR /src
RUN git init -q . \
    && git fetch -q --depth 1 https://github.com/pulzar-net/zwave-bridge "$ZWAVE_BRIDGE_COMMIT" \
    && git checkout -q FETCH_HEAD
ENV CARGO_PROFILE_RELEASE_LTO=true \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_STRIP=true
RUN cargo build --release --locked -p zwave-bridge

FROM rust:1.96-alpine AS thread
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY thread-routes/Cargo.toml thread-routes/Cargo.lock ./
COPY thread-routes/src ./src
RUN cargo build --release --locked

FROM alpine:3
RUN apk add --no-cache tzdata
WORKDIR /app
COPY --from=zigbee /src/target/release/zigbee2mqtt-rs /app/zigbee2mqtt-rs
COPY --from=zigbee /src/assets /app/assets
COPY --from=zigbee /src/LICENSE /app/licenses/zigbee2mqtt-rs
COPY --from=zwave /src/target/release/zwave-bridge /app/zwave-bridge
COPY --from=zwave /src/LICENSE /app/licenses/zwave-bridge
COPY --from=thread /src/target/release/thread-routes /app/thread-routes
COPY --chmod=755 entrypoint.sh zigbee.sh zwave.sh /app/
VOLUME /app/data /app/zwave
EXPOSE 8080
ENTRYPOINT ["/app/entrypoint.sh"]
