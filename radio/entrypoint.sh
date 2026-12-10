#!/bin/sh
# One image, four services (the first argument):
# - matter: matterjs-server;
# - zigbee: Zigbee2MQTT, waiting for its configuration;
# - zwave (the default, as the radio service before): zwave-bridge, waiting for its configuration,
#   started again after a while when it stops;
# - thread: thread-routes.
set -u
case "${1:-zwave}" in
    matter)
        export STORAGE_PATH="${STORAGE_PATH:-/data}"
        exec node --enable-source-maps /app/matter/node_modules/matter-server/dist/esm/MatterServer.js
        ;;
    zigbee)
        exec /app/zigbee.sh
        ;;
    thread)
        exec /app/thread-routes
        ;;
    zwave)
        child=
        trap 'if [ -n "$child" ]; then kill -TERM "$child" 2>/dev/null; wait "$child"; fi; exit 0' TERM INT
        while :; do
            /app/zwave.sh &
            child=$!
            wait "$child"
            echo "radio: /app/zwave.sh stopped ($?), starting again in 10 s" >&2
            child=
            sleep 10 &
            wait $!
        done
        ;;
    *)
        echo "usage: matter | zigbee | zwave | thread" >&2
        exit 2
        ;;
esac
