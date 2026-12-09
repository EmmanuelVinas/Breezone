#!/bin/sh
# Zigbee in the radio container: starts zigbee2mqtt-rs once it has a configuration, the one already
# in its data folder, or one written from Breezone's request or ZIGBEE_COORDINATOR (the address of
# a network coordinator). A configuration already there is never rewritten: it holds the key of
# the Zigbee network.
set -eu
data=${ZIGBEE_DATA:-/app/data}
config=$data/configuration.yaml
# Shared with Breezone, which leaves there which coordinator to use (settings › Zigbee).
setup=${ZIGBEE_SETUP:-/app/setup/zigbee}
mkdir -p "$data" "$setup"
chown 10001 "$setup" 2>/dev/null || true
touch "$setup/ready"
rm -f "$setup/configured"
if [ ! -f "$config" ] && [ -z "${ZIGBEE_COORDINATOR:-}" ]; then
    echo "Zigbee: waiting for a coordinator (from Breezone or ZIGBEE_COORDINATOR) or for $config."
    trap 'exit 0' TERM INT
    while [ ! -f "$config" ] && [ ! -f "$setup/request" ]; do
        sleep 2 &
        wait $!
    done
    if [ ! -f "$config" ]; then
        # Read line by line, never run: the values are checked below.
        while IFS='=' read -r key value; do
            case $key in
                COORDINATOR) ZIGBEE_COORDINATOR=$value ;;
                CHANNEL) ZIGBEE_CHANNEL=$value ;;
                TOKEN) ZIGBEE_TOKEN=$value ;;
            esac
        done < "$setup/request"
    fi
fi

if [ ! -f "$config" ] && [ -n "${ZIGBEE_COORDINATOR:-}" ]; then
    coordinator=$ZIGBEE_COORDINATOR
    case $coordinator in *:*) ;; *) coordinator=$coordinator:6638 ;; esac
    token=${ZIGBEE_TOKEN:-$(head -c 18 /dev/urandom | base64 | tr '+/' '-_')}
    for value in "$coordinator" "$token" "${ZIGBEE_ADAPTER:-zstack}" "${ZIGBEE_CHANNEL:-11}"; do
        case $value in *[!A-Za-z0-9._:=-]*)
            echo "Zigbee: forbidden character in a setting: $value" >&2
            exit 1 ;;
        esac
    done
    umask 077
    # No MQTT broker is needed: Breezone talks to the web interface.
    cat > "$config" <<YAML
mqtt:
  base_topic: zigbee2mqtt
  server: mqtt://127.0.0.1:1883
serial:
  port: tcp://$coordinator
  adapter: ${ZIGBEE_ADAPTER:-zstack}
frontend:
  port: 8080
  auth_token: '$token'
advanced:
  pan_id: GENERATE
  ext_pan_id: GENERATE
  network_key: GENERATE
  channel: ${ZIGBEE_CHANNEL:-11}
YAML
    echo "Zigbee: configuration written. Token of the web interface (to give Breezone): $token"
fi

touch "$setup/configured"

# The coordinator's address as configured, for Breezone to show (none for a USB stick).
current() {
    sed -n 's|^  port: tcp://\([A-Za-z0-9.:-]*\)$|\1|p' "$config" | head -n 1
}

# A new address left by Breezone (settings › Zigbee): only the port line changes, the network and
# its key stay as they are.
move() {
    [ -f "$setup/move" ] || return 0
    to=$(sed -n 's/^COORDINATOR=//p' "$setup/move" | head -n 1)
    rm -f "$setup/move"
    case $to in *:*) ;; *) to=$to:6638 ;; esac
    case $to in
        :* | *[!A-Za-z0-9.:-]*) echo "Zigbee: refused coordinator address: $to" >&2; return 0 ;;
    esac
    if [ -z "$(current)" ]; then
        echo "Zigbee: the coordinator is not on the network, its address is left as it is." >&2
        return 0
    fi
    umask 077
    sed "s|^  port: tcp://.*\$|  port: tcp://$to|" "$config" > "$config.new" && mv "$config.new" "$config"
    echo "Zigbee: coordinator now at $to."
}

child=
trap 'if [ -n "$child" ]; then kill -TERM "$child" 2>/dev/null; wait "$child"; fi; exit 0' TERM INT
while :; do
    move
    now=$(current)
    printf 'COORDINATOR=%s\n' "$now" > "$setup/coordinator.new" && mv "$setup/coordinator.new" "$setup/coordinator"
    /app/zigbee2mqtt-rs --data "$data" --external-devices "$data/external" &
    child=$!
    # zigbee2mqtt-rs waits for its coordinator without end: a new address is watched for meanwhile.
    while kill -0 "$child" 2>/dev/null && [ ! -f "$setup/move" ]; do
        sleep 2 &
        wait $!
    done
    if [ ! -f "$setup/move" ]; then
        wait "$child"
        exit $?
    fi
    kill -TERM "$child" 2>/dev/null
    wait "$child" || true
    child=
done
