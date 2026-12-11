# syntax=docker/dockerfile:1
# Breezone: one small image with the Rust server, the fake Airzone (demo) and the web UI.

# --- Web UI (React + Vite) -----------------------------------------------------------------
# Static files, identical for every platform: built once, natively.
FROM --platform=$BUILDPLATFORM node:24-alpine AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

# --- Modules that come with Breezone (WebAssembly, the same for every platform) ------------
# Built once, natively; packed by the server's `module-publish` below. They are trusted like the
# binary they come with (the image, or the signed archive of a release).
FROM --platform=$BUILDPLATFORM rust:1-alpine AS modules
RUN rustup target add wasm32-wasip2
WORKDIR /src
COPY server/contracts/wit server/contracts/wit
COPY modules/ modules/
# The modules shipped with Breezone (each replaces the driver compiled in with the same id).
ARG SHIPPED_MODULES="tasmota shelly trydan forecast_solar reolink hoymiles anker deye tplink tydom deltadore hue renson rte edf pvpc octopus nordpool entsoe weather linky netatmo ezviz anker_cloud esphome homekit airzone_local overkiz sonos ambiance generic_camera hoben zigbee2mqtt matter mqtt tuya sonoff webos samsungtv wled broadlink androidtv lg_thinq wiz homewizard denonavr roku yeelight fronius lifx twinkly nanoleaf tesla_wall_connector musiccast daikin magichome wemo bond gree elgato met electricity_maps fritzbox nut appletv openweathermap meross_cloud meross smlight heos govee ecowitt unifiprotect xiaomi_cloud xiaomi homeconnect switchbot roborock ecovacs enphase sunspec heatzy"
# The registry and the build folder are caches kept by BuildKit (locally; the CI starts afresh):
# only what changed is compiled again. The crates are downloaded by one build at a time (`locked`:
# the images of both architectures are built at once, and share the registry), then unpacked by
# each build in a folder of its own (`registry/src`: the modules and the server are compiled at
# the same time, and unpacking a crate twice at once fails).
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=cargo-git,target=/usr/local/cargo/git,sharing=locked \
    cd modules && cargo fetch --locked
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=cargo-src-modules,target=/usr/local/cargo/registry/src,sharing=locked \
    --mount=type=cache,id=cargo-git,target=/usr/local/cargo/git \
    --mount=type=cache,id=modules-target,target=/src/modules/target \
    cd modules \
 && cargo build --release --locked --target wasm32-wasip2 $(for m in $SHIPPED_MODULES; do printf -- '-p breezone-module-%s ' "$m"; done) \
 && for m in $SHIPPED_MODULES; do \
      mkdir -p "/out/$m" && cp "target/wasm32-wasip2/release/breezone_module_$m.wasm" "$m/manifest.json" "/out/$m/"; \
    done

# --- Server (Rust, static musl binary) -----------------------------------------------------
# cargo-chef: the dependencies are compiled in a layer of their own, kept (in the CI: in the
# registry, see the workflows) until Cargo.lock changes. The version of Breezone is masked in the
# recipe: a new version compiles only the server.
FROM rust:1-alpine AS chef
RUN apk add --no-cache musl-dev gcc make \
 && cargo install cargo-chef --locked --version 0.1.78
WORKDIR /src

FROM chef AS recipe
COPY server/ ./
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS server
COPY --from=recipe /src/recipe.json recipe.json
RUN cargo chef cook --release --locked --bins --recipe-path recipe.json
COPY server/ ./
# The reference of the API, embedded for the MCP server (`include_str!("../../../docs/API.md")`).
COPY docs/API.md /docs/API.md
# The binaries are copied out and the build folder removed in the same step: the layer keeps the
# binaries only, not the gigabytes of the build.
RUN cargo build --release --locked --bins \
 && mkdir -p /src/out \
 && cp target/release/breezone-server target/release/mock-airzone target/release/module-publish /src/out/ \
 && rm -rf target \
 && /src/out/module-publish host > /src/host.json
COPY --from=modules /out/ /src/modules-in/
RUN mkdir -p /src/modules-out \
 && for m in /src/modules-in/*/; do \
      /src/out/module-publish pack "$m/manifest.json" "$m"/*.wasm /src/modules-out; \
    done \
 && rm -f /src/modules-out/*.message

# --- Release files (self-update, issue #40) ------------------------------------------------
# The server and the web UI only, exported by the release workflow to make the signed archive
# that installations download (`--target release-files --output type=local`).
FROM scratch AS release-files
COPY --from=server /src/out/breezone-server /breezone-server
COPY --from=web /web/dist /web
# What this version hosts for modules: read before updating, to check the modules installed.
COPY --from=server /src/host.json /host.json
COPY --from=server /src/modules-out /modules

# --- Runtime -------------------------------------------------------------------------------
FROM alpine:3.24
ARG VERSION=dev
LABEL org.opencontainers.image.title="Breezone" \
      org.opencontainers.image.description="Local control of Airzone HVAC systems: server, web UI and API for the mobile app. Not affiliated with Airzone." \
      org.opencontainers.image.source="https://github.com/EmmanuelVinas/breezone" \
      org.opencontainers.image.url="https://github.com/EmmanuelVinas/breezone" \
      org.opencontainers.image.licenses="LicenseRef-PolyForm-Noncommercial-1.0.0" \
      org.opencontainers.image.version="${VERSION}"
RUN apk add --no-cache ca-certificates tzdata \
 && adduser -D -H -u 10001 breezone \
 && mkdir -p /data /app \
 && chown breezone:breezone /data
COPY --from=server /src/out/breezone-server /src/out/mock-airzone /usr/local/bin/
COPY --from=web /web/dist /app/web
COPY --from=server /src/modules-out /app/modules
# Breezone's licence; those of the software it includes are in the web UI (third-party-licenses.txt).
COPY LICENSE.md /app/LICENSE.md
ENV BREEZONE_DATA_DIR=/data \
    BREEZONE_WEB_DIR=/app/web \
    BREEZONE_PORT=8427 \
    RUST_LOG=info,tower_http=warn,sqlx=warn
USER breezone
VOLUME /data
EXPOSE 8427
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s CMD wget -qO- http://127.0.0.1:8427/health >/dev/null || exit 1
ENTRYPOINT ["breezone-server"]
