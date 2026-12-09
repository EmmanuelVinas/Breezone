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

exec /app/zigbee2mqtt-rs --data "$data" --external-devices "$data/external"
