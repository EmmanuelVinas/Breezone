# syntax=docker/dockerfile:1
# zigbee2mqtt-rs (https://github.com/founek2/zigbee2mqtt-rs, MIT) built from a pinned commit, with
# an entrypoint that waits for its configuration: until then nothing but a shell runs.
# The web interface and settings schema it fetches are Zigbee2MQTT's (GPL-3.0).
ARG Z2MRS_COMMIT=36124a94a82895afee612aff2a54b9f3ecef559b

FROM rust:1.96-alpine AS build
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

FROM alpine:3
RUN apk add --no-cache tzdata
WORKDIR /app
COPY --from=build /src/target/release/zigbee2mqtt-rs /app/zigbee2mqtt-rs
COPY --from=build /src/assets /app/assets
COPY --from=build /src/LICENSE /app/LICENSE
COPY --chmod=755 entrypoint.sh /app/entrypoint.sh
VOLUME /app/data
EXPOSE 8080
ENTRYPOINT ["/app/entrypoint.sh"]
