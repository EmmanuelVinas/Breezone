#!/bin/sh
# The radio container: Z-Wave (zwave-bridge), waiting for its configuration, using next to no memory
# until then. When it stops, it starts again after a while.
set -u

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
