# Node.js container

The Node.js stacks beside Breezone, until the Rust ones are ready, published as
`ghcr.io/emmanuelvinas/breezone-node` (version in `VERSION`, to raise with any change of the image).
Each is installed from a pinned version (build arguments of the `Dockerfile`):

- **Matter**: [matterjs-server](https://github.com/matter-js/matterjs-server) (`matter-server`,
  Apache-2.0), the Matter controller, on its WebSocket port 5580.
- **Zigbee**: [Zigbee2MQTT](https://www.zigbee2mqtt.io) (GPL-3.0) with its web interface
  [windfront](https://github.com/Nerivec/zigbee2mqtt-windfront) (GPL-3.0), and
  [Mosquitto](https://mosquitto.org) (EPL-2.0) as its broker, private to the container
  (`127.0.0.1:1883`): Breezone talks to the web interface, never to this broker.

One image, run as two services of `docker-compose.yml`: `matter` (`command: ["matter"]`) and
`zigbee` (`command: ["zigbee"]`), so that a failure of one stays its own.

## Matter

`entrypoint.sh matter` runs matterjs-server with its storage in `/data` (`STORAGE_PATH`), the
`matter_data` volume. Its other settings are matterjs-server's own environment variables.

## Zigbee

`zigbee.sh` waits, using next to no memory, until it has a configuration, then runs Zigbee2MQTT;
when it stops (an unreachable coordinator, for instance), it starts again after 10 s.

### Turning it on

From Breezone (Modules): add the Zigbee2MQTT module, "Turn Zigbee on", pick the coordinator.
Breezone leaves a request in the folder it shares with the container (`radio_setup` volume,
`zigbee/`); `zigbee.sh` writes the configuration once, with a token for the web interface, and
leaves `zigbee/configured`.

Or by hand, in `.env`: `ZIGBEE_COORDINATOR=<address>` (port 6638 unless given, `/dev/…` for a USB
stick); the token of the web interface is then in `docker logs breezone-zigbee`. `ZIGBEE_CHANNEL`
sets the channel of a new network.

A USB stick is given to the `zigbee` service with `devices` in `docker-compose.yml`.

### Moving the coordinator

When a network coordinator changes address, Breezone (the module's page) leaves `zigbee/move`
(`COORDINATOR=host[:port]`) in the shared folder. `zigbee.sh` watches for it, stops Zigbee2MQTT,
rewrites the `port: tcp://…` line of `configuration.yaml` alone and starts it again: the network and
its key are kept. It also leaves `zigbee/coordinator`, the address in use (empty for a USB stick,
which has nothing to move).

### The network's keys

`configuration.yaml`, in the `zigbee_data` volume, is written once; Zigbee2MQTT generates the keys
of the network at its first start and writes them back there. Removing it means pairing everything
again. Breezone never sees them.

### Coming from zigbee2mqtt-rs

Before this image, Zigbee ran zigbee2mqtt-rs in the radio container. Its configuration follows
Zigbee2MQTT's: the `zigbee_data` volume moves to the `zigbee` service as it is, and Zigbee2MQTT
migrates the file at its first start. Not yet tried with a real coordinator.
