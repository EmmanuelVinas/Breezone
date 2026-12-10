# Radio container (alpha)

The radios beside Breezone, published as `ghcr.io/emmanuelvinas/breezone-radio` (version in
`VERSION`, to raise with any change of the image). Each stack is built from a pinned commit:

- **Z-Wave**: [zwave-bridge](https://github.com/pulzar-net/zwave-bridge) (MIT), on Breezone's own
  MQTT broker.

Zigbee runs in the Node.js image for now (Zigbee2MQTT, see [node/README.md](../node/README.md)),
until a Rust stack is ready.

`entrypoint.sh` runs `zwave.sh`, which waits, using next to no memory, until it has a configuration,
then runs zwave-bridge; when it stops, it starts again after 10 s.

## Turning it on

From Breezone (Modules): add the MQTT module, "Z-Wave (alpha)", give the controller (`/dev/…` or
`tcp://host:port`). Breezone leaves a request in the folder it shares with the container
(`radio_setup` volume, `zwave/`), turns its broker on and tells zwave-bridge how to reach it.

Or by hand, in `.env`: `ZWAVE_SERIAL=<port>` with `ZWAVE_MQTT_HOST`, `ZWAVE_MQTT_PORT`,
`ZWAVE_MQTT_USER` and `ZWAVE_MQTT_PASSWORD`.

A USB stick is given to the `radio` service with `devices` in `docker-compose.yml`.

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

## The network's keys

The configuration is written once and holds the keys of the network: `config.toml` and `keys.json`
in the `zwave_data` volume. Removing them means pairing everything again. Breezone never sees them.

Not yet tried with a real controller: zwave-bridge's simulator only.
