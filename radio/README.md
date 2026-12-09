# Radio container (alpha)

The radios beside Breezone, published as `ghcr.io/emmanuelvinas/breezone-radio` (version in
`VERSION`, to raise with any change of the image). Each stack is built from a pinned commit:

- **Zigbee**: [zigbee2mqtt-rs](https://github.com/founek2/zigbee2mqtt-rs) (MIT). Its web interface
  is Zigbee2MQTT's ([windfront](https://github.com/Nerivec/zigbee2mqtt-windfront), GPL-3.0).
- **Z-Wave**: [zwave-bridge](https://github.com/pulzar-net/zwave-bridge) (MIT), on Breezone's own
  MQTT broker.

`entrypoint.sh` runs `zigbee.sh` and `zwave.sh` side by side. Each waits, using next to no memory,
until it has a configuration, then runs its stack; when one stops, it starts again after 10 s and
the other goes on.

## Turning them on

From Breezone (Modules), which leaves a request in the folder it shares with the container
(`radio_setup` volume: `zigbee/` and `zwave/`):

- Zigbee: add the Zigbee2MQTT module, "Turn Zigbee on", pick the coordinator.
- Z-Wave: add the MQTT module, "Z-Wave (alpha)", give the controller (`/dev/…` or
  `tcp://host:port`). Breezone turns its broker on and tells zwave-bridge how to reach it.

Or by hand, in `.env`: `ZIGBEE_COORDINATOR=<address>` (port 6638 unless given; the token of the web
interface is then in `docker logs breezone-radio`), `ZWAVE_SERIAL=<port>` with `ZWAVE_MQTT_HOST`,
`ZWAVE_MQTT_PORT`, `ZWAVE_MQTT_USER` and `ZWAVE_MQTT_PASSWORD`.

A USB stick is given to the `radio` service with `devices` in `docker-compose.yml`.

## Moving the Zigbee coordinator

When a network coordinator changes address, Breezone (the module's page) leaves `zigbee/move`
(`COORDINATOR=host[:port]`) in the shared folder. `zigbee.sh` watches for it, stops zigbee2mqtt-rs,
rewrites the `port: tcp://…` line of `configuration.yaml` alone and starts it again: the network and
its key are kept. It also leaves `zigbee/coordinator`, the address in use (empty for a USB stick,
which has nothing to move).

## Thread routes

`thread-routes` (in this folder, MIT) is not run by the entrypoint: the `thread` service of
`docker-compose.yml` starts it from the same image, on the host's network with `NET_ADMIN` and
`NET_RAW`. Thread border routers announce the prefix of their Thread network in their router
advertisements (route information option, RFC 4191); some kernels never take it (no
`CONFIG_IPV6_ROUTE_INFO`, or `accept_ra_rt_info_max_plen` at 0). It listens to them (link-local
sources, hop limit 255, unique local prefixes only), sends a router solicitation at start, and keeps
each route with its lifetime, at metric 1100 beside the kernel's own. Of several routers offering a
prefix, the one in use is kept while it announces it. It writes `thread/routes` in the shared folder,
one line per route (`prefix/len router interface seconds-left`, `-` for ever), and `thread/ready`
while it runs; on its way out it removes its routes. `THREAD_INTERFACES` limits the interfaces
(default: the physical ones).

## The networks' keys

Each configuration is written once and holds the key of its network: `configuration.yaml` in the
`zigbee_data` volume, `config.toml` and `keys.json` in the `zwave_data` volume. Removing them means
pairing everything again. Breezone never sees them.

Not yet tried with a real coordinator or controller: Zigbee without a coordinator, Z-Wave with
zwave-bridge's simulator only.
