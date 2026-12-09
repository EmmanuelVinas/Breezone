#!/bin/sh
# Z-Wave in the radio container: starts zwave-bridge once it has a configuration, the one already in
# its data folder, or one written from Breezone's request (the controller's port and Breezone's MQTT
# broker) or ZWAVE_SERIAL and ZWAVE_MQTT_*. The network keys stay in the data folder: Breezone
# never sees them.
set -eu
data=${ZWAVE_DATA:-/app/zwave}
config=$data/config.toml
setup=${ZWAVE_SETUP:-/app/setup/zwave}
mkdir -p "$data" "$setup"
chown 10001 "$setup" 2>/dev/null || true
touch "$setup/ready"
rm -f "$setup/configured"
if [ ! -f "$config" ] && [ -z "${ZWAVE_SERIAL:-}" ]; then
    echo "Z-Wave: waiting for a controller (from Breezone or ZWAVE_SERIAL) or for $config."
    trap 'exit 0' TERM INT
    while [ ! -f "$config" ] && [ ! -f "$setup/request" ]; do
        sleep 2 &
        wait $!
    done
    if [ ! -f "$config" ]; then
        # Read line by line, never run: the values are checked below.
        while IFS='=' read -r key value; do
            case $key in
                SERIAL) ZWAVE_SERIAL=$value ;;
                MQTT_HOST) ZWAVE_MQTT_HOST=$value ;;
                MQTT_PORT) ZWAVE_MQTT_PORT=$value ;;
                MQTT_USER) ZWAVE_MQTT_USER=$value ;;
                MQTT_PASSWORD) ZWAVE_MQTT_PASSWORD=$value ;;
            esac
        done < "$setup/request"
    fi
fi

if [ ! -f "$config" ] && [ -n "${ZWAVE_SERIAL:-}" ]; then
    case $ZWAVE_SERIAL in
        /dev/*|tcp://*) ;;
        *) echo "Z-Wave: the controller is /dev/… or tcp://host:port, not $ZWAVE_SERIAL" >&2; exit 1 ;;
    esac
    for value in "$ZWAVE_SERIAL" "${ZWAVE_MQTT_HOST:-breezone}" "${ZWAVE_MQTT_PORT:-1883}" "${ZWAVE_MQTT_USER:-}" "${ZWAVE_MQTT_PASSWORD:-}"; do
        case $value in *[!A-Za-z0-9._:/-]*)
            echo "Z-Wave: forbidden character in a setting: $value" >&2
            exit 1 ;;
        esac
    done
    umask 077
    printf '%s' "${ZWAVE_MQTT_PASSWORD:-}" > "$data/mqtt-password"
    {
        echo "[serial]"
        echo "port = \"$ZWAVE_SERIAL\""
        echo
        echo "[store]"
        echo "dir = \"$data\""
        echo
        echo "[mqtt]"
        echo "host = \"${ZWAVE_MQTT_HOST:-breezone}\""
        echo "port = ${ZWAVE_MQTT_PORT:-1883}"
        echo "client_id = \"zwave-bridge\""
        echo "base_topic = \"zwave\""
        if [ -n "${ZWAVE_MQTT_USER:-}" ]; then
            echo "username = \"$ZWAVE_MQTT_USER\""
            echo "password_file = \"$data/mqtt-password\""
        fi
        echo
        echo "[homeassistant]"
        echo "enabled = true"
        echo "discovery_prefix = \"homeassistant\""
    } > "$config"
    # The password is in its own file now.
    rm -f "$setup/request"
    echo "Z-Wave: configuration written for $ZWAVE_SERIAL."
fi

touch "$setup/configured"

exec /app/zwave-bridge --config "$config"
