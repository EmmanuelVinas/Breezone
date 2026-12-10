#!/bin/sh
# One image, two services: `matter` (matterjs-server) and `zigbee` (Zigbee2MQTT, waiting for its
# configuration).
set -eu
case "${1:-}" in
    matter)
        export STORAGE_PATH="${STORAGE_PATH:-/data}"
        exec node --enable-source-maps /app/matter/node_modules/matter-server/dist/esm/MatterServer.js
        ;;
    zigbee)
        exec /app/zigbee.sh
        ;;
    *)
        echo "usage: matter | zigbee" >&2
        exit 2
        ;;
esac
