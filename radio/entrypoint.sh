#!/bin/sh
# The radio container: Zigbee (zigbee2mqtt-rs) and Z-Wave (zwave-bridge), each waiting for its
# configuration, using next to no memory until then. Each runs on its own: when one stops, it starts
# again after a while, and the other goes on.
set -u

run() {
    child=
    trap 'if [ -n "$child" ]; then kill -TERM "$child" 2>/dev/null; wait "$child"; fi; exit 0' TERM INT
    while :; do
        "$@" &
        child=$!
        wait "$child"
        echo "radio: $1 stopped ($?), starting again in 10 s" >&2
        child=
        sleep 10 &
        wait $!
    done
}

run /app/zigbee.sh &
zigbee=$!
run /app/zwave.sh &
zwave=$!
trap 'kill -TERM "$zigbee" "$zwave" 2>/dev/null; wait' TERM INT
wait
