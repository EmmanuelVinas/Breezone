# syntax=docker/dockerfile:1
# The Node.js stacks beside Breezone, until the Rust ones are ready, each from a pinned version:
# - matter-server (matterjs-server, Apache-2.0): the Matter controller, as in its own image.
# - Zigbee2MQTT (GPL-3.0) with its web interface windfront, and Mosquitto (EPL-2.0) as its broker,
#   private to the container.
# One image, run as two services: `matter` and `zigbee` (the first argument).
ARG MATTER_SERVER_VERSION=1.6.1
ARG ZIGBEE2MQTT_VERSION=2.14.4

FROM node:24-alpine AS build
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
COPY --from=build /app/matter /app/matter
COPY --from=build /app/zigbee /app/zigbee
COPY mosquitto.conf /app/mosquitto.conf
COPY --chmod=755 entrypoint.sh zigbee.sh /app/
ENV NODE_ENV=production
VOLUME /app/data /data
EXPOSE 8080
ENTRYPOINT ["/app/entrypoint.sh"]
