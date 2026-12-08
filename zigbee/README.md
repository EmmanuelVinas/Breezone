# Zigbee (alpha)

[zigbee2mqtt-rs](https://github.com/founek2/zigbee2mqtt-rs), built from a pinned commit, beside
Breezone, published as `ghcr.io/emmanuelvinas/breezone-zigbee` (version in `VERSION`, to raise with
any change of the image). Its web interface is Zigbee2MQTT's
([windfront](https://github.com/Nerivec/zigbee2mqtt-windfront), GPL-3.0). Tried without a coordinator only: nothing here has been run against a real radio yet.

1. In `.env`: `ZIGBEE_COORDINATOR=192.168.1.40` (port 6638 unless given: check it in the
   coordinator's own interface). For a SMLIGHT SLZB-MR1, use its Zigbee radio.
2. Breezone is built from this branch too (its Zigbee2MQTT module is not published):
   `docker compose -f docker-compose.yml -f docker-compose.build.yml up -d --build`
3. `docker logs breezone-zigbee` gives the token of the web interface (`http://<server>:8088`).
4. In Breezone, add the Zigbee2MQTT module with the address `zigbee:8080` (`localhost:8088` if
   Breezone uses `network_mode: host`) and that token.

The log repeats MQTT connection errors: there is no broker, and none is needed.
The configuration is written once; to change it, edit `configuration.yaml` in the `zigbee_data`
volume. That file holds the key of the Zigbee network: removing it means pairing everything again.
