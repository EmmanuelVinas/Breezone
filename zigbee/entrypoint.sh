#!/bin/sh
# Starts zigbee2mqtt-rs once it has a configuration: the one already in the data folder, or one
# written from ZIGBEE_COORDINATOR (the address of a network coordinator). A configuration already
# there is never rewritten: it holds the key of the Zigbee network.
set -eu
data=${ZIGBEE_DATA:-/app/data}
config=$data/configuration.yaml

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

if [ ! -f "$config" ]; then
    echo "Zigbee: waiting for $config (or set ZIGBEE_COORDINATOR)."
    trap 'exit 0' TERM INT
    while [ ! -f "$config" ]; do
        sleep 5 &
        wait $!
    done
fi

exec /app/zigbee2mqtt-rs --data "$data" --external-devices "$data/external"
