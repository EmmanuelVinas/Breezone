# Radio image (alpha)

The one image beside Breezone, published as `ghcr.io/emmanuelvinas/breezone-radio` (version in
`VERSION`, to raise with any change of the image). Each stack comes from a pinned version (build
arguments of the `Dockerfile`):

- **Matter**: [matterjs-server](https://github.com/matter-js/matterjs-server) (`matter-server`,
  Apache-2.0), the Matter controller, on its WebSocket port 5580.
- **Zigbee**: [Zigbee2MQTT](https://www.zigbee2mqtt.io) (GPL-3.0) with its web interface
  [windfront](https://github.com/Nerivec/zigbee2mqtt-windfront) (GPL-3.0), and
  [Mosquitto](https://mosquitto.org) (EPL-2.0) as its broker, private to the container
  (`127.0.0.1:1883`): Breezone talks to the web interface, never to this broker.
- **Z-Wave**: [zwave-bridge](https://github.com/pulzar-net/zwave-bridge) (MIT), on Breezone's own
  MQTT broker.
- **Thread routes**: `thread-routes` (in this folder, MIT).

Matter and Zigbee run on Node.js until Rust stacks are ready; Z-Wave and the Thread routes are
static Rust binaries in the same image.

One image, run as four services of `docker-compose.yml`, the first argument picking the stack:
`matter`, `zigbee`, `radio` (`zwave`, the default) and `thread`. Each service is a container of its
own, so that a failure stays its own, with its own network (Matter and Thread on the host's), rights
and memory limit. The image declares no volume: each service mounts only its own folders.

Before 0.4.0, Matter and Zigbee were in a separate image, `breezone-node`: its services now name
this one, their volumes are unchanged.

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

Before Zigbee2MQTT, Zigbee ran zigbee2mqtt-rs in this image. Its configuration follows
Zigbee2MQTT's: the `zigbee_data` volume moves to the `zigbee` service as it is, and Zigbee2MQTT
migrates the file at its first start. Not yet tried with a real coordinator.

## Z-Wave

`entrypoint.sh zwave` (the default) runs `zwave.sh`, which waits, using next to no memory, until it
has a configuration, then runs zwave-bridge; when it stops, it starts again after 10 s.

### Turning it on

From Breezone (Modules): add the MQTT module, "Z-Wave (alpha)", give the controller (`/dev/…` or
`tcp://host:port`). Breezone leaves a request in the folder it shares with the container
(`radio_setup` volume, `zwave/`), turns its broker on and tells zwave-bridge how to reach it.

Or by hand, in `.env`: `ZWAVE_SERIAL=<port>` with `ZWAVE_MQTT_HOST`, `ZWAVE_MQTT_PORT`,
`ZWAVE_MQTT_USER` and `ZWAVE_MQTT_PASSWORD`.

A USB stick is given to the `radio` service with `devices` in `docker-compose.yml`.

### The network's keys

The configuration is written once and holds the keys of the network: `config.toml` and `keys.json`
in the `zwave_data` volume. Removing them means pairing everything again. Breezone never sees them.

Not yet tried with a real controller: zwave-bridge's simulator only.

## Thread routes

`entrypoint.sh thread` runs `thread-routes`, as the `thread` service of `docker-compose.yml`, on the
host's network with `NET_ADMIN` and `NET_RAW`. Thread border routers announce the prefix of their
Thread network in their router advertisements (route information option, RFC 4191); some kernels
never take it (no `CONFIG_IPV6_ROUTE_INFO`, or `accept_ra_rt_info_max_plen` at 0). It listens to them
(link-local sources, hop limit 255, unique local prefixes only), sends a router solicitation at
start, and keeps each route with its lifetime, at metric 1100 beside the kernel's own. Of several
routers offering a prefix, the one in use is kept while it announces it. It writes `thread/routes` in
the shared folder, one line per route (`prefix/len router interface seconds-left`, `-` for ever), and
`thread/ready` while it runs; on its way out it removes its routes. `THREAD_INTERFACES` limits the
interfaces (default: the physical ones).
