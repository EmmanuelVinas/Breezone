# Breezone

**The most common devices of your home in one simple app: air conditioning, lights, shutters,
energy, solar panels, EV charging and ventilation. Local first, for one home or several, on the web
and on your phone.**

![CI](https://github.com/EmmanuelVinas/breezone/actions/workflows/ci.yml/badge.svg)
![License: PolyForm Noncommercial](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-blue)
![Image](https://img.shields.io/badge/image-ghcr.io%2Femmanuelvinas%2Fbreezone-2496ED?logo=docker&logoColor=white)

🌐 [breezone.cloud](https://breezone.cloud) · 🇫🇷 [Lire en français](README.fr.md)

## Why Breezone

Breezone is home automation for people who do not want to *do* home automation. You add a device,
its pages are ready: no YAML, no templates, no dashboard to build, no broker to install.

- **Simple.** Breezone finds your devices on the network; you add one with a button, a code or an
  address. Each kind of device gets its own page (climate, lights, shutters, energy…), the same on
  the web and on the phone.
- **The common devices, not every device.** Breezone supports the integrations found in most homes
  (France and Europe first), and says no to niche or complicated ones. It will never have as many
  integrations as Home Assistant: that is not the goal.
- **Local first.** Devices are driven on your home network, through their local API. A cloud account
  is only used when it stays simple and occasional (importing your Airzone account, for instance),
  never to drive what can be driven locally.
- **Several sites.** Your home, your parents', a holiday home: each site runs its own small Breezone
  server, and they can be linked **without a VPN** (single-use invitation, signed requests, read-only
  or control, revocable). The web UI and the app show all of them.
- **Small.** A server under 60 MB, a few MB of RAM: it runs on a NAS or a Raspberry Pi.

Breezone started in 2025, when features of the Airzone app that used to be free became part of a
paid subscription ([Next.ink, in French](https://next.ink/265416/airzone-withings-quand-des-fonctions-connectees-gratuites-deviennent-payantes/))
while the Airzone WebServer has a documented local API. It now covers much more than air
conditioning.

## Supported devices

| Kind | Brands and models | How |
| --- | --- | --- |
| Air conditioning and heating | **Airzone** (WebServer) | Local API of the WebServer; Airzone account optional (import, schedules) |
| Lights | **Philips Hue** (bridge): lights, rooms and scenes of the Hue app; **WLED** LED strips: color, white, segments, effects, palettes, presets | Local API of the bridge, added with its button; WLED's local JSON API |
| Shutters, blinds, roof windows | **Legrand** Home + Control (with Netatmo), **VELUX** App Control (KIG 300), and other **HomeKit** accessories | HomeKit, locally, paired with the accessory's code; presses of remotes shown |
| Shutters, awnings, gates, garage doors, lights, plugs | **Somfy** TaHoma, TaHoma Switch and Connexoon (io devices), **Rexel** Energeasy Connect | Local API of the box (developer mode); the local token made once from the Somfy account, or typed for Energeasy Connect |
| Plugs, relays, energy meters | **Shelly** of every generation: Plus, Pro, Gen3, Gen4 (Pro 3EM, Pro EM, relays, plugs…) and first generation (1, 1PM, 2.5 as relays or roller, Plug S, EM, 3EM, Dimmer, RGBW2, Duo, Bulb) | Local API (RPC, or HTTP for the first generation), no Shelly Cloud; not yet the battery models of the first generation |
| Plugs, IR and RF remotes | **Broadlink**: SP plugs (with their power when they measure it), MP1 power strips, RM mini 3, RM pro and RM4 remotes (IR codes learned in Breezone, RF too on the pro models, or imported; temperature and humidity), A1 sensors | Local, encrypted UDP, no Broadlink account |
| Solar panels | **Hoymiles** micro-inverters (Wi-Fi DTU, encrypted firmware included) | Local API of the DTU: production per inverter and per panel |
| Solar panels and batteries | **Enphase** IQ Gateway (Envoy): production, each micro-inverter, grid, consumption, IQ Batteries and their backup reserve | Local API of the gateway; from firmware 7, with the token the Enlighten account gives once (or a pasted token) |
| Inverters, meters, batteries | **Modbus SunSpec** (SolarEdge, Fronius, SMA, Huawei, Kostal, Victron…): production, panel inputs, meter, battery charge and power, adjustable reserve | Modbus TCP on the local network, no account |
| EV charging | **V2C Trydan** | Local API of the charger: start, stop, current, dynamic mode, lock |
| Speakers | **Sonos** (S1 and S2): playback, volume, favourites and groups of the whole Sonos household | Local API of the speakers, no Sonos account |
| TVs | **LG webOS** (2014 and later) and **Samsung** Tizen (2016 and later): power on (Wake-on-LAN) and off, volume, inputs, apps and remote | Local API of the TV, accepted once on its screen; no LG or Samsung account |
| TV boxes | **Apple TV** (HD and 4K, tvOS 15 and later): wake and sleep, keys of the remote, volume (TV or receiver over HDMI-CEC), apps to open | Companion link of the Apple TV (as the iPhone's remote), paired once with the 4-digit code it shows; no Apple account; found by the network search |
| TVs and players with **Android TV / Google TV** (TCL, Sony, Philips, Hisense, Xiaomi, Chromecast with Google TV, Nvidia Shield…) | Power, volume, mute, common apps and remote | Remote service of the TV (as the Google TV app), paired once with the code it shows; no Google account |
| Household appliances | **LG ThinQ**: air conditioners, purifiers, fans and dehumidifiers driven; cycle and time left of washers, dryers, dishwashers, ovens and robots; refrigerator temperatures and doors | LG's ThinQ Connect cloud API, with a personal access token of the ThinQ account |
| Household appliances | **Home Connect** (Bosch, Siemens, Neff, Gaggenau, Constructa): state and time left, door, on and off, oven temperature, programs started and stopped, end of program for automations | Official Home Connect API, with an application of your own, followed live by its stream of events |
| Lights, plugs, ceiling fans | **WiZ** (and Philips Smart Wi-Fi): bulbs in white and colour with their scenes, plugs with their power, ceiling fans | Local UDP API of the device, no WiZ account |
| Energy meters | **HomeWizard**: P1 meter (power per phase, import and export, gas and water of the smart meter), kWh meters, Energy Socket, water meter | Local API of the meter, switched on in the HomeWizard Energy app |
| Plugs, thermostats, blinds, bulbs | **FRITZ!Box** Smart Home: FRITZ!DECT plugs with their power and consumption, radiator thermostats, HAN-FUN blinds, FRITZ!DECT 500 bulbs, door and window contacts, temperature and humidity sensors | Local interface of the box, with a user that has the Smart Home right; found by the network search |
| UPS | **NUT** (Network UPS Tools): battery charge, runtime, output load and power of each UPS a NUT server watches, power cuts and a battery to replace; beeper, battery test and switchable outlets with a user of the server | NUT server of the local network (port 3493), found by the network search |
| Weather | **OpenWeather** (OpenWeatherMap): the forecast now, today, tomorrow and for the next hours, as the main source or a backup of Open-Meteo and Met.no | OpenWeather online service, with a free API key (One Call 3.0 when the key has it, the free APIs otherwise) |
| Grid electricity | **Electricity Maps**: carbon intensity of the grid's electricity now, its low-carbon and renewable shares, in the zone of the home (to start appliances when the grid is clean) | Electricity Maps online service, with a personal API key (free) |
| AV receivers | **Denon** and **Marantz** (main zone): power, volume, mute and input | Local API of the receiver, no account |
| TVs and players | **Roku** players and **Roku TV** (TCL, Hisense, Sharp…): power (TVs), channels, inputs and remote | Roku's local control protocol (ECP), no account |
| Lights | **Yeelight** bulbs, strips and ceiling lights (with their ambient light): white and colour | Local API of the light (« LAN Control »), no account |
| Solar panels | **Fronius** inverters (Datamanager, GEN24, Tauro): production per inverter, grid and battery | Local Solar API of the inverter |
| Lights, switches | **LIFX** bulbs, strips and switches: on, brightness, white, colour, relays | Local protocol, no LIFX account |
| Lights | **Twinkly** strings, curtains and panels: on, brightness, colour, saved effects | Local API of the lights, no account |
| Lights | **Nanoleaf** panels (Shapes, Canvas, Elements, Lines, Light Panels): on, brightness, white, colour, saved effects | Local API of the controller, paired with its power button |
| EV charging | **Tesla Wall Connector** gen 3: power per phase, energy, state of the charge, session (read only) | Local API of the Wall Connector |
| AV receivers | **Yamaha MusicCast** receivers, amplifiers, sound bars and speakers: power, volume, input, what plays, zone by zone | Yamaha Extended Control local API |
| Air conditioning and heating | **Daikin** with a BRP069 Wi-Fi adapter: on, mode, setpoint, fan | Local API of the adapter, no account |
| Lights, plugs | **Magic Home** (LEDENET, Zengge…): LED strip controllers, bulbs in white and colour with their effects, plugs | Local TCP API of the device, no account |
| Plugs and switches | **Belkin WeMo**: plugs, light switches and dimmers, Insight plug with its power and energy | Local UPnP API of the device, no account |
| Ceiling fans, shades, fireplaces | **Bond Bridge**: the ceiling fans (speed, direction, light), shades and fireplaces it drives by radio or infrared | Local API of the Bridge, paired after plugging it back in |
| Air conditioning and heating | **Gree** and the brands with its Wi-Fi module (Cooper & Hunter, Sinclair, Tosot…): on, mode, setpoint, fan, room temperature | Local encrypted UDP API of the unit, no account |
| Plugs, lights, shutters, garage doors | **Meross** Wi-Fi plugs (with their power), power strips, switches, bulbs, roller shutters and garage door openers | Local HTTP API of the device, with the key the Meross account gives once |
| Zigbee, Thread and Z-Wave adapters | **SMLIGHT SLZB** (06, 07, MR, Ultima): temperature of each radio, its role, a Zigbee or Thread stack connected, Ethernet or Wi-Fi, firmware; restart, LEDs | Local API of the adapter, no account |
| Speakers | **Denon HEOS** speakers, amplifiers and sound bars, Denon and Marantz receivers with HEOS: play and pause, volume, what plays, HEOS favourites, playing together | HEOS protocol on the local network, no account |
| Lights | **Govee** Wi-Fi strips, bulbs and lamps with « LAN Control »: on, brightness, white, colour | Govee's local API (UDP), no account |
| Heating, weather stations, cameras | **Netatmo**: thermostat and valves (by room: setpoint, off, back to the schedule, demand, battery), weather station and its outdoor, wind and rain modules, Home Coach, indoor and outdoor cameras and the doorbell (picture, motion and what was seen, the outdoor camera's floodlight), door tags, smoke and CO alarms; Legrand's pilot-wire radiators by room (comfort, eco, frost guard, off, schedule); the rooms of the Netatmo app | Netatmo's cloud, with one's own free app on dev.netatmo.com (client id, secret and refresh token) |
| Weather stations | **Ecowitt** gateways and consoles (GW1100, GW2000, GW3000…): temperature, humidity, pressure, wind, rain, sun, UV, and their room, soil, air quality, leak and lightning sensors | Local API of the gateway, no account |
| Plugs, lights, fans, purifiers, curtains | **Xiaomi** (Mi Home) Wi-Fi devices of the MIoT generation: plugs with their power, lights in white and colour, fans and air purifiers with their speed and modes, curtains, and their temperature, humidity, CO₂ and PM2.5 | Local miIO protocol, with the token the Xiaomi account gives once |
| Plugs, curtains, sensors, lights, locks | **SwitchBot**: plugs with their power, Bots, curtains and roller shades, Meters (temperature, humidity, CO₂), contact, motion and leak sensors, bulbs and strips, locks | Official SwitchBot cloud API, with the token and secret key of the app |
| Robot vacuums | **Roborock** (Roborock app: S5 to S8, Q5 to Q8, Qrevo, Saros): state, battery, suction power, start, pause, back to the dock, locate | Local protocol of the robot, with the key the Roborock account gives once |
| Robot vacuums | **Ecovacs** (Ecovacs Home app: Deebot T, X, N, OZMO…): state, battery, suction power, start, pause, back to the dock, locate | Cloud, with the account of the Ecovacs Home app |
| Cameras, doorbells, sensors | **UniFi Protect**: picture, motion and what was seen, doorbell rings, floodlight detectors, UP Sense sensors (doors, motion, temperature, leaks) | Integration API of the console on the local network, with an API key |
| Lights | **Elgato** Key Light, Ring Light and Light Strip: on, brightness, white, colour | Local API of the light, no account |
| Plugs, switches, lights, sensors | **Tuya** and **Smart Life** (and the many brands sold with their app): plugs with their power, lights, shades, thermostats, fans, sensors | Tuya's cloud for the list and the keys; each device heard on the local network driven directly (protocols 3.3 to 3.5) |
| Relays, plugs, switches | **Sonoff** and the other eWeLink devices: relays and switches by channel with their power (POW, DualR3, S40…), D1 dimmer, DW2 door sensor, TH temperature and humidity | eWeLink account (a free application of dev.ewelink.cc) for the list and the keys; each device heard on the local network driven directly |
| Ventilation | **Renson Healthbox 3.0** | Local API: air flow per room, boost, profiles; humidity, CO₂ and VOC per room with Renson's API key |

**More are coming**, chosen for how common, how local and how simple to add they are: Matter, IKEA
DIRIGERA, TP-Link Tapo / Kasa, Somfy TaHoma, Linky, OCPP chargers,
EZVIZ cameras, garden watering… A common device is missing? Open an issue.

> Breezone is an independent project, **not affiliated with, endorsed by or supported by** any of the
> manufacturers above. Their names and trademarks (Airzone, Philips Hue, Legrand, Netatmo, VELUX,
> Shelly, Hoymiles, V2C, Renson, Sonos, HomeKit…) belong to their owners and are used only to describe
> compatibility.

## Features

- **A page per kind of device**: climate (zones, setpoint, mode, fan speed, sleep, groups), lights
  (brightness, white, colours, Hue scenes), openings: shutters, blinds, curtains, awnings, gates and garage doors (open, close, position, a button per sort, gates kept out of « open all »), plugs and remotes (what is plugged in, a timer,
  a safety stop, plugs never switched off by scenes, favourites), energy (the home now,
  the day, use by use), solar (each panel), charging, ventilation.
- **Rooms**: the same rooms for every module; those of the Hue and Renson apps can be taken as they
  are.
- **Schedules**: the schedules of the Airzone app, created and edited from Breezone, run by Airzone.
- **Routines**: scenes started on demand, run by your server (each step can wait, e.g. "switch the
  living room off now, the bedrooms in 2 hours"), and timers ("in 2 hours, switch everything off").
- **History** of every device and a real-time **activity feed**, with the server's errors explained.
- **Several sites without VPN**: see [Linking two sites](docs/federation.md) (in French).
- **Users and devices**: administrators and users; each user only sees the installations given to
  them, read-only or with control; sessions revocable per device.
- **Backup and moving**: export and import of the configuration (without secrets or history).

## Screenshots

### Web UI

<picture>

  <source media="(prefers-color-scheme: light)" srcset="docs/images/web/overview-light.webp">

  <img alt="Breezone overview: each room with its air conditioning, lights, shutters, measures and sensors" src="docs/images/web/overview.webp">

</picture>


| | |
| --- | --- |
| ![Air conditioning: the Airzone zones](docs/images/web/climate.webp) | ![Energy: production, consumption and grid](docs/images/web/energy.webp) |
| **Air conditioning**: each zone, its setpoint and its curve | **Energy**: solar production, consumption, grid, by day or by year |
| ![Lights: brightness, white and colours](docs/images/web/lights.webp) | ![Shutters](docs/images/web/shutters.webp) |
| **Lights** (Hue, Tasmota, ESPHome…): brightness, white, colours and scenes | **Shutters**: position, open and close by room |
| ![Ventilation: flow and humidity of each room](docs/images/web/ventilation.webp) | ![Vehicle charging](docs/images/web/charging.webp) |
| **Ventilation**: flow, humidity and CO₂ of each room, boosts | **Charging**: the charger, its session and the solar surplus |
| ![Zone: setpoint, mode and history](docs/images/web/zone.webp) | ![Routines: timers and scenes](docs/images/web/routines.webp) |
| **Zone**: setpoint, mode, fan speed, sleep and history | **Routines**: timers and scenes |
| ![Modules: an ESPHome module](docs/images/web/modules.webp) | ![Installations: Airzone account and access](docs/images/web/settings-installations.webp) |
| **Modules**: Shelly, Hue, ESPHome, Tasmota, TP-Link, Reolink… found on the network | **Installations**: on this network or through another site |


### Mobile app


| Home | Energy | A zone | Lights |
| :---: | :---: | :---: | :---: |
| <img src="docs/images/mobile/en/1-home.jpg" width="200" alt="The home at a glance"> | <img src="docs/images/mobile/en/2-energy.jpg" width="200" alt="Live energy: solar, home, grid"> | <img src="docs/images/mobile/en/3-zone.jpg" width="200" alt="A zone: setpoint, on/off, mode"> | <img src="docs/images/mobile/en/4-lights.jpg" width="200" alt="The lights, room by room"> |


## Install (Docker)

```bash
docker run -d --name breezone --restart unless-stopped --network host \
  -v breezone_data:/data -e TZ=Europe/Paris ghcr.io/emmanuelvinas/breezone:latest
```

Then open `http://<your-server>:8427`: the first page creates the administrator account.

**Full guide: [docs/installation](docs/installation/README.md)**: Docker Compose, network, remote
access without VPN, behind a reverse proxy under a sub-path (`https://nas.local/breezone/`), updates,
backup, every setting, modules. Synology NAS, step by step (in French):
[docs/installation/synology.md](docs/installation/synology.md).

### Zigbee (alpha)

From a clone of the `alpha-gde` branch, with a network coordinator (such as a SMLIGHT SLZB):

1. Run `docker compose -f docker-compose.yml -f docker-compose.build.yml up -d --build`.
2. In Breezone, Modules › Add a module, choose Zigbee2MQTT: "Turn Zigbee on" lists the
   coordinators announced on the network, or asks for the address. The module is added once Zigbee
   has started.

Coordinators are only found by themselves when Breezone is on the host network
(`network_mode: host`, then with `BREEZONE_ZIGBEE_HOST=127.0.0.1:8088` in `.env`). If the
coordinator's address changes, give the new one in the module's page (« Zigbee coordinator » card):
the network and its devices are kept. You can also set
`ZIGBEE_COORDINATOR=<address>` in `.env`; the token is then given by `docker logs breezone-zigbee`.

Zigbee runs [Zigbee2MQTT](https://www.zigbee2mqtt.io) in the `zigbee` service, from the radio image
that also holds Z-Wave and the Matter server. Details in [radio/README.md](radio/README.md).

### Z-Wave (alpha)

Z-Wave runs in the radio container, through [zwave-bridge](https://github.com/pulzar-net/zwave-bridge) (Rust), and reaches Breezone through its own MQTT broker.

1. For a USB stick, give it to the `radio` service (`devices` in `docker-compose.yml`). A controller on the network (ser2net) needs nothing.
2. In Breezone, Modules › Add a module, choose MQTT: "Z-Wave (alpha)" asks for the controller (`/dev/…` or `tcp://address:port`), turns the broker on and adds the MQTT module.
3. Add the devices from the Z-Wave controller in the module's Network tab (plain inclusion, S2 PIN or SmartStart).

Only tried with zwave-bridge's simulator so far.

### Matter (alpha)

Breezone controls Matter devices through a separate [Matter server](https://github.com/matter-js/matterjs-server), which holds the Matter network and runs from the same image as Zigbee and Z-Wave (`breezone-radio`); the Matter module connects to it. It needs a Linux host with IPv6 on the local network, and about 300 MB of memory. No certification and no third-party account are needed.

1. Put `COMPOSE_PROFILES=matter` in `.env`.
2. Run `docker compose up -d`.
3. In Breezone, Modules › Add a module, choose Matter with the address `host.docker.internal` (filled in for you).
4. In the module's page, "Add a device" with its Matter code.

It reads and drives lights, plugs and switches, shutters, thermostats, sensors, fans and air purifiers (speed, modes, oscillation) and door locks. In the app, add the Matter server to a page as a device and touch it to see the network.

The Matter server has **no password**, so it only listens on Docker's internal network (`172.17.0.1`). If that network has another address on your host, or to open the server's own page from your browser, set `MATTER_LISTEN=<address>` in `.env`; `0.0.0.0` opens it to your whole network, never expose it to the Internet. For now it only adds devices already on the network, for instance shared from another app (no Bluetooth pairing), and Thread devices need a Thread border router.

**Thread devices** go through the border router already in the home (a smart speaker, a TV box, a coordinator in border router mode): add them to its app, then share them to Breezone with the code it gives. Some NAS kernels ignore the route to the Thread network that border routers announce, which leaves these devices out of reach; the `thread` service, started with the same profile, adds those routes itself (the Network tab of the Matter module and `docker logs breezone-thread` list them). It runs on the host's network with the `NET_ADMIN` and `NET_RAW` rights and uses a few MB. To listen on given interfaces only, set `THREAD_INTERFACES=eth0` in `.env`.

## Mobile app

An Android and iOS app (English, French, Spanish) to drive your homes from your phone: the same pages
as the web (climate, lights, shutters, energy, solar, charging, ventilation), routines and schedules,
live updates, several servers.

**Android: [Breezone on Google Play](https://play.google.com/store/apps/details?id=com.breezone.app). iOS:
[Breezone on the App Store](https://apps.apple.com/app/id6837482814).** You can also build it yourself from [`mobile/`](mobile).

Add your server's address (`http://192.168.1.10:8427` at home, or your tunnel's `https://` address)
and sign in; add one server per site. The device session is kept in the Android Keystore / iOS
Keychain: you sign in again only if it changes or if the device is revoked from the web UI. No server
yet? « Try the demo » on the first screen opens a simulated home.

## How it works

```
 Airzone WebServers  ─┐
 Hue, Shelly, Trydan  ├─(local APIs, LAN)── Breezone server ──(REST + WebSocket)── mobile app
 Hoymiles, Renson     │                      Rust · SQLite                         web UI (served by the server)
 HomeKit accessories ─┘                       ├─ other Breezone servers (federation, HTTPS)
                                              └─ Airzone Cloud (optional: import, schedules)
```


| Folder                               | Content                                                                                                                       |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| [`server/`](server)                  | Rust server (axum, sqlx/SQLite): API, Airzone polling, device drivers (Hue, HomeKit, Shelly, Hoymiles, Trydan, Renson), routines, timers, auth, federation, a fake Airzone for demos and tests |
| [`web/`](web)                        | Web UI: React 19, Vite, Tailwind 4, shadcn/ui                                                                                 |
| [`mobile/`](mobile)                  | Compose Multiplatform app (Android and iOS)                                                                                   |
| [`docs/installation/`](docs/installation/README.md) | Installation, settings, modules                         |
| [`modules/`](modules/README.md)      | Modules in WebAssembly, and how to write one             |
| [`docs/API.md`](docs/API.md)         | API reference (in French)                                                                                                     |


Airzone APIs used:

- **Local** (WebServer, port 3000): `POST /api/v1/hvac` to read, `PUT /api/v1/hvac` to write,
`POST /api/v1/webserver`. The mode can only be written on the master zone of a system; Breezone
handles it.
- **Airzone Cloud** (optional, with your account): import of the organisation (read-only) and the
schedules of the Airzone app (the local API has none).

Thanks to [`aioairzone`](https://github.com/Noltari/aioairzone) and
[`aioairzone-cloud`](https://github.com/Noltari/aioairzone-cloud) for documenting these APIs.

## Contributing

Bug reports, ideas and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). Try it
without hardware: `./scripts/run-local.sh --demo` starts a fake Airzone WebServer and a fake 
Cloud. Security issues: see [SECURITY.md](SECURITY.md).

## License

[PolyForm Noncommercial 1.0.0](LICENSE.md): you may use, study, modify and share Breezone for any
**noncommercial** purpose (personal use, home, associations, education…). Commercial use — selling it,
including it in a paid product or service — requires a separate agreement with the author.
This is a *source-available* license, not an OSI-approved open-source license.