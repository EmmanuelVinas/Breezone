#!/bin/sh
# Zigbee in the Node.js container: starts Zigbee2MQTT once it has a configuration, the one already
# in its data folder, or one written from Breezone's request or ZIGBEE_COORDINATOR (the address of
# a network coordinator). A configuration already there is never rewritten, but for the coordinator's
# address: it holds the key of the Zigbee network. Zigbee2MQTT writes the generated keys into it.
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
    # Breezone talks to the web interface; the broker is the container's own.
    cat > "$config" <<YAML
mqtt:
  base_topic: zigbee2mqtt
  server: mqtt://127.0.0.1:1883
serial:
  port: tcp://$coordinator
  adapter: ${ZIGBEE_ADAPTER:-zstack}
frontend:
  enabled: true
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
    # Zigbee2MQTT may quote the value when it writes the file again.
    sed -n "s|^  port: ['\"]\{0,1\}tcp://\([A-Za-z0-9.:-]*\)['\"]\{0,1\}\$|\1|p" "$config" | head -n 1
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
    sed "s|^  port: ['\"]\{0,1\}tcp://.*\$|  port: tcp://$to|" "$config" > "$config.new" && mv "$config.new" "$config"
    echo "Zigbee: coordinator now at $to."
}

# Settings the container owns, over those of the configuration (which may come from zigbee2mqtt-rs,
# the stack of the radio container before): its own broker, the web interface Breezone talks to.
export ZIGBEE2MQTT_DATA="$data"
export ZIGBEE2MQTT_CONFIG_MQTT_SERVER=mqtt://127.0.0.1:1883
export ZIGBEE2MQTT_CONFIG_FRONTEND_ENABLED=true
export ZIGBEE2MQTT_CONFIG_FRONTEND_PORT=8080
export ZIGBEE2MQTT_CONFIG_FRONTEND_PACKAGE=zigbee2mqtt-windfront

mosquitto -c /app/mosquitto.conf &
broker=$!

child=
trap 'if [ -n "$child" ]; then kill -TERM "$child" 2>/dev/null; wait "$child"; fi; kill -TERM "$broker" 2>/dev/null; exit 0' TERM INT
while :; do
    move
    now=$(current)
    printf 'COORDINATOR=%s\n' "$now" > "$setup/coordinator.new" && mv "$setup/coordinator.new" "$setup/coordinator"
    (cd /app/zigbee/node_modules/zigbee2mqtt && exec node index.js) &
    child=$!
    # A new address is watched for while Zigbee2MQTT runs.
    while kill -0 "$child" 2>/dev/null && [ ! -f "$setup/move" ]; do
        sleep 2 &
        wait $!
    done
    if [ -f "$setup/move" ]; then
        kill -TERM "$child" 2>/dev/null
        wait "$child" || true
        child=
        continue
    fi
    # Zigbee2MQTT stops when it cannot reach its coordinator: it starts again after a while, with a
    # new address if Breezone left one meanwhile.
    wait "$child" || echo "Zigbee: Zigbee2MQTT stopped ($?), starting again in 10 s" >&2
    child=
    sleep 10 &
    wait $!
done
