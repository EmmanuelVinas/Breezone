# syntax=docker/dockerfile:1
# The one image beside Breezone, each stack from a pinned version, run as four services of
# docker-compose.yml (the first argument picks one, see entrypoint.sh):
# - matter: matterjs-server (matter-server, Apache-2.0), the Matter controller.
# - zigbee: Zigbee2MQTT (GPL-3.0) with its web interface windfront, and Mosquitto (EPL-2.0) as its
#   broker, private to the container.
# - zwave: zwave-bridge (https://github.com/pulzar-net/zwave-bridge, MIT), tag v0.2.2, on Breezone's
#   MQTT broker.
# - thread: thread-routes (this folder), routes to the Thread networks of the home.
# Matter and Zigbee run on Node.js until Rust stacks are ready; the Rust ones are static binaries.
# Each service waits for its configuration: until then nothing but a shell runs.
ARG ZWAVE_BRIDGE_COMMIT=45d2513fa1252813358ead947c0837f6e70f4895
ARG MATTER_SERVER_VERSION=1.6.1
ARG ZIGBEE2MQTT_VERSION=2.14.4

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

FROM node:24-alpine AS node
ARG MATTER_SERVER_VERSION
ARG ZIGBEE2MQTT_VERSION
# For the native parts that have no prebuilt binary for this platform (the serial port).
RUN apk add --no-cache python3 make g++ linux-headers
WORKDIR /app/matter
RUN npm install --omit=dev --no-audit --no-fund "matter-server@$MATTER_SERVER_VERSION"
WORKDIR /app/zigbee
RUN npm install --omit=dev --no-audit --no-fund "zigbee2mqtt@$ZIGBEE2MQTT_VERSION"

FROM node:24-alpine
RUN apk add --no-cache tzdata mosquitto
WORKDIR /app
COPY --from=node /app/matter /app/matter
COPY --from=node /app/zigbee /app/zigbee
COPY --from=zwave /src/target/release/zwave-bridge /app/zwave-bridge
COPY --from=zwave /src/LICENSE /app/licenses/zwave-bridge
COPY --from=thread /src/target/release/thread-routes /app/thread-routes
COPY mosquitto.conf /app/mosquitto.conf
COPY --chmod=755 entrypoint.sh zigbee.sh zwave.sh /app/
ENV NODE_ENV=production
# No VOLUME here: each service mounts only its own (docker-compose.yml), without anonymous volumes
# for the others' folders.
EXPOSE 8080
ENTRYPOINT ["/app/entrypoint.sh"]
