# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Electric heaters on the Thermal comfort page, on the web and in the app: a Heaters block with one
  card per room (temperature from the heaters or a sensor of the room, humidity, curve of the day)
  and its mode, all rooms at once, and a page for each room with its modes, each heater and its
  power, and its history.
- Matter fans and air purifiers: on and off, speed, their modes (low, medium, high, auto…),
  oscillation and direction when they have them; Matter door locks, locked and unlocked, and opened
  for those that can unlatch the door (Matter module 1.0.0-beta.2).
- Fans have their place on the Plugs and remotes page, with their own filter and block, on the web
  and in the app.
- The app shows the network of a Matter or Z-Wave controller added to a page: touching it opens each device under
  the one it goes through with the strength of the link, a new survey, adding a device by its code,
  testing the connection and removing one.
- Hoymiles DTUs on recent firmware, which encrypt their messages, are now read: the key the DTU
  gives is used to decrypt, with nothing to set (Hoymiles module 1.2.0).
- Enphase IQ Gateway (Envoy) on the local network: the production, each micro-inverter, the grid
  with its imported and exported energy and the consumption (with the clamps of a Metered
  gateway), the IQ Batteries (charge, power, capacity) or the older AC Batteries, and the backup
  reserve, which can be set. From firmware 7 the gateway wants a token: the Enlighten account gives
  it once and it is kept, asked again when refused; an account with two-factor authentication
  pastes a token instead.
- Modbus SunSpec: inverters, meters and batteries that speak SunSpec over Modbus TCP (SolarEdge,
  Fronius, SMA, Huawei, Kostal, Victron…): the production and the energy of the day, each panel
  input, the meter (on its own unit id when separate), the charge and power of the battery, and
  its reserve, which can be set.
- Netatmo through the account already used for Legrand: the thermostat and valves by room
  (setpoint for the home's usual time, off, back to the schedule, heating demand, battery), the
  weather station with its outdoor, wind and rain modules, the Home Coach, the indoor and outdoor
  cameras and the doorbell (picture now, motion and what was seen, the outdoor camera's floodlight),
  the door tags and the smoke and CO alarms; Legrand's pilot-wire radiators by room (comfort, eco,
  frost guard, off or back to the schedule); the rooms of the Netatmo app are offered (Netatmo
  module 1.2.0). Each family needs its rights ticked in the
  Token generator of one's Netatmo app.
- The Shutters page becomes Openings: each opening has its sort (shutter, blind, curtain, awning,
  pergola, roof window, door, gate, garage door), read from Somfy TaHoma and SwitchBot; « Open
  all » gives way to a pair of buttons per sort (« Open all the shutters », « … the blinds »), in
  a menu when several sorts are there, on the web and in the app. An opening can be set apart:
  left out of these buttons and of the groups of the automations, timers and agenda, still driven
  alone or by an automation that names it. Gates and garage doors are apart by default.

- Ecovacs Deebot robot vacuums through the account of the Ecovacs Home app (the password is kept
  only as the hash Ecovacs asks for; a new device confirmed once with the code Ecovacs e-mails):
  state, battery, suction power, error, area and time of the cleaning; start, pause, stop, back to
  the dock, locate, suction power. Mowers and the oldest robots are listed, not driven yet.
- Roborock robot vacuums on the local network, with the key the Roborock account gives once (its
  e-mail, then the code Roborock e-mails): state, battery, suction power, error, area and time of
  the last cleaning; start, pause, stop, back to the dock, locate, suction power. Found by their
  announces on the local network, in the 1.0 and L01 protocols. Robot vacuums are a new kind of
  device, shown for now on the Plugs and remotes page, in a section and a filter of their own.
- Somfy TaHoma, TaHoma Switch and Connexoon boxes through their local API, in developer mode: the
  local token is made once from the Somfy account and kept, made again if it is removed; their io
  shutters, awnings, gates, garage doors, curtains and pergolas join the lights and plugs already
  driven, also on Rexel Energeasy Connect boxes (Overkiz module 1.1.0).
- SwitchBot through its official API, with the token and secret key of the app: plugs with their
  power, Bots, curtains and roller shades, Meters with temperature, humidity and CO₂, contact,
  motion and leak sensors, bulbs and strips, and locks; each device read as often as the 10,000
  calls a day SwitchBot allows let it, the devices it does not drive listed with the account.
- Home Connect: Bosch, Siemens, Neff, Gaggenau and Constructa washing machines, dryers,
  dishwashers, ovens, hoods, fridges and coffee machines through the official API: state and time
  left, door, on and off, the oven's temperature, programs to start and stop, and the end of a
  program for automations; followed live by the stream of events, within the 1000 calls a day
  Home Connect allows. The account is an application of one's own on developer.home-connect.com,
  authorised once in the browser.
- Xiaomi (Mi Home) Wi-Fi devices on the local network: plugs with their power, lights in white and
  colour, fans and air purifiers with their speed, modes and oscillation, curtains, and their
  temperature, humidity, CO₂ and PM2.5, as each model describes itself; found by the network
  search. Their token, address and name come once from the Xiaomi account (Settings › Accounts and
  services, with the code Xiaomi sends by e-mail when it asks), whose password is not kept.
- UniFi Protect through the console on the local network, with an API key: the picture of each
  camera, motion and what was seen, doorbell rings as presses, floodlight detectors, and the doors
  and windows, motion, temperature, humidity, light and leaks of the UP Sense sensors.
- Ecowitt weather stations on the local network: outdoor and indoor temperature, humidity and
  pressure, wind, rain, sun and UV, and the room, soil, air quality, leak and lightning sensors of
  the gateway, in metric whatever units it uses; found by the network search.
- Govee Wi-Fi lights with « LAN Control » on the local network: on and off, brightness, white and
  colour, without Govee's cloud; added by their IP address.
- Denon HEOS speakers, amplifiers and sound bars, and the Denon and Marantz receivers with HEOS, on
  the local network: play and pause, volume, mute, what plays, the next and previous track, the
  HEOS favourites, playing together or alone; one device gives all the home's, found by the network
  search.
- SMLIGHT SLZB Zigbee, Thread and Z-Wave adapters on the local network: the temperature of each
  radio and of the processor, the role of each radio, whether Zigbee2MQTT or a Thread stack is
  connected, Ethernet or Wi-Fi; restart the adapter or a radio, turn its LEDs off or to night mode;
  found by the network search.
- Meross on the local network: plugs with their power, power strips outlet by outlet, switches,
  bulbs in white and colour, roller shutters and garage door openers, found by the network search.
  Their key and names come once from the Meross account (Settings › Accounts and services), whose
  password is not kept; the devices are then driven without the cloud, encrypted for the recent ones.
- Tuya and Smart Life devices on the local network: each one heard announcing itself is read and
  driven directly (protocols 3.3, 3.4 and 3.5), faster and still when the Internet is down; the
  others keep going through Tuya's cloud, which also gives the local keys.
- Sonoff and the other eWeLink devices: relays and switches by channel with their power, the D1
  dimmer, the DW2 door sensor, the temperature and humidity of the TH. Their keys come from the
  eWeLink account (through a free application of eWeLink's developer platform); each device heard on
  the local network is then read from its announces and driven directly, still when the Internet is
  down, the others through eWeLink's cloud.
- FRITZ!Box Smart Home, on the local network: FRITZ!DECT plugs with their power and consumption,
  radiator thermostats, blinds, bulbs, door and window contacts, temperature and humidity sensors;
  found by the network search.
- Weather from OpenWeather (OpenWeatherMap), worldwide, with a free API key: the main source or a
  backup of Open-Meteo and Met.no (Settings › Accounts and services); One Call 3.0 when the key has
  it, the free APIs otherwise.
- Apple TV on the local network, paired once with the code it shows: wake and sleep, the keys of
  the remote, the volume of the TV or receiver it drives, the apps to open; found by the network
  search, its new port followed after a restart.
- UPS watched by a NUT (Network UPS Tools) server on the local network: battery charge, runtime,
  output load and power supplied, a power cut (on battery) and a battery to replace, which the
  automations read; beeper, battery test and switchable outlets with a user of the server; found by
  the network search.
- Electricity Maps: how much CO₂ the grid's electricity emits now, and its low-carbon and renewable
  shares, in the zone of the home, with a personal API key; the automations read them like any other
  measure, to start an appliance when the grid is clean.
- Modules can listen on a fixed UDP port of the server for what the devices of the local network
  announce there, and hear the devices that announce themselves by mDNS.
- Weather from Met.no (the Norwegian Meteorological Institute), worldwide and without an account,
  beside Open-Meteo. When several services give the forecast, one is the main source and the others
  are backups, asked only when it does not answer (Settings › Accounts and services); the forecast
  credits the source that gave it.
- Elgato Key Light, Ring Light and Light Strip, on the local network: on, brightness, white and colour;
  found by the network search.
- Gree air conditioners and the brands with the same Wi-Fi module (Cooper & Hunter, Sinclair, Tosot…),
  on the local network: on, mode, setpoint, fan and room temperature, with the ciphers of the first
  and the newer firmwares; found by the network search.
- Bond Bridge: the ceiling fans (speed, direction and light), shades, fireplaces and lights it drives
  by radio or infrared, on the local network; paired with the token the Bridge gives after a restart.
- Belkin WeMo plugs, light switches and dimmers, and the Insight plug with its power and energy, on the
  local network; found by the network search, the port a WeMo moves to after a restart found again.
- Magic Home LED strip controllers, bulbs and plugs (LEDENET, Zengge and the other brands of the
  app), on the local network: colour, whites, built-in effects and plugs; found by the network search.
- Daikin air conditioners with a BRP069 Wi-Fi adapter, on the local network: on, mode, setpoint and
  fan, with the room's temperature and humidity; found by the network search.
- Yamaha MusicCast receivers, amplifiers, sound bars and speakers, on the local network: power, volume,
  mute, input and what plays, zone by zone; found by the network search.
- Tesla Wall Connector (gen 3), on the local network: power per phase, energy, state of the charge and
  energy of the session, read only; found by the network search.
- Nanoleaf light panels (Shapes, Canvas, Elements, Lines, Light Panels), on the local network: paired
  with the controller's power button; on, brightness, white, colour and the effects saved in the
  Nanoleaf app; found by the network search.
- Twinkly lights, on the local network: on, brightness, one colour for the whole string and the effects
  saved in the Twinkly app; found by the network search.
- LIFX bulbs, strips and switches, on the local network with no LIFX account: on, brightness, white and
  colour with a fade, and each relay of a LIFX Switch; found by the network search.
- Fronius inverters (with a Datamanager, GEN24 and Tauro), on the local network: production of each
  inverter, the power exchanged with the grid and the battery, through the Solar API; found by the
  network search.
- Yeelight bulbs, strips and ceiling lights, on the local network: white, colour and the ambient
  light of ceiling lights; found by the network search once « LAN Control » is on.
- Roku players and Roku TVs, on the local network: power of the TVs, channels, inputs and remote
  keys; found by the network search.
- Denon and Marantz AV receivers, on the local network: power, volume, mute and input of the main
  zone, with the inputs' own names; receivers before and after 2016.
- HomeWizard Energy, on the local network: the P1 meter (power per phase, import and export, and the
  gas and water meters it relays), kWh meters, the Energy Socket (switched from Breezone) and the water
  meter; found by the network search.
- WiZ bulbs, plugs and ceiling fans (and Philips Smart Wi-Fi bulbs), on the local network: white,
  colour and scenes, power of the plugs, fan speed and direction; found by the network search.
- LG ThinQ appliances, through LG's ThinQ Connect API and a personal access token: air
  conditioners (on, mode, setpoint), purifiers, fans, dehumidifiers and humidifiers (speed, mode),
  the cycle and time left of washers, dryers, dishwashers, ovens and robots, and the temperatures and
  doors of refrigerators.
- Thread devices behind a border router already in the home (smart speaker, TV box…) are reached
  even on hosts whose kernel ignores the route it announces: a `thread` service of the radio image,
  started with Matter, keeps those routes itself, and the network tab of the module shows them
  (`GET /api/thread`), or why there are none.
- The address of a Zigbee network coordinator can be changed from the module's page: the radio
  container takes the new one and keeps the Zigbee network and its devices.

### Changed

- One image beside Breezone, `breezone-radio` 0.4.0, run as services of their own (`zigbee`,
  `radio`, `thread`, `matter`): Zigbee now runs Zigbee2MQTT (container `breezone-zigbee`), beside
  Z-Wave, the Thread routes and the Matter server. The `breezone-node` image of the alpha is no
  longer published. To update, take `docker-compose.yml` again: the volumes move as they are and
  the Zigbee, Z-Wave and Matter networks are kept; the token of the Zigbee web interface is in
  `docker logs breezone-zigbee`. `MATTER_VERSION` no longer applies (the Matter server follows
  `RADIO_VERSION`).

## [0.17.1] - 2026-12-15

The stable release of 0.17.1: everything of its betas below, above all a choice of themes for the
web and the app, a « Consommation par ligne » block, lights that follow the beat of the music,
routines that set a light fully (colour, brightness, a flash), linked servers told when they stop
answering, and the history kept as long as chosen; and what follows.

### Added

- Themes: the web UI and the app each have their own theme, chosen among Original (the theme so
  far), Classic (the night blue and the teal of the brand visuals, very bold headings), Breezone
  (the original refined: a crisper light mode, a more readable cyan), Aurora (warm sand and
  terracotta, serif headings) and Graphite (plain greys, one blue accent), each in dark, light or
  as the system. On the web it is set in « Mon compte » and kept in the profile (`web_theme` of
  `/api/me`, `PUT /api/me/web-theme`); in the app, in its settings, kept on the phone. Heating,
  cooling and the states keep their colours in every theme.

### Fixed

- Energy: « En ce moment » shows only the lines measured now; a line told late (by half hour, an
  hour after, like the Legrand Ecocompteur) is left out instead of showing its last average (web
  and app).

## [0.17.1-beta.14] - 2026-12-14

### Added

- Ambience: a song or a video far quieter than the others (a recording of a talk, an old record) is
  raised as the browser plays it, up to the loudness of the music services; a loud song is never
  lowered, so the volumes of a scenario stay right. A limiter keeps the mix from clipping.

### Changed

- Ambience: the picture of a video shows whole in the stage, as high as it, its edges fading into
  the page: the stage no longer grows and the decks stay in sight. In a presentation, the stage
  takes the height the decks and the scenario leave, the library below them.

### Fixed

- Ambience: a scenario run again no longer goes on to its second step at once, as the deck still
  told where the last run had left its track (ambiance 1.12.3).
- Ambience: a browser gone (closed, or another browser of the computer that played once) no longer
  stays on the stage as an unavailable speaker; it still shows while a deck plays on it.

## [0.17.1-beta.13] - 2026-12-14

### Added

- Ambience: videos (MP4, M4V, MOV, WEBM) play like songs on the browser speaker. Their sound goes
  through the table (mix, crossfader, DJ cue, lights with the music) and their picture shows behind
  the spectrum, its edges fading into the page and its black bars cut away; with two videos, the one
  heard most shows. A « Vidéo » button hides the picture on this screen. The library, the playlist
  and the scenario editor mark the videos (ambiance 1.12.2).

## [0.17.1-beta.12] - 2026-12-14

### Changed

- Ambience: the lights « with the music » pulse wider at medium speed: between the hits the room
  falls back lower, and every hit lands clearly, even in a quiet part of the song (Hue 1.7.1).

### Fixed

- Automations: a rule with an action on a device deleted since can be changed again by an
  administrator (it showed neither « Modifier » nor « Dupliquer »); the editor tells to remove what
  concerns that device before saving. A scene deleted since no longer locks a rule either.
- Ambience: a second tab of the same browser takes its speaker, and the first one falls silent
  instead of playing on, out of step and no longer driven by the table; « Jouer ici » on its deck
  takes the speaker back. A tab that loses its link no longer takes the speaker back on its own
  when it comes back.

## [0.17.1-beta.11] - 2026-12-14

### Fixed

- Energy: the Linky block covers the days of the period, today included, like the « Coût » block:
  over 30 days the two no longer start on a different day nor show two different amounts (Enedis
  gives a day the next one, so the block counts one day less, said in its title).
- Servers: the dialog of a share stays within the screen; a long line of a part is cut instead of
  widening it.

## [0.17.1-beta.10] - 2026-12-13

### Fixed

- Energy: the lines of the Legrand Ecocompteur, which Legrand tells by half hour and an hour or so
  late, are written at the time they describe, no longer at the time they are read: the water
  heater no longer heats an hour after it stopped. In « En ce moment », such a line says the time
  of its last half hour (« moyenne jusqu'à 18:30 ») and is no longer taken from « Autres usages ».
  A device may date what it measures (`measured_at`, `measured_over` of `energy.power`, revision 1;
  Netatmo 1.1.1).

## [0.17.1-beta.9] - 2026-12-12

### Added

- Energy: a « Consommation par ligne » block, on the energy page and the overview: a curve for each
  consumption measure (as in « En ce moment », same colours) and « Autres usages », with the home
  behind. It follows the period: a day by quarter of an hour, 7 days by 2 hours, 30 days by day,
  a year by week. `/api/energy/day` and `/api/energy/period` give the consumption line by line
  (`lines`), and the period takes a `bucket`.

## [0.17.1-beta.8] - 2026-12-12

### Changed

- Energy: the cost of several days says how many days it adds up.
- Ambience: on a wide screen, the lights stand out in the margins of the page; the page has no
  title any more, and in full screen its light scenes are hidden.
- Routines: the zones are chosen with the devices (« Appareil »), all the zones at once too; a
  group (« Volets · toute la maison ») adds the same action for each of its devices, where it was
  ignored.
- Routines: choosing a group (« Volets · toute la maison ») adds the same action for each of its
  devices; it was ignored.

### Added

- Ambience: the lights « with the music » follow the kicks of the song, found on its tempo from its
  lows (they followed how loud it was, ten times a second, and missed most of them). Fast, each kick
  lights the whole room in two vivid opposite colours that swap on every kick, a lamp after the
  other turning white with it; between the kicks the room falls back low, and the drop (the song
  bursting out after a quieter part) strobes. The colours are vivid in every speed (module
  interface 1.10, Hue 1.7.0).
- Servers: a linked Breezone that no longer answers is told at the top of every page of the web and
  on the home pages of the app (its certificate changed, it is offline, its share was revoked or
  expired). When its certificate changed, an administrator compares it with the one trusted so far
  and trusts it from there, on the web or in the app.

### Fixed

- Devices: a device keeps the last name its source gave it while that source does not answer (a
  linked Breezone offline, after a restart), instead of showing its reference (« 14/25 »).
- Servers: a linked Breezone whose certificate was trusted by hand is still reached once it gets a
  certificate from a public authority (a NAS renewing its Let's Encrypt one), instead of being
  refused until its new certificate is accepted again.

## [0.17.1-beta.7] - 2026-12-11

### Changed

- Ambience: the page draws the lights given to the decks only (every light until one is given), and
  brings them closer together so that they all fit.

## [0.17.1-beta.6] - 2026-12-11

### Fixed

- Linky: on a meter read every 10 or 15 minutes, the cost of the days counted two or three times
  their energy (Linky 1.2.1).

## [0.17.1-beta.5] - 2026-12-11

### Added

- Access tokens (MCP): when the certificate of the server is refused, an administrator can allow it
  anyway: the commands given then accept the key of that certificate only.

### Changed

- Ambience: the page shows as soon as the table is added, even without any speaker: its decks can
  play on this device (Table of ambience 1.12.1).

## [0.17.1-beta.4] - 2026-12-11

### Added

- Routines: a light added with « Appareil » gets its full setting: on or off, colour or white,
  brightness, and how long: for good, or for a moment (from 50 ms to 10 min, or any other length)
  after which it goes back as it was or switches off. A short moment makes a flash, down to 50 ms
  on Hue lights; lights that cannot go that fast show their shortest moment. Running the routine
  again during the moment starts it over and still puts back the state from before. Works for the
  delayed actions of a scene and for timers too.

### Changed

- Charger: its own load shedding (from its clamp) is kept unless the new option « Breezone may
  switch this load shedding off » is on; without it Breezone only starts and stops the charge,
  on the solar surplus too, and no longer sets its current.

## [0.17.1-beta.3] - 2026-12-10

### Fixed

- Ambience: a deck played by this browser can be scratched again, by hand or with two fingers on a
  trackpad; the browser refused the audio code of the scratch. Two fingers over a deck no longer
  scroll the page.

## [0.17.1-beta.2] - 2026-12-10

### Added

- How long the history and the activity feed are kept is set from Settings › Breezone, with the
  size of the database (administrators; the environment variables give the defaults). The hourly
  summary of the devices now goes back five years.

### Fixed

- Charger: Breezone drives it whatever its own app says. As soon as an automation or a charge now
  drives it, the schedule and the power profiles of its app are switched off, whoever switched them
  on, and they are no longer switched on again once a charge now is over; its automations are no
  longer "paused" by them. Switching them on from Breezone leaves the charger to its app. Its own
  load shedding (from its clamp) is kept.

## [0.17.1-beta.1] - 2026-12-10

### Fixed

- The pads of the ambience page can be set again from the pad itself: a right-click or a long
  press opens its sheet without pressing it, to run another routine or scenario, or nothing; a pad
  without a name shows what it runs, and the pencil reads « Régler » (web).
- The day and period cards of the solar page fill their slot and keep the same height side by
  side (web).
- TP-Link (Tapo, Kasa): the module also tries the account e-mail with the password of the setup,
  the e-mail in lower case, and the default TP-Link accounts, as python-kasa does (tplink module
  1.2.1).

## [0.17.0] - 2026-12-09

The first stable release of 0.17: everything of its betas below, above all Hoben pellet stoves
through MyHoben, a « Confort thermique » page that shows the heating devices of the modules under
the zones, and rooms and devices kept to the installation chosen; and what follows.

### Added

- Hoben pellet stoves (Fondis, Supra… run by the MyHoben app): the `hoben` module reads the
  stove through the MyHoben cloud (room temperature, setpoint, state, power, smoke, fault) and
  sets the setpoint as an override for a set time (180 minutes by default); turning the stove on
  or off is not offered yet.
- Modules can subscribe to `tls://host:port` streams (module interface 1.9).

### Changed

- « Climatisation » becomes « Confort thermique » (« Heating & cooling »): the page also shows the
  heating devices of the modules, in a block of their own under the zones (a stove: its state, its
  24 h curve, its setpoint and what it reads), and shows up without Airzone as soon as there is one
  (web, app).

## [0.17.0-beta.2] - 2026-12-08

### Fixed

- The spots of the ambience page show what each lamp of a real-time Hue area shows: its own colour
  among those of the step, moving on with the hits of the song as on the lamps, instead of the
  deck's one colour on all of them (ambiance module 1.12.0, web).
- The room of a device is chosen among the rooms of the installation chosen only: the rooms made
  for the devices another server shares no longer show in the modules, the rooms settings, the
  timers and the automations; the devices blocks of the module pages and the energy blocks show
  only the installation chosen, and a server shares only its own rooms (web).

## [0.17.0-beta.1] - 2026-12-08

### Fixed

- A deck played by this browser can be scratched while a scenario mixes it in: the hand takes the
  record off the beat of the other deck, where it was refused for the whole mix (web).

## [0.16.1] - 2026-12-08

### Fixed

- The Linky card on the energy page follows the period chosen there (7 days, 30 days, year, 5
  years), with a bar a month beyond a quarter; set in the card, a period of its own still wins. The
  Linky readings can be asked for up to 5 years (`GET /api/energy/linky?days=`, up to 1826).

## [0.16.0] - 2026-12-08

The first stable release of 0.16: everything of its betas below, above all a table of ambience that
mixes like a DJ (a deck played by this browser or device, its speed and scratching, equal-power
crossfades, EQ during long mixes, scenarios that can be paused, start further in and mix several
colours over the lights), Hue entertainment areas lit as in a club; timers that start a scene or
drive any device, scenes started later or at a set time, and a day timeline at the top of
Schedules; a server that installs its new versions on its own; and what follows.

### Added

- A consumption on the energy page can have its own name (« Lave-linge » for a plug), set in the
  devices of a module (web, `label` in the measures of a device).
- The energy flows are drawn as curves (web).
- The Tapo plugs are found in the network scan (tplink module 1.2.0).

### Changed

- « Prises et relais » is now « Prises et boutons » (web, app).

### Fixed

- A Tapo that refuses a connection says at which step, and what to check (tplink module 1.2.0).
- The day's timeline on the schedules page shows only the installation chosen, as the rest of the
  page does: no more Airzone schedules, automations or timers of another installation (each item of
  `GET /api/agenda` now gives the `devices` and `installations` it touches).

## [0.16.0-beta.11] - 2026-12-08

### Added

- The server can install its new versions on its own: switched on in the update settings, it looks
  for one every hour and installs it, with the same database backup and rollback as an update by
  hand (web, `PUT /api/system/update/auto`).
- A server tells the oldest app that can drive it (`min_app_version` in `/health`): an older app
  asks to be updated from the store, so a server updating itself can move ahead of the stores
  (app).
- A scenario starting from silence fades its first track in over the step's fade, slow at first,
  on a deck played by a browser (ambiance module 1.11.0, web).
- Timers start a scene or drive any device, not only the air conditioning: « Sur » offers the
  scenes first, then the targets of each type of device, and every device of a type in a room or
  in the whole home (« Volets · Salon »), found when the timer runs. « Action » follows the target
  (web, server, MCP).
- A scene card starts it later (a delay, or a time today) or at a set time (a time, sunrise or
  sunset, on some days: an automation starting the scene), and shows its timers waiting and the
  times it is started at (web).
- A day timeline at the top of Schedules: by type of device, what the automations will do (at a
  time, with the sun, the sun on a façade), what they did, the timers waiting and the Airzone
  schedules; today, tomorrow or the week (web, `GET /api/agenda`).
- Timers in the app: the timers waiting, cancelled from there, a new one on a scene or the zones,
  and an hourglass on each scene to start it once later or every week; the same pills as on the web
  (app).

### Changed

- The automation editor offers the scenes first among the actions, and an automation starting a
  scene shows its icon (web).
- The texts of Routines and Schedules say what runs where, and why an Airzone schedule cannot start
  a scene (web).
- Deleting a scene cancels the timers that would start it.

### Fixed

- The crossfader of the table follows a mix a browser plays by itself, instead of jumping to its
  end as it starts (web).

## [0.16.0-beta.10] - 2026-12-08

### Added

- Scratching: on a deck played by this browser, the record follows the hand, held and moved (or
  two fingers on a trackpad, or the wheel, over it), forwards and backwards at the hand's speed,
  and runs on from there once let go. Elsewhere, turning it still moves within the track (web).

### Changed

- The crossfader and the volume faders of the ambience table are heard while they move, not only
  once let go, and no longer jump back for a moment after; the wheel, or two fingers on a trackpad,
  moves the crossfader too (web).
- During a DJ mix played by this browser, the bass and treble knobs of the decks turn as the mix
  moves them (web).

### Fixed

- A deck fading out of a DJ mix played by this browser no longer says it is muted all along the
  mix (web).

## [0.16.0-beta.9] - 2026-12-07

### Added

- A scenario can be paused and resumed from its bar, and started over from its first step. A deck
  paused by hand during a scenario pauses the whole scenario, which no longer moves on to the next
  step and starts playing again (ambiance module 1.10.0).
- A scenario step may set the volume of its decks (`volume`), to even out tracks mastered louder or
  softer than the others (ambiance module 1.10.0).
- A pad's sheet can take the pad off any automation that listens to it, not only the one the page
  made (web).

### Changed

- The browser crossfades the two decks along an equal-power curve: the mix no longer dips in the
  middle of a transition (web).
- The track sent ahead starts on the beat to within a few milliseconds: the browser starts it a
  little early, by the time it takes to sound, then keeps it locked on the other track all along
  the mix by nudging its speed (web).
- During a long DJ mix, the browser works the EQ as a DJ does: the track coming in plays without
  its basses and with softened trebles, and takes them back halfway, when the one going out loses
  its basses, then its trebles little by little until it is gone (web).
- A long DJ mix is no longer a straight crossfade: the track coming in rises to about half its
  level in the first phrase and stays there, under the other, both playing together; after the
  swap of the basses it takes the lead while the one going out steps back to a quarter, then
  leaves in the last phrase: the mix stays about as loud as the tracks alone (web).
- A scenario's crossfade may last up to 60 s, enough for a DJ mix of 16 bars; a speaker takes a
  fade of up to 60 s at the start of a file (server, ambiance module 1.10.0). Against an older
  server, the mix lasts 30 s.

### Fixed

- The lights of the ambience table no longer stay off when a step mixes several colours: the server
  refused any list in a device action (server). Against an older server, the lamps take the main
  colour alone (ambiance module 1.10.0).
- From the second DJ transition on, a scenario no longer skips a step and cuts a track short: the
  browser told the track waiting for its point as already playing (web, ambiance module 1.10.0).

## [0.16.0-beta.8] - 2026-12-07

### Changed

- « With the music » on a Hue entertainment area lights the room as in a club: it never goes dark
  (a light that follows how loud the song is of late), the hits come on top, and the lamps no longer
  all move at once: slow, a wave; medium, each hit runs over the lamps one after the other; fast,
  each hit lights the next lamp, and the loudest flash white (Hue module 1.5.0).

### Fixed

- The equalizer of the ambience page moves only with the music of the table: no longer with a
  speaker of no deck, nor with the sound of a TV going through a speaker (web).

## [0.16.0-beta.7] - 2026-12-07

### Added

- Scenarios mix like a DJ: a step's track may start further in (`start_s`, on a downbeat) and at
  its own speed (`rate`), and the next step may come when the track reaches a point (`at_s`).
  When both decks play on this device, the next track is loaded ahead and starts exactly on that
  point, the browser fading from one deck to the other itself, on the beat (ambiance module 1.9.0).
- A scenario step may mix several colours over the lights at once (`colors`): each lamp takes one,
  and they move with the effect (ambiance module 1.9.0, Hue module 1.4.0).
- « With the music » on a Hue entertainment area varies much more: medium, the lamps move through
  a palette with the hits of the song; fast, every hit, the lamps take turns and the loudest hits
  flash white (Hue module 1.4.0).

### Changed

- The lights follow the mix: those of a deck show the other deck when that one has no lights of
  its own and is the one heard.
- This device tells where its song is to the millisecond, and the lights of a Hue entertainment area
  follow it as closely; « with the music » now also works on the songs played in a browser.
- Stopping a scenario stops the decks too, and « Stop all » stops the scenario playing (web).
- The bar of the scenario playing shows under the decks (web).

## [0.16.0-beta.6] - 2026-12-07

### Added

- The favourites of the ambience library show their cover and where they come from (Spotify,
  Deezer, TuneIn, Apple Music, the library, a radio…), can be filtered by service, and stay
  listed when a deck has no speaker. Sonos module 1.6.0 (`favorite_arts` and `favorite_services`
  in `media.player`, revision 6, and `audio.deck`, revision 6). A cover kept by a speaker cannot
  show on a page served in HTTPS: the sign of the favourite stands in for it (web).

### Changed

- « This device » becomes a real Breezone speaker: the open ambience page offers itself to the
  server, which tells it what to play. The table, scenarios, pads, automations, the app or another
  screen (iPad, phone) drive it, and the lights follow what it plays.
- A speaker may play several streams at once (`streams`, `stream_states`, a `stream` parameter on
  each action of `media.player`): both decks of the table then play on it, each with its own music
  and volume. A browser plays two (ambiance module 1.8.0).
- The ambience page warns when this device waits for a touch to play, or when its deck is silent
  (crossfader on the other side) (web).

## [0.16.0-beta.5] - 2026-12-07

### Changed

- The equalizer over the speakers moves while a deck plays on this device too, and then shows the
  real spectrum of what plays (the speakers keep an animation: Sonos does not give the sound) (web).

## [0.16.0-beta.4] - 2026-12-07

### Added

- A whole folder can be dropped on a deck of the ambience page: an album of the library, dragged
  on its wheel or its playlist (its songs, then those of its folders), or a folder of the computer
  (its audio files sent, in the order of their names) (web).

### Changed

- The speed knob of a deck played on this device goes from 25 to 300 %, finer around 100 % (its
  turn follows ratios), and a double click on it gives back 100 % (web).

## [0.16.0-beta.3] - 2026-12-07

### Added

- A deck played on this device has a speed knob (50 to 150 %, the pitch kept or following, as a
  record), and its bass and treble now work there too (web).
- A refresh button in the albums of the ambience library reads the folder again, to see the
  albums added since (web).

### Fixed

- « Fade to A / B » moves the crossfader on screen while the fade lasts, and the decks played on
  this device follow it smoothly instead of jumping at its end (web).

## [0.16.0-beta.2] - 2026-12-07

### Added

- A deck of the ambience page can play on this device instead of speakers (« This device » in its
  speakers panel): the browser plays its playlist, and when both decks play here the crossfader,
  their volumes and the main volume mix them on the spot. Only the songs Breezone serves (albums,
  files dropped), not the favourites of the speakers; the lights do not follow it (web).

## [0.16.0-beta.1] - 2026-12-07

### Changed

- The songs of the music library and the files dropped on a deck now travel as paths of the server
  (`/media/…`): the Sonos module (1.5.0) makes them the address its speakers fetch on the local
  network, through the new module interface 1.8 (`host::lan_url`). Update the Sonos module with the
  server. The ambience page says « Favourites » instead of « Sonos favourites » (web, app).

## [0.15.1] - 2026-12-07

### Changed

- The « Device » widget of the Android home screen shows what is chosen for it among everything:
  a device, a room, a measure and its curve, a card or a scene; every widget can be chosen again
  and resized (app).

### Fixed

- The energy page no longer shows the live flow block nor the Linky comparison curve when Linky is
  the only measure, and the tooltip of its charts follows the pointer at once (web).

## [0.15.0] - 2026-12-07

The first stable release of 0.15: everything of its betas below, above all cameras (a « Generic
camera » module for any camera with a still image or an RTSP stream, their live view on the web and
in the app, a camera as a block of a home page); Linky read again through the new routes of Enedis,
its history imported from a CSV file and shared between servers with the price of the electricity;
an energy page that offers only the periods with data; scenarios of the ambience page whose
crossfader may stop in the middle; the app on Firebase, Kotlin 2.5 and Compose Multiplatform 1.13;
and what follows.

## [0.15.0-beta.10] - 2026-12-06

### Added

- A step of a scenario of the ambience page says where the crossfader stops: in the middle, the
  deck of the step starts its music while the other deck goes on with its own, both at full volume,
  as a DJ would (web, ambiance module 1.7.0).

## [0.15.0-beta.9] - 2026-12-06

### Changed

- The energy page offers only the periods that have data and opens on the first: with Linky alone,
  which gives the day before at best, it opens on the last 7 days; the page is left out of the menu
  while nothing is measured yet (web).
- Crash reports and usage statistics of the app go through Firebase instead of PostHog, whose iOS
  SDK the App Store rejects (app).
- The app moves to Kotlin 2.5, Compose Multiplatform 1.13 and Material 3 1.13 (app).

## [0.15.0-beta.8] - 2026-12-04

### Added

- A share can give the Linky readings and the price of the electricity of its homes (« Linky et
  électricité », read only): the server that receives it shows them for these homes, read from the
  server that shares them, the 30 days at once; the number of the meter stays there, only its last
  digits are given (web, app).

### Changed

- Linky fills the days the grid meter has nothing, or stands for the grid itself without one; one
  measure is the grid, another may be its backup; the power curve of the energy page follows the
  period chosen (web, app).

### Fixed

- An installation another server shares counts and shows only its own rooms, no longer those of
  this server (web, app).
- With an installation another server shares, the settings no longer list the devices signed in
  to this server (web).
- The Linky block shows the readings of the installation shown, no longer those of the server
  whatever the installation (web, app).

## [0.15.0-beta.7] - 2026-12-03

### Fixed

- Changing installation in the app shows only the installation chosen: its pages no longer come
  back with the one left (the air conditioning of the previous one until the app was closed), and
  its lights, scenes, rooms, shutters, ventilation, charger and cameras are only its own (app).
- With an installation another server shares, the settings no longer show this server's
  administration (its modules, users, rooms, electricity…), which belongs to its own installations;
  the menu drops Modules likewise (web).
- The panel beside the lights only opens for a light with more to set than on and off (intensity,
  white, colours); a light that only turns on and off is driven from its card (web).

## [0.15.0-beta.6] - 2026-12-03

### Added

- A camera can be a block of a home page: its last picture, its live view when it has one, its
  last event; it takes half the width (web).

### Changed

- The last picture read of each camera is kept, so that coming back to the cameras shows it at
  once while the next one is read, also after a restart of the app; the web UI forgets them on
  logging out (web, app).

### Fixed

- A light or a switch turned on or off shows its new state at once and keeps it until the device
  reports it, instead of staying put (web) or going back and over again (app) while slow hardware
  takes a few seconds to answer. A refused command goes back with its message.

## [0.15.0-beta.5] - 2026-12-02

### Fixed

- The picture of a camera another Breezone server shares is shown: it is asked of that server,
  which must have this version too (web, app).
- The mobile app writes why a camera's picture or live view failed to the system log (logcat,
  the iOS console).

## [0.15.0-beta.4] - 2026-12-02

### Changed

- The picture of a camera fades from the one before to the next when it is read again, instead
  of going blank while the next one loads (Cameras page, Settings › Modules) (web).
- The menu of the web UI leaves out « Modules » (still a tab of the settings) when the home has
  many pages, and scrolls when it is taller than the screen.

### Fixed

- A generic camera renamed in its settings shows its new name in Settings › Modules, also when it
  was saved before the name followed the form (web).

## [0.15.0-beta.3] - 2026-12-02

### Added

- The live view of a camera, on the web and in the app (Android and iOS): the server reads the
  camera's RTSP stream only while someone watches, without transcoding, one stream per camera
  shared by every viewer, closed a minute after the last one. A generic camera takes the URL of its
  stream, of its still image, or both; an H.265 stream the browser cannot play says so (Generic
  camera 1.1.0).
- The generic cameras gather in one module in Settings › Modules, one line per camera, each with
  its stream, its image, its user and its password; every module can be renamed.

### Fixed

- Linky is read again: Enedis cut the former routes of Conso API, its new ones are used (Linky
  1.2.0).

## [0.15.0-beta.2] - 2026-12-02

### Added

- A « Generic camera » module adds any camera that gives a still image at a URL (Hikvision, Dahua,
  Axis, Foscam…), as Home Assistant's does: one per camera, as many as wanted, each with its name,
  its user and its password (Basic or Digest, as the camera asks; the camera's own certificate is
  accepted on the local network). The URL and the password are checked when it is added; its
  picture shows in the Cameras page and on the home page, read again every 10 s while it is shown
  (Generic camera 1.0.0).

## [0.15.0-beta.1] - 2026-12-02

### Added

- Linky: the history goes further back than a year from a CSV file exported from the Enedis
  customer area (half hours, hours or days, in W, kW, Wh or kWh), imported from Settings ›
  Accounts and services › Linky; its half hours are kept, and the energy of its whole days where
  Enedis had not given it. A file of another meter or of the production is refused (web).
- Linky: « Read the last days again » and « Read everything again », which forgets what was kept
  and reads the last year again once Enedis has answered (web).

### Changed

- Linky is read when Enedis publishes the day before, at 6:30, then again at 9:45 and 14:00 while
  that day is still missing, instead of every six hours.

## [0.14.0] - 2026-12-02

The first stable release of 0.14: everything of its betas below, above all Sonos speakers through
their local API and a table of ambience that drives them like a mixing desk (two decks, a
crossfader, pads, playlists, the albums of a folder of the server, scenarios), with Hue lights
streaming in real time to the music; modules that add their own pages and drive the devices of
other modules; sharing between servers by parts of the home; the password changed from the app;
and what follows.

## [0.14.0-beta.13] - 2026-12-01

### Added

- The spots of the « Ambience » page move as the lamps of a real-time area do: the browser works
  out each frame as the bridge's stream does (the song's profile where it plays, the effect, the
  offset), from the profile of the song now served to it (`GET /api/media/profile`) (web).

## [0.14.0-beta.12] - 2026-12-01

### Added

- The lights of a deck of the « Ambience » page come to life in real time, like a sync box: a Hue
  entertainment area (made in the Hue app) taken by a deck streams 25 frames a second on the local
  network, its brightness following each moment of the song Breezone serves, or its colour
  breathing and swaying smoothly. The bridge is linked once for it in Settings › Modules › Hue (its
  button pressed); the lights panel of the deck lists the areas, groups their lamps, shows « REAL
  TIME » while it streams and has an offset to catch up with the delay of the speaker; the spots
  of the page beat with it (web; Hue 1.3.0, Ambience table 1.6.0).
- Modules (interface 1.7) open a DTLS link keyed by a shared secret (`dtls://`) and get a beat in
  milliseconds (`tick://`), to stream frames to a bridge of lights.

## [0.14.0-beta.11] - 2026-12-01

### Added

- The app changes the password of the signed-in user (« My account » in the settings, the other
  devices are signed out), and an administrator sets the password of the other users of the
  server, as the web UI already did.

### Fixed

- The lights, shutters and other devices another Breezone server shares go with that server's
  installation, as its climate zones do: shown with it (its pages, its home page, its scenes and
  automations), no longer mixed with this server's own devices; with it chosen, the pages of the
  lights and shutters show instead of being hidden (web and app).
- The lights of a deck of the « Ambience » page in sync no longer follow the sound of a TV or of a
  line-in going through its speakers: only the music or the radio it plays (Ambience table 1.5.1).

## [0.14.0-beta.10] - 2026-12-01

### Added

- An assistant connected over MCP reads the music library (`media_folder`, with the link of each
  song) and writes the scenarios of the « Ambience » page (`save_ambience_scenario`, whose
  description gives their format).

### Changed

- The scenarios of the « Ambience » page are a tab of the library (beside the albums and the Sonos
  favourites) instead of a band above the console; the band shows only while a scenario plays,
  with its steps, previous, next and stop (web).

### Fixed

- Scenes and automations offer the lights, shutters, decks and other devices of the modules (those
  another Breezone server shares among them) whatever installation is chosen: with an installation
  reached through another server chosen, only its zones were offered (web).

## [0.14.0-beta.9] - 2026-12-01

### Added

- Each deck of the « Ambience » page drives the lights chosen for it (a light follows one deck at
  most, its spot tells which): with « Sync » on, while the deck plays, they take its colour at its
  brightness, or the colour chosen for the track playing (a dot beside each title of the playlist)
  (web).
- The lights of a deck come to life with an effect, at a slow, medium or fast speed: fixed,
  breathing (their brightness rises and falls), shades (the hue sways around the colour of the
  track) or with the music (their brightness follows how loud the song is where it plays). Breezone
  works out once how loud each song it serves is along its length; a radio or a favourite breathes
  (web).
- Scenarios on the « Ambience » page: steps played one after the other, each saying where (deck
  A, B, or both with the same music), what (a Sonos favourite, an album or titles of the folder),
  the colour and the effect of the lights, the crossfade to it and when the next step comes (by
  hand, after a time, at the end of the track). Breezone plays them by itself, page closed; the bar
  above the console starts them, shows the step playing (previous, next, stop) and edits them. A pad
  runs a scenario as it runs a routine (web).
- Modules: `host::media_profile` (interface 1.6), the address of the track playing on a speaker
  (`media.player`, revision 4), a fade for a light (`light`, revision 1) and the scenarios of a
  table (`audio.mixer`, revision 1). Table of ambience 1.5.0, Sonos 1.4.0 and Hue 1.2.0 need this
  version.

### Fixed

- The « Ambience » page shows as spots and on its stage the lights and speakers of this home only,
  not those another server shares (web and app); a module drives the devices of this home only.

## [0.14.0-beta.8] - 2026-12-01

### Added

- The playlist of a deck of the « Ambience » page is edited title by title: a cross removes a
  title, its handle moves it, and a bin empties the playlist (after a confirmation) (web).
- A title of the library is dragged into an open playlist, where a line shows its place. « A » and
  « B » add a title (or « Add all » the album) at the end of the playlist without stopping what
  plays; they start it only when the deck plays nothing. Its « ⋯ » menu plays it now, or right
  after the title playing (web).
- A pad nothing listens to opens its sheet when touched: its name, its colour and the routine it
  runs (an automation « when this pad is pressed » made for it), or « Something else », which opens
  the editor of automations with the pad as trigger. The pencil above the pads opens the sheet of
  any pad, which tells what else listens to it and can empty it (web, administrators).
- Speakers and decks: insert a file at a place of the queue, remove a track, move a track, empty
  the queue (`media.player` and `audio.deck`, revision 3). Sonos module 1.3.0, Table of ambience
  1.4.0, which need this version.

## [0.14.0-beta.7] - 2026-12-01

### Added

- The playlist of a deck of the « Ambience » page opens beside its deck, as high as the console,
  instead of lengthening it (over the deck when the width is short, under it on a phone); the
  buttons of the decks are icons, their name in a tooltip, and the pages of the modules take the
  width of the screen (web).
- The pads of the decks are lit from behind like those of a DJ controller: in their colour once
  set, a night light of the colour of their deck while empty, a flash when pressed (web).
- A « Full screen » button at the top of every page of the web UI shows the page alone, like a
  presentation: the browser goes full screen and the top bar and the side menu are hidden. Escape,
  or the button that shows when the mouse moves, brings them back.

### Changed

- Breezone finds by itself its address on the local network, which the speakers play the files
  and albums from, also in a container: the server's own with `network_mode: host`, else the one
  the browser opens it at, once checked. It can be given or changed in Settings › Servers (« This
  server »), no longer on the « Ambience » page, which only points there while it is unknown.

### Fixed

- The « Albums » tab of the « Ambience » page shows why the folder of albums cannot be read
  (missing in the container, no read access for the container's user) instead of hiding.
- The playlist of a deck shows the name of a dropped file, not a random identifier, until the
  speaker has read its tags.
- In the app, a tap on a light of the « Ambience » page switches it off when it is on and on when
  it is off (it kept sending the same command).

## [0.14.0-beta.6] - 2026-11-30

### Added

- The « Ambience » page plays the albums of a folder of the server, read only: the variable
  `BREEZONE_AMBIANCE_MUSIC` names it (a folder of the NAS mounted in the container). Its library
  gains an « Albums » tab to browse its folders, play a whole album or a song and those after it
  on a deck, or drag them onto a wheel; on the web and in the app (table of ambience module 1.3.0).
  A module names such a folder with `permissions.folder` of its manifest; Breezone lists and
  serves it itself, the module never opens it. The installation guide tells how to mount the
  folder and set the variable, on Docker and on a Synology NAS.

## [0.14.0-beta.5] - 2026-11-30

### Added

- Audio files (MP3, M4A, AAC, FLAC, WAV, OGG) dropped on a deck of the « Ambience » page, or added
  with its button, play on its speakers: Breezone keeps them for a day and serves them to the
  speakers on the local network through a signed link. Inside a container, an administrator gives
  once the address of Breezone on the local network, checked when it is saved.
- Each deck shows its playlist (the queue of its speakers, the track playing), a track played with
  a click; on the web and in the app (Sonos module 1.2.0, table of ambience module 1.2.0).
- An equalizer moves behind the speakers while one plays, higher as its volume rises (an
  animation: Sonos does not give the sound itself).

## [0.14.0-beta.4] - 2026-11-30

### Added

- The « Ambience » page of the table of ambience is a mixing console, on the web and in the app:
  the speakers drawn as speakers (their woofer beats while they play), the lights as spots on the
  sides of the page throwing their colour on it, two decks with a wheel to turn (it moves within
  the track), the sound of their speakers (bass, treble, loudness), their pads, a table with the
  faders of the decks, the main volume, the fade and the crossfader, and the favourites to load on
  a deck (table of ambience module 1.1.0).
- Sonos speakers give where they are in the track and its length, go to a position within it, and
  have their bass, treble and loudness set; their model is shown (Sonos module 1.1.0).

### Fixed

- A module that reaches no hardware of its own (the table of ambience) can be added from Settings ›
  Modules › Add a module, without an address; its page shows in the menu at once.

## [0.14.0-beta.3] - 2026-11-30

### Added

- A table of ambience (module 1.0.0) drives the speakers like a mixing desk: two decks each playing
  on its own speakers (grouped behind the first), with their favourites, a crossfader that lowers
  one deck's speakers while it raises the other's (at once, or step by step over the time of the
  fade), a main volume, and eight pads per deck the automations listen to, each with a name and a
  colour. It adds the « Ambience » page to the web UI and to the app.
- Remotes and pads may give their buttons a name and a colour.

## [0.14.0-beta.2] - 2026-11-30

### Added

- Sonos speakers, through their local API: play, pause, volume, favourites and groups, as a new
  kind of device (a media player) in the web UI and in the app; the speakers are found by the
  network scan (Sonos module 1.0.0).
- Sharing between servers works by parts of the home (Climate, Energy, Solar, Lights, Shutters,
  Ventilation, Charging, Cameras, Plugs and other devices), each with its own right (no access,
  read only, control), and can be limited to some rooms. A part follows the server: a light added
  later shows on the other server too. The devices received appear in their pages, routines,
  automations and in the app, and go unavailable when the sharing server stops answering. Each
  room received goes into a room of the home of your choice, or stays hidden.
- A module can add its own page to the menu of the web UI and to the bar of the app (on a phone as
  on a tablet): it describes the page in its manifest with blocks Breezone knows (devices shown
  with their picture, a panel kept at the bottom…), which each client draws with its own
  components; a block a client does not know yet asks for an update in its place.
- A module can read and drive the devices of other modules of the kinds its manifest names (a
  table of ambience driving the speakers), never its own and never another kind: module interface
  1.5.

### Changed

- The Overkiz module asks for « Local API token » only, the path to it is in its documentation
  (Overkiz module 1.0.1).

## [0.14.0-beta.1] - 2026-11-30

### Added

- Rexel Energeasy Connect boxes (V2, V3, Ambiance V3, DIN rail), through their local API, with the
  token made in the Energeasy Connect app: their shutters (position and stop), lights (on, off and
  brightness) and plugs become devices like the others. The changes the box reports show within a
  few seconds, also after a button pressed or an order from the Rexel app; the box is found by the
  network scan (Overkiz module 1.0.0).
- A box that holds other devices shows as a gateway in Settings › Modules: whether it is connected,
  how many devices it holds and how many do not answer.

## [0.13.0] - 2026-11-29

The first stable release of 0.13: everything of its betas below, above all a home of its own on
every server, Airzone being one integration among others; new hardware (Zigbee through a SONOFF
ZBBridge Pro, Delta Dore Tydom, Anker SOLIX and SolarBank, Deye micro-inverters, batteries);
automations with a priority, which take over the solar surplus; pages arranged as dashboards;
access tokens and an MCP server for assistants; widgets on Android's home screen; and what follows.

### Fixed

- Mobile app: a shutter tapped to a position no longer jumps there and back before it moves: it
  only moves, at the pace of a real one, from where it is (dragging still moves its edge under the
  finger).

## [0.13.0-beta.15] - 2026-11-29

### Added

- The power profiles of a charger's own app can be switched off from Breezone (« Profils de
  puissance de la borne », in its settings, on the web and in the app): they lower its contracted
  power by the hour, down to no charge (V2C Trydan module 1.3.0).

### Fixed

- A plug switched from Breezone showed its power from before for up to ten seconds (off while still
  drawing 300 W, on at 0 W): the device is read again a few seconds after a command, when its
  measure has followed.
- A charge now also switches off the power profiles of the charger's app, and on again once it is
  over: on a V2C Trydan, a profile held the charge at 0 W, whatever the charge now asked.

## [0.13.0-beta.14] - 2026-11-29

### Changed

- The switch "Programmation de son appli" of a charger is named « Minuterie de la borne », and says
  that an eco mode of the charger's app is switched off in that app only.
- The panels of an Anker SolarBank show one by one on the solar page (2 for the E1600 AC), their
  power shared equally between them: Anker's cloud tells it for all of them together only, never
  per panel, so each is named « estimé » (Anker SOLIX cloud module 1.2.1).

### Fixed

- A charge now starts on a charger whose timer is on: the timer kept it from charging outside its
  hours. It is switched off for the charge now and on again once it is over (unless it was switched
  by hand meanwhile); the "Charge now" window says so, on the web and in the app.
- A charger told to charge that draws nothing (a full car, or a setting of the charger holding it
  back: its subscribed power, an eco mode of its app, its timer) says so, instead of "charging".

## [0.13.0-beta.13] - 2026-11-28

### Added

- The Anker Smart Meter of a SolarBank (the first one, without local access) is read from Anker's
  cloud: the power drawn from the grid or returned to it, for the role « Réseau ». The panels of a
  SolarBank tell what they produced since the start (Anker SOLIX cloud module 1.2.0).

### Fixed

- The Delta Dore Tydom 1.0 gateway was still refused: its RSA key has 512 bits, below even the
  legacy minimum of the TLS library. The signatures of the local hardware are now checked whatever
  the size of their RSA key.
- The daily bars of the energy page could stack what was returned to the grid under what was used
  on the spot, depending on what loaded first.

## [0.13.0-beta.12] - 2026-11-28

### Fixed

- The Delta Dore Tydom 1.0 gateway could not be reached (« invalid peer certificate:
  BadSignature »): it signs with an RSA key of 1024 bits, now accepted for the hardware of the
  local network, whose own certificate is already accepted.

## [0.13.0-beta.11] - 2026-11-28

### Added

- The climate, lights, shutters, ventilation, charging and solar pages are arranged as dashboards,
  on the web and in the app, each in its own layout; the app shows the blocks of the web it lacked.
- The panels wired to an Anker SolarBank show on the solar page, as an inverter and its inputs,
  with what they gave today (counted by the module from each read: the cloud does not tell it).
  The diagnostic of the Anker SOLIX (cloud) module also lists the Smart Meter, the plugs and the
  totals of the site (Anker SOLIX cloud module 1.1.0).

### Changed

- Airzone is one integration among others: the server always has a home of its own, created at
  start when it has none, whose devices come from the modules. An Airzone WebServer, added by hand
  or from the Airzone account, joins that home and keeps its rooms, devices and settings; deleting
  the last home only removes its WebServer. « Climatisation » only shows when there is Airzone.
- The total production of an inverter or a panel may be unknown (a cloud that does not tell it).

### Fixed

- The overview and energy pages were empty on a server without an Airzone installation.

## [0.13.0-beta.10] - 2026-11-27

### Added

- Automations have a priority: the order of their list, set by dragging them in « Priorités ». The
  solar surplus is shared in this order, and when two automations drive the same device at the
  same time, the higher one wins: the step of the lower one is left, and its history says so.
- A relay (water heater, pool pump) or a zone of the air conditioning follows the solar surplus
  through an automation action « Suivre le surplus solaire », with its power, minimum run time and
  grid tolerance (a zone: heat or cool, to its setpoint), until the automation tells it otherwise;
  it is then put back as it was. A new lasting trigger « Tant qu'il fait jour » and a recipe
  « Surplus solaire : chauffe-eau » go with it.
- The solar page (web and app) lists the devices on the solar surplus, read only, in the order of
  their priority, with the automation that put each there and what it does now.
- Each channel of a multi-channel Zigbee module (2- or 4-channel relays, ubisys S2-R) under a
  ZBBridge is a device of its own, driven alone (Tasmota module 1.2.0).
- Generic traits (on/off, number, choice, measure, button) for the values and settings no trait
  fits, shown and driven in the web, the app and the automations.
- The app reads its data again and reconnects the live channel when a screen is pulled down.

### Changed

- The list of the solar surplus steering becomes automations at the first start, first in
  priority (a zone: one to heat, one to cool); it is no longer set on its own page. The recipes
  « chauffer / rafraîchir » use the new action.
- The connection state and latency of an Airzone installation show in the Airzone module instead
  of the climate view.

## [0.13.0-beta.9] - 2026-11-27

### Added

- The network scan finds the Delta Dore Tydom gateways, with their MAC address filled in: the scan
  now gives the MAC of the hardware it finds from the server's network when the hardware does not
  tell it (Linux).

### Changed

- A Delta Dore account that lists no gateway says to add the gateway in Modules by its address,
  password empty, instead of « 0 gateway(s) ».

## [0.13.0-beta.8] - 2026-11-27

### Fixed

- A Zigbee device paired to a ZBBridge Pro under Tasmota 16 shows up in Breezone: the word Tasmota
  adds after the data of its devices (`"ZbInfo":"Done"`) replaced them, so no device was ever
  found.
- A device read but not yet described (just paired, not ready the first time) has its source
  described again 5 minutes later, instead of never until Breezone restarts.
- The Zigbee bridge can search for devices from the page of its module: « Search for Zigbee
  devices (60 s) », shown with the bridge in its list of devices.

## [0.13.0-beta.7] - 2026-11-26

### Added

- The devices of a module show their type beside their state (« Zigbee bridge », « Ambient
  sensor »…), to tell which is which before naming them.

### Fixed

- A ZBBridge Pro whose Zigbee did not answer when it was described (its template not applied yet,
  or just restarted) is described again later, instead of losing its Zigbee bridge (shown
  unavailable under a name like `11/zigbee`); once its Zigbee answers, the bridge comes back at the
  next readings by itself.
- A dialog taller than the screen scrolls (adding a module with many devices found).
- The library no longer offers an older version of a module as an update: a module that came with
  Breezone before the library has it (Tasmota 1.1.0, the library at 1.0.1) showed « Update (1.0.1) »,
  which failed and went back. The server refuses it too, unless a version is asked by its number.

## [0.13.0-beta.6] - 2026-11-26

### Fixed

- A module installed from Breezone's library is replaced at start by the newer one that comes with
  Breezone: until now it stayed at its old version (the Tasmota module of 0.13.0-beta.5, which
  finds Tasmota 16 and the Zigbee bridges, was not taken). A module from another source still
  takes its updates from there only.

## [0.13.0-beta.5] - 2026-11-26

### Added

- Zigbee through a SONOFF ZBBridge Pro flashed with Tasmota (Zigbee2Tasmota, no Zigbee2MQTT nor MQTT
  server): the bridge is a device whose switch opens the network to a new device for a minute, and
  the devices paired to it show up by themselves. Temperature and humidity sensors (SONOFF
  SNZB-02D…) give their measures and battery, a measure older than three hours is no longer told;
  Zigbee plugs are switched on and off, Zigbee lamps dimmed and their white set (not their colours
  yet). A name given in Breezone goes to the bridge, and to the relays of any Tasmota. Devices
  Breezone cannot translate yet (contact, motion…) are listed in the module's diagnostic, which
  also tells what to do when the bridge's Zigbee is off. The fake modules of the demos have a
  Zigbee bridge.
- Modules can give the hardware the name of a device chosen in Breezone (module interface 1.4).
- The Delta Dore account in Settings › Accounts: a Tydom gateway whose password is on no label gets
  it from there. Leave its password empty when adding it; Breezone learns it once, keeps it
  encrypted, then reaches the gateway on the local network only.
- The web UI works behind a reverse proxy that publishes it under a path
  (`https://nas.local/breezone/`), with `BREEZONE_BASE_PATH` when the proxy keeps that path in the
  requests.

### Fixed

- Tasmota 16 is read and found on the network again: it answers only requests that say where they
  come from.
- The HomeKit, ESPHome and EZVIZ modules come with a higher version, so that installations that
  kept their first version get their latest changes: a paired gateway shows as already added in the
  network scan, and the Ecometer points to its Netatmo account.

## [0.13.0-beta.4] - 2026-11-26

### Added

- Anker SOLIX Smart Plug Gen 2 and Smart Meter Gen 2, read locally through the Modbus TCP their app
  turns on: the plug's state, power and energy, switched on and off; the meter's power (per phase in
  three phase), the energy drawn and returned, and its second set of clamps when used. The network
  scan finds them.
- Deye micro-inverters (SUN-M200G4, SUN600 to SUN2000G3), read locally through the Wi-Fi logger
  built in: the inverter and each of its inputs. The logger's serial number is read from its web
  page when not typed; when the logger closes its port, its web page still gives the power and the
  production. Read only.
- The Anker SolarBank 2 and 3, through Anker's cloud (Anker gives them no local access), with the
  account of the app in Settings › Accounts: the battery's charge, what it charges or gives back,
  its panels and what it sends to the home, every minute. A second account the system is shared
  with keeps the app logged in. Read only.
- A battery type of device, with its charge, its state (charging, discharging, idle), its panels and
  what it sends to the home; it takes the battery role of the energy page.
- Delta Dore Tydom gateways, locally, with the MAC address and the password of the gateway: shutters
  (position, stop) and lights (on, off, brightness). Its other devices are listed in the module's
  diagnostic, to be supported next. Modules may now open a WebSocket with headers (module
  interface 1.3).
- The Android widget of a device can switch all the lights of a room, or of the home, at once.

### Fixed

- The devices of a cloud module are linked to the local ones again, by hand or by their name; a
  choice shows it is being sent, then applied or refused.

## [0.13.0-beta.3] - 2026-11-25

### Added

- The history Breezone missed while it was stopped, or while a device could not be reached, is
  taken back from the hardware that keeps its measures: only what it measured, never an estimate.
  Shortly after a start, then every hour, the gaps of the last seven days are filled, the counters
  joining what was recorded, and the activity feed says it. The Shelly module 1.2.0 gives the
  minutes a Pro 3EM in single phase keeps (some seven weeks of them). Modules declare it with the
  call `history` (module interface 1.2).
- An automation can be deleted from its editor, next to Save.

### Changed

- The action of the charger in the automations charges "up to" a profile or at the charger's
  maximum: no profile is needed for the latter, and the recipes "off-peak hours" and "blue night"
  use it when there is no profile yet (they no longer say "do not charge" then). Their descriptions
  are clearer.

### Fixed

- The friezes of the charging profiles page no longer show a broken frame when a stretch is
  pointed at.

## [0.13.0-beta.2] - 2026-11-24

### Changed

- A charging profile is now a power only: up to some kW, or the charger's maximum, with a colour.
  When a charger charges is up to the automations: their action "charging of the charger" tells it
  to follow a profile, not to charge, to charge on the solar surplus (following it up to some kW,
  or at a fixed power once the surplus is over a threshold, the rest from the grid), or to leave it
  to the charger's own app. The profiles of before (kinds of day, slots, calendar) are removed by
  this update: make the profiles again, then the automations with the recipes of Charging ›
  Profiles (off-peak hours, blue nights of Tempo, solar).
- The page of the charging profiles shows what the automations plan, a frieze for each one (a day
  of each kind of the tariff it names, and the other days); a stretch opens its automation, and
  those without a set time are listed apart. The charging screen (web and app) tells what the
  charger follows and which automation chose it, with the next three days; the profile is no
  longer chosen there by hand.
- With the schedule of the charger's own app switched on, the automations of Breezone leave that
  charger alone (they are shown paused, and fail with that reason).

### Added

- Mobile app: a search and filters by part of the home when adding a card to the home screen of
  the app (cards, rooms, devices and charts, added in one touch).
- Mobile app (Android): widgets for the phone's home screen: a zone of the air conditioning (its
  setpoint and power), energy now, the electricity price of the day, a device (a light, a plug, the
  charger) and scenes. What each one shows is chosen when it is placed; it is read again about every
  30 minutes, after each of its buttons, and when leaving the app.

## [0.13.0-beta.1] - 2026-11-24

### Added

- Access tokens: a user creates them in Settings › Connected devices for an assistant or a script,
  which then signs in without the password, with the rights of that user. A token is shown once,
  can be revoked at any time, and is removed when the password changes.
- An MCP server (`/mcp`): an assistant (Claude, ChatGPT…) reads the state of the home, drives the
  zones and the devices, writes routines, automations, Airzone schedules and timers, and installs
  modules for an administrator, through the API and its rights. The web UI gives the command to
  add it to Claude Code.
- A QR code connects a phone: the web UI shows it for oneself (Connected devices) or for a user;
  scanned with the phone's camera, it opens the app with the server and the username filled in
  (never the password). It can be copied as a link, downloaded or shared.
- The app has a card of today's electricity price: the price now, the next change, the slots of
  the whole day on a band, and the Tempo colours. The price route gives the periods of the whole
  local day with `today=true`.

## [0.12.0] - 2026-11-23

The first stable release of 0.12: everything of its betas below, above all the hardware and the
online services driven by modules shipped with Breezone (and a library to add more), the
charging profiles of the car (off-peak hours, Tempo days, solar surplus, « charge now »), written
from the web and the app, and what follows.

### Added

- Automations can follow the stretches of the electricity tariff, whatever it is: a condition
  "the tariff is in" a kind of day and/or a slot (today, or tomorrow's kind of day), and a trigger
  "the tariff comes into" one, chosen among those of the tariff of the home (a blue day, the
  off-peak hours…).
- An automation can turn the solar surplus on or off for a device of its list.
- Modules bring their own conditions to the automations (the `conditions` of their manifest, a
  new service contract `conditions@1`): yes/no and choices as conditions and triggers, numbers as
  measures. The RTE module gives today's and tomorrow's Tempo colour and the red and white days
  left in the season.

## [0.12.0-beta.11] - 2026-11-23

### Added

- The charging profiles are written from the mobile app too (Recharge › Manage profiles, for the
  administrators): from a template, slot by slot, with their calendar and Tempo colours.
- The schedule of the charger's own app (V2C Trydan) can be turned off from its settings, so that
  only the Breezone profile decides when it charges.

### Changed

- A charger follows the solar surplus by its charging profile, no longer by the list of the
  surplus: a charger that was in it now follows a "Solaire" profile with the same currents, and
  takes the surplus before the other loads. Its guarantee is to be made again with a schedule
  (the activity feed says so). The mode of the charger on the charging page is gone.

### Fixed

- Mobile app: the boxes of the energy now take the same height, drawing from the grid is no
  longer said under its power, and no backslash shows before an apostrophe.
- The image of a release no longer fails now and then while its modules and its server are
  built at once.

## [0.12.0-beta.10] - 2026-11-23

### Added

- Charging profiles: the plan of the week of a charger, written like the prices of electricity
  (kinds of day cut into slots, a calendar by day of the week or by Tempo colour, days from 06:00
  to 06:00). A slot says what the charger does: nothing, charge up to some kW whatever the sun, or
  charge on the solar surplus only. Recharge › Manage profiles writes them, from a template
  (off-peak hours, blue nights, solar) or from the off-peak hours of the contract.
- Charge now: at some kW, without a break, until the car is unplugged, until a time or until some
  kWh more; then the charger follows its profile again.
- The charging page (web and app) tells why the charger charges or not, when it charges next, the
  next three days of its profile, and lets the profile be chosen; the load shedding of the charger
  and its lock are among its settings.
- Automations: two actions for a charger, give it a profile and charge now. The Tempo colour of
  today or tomorrow can be read in a rule as soon as a charging profile follows it.
- The recipe "Solar surplus: charge the car" makes the charger follow a "Solar" profile.

### Changed

- The solar surplus steering is set among the automations; the energy page shows what it runs.
- A charging profile acts even without a grid meter; only its solar slots wait for one. A charger
  that sets its own current (its load shedding) keeps doing so when a profile or a charge now
  starts it.
- The Airzone WebServers are spoken to by a module shipped with Breezone (`airzone_local`), like
  the other hardware; the installations, zones, history, Airzone Cloud, schedules and the links
  between servers stay as they are.

### Fixed

- A module sent again in the same version runs its new code at once, without a restart.
- A charger stopped, started or resumed by hand (from Breezone, from its own app or its button) is
  no longer paused or started again by the solar surplus or its guarantee: the surplus takes it
  back once the car is unplugged, or when it is given back to it. A charge that starts by itself
  when the car is plugged in still waits for the sun.
- EZVIZ: the rings just after midnight are no longer missed (the day of the server, not UTC).
- Mobile app: two half cards side by side on the home really take the same height (the solar and
  home cards, one with a line more than the other).
- Mobile app: the kinds of devices a server brings after an update are shown without restarting
  the app; the colour of a device of an unknown kind can be chosen.
- The charging curve no longer shows a solar surplus at night (the charger and the grid meter are
  averaged over windows that do not quite match).

## [0.12.0-beta.9] - 2026-11-22

### Changed

- The drivers compiled into the server are gone: the modules shipped with Breezone drive all the
  hardware and the online services (Airzone stays part of the core). Nothing to do: the sources,
  accounts and pairings are kept, and the modules were already the ones running since the betas
  of 0.12.
- The network search asks the modules what they find, with the same details as before (model,
  serial number, firmware, what to do to add it); the HomeKit accessories are told by what they
  announce, without connecting to them.
- Settings › Accounts and services lists the modules by name, after the Airzone account.

### Fixed

- Forecast.Solar could not be connected from Settings › Accounts and services.
- A module that waits for its hardware (the key of a Renson unit, checked in a few seconds) was
  stopped after 10 seconds: only the time it computes counts now.
- Netatmo and EZVIZ show again what their account reaches (homes, devices); a refused password or
  key is told as such, no longer as a service that does not answer.
- Linky: the history of the past year is there as soon as the account is connected.

## [0.12.0-beta.8] - 2026-11-22

### Fixed

- Forecast.Solar: after the service refuses (12 requests an hour from one address, every server
  behind it together) or fails, the forecast is no longer asked again at each reading, but at the
  time the service says (an hour without one, ten minutes after a failure); the last forecast is
  kept across restarts, so that a restart does not ask again.
- Memory shown for the container: the backup of the database taken before an update no longer
  stays in the system's file cache (it is only read to go back).
- Library of modules: the modules published for an earlier version of Breezone load again (a call
  added to the interface no longer refuses them), and a module that needs a newer Breezone is no
  longer offered to an older one. Tasmota 1.0.1 replaces a 1.0.0 that no server could load.

## [0.12.0-beta.7] - 2026-11-22

### Added

- ESPHome and HomeKit come as modules shipped with Breezone too, in place of their drivers compiled
  in: ESPHome nodes in clear or encrypted, HomeKit accessories (Legrand, VELUX…) with their shutters,
  switches and remotes. Paired accessories and existing sources are kept as they are, without
  pairing them again; removing a HomeKit source still removes Breezone's own pairing from the
  accessory.
- Library: it comes first in Settings › Modules, lists the modules shipped with Breezone, and has
  a search field.
- Mobile app: the energy flow of the home now, as on the web; a Modules card in the settings of
  each server (administrators); the controls of the kinds of devices this version does not know,
  as their module describes them (on the web too).

### Fixed

- Memory: each source of a module took about 2 MB more than needed; a server with a few sources
  of modules uses about a third less memory.
- Pairing a module: a wrong code or a refused entry is told as such, no longer as hardware that
  does not answer.

## [0.12.0-beta.6] - 2026-11-22

The 0.12.0-beta.5 published before was built from the wrong commit (it said 0.12.0-beta.4, so the
self-update refused it): this is the same content, released properly.

### Added

- Loadable modules: the drivers of the hardware and the online services become modules in
  WebAssembly, signed like Breezone's updates, loaded only when a source uses them, each in its own
  sandbox (memory and time limits, only the addresses its manifest allows, local network or named
  hosts). A module that misbehaves puts only its own source in error.
- Modules shipped with Breezone, in place of the drivers compiled in (which take over if a module
  cannot start): Tasmota, Shelly (its WebSocket heard at once), V2C Trydan, Forecast.Solar,
  Reolink, Hoymiles, TP-Link Kasa and Tapo, Philips Hue, Renson Healthbox, RTE (colour of the Tempo
  days), the weather (Open-Meteo, MeteoAlarm), Linky (Conso API), Netatmo and EZVIZ. Existing
  sources and accounts are kept as they are.
- Library of modules: Settings › Modules › Library lists the modules that work with this server,
  from Breezone's own source and from sources an administrator adds (each with its own key);
  installing, updating (confirmed, with a way back) and removing a module.
- The network search also finds the hardware of modules not installed yet (by HTTP and mDNS) and
  proposes to install their module.
- Accounts of modules: Settings › Accounts and services shows the form of a module's account from
  its manifest; OAuth accounts are renewed by Breezone, which keeps the new refresh token.
- Schedules kept by the hardware: a source whose module offers them shows them in its detail, and
  they are added, changed and switched on or off from there (the same model as the Airzone
  schedules: devices, days, time, action, optional end).
- Solar forecast curves: the solar page, the home cards and the automations show what the panels
  should produce.
- Writing a module: a kit (`modules/sdk`) with a test bench, a guide in `modules/README.md`, and a
  folder of modules in development (`BREEZONE_MODULES_DEV`, development builds only).
- Development: `scripts/dev.sh --shipped` runs the shipped modules as the image does; every option
  of `dev.sh` is described in `CONTRIBUTING.md`. The installation guide moved to
  `docs/installation`.

### Changed

- Automations: up to 12 actions in each branch (8 before); the editor says when the limit is
  reached, and why there is no « Afterwards » for a trigger that is a moment (a time, a sunrise).
- App, a shutter's page: the shutter itself is the control. Drag it, and its edge follows the finger,
  or tap where it should stop; its state is written on it. The side bar and the line under it are
  gone, and the Open / Stop / Close buttons keep their label on one line. A shutter moves smoothly
  to its target.
- iOS: the bundle identifier is `io.monkeypatch.mobile.breezone`.
- Build: the Docker image compiles only what changed (the compilation caches are kept, by the CI
  too), and a full build takes minutes instead of most of an hour. A release whose tag is not the
  version of the server, or has no section here, now stops before anything is published.

## [0.12.0-beta.4] - 2026-11-20

### Fixed

- Matter bridge: on a host without IPv6 on its network (Matter needs it), the bridge stopped with a
  bare `StdIoError`; the log now says which interfaces were seen and that IPv6 must be turned on. The
  bridge is announced on the home network, never on a Docker, bridge or VPN interface, and
  `BREEZONE_MATTER_INTERFACE` (`eth0`…) chooses the interface when needed.
- App, home: two half cards side by side take the same height (the solar card, with its line
  for today, was taller than the home one).

## [0.12.0-beta.3] - 2026-11-20

### Added

- Matter bridge, experimental (ADR 0015), off unless `BREEZONE_MATTER=1`: Breezone answers as a
  Matter bridge, and the lights it knows (up to 8, on and off) can be added to Google Home (Nest Hub),
  Apple Home, Alexa or SmartThings and driven from them, in local; a light switched in Breezone is
  told to them. The codes to add the bridge are written in the log; its fabrics are kept in
  `<data>/matter`. It uses the test identity of the Matter standard for now.
- The small curves (overview, energy figures, zones, ventilation) tell, under the mouse, the time
  and the value of the point, as the large charts do.
- Play Store listing: seven screenshots of the app (French and English) in
  `fastlane/metadata/android/*/images/phoneScreenshots`, at the 2:1 ratio the store accepts.

### Fixed

- App: the decimals follow the language (« 4.0 kW » in English, « 4,0 kW » in French and Spanish),
  and the power axis of the day's chart reads in kW.

### Changed

- Colours: the heating orange leans to red, apart from the solar yellow, on the web and in the app;
  the selected period of the energy page and the selected chips of the app take the accent (teal).
- Screenshots of the README, of the showcase site and of the store made on a fresh demonstration
  home (« Maison », Annecy): no place nor data of a real home; the example city in the forms and the
  API is Annecy.
- Development: `BREEZONE_DEV_DATA` gives `dev.sh` another database (`--reset --modules` on it: a
  fresh demonstration home, for the screenshots).
- Forecast.Solar is set in Settings › Accounts and services, as the online service it is (like the
  weather), no longer added as a module by hand: the panels (peak power, tilt, orientation) and an
  optional key; connecting it adds or sets again its module, removing it removes the module, and
  its switch stops it. A module added in 0.12.0 betas keeps working and is set again at the next
  connection.

## [0.12.0-beta.2] - 2026-11-20

### Added

- Development: `./scripts/dev.sh --modules` starts one fake module of each kind (Shelly, Philips
  Hue, V2C Trydan, Renson, Tasmota, ESPHome, Forecast.Solar), adds them with 30 days of history:
  every kind of device to try Breezone with, and the screenshots of the README.

### Changed

- README: new screenshots of the web UI, one per kind of device (overview, air conditioning,
  energy, lights, shutters, ventilation, charging, modules).

### Fixed

- Overview: the sensors (temperature, humidity, CO₂…) show their readings on their line.
- Lights: the percentage stays readable when the bar of a light is half filled (web and app); the
  product of a Tasmota or ESPHome light is named as it should be.
- The ESPHome driver passes the checks of the continuous integration (clippy).
- Add a module: the search no longer offers to pair a Legrand Ecometer through HomeKit, which gives
  nothing there; it leads to the Netatmo account, where its measures come from.

## [0.12.0-beta.1] - 2026-11-20

### Added

- New integrations, all local except the forecast:
  - **ESPHome**, by its native API (port 6053, encrypted with the device's API key, or in clear):
    a connection kept open, each change pushed by the device; switches, lights (brightness, white,
    colours), covers, power sensors and the air sensors (temperature, humidity, pressure, CO₂,
    illuminance).
  - **Tasmota**, by its HTTP API: relays, lights, energy metering, air sensors.
  - **TP-Link Kasa and Tapo** plugs, power strips and bulbs: the old Kasa protocol (port 9999)
    or KLAP with the TP-Link account (it only opens the local session); power and energy of the day.
  - **Reolink** cameras, doorbells and NVR: motion and what caused it (person, vehicle, animal),
    the picture, and a doorbell's ring as a button press for the automations.
  - **Forecast.Solar**: the solar production expected now, today, still to come and tomorrow.
- The search on the network finds ESPHome and Tasmota modules, Kasa plugs and Reolink cameras.
- Settings › Modules: a module whose driver asks more than its address (credentials, a key, its
  panels) is added with a form, and a « Settings » card changes them later; passwords and keys stay
  encrypted on the server and are never shown again.
- New traits `environment.sensor@1` and `solar.forecast@1`; new device types « Sensors » and
  « Cameras ».
- Mobile app, home: the cards of the web overview that it lacked: a light or the lights of a room
  (brightness, white, colours), the price of the kWh with the Tempo colours of today and tomorrow,
  a measure with its curve of the last 24 hours (the setting of a device card), and the chart of
  the ventilated rooms (one measure, one curve per room).
- The licences of the software Breezone includes: those of the server's crates and of the web UI's
  packages in `third-party-licenses.txt`, linked at the bottom of the menu; those of the app's
  libraries in its Settings › Licences. Breezone's own licence is in the Docker image.
- Weather: « Weather data: Open-Meteo.com » under the forecasts (web and app), as Open-Meteo asks.
- Energy page of the app: Day, 7 days, 30 days, Year and 5 years as on the web; the day's curve goes
  to the previous or next day, or any day chosen in a calendar; the other periods in bars.
- Mobile app, home: the wave turns in the middle while the home loads, instead of « Installation
  not found ».

### Changed

- Mobile app: the demonstration has the modules too: lights and their scenes, shutters, the solar
  production, the grid, a water heater and a charger on the surplus, ventilation room by room, a
  remote, the weather and a few automations; their measures follow the time of day.
- Showcase site and README: Breezone is presented as a simple home automation, its source code
  available (« au code ouvert », not « open source », as its licence is), with the list of its
  integrations; new screenshots of the app, taken in its demonstration.
- Settings › Accounts and services: a grid of small tiles (state, a line, the switch), four by row
  on a wide screen; the steps and the credentials of an account open in a dialog on a click.
- Settings: the tabs in a new order (Breezone first), « Devices » renamed « Connected devices ».

## [0.11.0] - 2026-11-19

The first stable release of 0.11: everything of its betas below (linked accounts and services,
Netatmo · Legrand, EZVIZ and the cameras page, the configurable overview and mobile home, the
solar surplus for the air conditioning…), and what follows.

### Added

- Overview: a small block « Price and Tempo colour » (a quarter of a row): the price of the kWh
  now, its slot, and the colour of today and of tomorrow.
- Overview: a block « Light or room, brightness and colours », as the detail of the lights page:
  its big brightness bar, the white temperature and the colours (each can be left out), for one
  light or for all the lights of a room at once.
- Overview: a chart of the ventilated rooms (section Ventilation): one measure (humidity, flow,
  CO₂, temperature, VOC, level) of every room, one curve each, over 24 hours or 7 days; a curve
  hides by its legend.
- Solar surplus steering: a zone of the air conditioning can follow the surplus, in the same order
  of priority as the charger and the relays. It heats to its setpoint when it is cold outside and
  its system heats, cools when it is hot and its system cools, and is put back as it was when the
  surplus runs short; a zone set by hand is left alone. Programmations show the steering as a card
  of its own (set on the energy page), and an automation that drives a device it runs too is
  flagged on both sides. The recipe « heat or cool on the surplus » waits for the car to be
  unplugged (the charger first).

### Fixed

- Overview › « Add a block »: the air quality of a zone is offered only for the zones whose sensor
  measures it; the others showed an empty preview (their card stays hidden without a measure).

## [0.11.0-beta.44] - 2026-11-19

### Added

- Overview: the « Device » block of a measure can show its curve of the last 24 hours, its value
  large, as the figures of the energy page. In « Add a block », each component has a fine frame,
  so that its name goes with its preview.
- Netatmo · Legrand: in the card « Matching with your devices », a device of its own (a line of
  the Ecometer…) is named there as one wishes; the name Netatmo gives it shows below when it differs.
- Energy › « Measured devices »: each measure tells the module it comes from (Shelly, Hoymiles,
  Legrand Écocompteur…), two measures may bear the same name.

### Fixed

- Overview: the block of a shutter, a light, a ventilated room or a zone is as high as the others
  of its row (the shutter's window in the middle, its buttons below).
- Automations and scenes: those of the modules alone (shutters, lights…) are this server's: they are
  no longer shown on an installation reached through another server, as if they were its own (one
  rule, one switch, on both). Web and mobile.
- The lists of choices open below their field and keep where they are scrolled: aligned on the
  chosen item, they jumped back to it at each refresh of the page (every few seconds).
- Settings › Modules › Airzone: the dot of the module only counts this server's installations (one
  reached through another server no longer turns it orange), and the card « Your installations »
  lists them again (this server's were all left out). It now shows only when there is something to
  link: an installation of the Airzone account not reached yet, or a WebServer in none of them.

## [0.11.0-beta.43] - 2026-11-18

### Fixed

- The mobile app builds again: the types generated for the button's new « press » action no
  longer declare `ButtonPress` twice (the enum of the press is `ButtonPressValue`).

## [0.11.0-beta.42] - 2026-11-18

### Added

- A remote (`button@1`, such as a Legrand remote switch through HomeKit) can be added to the
  overview with the « Device » block: its buttons are pressed from there, each starting the
  automations set on it, and each tells which ones. A press from Breezone does what a press on the
  remote does for Breezone; what the remote does in its own app (Legrand) is not asked.

### Fixed

- Netatmo · Legrand: the lines of the Ecometer (NLE) show their power. Netatmo gives none in their
  status: it is now the mean of their last whole half hour, from their measures (read every
  10 minutes; Legrand tells them late).

## [0.11.0-beta.41] - 2026-11-18

### Added

- EZVIZ account (Settings › Accounts and services), with the user name and password of the EZVIZ
  app (no developer key), two-step verification by code. Its module comes with it: the cameras
  and doorbells, online or not, their last event and its picture (decrypted with the verification
  code of the cameras), and a « Cameras » page. A ring of the doorbell is a button press: it shows
  in the activity and can start an automation.

### Fixed

- Automations: two rules whose conditions cannot both be true (outdoor below 14° and above 25°,
  « Salon · Mode : Heat » and « … : Cool »…) are no longer said to contradict each other; what one
  does otherwise still counts.

## [0.11.0-beta.40] - 2026-11-18

### Added

- Netatmo · Legrand: each device of the cloud is matched with its local device by the words of its
  name (« Volet roulant salon institut » is « Volet Institut »: the words that only name a kind,
  shutter, roller…, are left out), and can be set by hand in the module's card « Matching with your
  devices »: same as a local device, a device of its own, or ignored. The duplicates made before go.
- Any device of any module can be ignored (Settings › Modules, the hidden-eye button of its row):
  it leaves Breezone, and the card « Ignored devices » brings it back. Each line of the matching
  card shows its last reading (power, position, on/off) to tell the Ecometer's lines apart.
- Settings › « Accounts and services »: the weather (Open-Meteo, MeteoAlarm) is a linked service,
  each account or service has a switch to turn it off without forgetting it (the Tempo colours
  then come from the public relay, the Netatmo module stops…), and a search narrows the list.

## [0.11.0-beta.39] - 2026-11-18

### Added

- Netatmo · Legrand module (cloud), added with the Netatmo account: the lines of the Ecometer as
  energy measures, and what the gateway does not give HomeKit. A device the local modules already
  have (same name and kind) is not repeated: it stays driven locally and goes through the cloud
  only for what the local cannot do, or when the local does not answer. A Legrand shutter can now
  be stopped midway (the stop button shows), through the cloud.

## [0.11.0-beta.38] - 2026-11-18

### Added

- Automations: the recipe “Solar surplus: heat or cool the home” — rather than giving the surplus
  back to the grid, heat the rooms chosen when it is cold outside (or cool them when it is warm) up
  to the temperature wanted, and put each room back as it was once the home draws from the grid
  again. A form sets the rooms, the two temperatures, the outdoor thresholds and the surplus; one
  rule per Airzone system, each following the mode of its own system (never changing it).
- Linked accounts (Settings › Linked accounts, administrators): a connection to an online
  service, always on top of what Breezone reads locally, its secrets encrypted on the server. The
  Airzone Cloud account moves there without asking anything again. New ones:
  - **RTE**: the official colour of the Tempo days (the public relay stays when there is none, or
    when RTE fails);
  - **Linky** through Conso API: what Enedis measured, day by day and per half hour, read every
    6 hours, with its cost at the tariff (each half hour at its price), and how much the modules
    measure of it; a “Linky consumption” block for dashboards;
  - **Netatmo · Legrand Home + Control**: connected with one's own Netatmo app (client id, secret and
    a refresh token from its token generator, nothing to open to the internet); Breezone renews the
    access itself and shows the homes, rooms and modules it reaches.
- Dashboards: a “Self-consumption / autonomy” figure, the two side by side (“47 % / 13 %”), on its
  own or ticked in the figures of the period (not shown unless chosen).

## [0.11.0-beta.37] - 2026-11-18

### Added

- Airzone schedules can be switched off all at once (web and app, administrators), so that
  Breezone's automations and schedules do not compete with them: those that were on are switched
  off in Airzone, and only they come back on when switched on again. While they are all off, the
  section is folded; one switched on again, even in the Airzone app, unfolds it.
- App: the automations of Breezone come first in Schedules, the Airzone schedules after.
- Settings › Modules: a Philips Hue bridge and a HomeKit accessory (Legrand, VELUX…) can also be
  added by their address (the bridge's button, or the accessory's code, as when found).
- Dashboards: a “Grid cost / solar gain” figure, the two side by side (“1,19 € / 0,10 €”): what was
  bought from the grid, against what the solar saved or sold. Added on its own or ticked in the
  figures of the period (not shown unless chosen).
- App: the page shortcuts of Home can show some pages only (chosen in the card's settings), and a
  single page can be added as a half card of its own.


### Changed

- The network searched for modules defaults to the one of the hardware already added (WebServers,
  modules) when the server runs in a container, instead of asking for it.
## [0.11.0-beta.36] - 2026-11-18

### Added

- Dashboards: the figures of the period are shown in the order chosen — in the block's settings,
  each figure ticked moves up or down.
- Dashboards (web and app): an “Empty space” block, a cell left empty (¼, ½ or a whole row), to set
  a block apart on its own row without changing its size; seen only while arranging.

## [0.11.0-beta.35] - 2026-11-18

### Fixed

- HomeKit gateway unreachable after updates (“timed out, before the session was set up”): the
  search for lost sources no longer opens connections to the HomeKit accessories already added
  (they are found through mDNS only), so it no longer uses up the few connections of a gateway; a
  source is no longer taken for lost right after a restart (it is given 3 minutes to answer); and
  the server ends its HomeKit sessions cleanly before it stops or restarts on a new version.
- The web interface no longer names a brand of NAS: the image is updated “from your container
  manager”, and the hint for a reverse proxy without WebSocket gives the headers to add (Upgrade
  and Connection).

## [0.11.0-beta.34] - 2026-11-18

### Added

- Dashboards: “Add a block” shows every component of the home as it looks, by section on the left
  (overview, rooms, types, devices, charts, energy, climate, lights, charging, solar, ventilation)
  and their live previews on the right; a component is then set up beside its preview.
- Dashboards: the parts of the other pages as blocks — a zone's history and its air quality, the
  Hue scenes, the charger and its power, the solar production of the day and day by day, the
  micro-inverters and their panels, the house's ventilation. Each figure of the period
  (production, consumption, grid, self-consumption, autonomy, cost, solar gains, battery) can be
  added on its own.
- App: the same parts as cards of Home (zone history and air, charger and its power, solar
  production, micro-inverters, ventilation), and card settings: the devices of a room or a type
  the card shows (asked as soon as one is added), the scenes, the measures and period of a chart.

## [0.11.0-beta.33] - 2026-11-18

### Added

- App: a bottom bar with every page of the installation shown (Home, Climate, Energy, Solar,
  Charging, Lights, Shutters, Ventilation, Routines, Schedules, Settings); it scrolls sideways when
  they do not all fit. The installation chosen is kept from one launch to the next, and the list of
  installations opens from the title of Home.
- App: Home is made of cards each user arranges on the phone, apart from the web's overview (the
  server keeps it as the dashboard page `mobile`): page shortcuts, weather, presence, an energy
  figure, energy now, today and by use, climate zones, a room, a type of devices, a device, a chart,
  scenes. Arrange moves, resizes (half or full width), removes and adds cards; “Back to the
  suggested view” forgets them. The cards reuse the rows and cards of each page (a light and its
  brightness, a shutter and its buttons, a zone and its setpoint).

### Fixed

- A source that does not answer is no longer asked again every few seconds: once offline, it is
  read twice as late after each failure, up to every 5 minutes (“Test” still reads it at once), so
  that a struggling device — a HomeKit gateway after a restart of the server — can recover.
- HomeKit: the remotes are listened to only once the gateway answered a reading, so that a starting
  server no longer opens two sessions at once on a gateway that may still hold the previous ones.

## [0.11.0-beta.32] - 2026-11-17

### Added

- Automations: an action on a group — all the devices of a type in a room, or in the whole home
  (“Shutters · Living room”, “Shutters · whole home”) — offered at the top of each type in the list
  of devices. The devices are found at each run, so one added later follows; driving a group needs
  control of the whole type or room.

### Changed

- Modules › Airzone no longer shows the installations of another Breezone server, nor a way to add
  one: servers are linked, and what they share chosen, in Settings › Servers only.
- Solar: the “Production per panel” chart goes back day by day, like the energy curve.
- Automations and scenes: a shutter sent to 0 % reads “Close”, to 100 % “Open”, and “Open to 40 %”
  in between, instead of “Open to (Opening 0 %)”; a relay reads “Switch on” or “Switch off”.
- In the automations, a device of a module can be driven by any user who controls it (fine-grained
  rights), not only by an administrator.

## [0.11.0-beta.31] - 2026-11-17

### Added

- Fine-grained rights: the devices of the modules (Shelly, Hue, shutters, ventilation…) are given to
  a user apart from the installations — all of them, those of a room, of a type or one by one,
  read-only or with control (the widest wins), in Settings › Users › Access and rights. A device not
  given is not shown; a device given read-only is not driven, nor by a scene or an automation. The
  energy of the home needs the Energy or Solar type. Kept in the configuration backup.

### Changed

- A new user is given no device of a module by default (as for the installations); the users there
  were keep seeing them all, read-only.
- Overview: the curve of an energy block stays inside its card instead of being cut by its corners.
- Modules › Airzone shows only the installations this server reaches on its own network: one shared
  by another Breezone server is shown as such, with a link to Settings › Servers, and is no longer
  counted, edited or added from there.

## [0.11.0-beta.30] - 2026-11-17

### Added

- Overview: a block with the price of electricity now, the next 24 hours and the Tempo days, for
  an installation of the server that has the tariff.
- Every page becomes a dashboard, starting with Energy: “Edit” lets one move, resize, remove and
  set up its parts (figures of the period, live flows, curve of the day, energy day by day, breakdown
  by use, measured devices, surplus steering, electricity price), for oneself or, for an
  administrator, for everyone, as on the overview. These parts can be added to the overview too,
  listed by page. The figures may show a curve in each tile and their amounts in euros (with a
  tariff).

### Changed

- Edit mode: the blocks are outlined with a dashed line.

### Fixed

- Electricity: each installation (the home, an office…) has its own contract and prices, set in
  Settings › Electricity for the installation chosen; the energy costs, the price block and the
  automations follow them. What was set goes to the first installation of the server.
- Tempo: the colours of the days are read as soon as a contract follows them, instead of up to half
  an hour later.

## [0.11.0-beta.29] - 2026-11-17

### Added

- Energy: what the home cost (each quarter of an hour at its price, plus the day's share of the
  subscription) and what the solar panels earned (production used on the spot, and what was sold at
  the buy-back price), for the day, week, month or year shown. The price now sits at the top of the
  page.
- Tempo: the colour of today and tomorrow, and the red and white days left in the season, read from
  the public relay api-couleur-tempo.fr (RTE's data, no account) while a tariff follows colours; the
  prices and costs of each day follow its colour.
- Electricity, EDF's regulated offers (Base, Off-peak hours, Tempo): the prices come from the open data
  of the CRE, for the subscribed power, with every past grid on its date (back to 2016), read again
  every week; the off-peak hours of the home are set in the contract. A custom offer starts from the
  prices shown.
- Automations: the price of electricity now (“when the price goes above…”, “if the price is below…”
  for the off-peak hours) and the colour of today's and tomorrow's Tempo day (“when tomorrow is
  red”), with a recipe that warns of a red day.

## [0.11.0-beta.28] - 2026-11-17

### Added

- Settings › Electricity (administrators): the contract of the home (country, supplier, subscribed
  power, offer) and its prices, set visually. An offer (Base, Off-peak hours, Tempo, Custom) fills
  the grid with its slots and indicative prices to check on the bill. Each profile of day is a bar
  of 24 hours: tap a slot for its name and price, drag a limit (by half hour), split or merge. The
  calendar picks a profile per day of the week, or per announced colour, and when the day starts.
  New prices start on a chosen day; the history lists them. The price now and the next 24 hours sit
  at the top.

## [0.11.0-beta.27] - 2026-11-17

### Changed

- Overview, energy blocks: one figure with its curve of the day at the bottom, or several figures
  side by side in one block (solar, home, battery, grid), as chosen in its settings.
- Overview, settings of the blocks: only what the home has is offered (no battery without one; the
  solar surplus, charts and scenes only when there are some), and a flow it has no measure of is
  left out of a block.
- Overview, charts: several curves of a device in one chart (temperature, setpoint, humidity…), and
  the outdoor temperature, added as chips; an air-conditioning zone may show its comfort day by day
  instead. Charts are compact (the comfort of the week in one small chart), or as tall as on their
  page, as chosen in their settings.

- Electricity price (server): the contract of the home (country, supplier, offer, subscribed power)
  and its dated tariffs (subscription, profiles of day cut into slots of clock time, a calendar by
  day of the week or by announced colour, a day that may start at 06:00 as Tempo's), the price now
  and the stretches of the next hours (`/api/energy/tariff`, `/api/energy/contract`,
  `/api/energy/tariffs/{day}`, `/api/energy/price`); kept in the configuration backup.

### Fixed

- Overview: an installation without energy measures (only air conditioning, or on another server)
  no longer shows the solar, home and grid figures of the home, nor its solar surplus.

## [0.11.0-beta.26] - 2026-11-17

### Changed

- Overview: a room card only shows (a device is driven from its own block): each line says the state
  of its device (a shutter drawn at its position, a light or the air conditioning lit), and may show
  its curve over 24 hours. A device block is the full card of its page (a shutter, a light, a zone, a
  valve of the ventilation), with its controls. A chart offers only the measures that have a history.
  The lists of devices and rooms are grouped by type, with their icon.
- More icons for the rooms (kitchen, vegetable garden, terrace, workshop, fireplace, pets…), and
  names that suggest them.

### Fixed

- Overview: a shutter's line showed nothing of its state.
- The history of an Airzone zone is read like that of any device (`/api/devices/{id}/history`): its
  temperature, humidity and setpoint. `GET /api/devices/charted` lists the devices with a history.

## [0.11.0-beta.25] - 2026-11-16

### Added

- Overview of an installation (menu « Vue d'ensemble »), as a dashboard of blocks: energy figures
  (solar, home, battery, grid), the solar surplus, a card per room or per type of device with its
  switches, a single device, a chart of a measure over 24 h or 7 days, the weather, the scenes.
  Without any set, it is composed from the rooms and devices, by room or by type. « Modifier »
  arranges it: blocks dragged into place (or with the keyboard), a quarter, half or full row,
  settings, added or removed. Each user saves their own; an administrator of the installation saves
  the one everyone sees, and a user can go back to it. The defaults go with the configuration backup.

## [0.11.0-beta.24] - 2026-11-16

### Changed

- Ventilation: a room is judged as the Renson app judges it, by the unit's own index of the room
  (up to 40 good, above 100 bad), with its cause (`air_quality_index`, `main_pollutant` in
  `ventilation.room@1`). Every room was "bad" as soon as its humidity passed 75 %.
- Ventilation: the temperature of a room is no longer shown: the Healthbox measures it at the unit,
  on the extract air (cold or hot in the attic). It keeps its history, named "Temperature at the unit
  (extract air)".

### Fixed

- Renson Healthbox, with the API key: the VOC of each room are also read from the value Renson
  documents (`voc_calc_embedded`), not only from `concentration` as firmware 2.6.9 gives it.
- Ventilation: the VOC of a room show as a whole number (one decimal under 10 ppm), like the CO₂.
- Renson Healthbox, « Diagnostic »: it holds the unit's raw answers (each sensor, each room's own
  air quality index), without the address of the home. It held nothing.
- HomeKit: a model that already names its maker no longer repeats it ("Legrand Legrand Ecometer").

## [0.11.0-beta.23] - 2026-11-16

### Fixed

- Modules, « Rechercher »: it says what the network announces of the device. Announced at the same
  address but refusing connections: restart it; announced as not paired (it was reset): pair it
  again. It said "not found on the network" whenever the module did not answer.

## [0.11.0-beta.22] - 2026-11-16

### Changed

- Activity shows the installation chosen only: its state, its events, and those of no installation
  (the server, security, presence…). Timers and scenes now say which installation they act on (a
  scene across installations or with devices of the modules stays shown everywhere).

### Fixed

- HomeKit: an accessory that closes the connection says why. Closed when Breezone shows its key, or
  refused then: the accessory no longer knows Breezone's pairing ("remove this module, then pair it
  again"); closed before: it may be restarting or have too many connections open. It said only
  "Connection reset by peer".

## [0.11.0-beta.21] - 2026-11-16

### Added

- App, Lights: a switch per room turns all its lights on or off.
- App, House: the Charging tile shows a car while a vehicle is plugged in, a bolt while it charges,
  a grey plug while the charger is free.
- Automations, "Afterwards — when it is no longer true": a rule started by a measure, a state, the
  sun on a façade or presence can do something when that trigger no longer holds (back past its
  threshold with the margin, for as long as it took to start): put back as before, or other steps.
  Steps of "Then" still under way stop. Shown in the app.
- Automation recipes "Solar surplus: heat a room" and "Solar surplus: cool a room": they follow the
  mode of the air conditioning instead of setting it.
- Scenes drive every module, not only the Airzone zones: a light, a shutter, a relay, the charger…
  with the same actions as the automations ("+ Device" in the scene editor on the web). A delayed
  action on a device becomes a timer. The app runs these scenes and keeps their device actions when
  it changes their zones. Devices of the modules stay for administrators.
- Each device says whether the signed-in user may drive it (`can_control` in `/api/devices`): the
  web and the app grey out the controls of a device they may not drive, instead of failing.
- Automations written by a newer version (then the server went back) are named to administrators
  (`GET /api/automations/unreadable`), on the web and in the app, and can be deleted. They were
  hidden without a word.
- The app is complete in Spanish (135 texts were shown in French).

### Changed

- The weather and the cities are looked up on the internet only when `BREEZONE_WEATHER` is on: on
  by default in a release build (the Docker image), off in a development build and the tests, so
  that working on the server sends nothing to Open-Meteo or MeteoAlarm. `GET /api/weather` tells it
  (`online`).
- Automations, "put back as before" leaves a device someone changed in the meantime as it is, and
  the history says so.
- The stored secrets (Airzone Cloud password, Hue keys, HomeKit pairings, this server's
  federation key) are encrypted with a key of their own, `data.key` in the data directory, to keep
  with the database. Changing `BREEZONE_JWT_SECRET` to sign everyone out no longer makes them
  unreadable. An existing server writes the key it had into `data.key` at its first start (nothing
  is encrypted again, an older version still reads them); a damaged `data.key` stops the server
  instead of being replaced.
- The main views of the API are described in `server/contracts/views.json`, checked against the
  real answers of the server; the web types are generated from it and the app's models are tested
  with it.

### Fixed

- Zone history: heating and cooling periods, when the installation does not record its demand time,
  are read on the temperature: a zone heats while its temperature rises from below its setpoint (and
  cools while it falls from above it), from the trough to the top. They were guessed from a 0.5°
  gap to the setpoint, which a well-regulated zone never reaches: the web showed none, the app showed
  thin bands at the tops of the curve, the wrong way round.
- App, House: a paused charger, which still says it is charging at 0 W, shows as paused.
- Automations: the values of a state are in words ("Vehicle plugged in", not "plugged"), and the
  number fields of an action show their name in full.
- A paused charger shows the same state everywhere: the app's Charging screen said "Charging" and
  the web's Modules tab ignored the pause.
- Numbers on the Modules tab and the solar surplus follow the language of the app, not the browser's.
- A failed read of the holiday pause no longer lets the automations start.

## [0.11.0-beta.20] - 2026-11-15

### Added

- Solar surplus steering (Energy page): what would go back to the grid runs the charger and the
  plugged loads of the home (water heater, pool pump…) in the order of their priority. The charger's
  current follows the sun between a minimum and a maximum; a load starts after a minute of surplus,
  stops after three minutes without (a passing cloud does not stop it), and a relay stays on at
  least the time set. Each start and stop is in the activity feed.
- Charging page: a charging mode, Manual, Solar or Solar + guarantee ("+20 kWh before 07:00": when
  the sun can no longer make it, the charger charges at its maximum from the grid, just in time).

### Changed

- Automations come first on the Schedules page, above the Airzone schedules.
- Automation editor: a short line says that "and" is a condition (If), next to "Add a trigger (or)".
- Lights: only the selected light is framed by its colour, while it is lit in colour.

## [0.11.0-beta.19] - 2026-11-15

### Added

- Automations go further, without becoming a programming language:
  - several triggers (any one starts the rule); a device that changes state (the charger starts
    charging); dawn and dusk; the sun reaching a façade; the weather (rain within the hour, rain,
    wind, tomorrow's low and high);
  - conditions joined by "and" or "or", with groups ("A and (B or C)"); the sun on a façade;
  - "wait", "wait until… (at most…)", and "put back as before" (settings, charge, boost);
  - an "else" branch, run when the conditions are false;
  - runs in the background, with what to do when the rule starts again while it waits (ignore or
    start over);
  - the history of each rule: its last 20 runs, and why it did not run ("conditions not met: living
    room 19.1 °C");
  - ready-made recipes built with your devices (solar surplus to the car or a room, shutters at
    sunset and sunrise, heat protection, window open, rain coming, light at dusk, ventilation boost,
    frost coming), and "duplicate".
- Automations, the rest of the plan:
  - the buttons of a remote start a rule (any button or one of them, single, double or long press);
  - presence: each user says "I am home" (web and app); "the first one gets home", "the last one
    leaves" and "someone is home" in the rules;
  - "Notify": the activity feed, a notice in Breezone while it is open (web and app), and a phone
    notification through ntfy (free, no account, can be self-hosted), with a test button;
  - the weather warning of the home's area (Météo-France vigilance through MeteoAlarm), from green to
    red;
  - holiday pause: no rule starts by itself until it is switched back off;
  - rules that may contradict each other (same device, another setting, at the same time) are flagged
    on both cards;
  - the app shows the automations of an installation (Schedules tab): the rule as a sentence,
    switch on or off, try, history, "I am home"; they are still created and changed on the web.
- Lights: a coloured light that is on is framed by its colour.
- Automations: the outdoor humidity, as a measure of the weather.

### Changed

- The weather follows the installation chosen (web and app): each installation has its own weather,
  sun, weather warnings and outdoor temperature curve. Its city is looked up once, when it is set (by
  hand, from the Airzone account or from another server), and kept with the installation; a rule uses
  the weather and the sun of the installation it drives. The city set for "the home" in earlier
  versions goes to the first installation.
- The ventilation is shown in a pale sky blue instead of violet (web and app).
- Automation editor: the thresholds follow the measure chosen (no more "500 °C"), and the lists of
  devices are grouped by type with an icon.

## [0.11.0-beta.18] - 2026-11-15

### Added

- Automations “when… if… then…” (Schedules page, next to the Airzone schedules): a rule reads like a sentence and runs on the server.
  When a measure crosses a threshold for some time (power returned to the grid, solar production,
  home consumption, outdoor temperature, the temperature of a room…), at a fixed time, or at sunrise
  or sunset; if up to three conditions are true (a measure, the state of a device, a period of the
  year, hours, days, day or night); then up to five actions on any device (a zone, a charger, a
  relay, a light, a shutter…) or a scene. Example: when more than 500 W go back to the grid for
  5 min, if the living room is below 18 °C from November to March, heat the living room and charge
  the car. Each run is in the activity feed with its reason.

### Changed

- A shutter that cannot be stopped on the way has no stop button any more, on the web and on the
  phone, instead of a button that answers with an error. This is the case of Legrand shutters
  through HomeKit: their gateway has no “hold position” and only updates the position at the end of
  the move (Home Assistant hides the button too). The new optional `stoppable` field of
  `cover.position@1` tells it; without it, the button stays.
- A shutter moves on the screen as soon as it is told to, on the web and on the phone: the window
  goes down or up at the pace of a real shutter (about 25 s from closed to open) and the slider
  stays on the position asked, instead of going back to where the shutter started until the
  gateway tells the end of the move. What the hardware tells wins as soon as it tells it.

## [0.11.0-beta.17] - 2026-11-15

### Added

- Settings › Rooms: each room has an icon, guessed from its name (sofa for the living room, bed for a
  bedroom, bath, kitchen, garden…) or chosen among 24; shown on the Lights and Shutters pages too.

- The city and country of an installation can be edited (Settings › Installations › an
  installation): the weather and the sun follow them at once, and the Airzone account no longer
  replaces a city set by hand (emptied, it goes back to the account's). The country helps to find
  the right city among those of the same name.

### Changed

- Programmations and Routines follow the installation chosen: its Airzone schedules (new ones for
  it), its scenes, its timers and its Airzone routines only, no longer those of every installation.

## [0.11.0-beta.16] - 2026-11-15

### Added

- Periods back to five years wherever a curve goes over time: Énergie (« 5 ans », by month),
  Solaire (30 days, 1 year, 5 years, by month), the charger and the ventilation (24 h to 5 years),
  the history of a zone (« 1 an », « 5 ans », a point per day). A longer period shows only when the
  history goes back further than the shorter one. In the app too: zone history, charger,
  ventilation. The days of the Airzone zones are kept for good, as those of the devices.
- Weather and sun (roadmap F9): sunrise and sunset computed by the server; the weather of the home
  from Open-Meteo (no account; the city of the first installation, turned once into coordinates)
  every 30 minutes. A weather card on « Mes installations » and on the house screen of the app,
  and the outdoor temperature on the history of the zones (`GET /api/weather`,
  `GET /api/weather/history`, `PUT /api/weather/place`).
- Settings › Modules › a module › « Diagnostic »: a file of what the hardware says about itself
  (the database of a HomeKit accessory…), to understand how a model behaves; without any secret.

### Changed

- The settings and fixed values of the hardware (limits of a charger, whites of a lamp, nominal
  flow of a valve, target of a shutter…) are no longer written to the history every few minutes.

### Fixed

- HomeKit shutters without « hold position » (Legrand): « Stop » sent the shutter to its current
  position, which the gateway updates only at the end of a move: the shutter went back where it
  started. Such a shutter now says it cannot be stopped through HomeKit.

## [0.11.0-beta.15] - 2026-11-15

### Fixed

- Zone history (web and app): without a recorded demand time, a zone heating while warmer than its
  setpoint was drawn as « Chauffage ». Heating is now estimated only when the room is too cold,
  cooling only when it is too hot.
- Zone history (web): the zoom bar under the chart shows an outline of the temperature instead of
  an empty strip.

### Changed

- History goes back years and the database stays small: every hour, the detail of the devices
  (every few minutes) is summed up per hour (kept about a year) and per local day (kept for good),
  and the energy of each day is kept once computed. A curve reads the summary that fits its period
  (`GET /api/devices/{id}/history` up to five years, with `oldest`, the oldest point;
  `GET /api/energy/days` up to five years; `GET /api/energy/range`, the first day with energy). Old
  rows are deleted in small batches, so that the cleanup no longer holds the database.

### Fixed

- Énergie › En ce moment: a charger is a consumption of the home without being given a role, even
  when idle, unless a meter on its line already measures it. A measure left as « Simple mesure »
  now says it is not counted.

### Added

- Mobile app: Énergie (the home now: solar, home, battery, grid; today's curve with what was
  produced, used and self-used; the uses now), Solaire (production now and today, each inverter and
  its panels) and Recharge (state, power, session and goal, pause and start, current, dynamic mode,
  lock). The house screen shows their tiles in the order of the web menu.

### Changed

- Solaire › Production par panneau: one panel in two is dashed, so two panels giving the same power
  (sharing an input of the inverter) both show instead of one hiding the other.
- Ventilation (web and app): without the Renson API key, the page says that the room measures come
  with the key, and where to add it.

- Android: the debug build is « Breezone Debug » (`com.breezone.app.debug`), installed next to the
  store version with its own data.

## [0.11.0-beta.14] - 2026-11-15

### Added

- Mobile app: the house screen of the mockups. Opening an installation whose server has modules
  shows its types (Climatisation, Lumières, Volets, Ventilation) with what each does now; without
  modules, it opens the climate as before. New screens:
  - Lumières: the Hue scenes, « Tout éteindre », the lights by room with their switch and
    brightness; the detail of a light with its big brightness bar, white temperature and colors;
  - Volets: « Tout ouvrir », « Tout fermer », the shutters by room with ▲ ■ ▼; the detail of a
    shutter with its window and its position bar to drag;
  - Ventilation: the level and flow of the house, the room most in demand and why, the boost of the
    house; a valve with its flow and humidity over 24 h, its boost (30 min, 1 h, 2 h) and profile.
  The pages of modules follow the installation chosen, as on the web: an installation reached
  through another Breezone server does not show this server's modules.

### Fixed

- The menu follows the installation chosen: with an installation reached through another Breezone
  server, the pages of this server's modules (Énergie, Lumières, Volets, Ventilation, Solaire,
  Recharge) are hidden, and opening one says they are this server's, instead of showing them as if
  they were that installation's.
- Adding a module: one spinner while the network is searched, on « Rechercher » (the line below no
  longer has its own).

## [0.11.0-beta.13] - 2026-11-15

### Added

- Ventilation: the Renson Healthbox 3.0, through its local API (no Renson account), found by the
  network scan. A « Ventilation » page shows the level and air flow of the house, the room most in
  demand and why (humidity, CO₂, VOC), and a card per valve with its air flow, profile and history;
  boost a room (30 min, 1 h, 2 h) or the whole house, change a room's profile. With the API key Renson
  gives on request (Settings › Modules › the Healthbox), the humidity, CO₂, VOC and temperature of
  each room are read too; the unit keeps the key, Breezone does not store it. The rooms of the
  Healthbox can be taken as Breezone rooms. New traits `ventilation.unit@1` and `ventilation.room@1`.
- HomeKit remotes (the Legrand 4-button remote…): found with the accessory, listened to on a session
  of their own, with the last press shown and each press noted in Activity (button, single, double
  or long). Breezone triggers nothing: what a button does stays set in the maker's app, so a press
  is never acted on twice. New trait `button@1`.

## [0.11.0-beta.12] - 2026-11-15

### Added

- Activity: an « Erreurs » tab with the server's own last errors (a request that failed: what was
  asked, when, and the cause, « database is locked » for instance) and the events in error or
  warning, each with its details unfolded on demand (`GET /api/system/incidents`).
- « Climatisation » in the menu, first of « Maison », as in the mockups: the zones of the installation
  chosen. « Mes installations » only lists the installations now.

### Fixed

- « database is locked » on a NAS when many changes were made at once: the database commits without
  waiting for the disk (WAL with `synchronous=NORMAL`), reading the devices no longer writes, a node
  seen again is written at most once a minute, and a write waits up to 10 s for its turn.

### Changed

- The installation chosen, under « Installations » in the menu, is a small label (no link).

## [0.11.0-beta.11] - 2026-11-14

### Changed

- The installation chosen in « Mes installations » shows in small under « Installations » in the
  menu. Settings › Rooms only lists the zones of that installation (with the modules of this server);
  for an installation reached through another Breezone server, it says its rooms are set there.
- The room of an object, and the role or measure of an energy channel, show the choice at once with a
  spinner until it is saved, instead of the former value for a moment.
- Lights page: the detail of a light follows the mockups: its room and brand under its name, the big
  brightness bar filled with its light (drag it, or use the arrow keys), the white temperature as a
  warm-to-cool gradient with its value in kelvins, and the color swatches.

## [0.11.0-beta.10] - 2026-11-14

### Added

- Settings › Rooms: the rooms of the house (create, rename, order, delete; the objects of a deleted
  room stay, without a room), and every object of every module (Airzone zones by installation, Hue
  lights, HomeKit shutters…) with its room, « sans pièce seulement » to see what is left to place.
  For Hue, its own rooms are taken from there too.
- A room is created from the room choice itself (« Nouvelle pièce… »), in Settings › Modules and on
  the Shutters page: until now no screen could create one, so only « Sans pièce » was offered.

## [0.11.0-beta.9] - 2026-11-14

### Added

- Rooms of the devices of modules: each device gets its room in Settings › Modules (and a shutter in
  its detail on the Shutters page). « Reprendre les pièces Hue » takes the rooms of the Hue app:
  the missing ones are created by name, the lights not in a room yet go in theirs.
- Hue scenes on the Lights page: those of a room under it, those over several rooms above; one click
  turns one on (`GET /api/scenes`, `POST /api/scenes/{source}/{scene}`).
- Shutters page (web), as in the mockups: shutters by room with « Tout ouvrir » and « Tout fermer »,
  a card per shutter showing how far it is open with ▲ ■ ▼, and the detail of the one chosen
  (position, open, stop, close, its room). In the menu when a module provides shutters.

### Changed

- HomeKit: a device takes its accessory's name (« Rolling shutter switch 1 ») rather than its
  service's (« Window covering »), and its kind says what it is: shutter, roof window or door
  (shown in Settings › Modules).

## [0.11.0-beta.7] - 2026-11-14

### Fixed

- HomeKit pairing of Legrand accessories (Home + Control gateway, Ecometer): they refused Breezone's
  controller identifier, which was not a UUID, and the pairing ended in « Code incorrect » although
  the code was right. Breezone now gives a UUID, as Apple's controllers do. A refusal after the code
  is accepted no longer says the code is wrong.

## [0.11.0-beta.6] - 2026-11-14

### Added

- Export and import of the configuration (Settings › Breezone), to restore a server or move it to
  another machine: installations, modules, devices and rooms, routines and timers, users and their
  rights, a few settings. The file holds no secret (passwords, Airzone account password, HomeKit
  pairings, Hue key, federation keys) and no history. An import replaces that configuration; on the
  same server, the secrets and history of what comes back are kept; elsewhere, a list says what to
  type again.

### Fixed

- A HomeKit pairing started and never finished no longer keeps the accessory busy: it is given up
  after 2 minutes, or as soon as the add dialog closes. An accessory busy with another pairing says
  so instead of « Réponse inattendue ». The `Host` header no longer carries the port, as the
  reference controllers send it.

## [0.11.0-beta.5] - 2026-11-14

### Changed

- Settings: the Nodes and Shares tabs become a single Servers tab, in three sections: « Ce serveur »,
  « À qui ce serveur est partagé » and « Quels serveurs partagent avec celui-ci ». Messages that
  pointed to Settings › Shares or Settings › Nodes now point to Settings › Servers (the old
  `?tab=nodes` and `?tab=shares` links still open it).
- Switches waiting for the server (lamps, relays, charger lock, Airzone schedules, beta channel)
  show a spinner in their thumb instead of turning grey with a “forbidden” cursor.

### Fixed

- HomeKit pairing of an accessory with a screen (Legrand Ecometer): such an accessory shows a new
  code each time a pairing starts, so the code typed beforehand was always refused. « Appairer » now
  starts the pairing first, then asks for the code shown; a wrong code starts a new pairing.
- The scanner no longer offers to pair a Hue bridge through HomeKit: it also answers as a HomeKit
  accessory, and its own driver is found at the same address.

## [0.11.0-beta.4] - 2026-11-14

### Added

- Philips Hue: the bridge is found by the scanner and added with its button (its local API, no Hue
  account), each lamp becomes a `light` device (new trait: on, brightness, white temperature, color,
  only what the lamp has). Lights page (web), as in the mockups: lamps by room with « Tout allumer » and
  « Tout éteindre », a card per lamp tinted with its light, and the detail of the lamp chosen
  (brightness, white temperature, colors).
- HomeKit controller: Breezone pairs with a HomeKit accessory or bridge (a Legrand Home + Control
  gateway, a VELUX gateway…) with its 8-digit code, then reads and drives it on the local network
  through encrypted sessions, without Apple Home or any account. The scanner finds the accessories
  (mDNS, asked to the group and to each address), « Ajouter un module » pairs them. Shutters, windows
  and doors are `cover.position` devices (new trait: opening, target, movement; open to, stop),
  outlets, switches and lights `switch.relay`. Pairing changes nothing else on the accessory;
  removing the module removes Breezone's own pairing, and only it.
- A module whose address changed is found again: each source keeps the identity of its hardware
  (Shelly id, Trydan id, Hoymiles serial number), learnt at its first reading when it was added by its
  address. Unreachable for 3 minutes, it is looked for on the network by this identity (at most every
  15 minutes), and its address follows; the move is in the activity. « Rechercher » in Settings ›
  Modules does it at once (`/api/sources/{id}/locate`).

## [0.11.0-beta.3] - 2026-11-14

### Added

- Solar page (web), for the detail: the production now and today, self-consumption and what is
  returned, each inverter with its temperature, voltage and frequency, its panels with their power,
  voltage, current and production, the power of each panel along the day (a curve per panel), today's
  production beside the consumption, and the last 30 days. The energy page keeps the solar production
  (figures, flow, curve, days) and leads to it.
- Device history over a period (`/api/devices/{id}/history?from=&until=&bucket=`), e.g. a local day.
- The menu in sections, as in the mockups: Home (energy, solar, charging), Automations, Server
  (modules, settings).

### Fixed

- A solar inverter is the solar production of the home without being told; a meter on its line
  (a Shelly channel) can say which inverter it measures, and both count once. A measure linked to an
  inverter counts as a production, whatever role it was given; a production that does not say what it
  measures leaves the inverters out unless they are told to count (another installation).
- A source that misses a reading (a Hoymiles DTU serves one client at a time) stays online with its
  last values for a minute, or three readings, instead of showing as unreachable.

## [0.11.0-beta.2] - 2026-11-14

### Changed

- Settings › Modules (web), as in the mockups: the list of modules on the left, Airzone first, and
  the detail of the chosen one on the right: its connection (address, search, test, state, firmware,
  last reading), who sets the charging current for a charger, its devices, and what the module reads
  and writes. Airzone is a module like the others: its installations and the Airzone account are in
  its detail; the « Compte Airzone » and « Installations » tabs are gone (old links still lead there).
- Energy page (web): the products measuring in the header, a Year period (bars per month), CSV export,
  and with a solar production, the bars show it used on the spot or returned, as in the mockups.
- Charging page (web): the charger and its maximum power in the header with when it was read, goal
  and estimated end, the solar surplus beside the charging power, charger settings with a link to the
  module, and the states shared by every charger.

## [0.11.0-beta.1] - 2026-11-14

### Added

- Hoymiles micro-inverters through their Wi-Fi DTU (DTU-W100, DTU-Lite-S, DTU-WLite, DTU-Pro), read
  locally every 30 seconds, found by the network scanner. Each inverter gives its AC power, today's and
  total production, temperature and grid frequency, and can be the solar production of the energy page;
  each panel gives its power, voltage, current and production, shown on the energy page. Read only.
  New traits: `solar.inverter`, `solar.panel`.
- V2C Trydan charger (local API), found by the network scanner and added in one click. New trait
  `ev.charger`: state, whether a vehicle is plugged in, session energy and duration, current; actions `start` (with a maximum current
  and an energy to add, after which Breezone stops the charge), `stop`, `set_limit`, `lock` and
  `set_auto_limit` (the charger sets its current itself, V2C dynamic mode). The charger also measures
  its power, so it can be a consumption on the energy page.
- Charging page (web): the state of each charger, start with a maximum current and an energy to add,
  stop, lock, who sets the current (the charger or Breezone), and its power over the last 24 hours.
- Drivers (ADR 0013): a common interface for every source of devices, with Shelly as the first one
  (Plus, Pro, Gen3, Gen4, local RPC API): a Pro 3EM gives a three-phase meter, plugs and relays give
  switchable relays that measure their power. Sources are configured by administrators
  (`/api/sources`), read every 5 seconds, and their devices are listed with the zones in
  `/api/devices`. A single route applies an action of a device's trait whatever its source
  (`/api/devices/{id}/actions`): it drives an Airzone zone as well as a Shelly relay. New traits:
  `energy.power`, `energy.meter`, `switch.relay`.
- Network scanner for every supported brand (`/api/discovery/products`): each address is asked at once
  whether it is an Airzone WebServer or a Shelly, and products are identified down to the model
  (« Shelly Pro 3EM, monophasé : 3 voies indépendantes »), with those already added marked.

- Settings › Modules (web): the sources of devices with their state, « Ajouter un module » that
  scans the network and adds a Shelly in one click (or by its address), and each energy measure
  named and given a role: grid (whole home), solar production, battery, or the consumption of a
  device or a room. The energy page will rely on these roles.
- Device history: every number of the state of a device (power, energy, relay…) is recorded every
  5 minutes, as the mean of the readings since the previous point, and served per device
  (`/api/devices/{id}/history`). Kept as long as the zone history.
- Energy page (web): the home right now (solar, battery, grid, home and its main consumers, with
  flows that move the way the energy goes), the curve of a day every 15 minutes, the energy per day
  over 7 or 30 days, where the energy goes, and the measured devices with their relay. Production,
  self-consumption and self-sufficiency appear with a solar channel and a main meter. Served by
  `/api/energy/live`, `/api/energy/day` and `/api/energy/days`; the page shows in the menu once a
  measure has a role.

### Fixed

- Network scan: devices were missed when many addresses were asked at once (a real device can take
  several hundred milliseconds to accept a connection then); it waits longer per address and asks
  more of them in parallel, about 3 seconds for a /24. The Airzone scan no longer reads every zone
  of each WebServer found before answering.

### Added

- Home model (ADR 0013), with nothing changed in the interface yet: Airzone zones are now also
  devices of the trait `climate.zone@1`, with a stable id, and can be named and placed in rooms
  (`/api/devices`, `/api/rooms`). The catalog of traits (`server/contracts/traits`, served at
  `/api/traits`) is the single contract from which the web and mobile types are generated.

### Changed

- Zone page (web and app): the air quality section only shows when the thermostat has measured the
  air quality now or in the last 24 hours (it was 30 days), so a sensor that stopped measuring does
  not leave an empty section for a month.

## [0.10.1] - 2026-11-14

### Added

- Servers of different versions now tell each other what they can do (ADR 0012), when their link
  opens and again after an update, a rollback or any change. Settings › Nodes and Shares show the
  other server's version (with a « bêta » badge) and whether they understand each other fully,
  partly (with what is missing and which one to update) or no longer. `GET /api/capabilities` gives
  the same for clients; its fingerprint is in `/api/version`.

### Changed

- A zone command with a field the server does not know is refused (`422`, `code: "unsupported"`)
  instead of being applied in part, so that the sender, an app or another server, knows this server
  must be updated. Commands to another server are checked against what it announced before they are
  sent.

## [0.10.0] - 2026-11-13

### Added

- Beta channel: Settings › Breezone › « Recevoir les versions bêta ». A server on it is offered the
  pre-releases (`v1.0.0-beta.1`…) as well, installed from the web UI like any version (signed, undone
  if it does not start); a « bêta » badge marks them. Leaving the channel never goes back to an older
  version.
- Releases: a pre-release tag (any branch, e.g. `beta`) publishes a GitHub pre-release and the
  `:beta` Docker image only; `latest` and stable versions only come from main, and a stable tag
  outside main is refused.

### Fixed

- Web UI: after an update from Settings › Breezone, the page did not reload once the server was back,
  and kept the previous interface. It now waits for the new version, and any open page reloads by
  itself when the server's version changes (checked every minute), after an update from the web UI
  or a new Docker image alike.

## [0.9.1] - 2026-11-13

### Fixed

- Settings › Breezone: a release older than the installed version (an image installed before its
  GitHub release was published) was shown as the latest version; « Breezone est à jour » now shows
  after any check that finds nothing newer.
- Zone page (web and app): the air quality section only shows when the thermostat has measured the
  air quality, now or in the last 30 days.

## [0.9.0] - 2026-11-12

### Added

- Update Breezone from the web UI (#40): **Settings › Breezone** shows the installed version and the
  latest release (checked once a day), and administrators install it in one click. The server and the
  web UI are downloaded from the official repository only, their Ed25519 signature checked against
  the project key compiled in, the database backed up, then the server restarts on the new version in
  a few seconds, without Docker. A version that does not start is undone at the next start (database
  restored, previous version). `BREEZONE_SELF_UPDATE=false` removes the button. The app tells
  administrators when their server has an update. Each release now publishes signed
  `breezone-<version>-linux-<arch>.tar.gz` archives.
- Zone history: heating and cooling periods as bands under the curves (web and app), from the
  recorded demand time, else estimated from the gap to the setpoint.
- `breezone-server --version`.

## [0.8.0] - 2026-11-12

### Added

- Charts (#30): a 24-hour temperature curve on every zone card (web and app), and the comfort of a
  zone day by day on its page: minimum, maximum and mean temperature, share of the time on within
  ±0.5° of the setpoint, time on, over 7 or 30 days.
- Zone history: pinch or drag to zoom (app) or zoom bar (web), touch or hover for every value at that
  time, tap the legend to hide a curve; the air quality of the zone shows as a colored band under the
  curves, and a gap without readings breaks the lines instead of joining them. The comfort chart
  also shows the mean humidity of each day. Charts use libraries (Recharts on the web, Vico in the
  app) instead of hand drawing.
- Air quality (#30), for the thermostats that measure it (other zones show nothing): a leaf on the
  zone card colored by level (good, moderate, poor), a band of the level under the history curves,
  and on the zone page the level now, the purification mode and the share of each level day by day. Read from the zone data the WebServer already sends; its `iaq` endpoint, which
  stops some WebServers from answering, is never called.
- Demand time: an installation can record how long each zone asks for heat or cold, with the
  history (installation settings, off by default). It is set on the server that owns the
  installation; the servers it is shared with follow it. Shown on the comfort chart, it prepares
  the energy features.
- API: `GET /api/installations/{id}/trends`, `GET /api/installations/{id}/zones/{s}/{z}/daily`,
  `record_demand` on installations, `air_quality` on zones, `demand_secs` and `air_quality` in the
  history.

## [0.7.4] - 2026-11-09

### Fixed

- Installations reached through another Breezone server: the latency shown counted the wait of the
  live link (up to 45 s) when the content changed meanwhile, e.g. « 14986 ms » for a fast network.

## [0.7.3] - 2026-11-09

### Fixed

- Airzone schedules of an installation reached through another Breezone server: creating, changing,
  switching on or off and deleting them now goes through the server that owns the installation,
  which writes them with its own Airzone account. Before, this server's account was used, and
  Airzone refused it without a subscription (« An active subscription is required »).

## [0.7.2] - 2026-11-09

### Fixed

- Airzone schedules: switching a schedule on or off failed with « Bad input parameters » when it
  has a setpoint. Breezone sent the schedule as read from Airzone Cloud (setpoints as
  `{celsius, fahrenheit}`, read-only fields); it now sends what the official app sends.

## [0.7.1] - 2026-11-09

### Changed

- Users: rights are given per installation — no access, read-only, control (with or without the
  right to change zone names and groups, routines, Airzone schedules) or administrator of the
  installation (every right, plus its settings: address, Airzone link, deletion, from the
  installation's page). Rights given until now apply to each installation of the user. Server
  administrators keep every right.
- Web and site: link to the Android app on Google Play.

- Web and app: changing the mode of a system asks for a confirmation first (it applies to every
  zone, an accidental tap could switch the house from heating to cooling).
- Security: device sessions last 60 days instead of 365 (still extended at each use).
- Security: sign-in attempts are limited per account and address, per address and per account
  (an attacker elsewhere no longer locks the owner out), the counters cannot fill the memory, and
  at most two passwords are hashed at a time.
- Security: the server sends a Content-Security-Policy, `X-Frame-Options: DENY`,
  `X-Content-Type-Options: nosniff` and `Referrer-Policy: no-referrer`.

## [0.7.0] - 2026-11-09

### Added

- Users: an administrator chooses what each user may change on the installations they drive:
  zone names and groups, routines, Airzone schedules (everything allowed by default, as before).
  Driving, running a routine and switching a schedule on or off stay possible; the web and the app
  hide what is not allowed. Server settings stay reserved to administrators.
- Languages: the web UI is in French, English and Spanish, chosen in the profile (My account ›
  Language; automatic follows the browser). The server writes its messages (errors, activity feed,
  connection and synchronisation states) in the language of each reader: the web and the app send
  theirs; the activity feed is stored in the three languages.

## [0.6.1] - 2026-11-09

### Changed

- App: the section bar of an installation stays visible (it no longer hides while scrolling), the
  lists end right above it.
- App: the setpoint in the routine and schedule editors follows the limits of the chosen zones; the
  Airzone password can be shown while typing it.
- App: going back from an installation no longer shows two bottom bars during the animation (the
  section bar switches in place, only the content slides); the home screen loader is the wavy
  Material 3 Expressive one.
- App (Android): the release build is shrunk, optimized and obfuscated by R8 (2 MB APK); exception
  names stay readable in error messages.

## [0.6.0] - 2026-11-08

### Added

- Federation: a server follows the installations another server shares with it **live** (long
  polling over the signed API): a change there shows here within a second, instead of at the next
  read. At rest, a few hundred bytes every 45 s; the full state only travels when something changes.
  The link reopens by itself when either server comes back (retries after 10 s, then 1, 2 and 4 min, then every 5 min; and at start);
  servers up to 0.5.x keep being read periodically.
- Web: the version of the Breezone server, at the bottom of the side bar and in the account menu.

### Changed

- App: the Zones / Routines / Schedules sections of an installation are a bottom bar that hides while
  scrolling down; the latency is no longer shown (a green dot when connected, « Offline » otherwise);
  the selected tab label is readable again.

## [0.5.0] - 2026-11-08

### Added

- API versions: `/health` announces `api_version` and `min_client_api`; the app sends its own in the
  `Breezone-Api` header and asks to update the app or the server when they are too far apart (clients
  without the header are still served).
- App: each installation has **Zones**, **Routines** and **Schedules** tabs; the Airzone schedules of
  the installation can be viewed, switched on or off, created, edited and deleted from the app. The
  separate « Routines » tab is gone.
- Web and app: the mode selector of a system sits on the row of its group when all its zones belong to
  that group (in the installation header otherwise).

- App: built-in demo (« Try the demo » on the first screen): a simulated home and workshop, with
  live updates, history and routines, without any server nor Airzone hardware.
  The demo account `https://breezone.cloud` / `demo` / `demo` opens it too (store reviews); no request
  is sent to that address.

- App: Spanish translation (French, English and Spanish, following the phone's language; per-app
  language in Android 13+ and iOS settings).
- App: a server whose HTTPS certificate fails the usual checks can be trusted after reviewing it
  (names, issuer, dates, SHA-256 fingerprint); only that exact certificate is then accepted.

### Changed

- App: the version shown in Settings comes from the build (it showed 0.1.0).
- App: explicit connection errors (invalid certificate, unknown address, refused connection, no
  answer, no network) instead of the raw system message.
- When live updates (WebSocket) are blocked, typically by a reverse proxy without the WebSocket
  headers, the server says so in the activity feed and the app shows « Live updates unavailable »
  with the reason instead of « Connecting… ».

## [0.4.1] - 2026-11-07

### Added

- Choose which of the installations another server shares are shown on this one (Settings ›
  Nodes); installations it shares later are shown until excluded.

## [0.4.0] - 2026-11-07

### Added

- Per-user access: a user only sees the installations an administrator gives them, read-only or
  with control (web, app and live updates); new installations are given to nobody. Existing users
  keep access to every current installation.
- "Add an installation outside Airzone" also offers an installation of another Breezone server.

### Changed

- Read-only installations show their controls disabled in the web UI.
- A reciprocal share tells whether the other server shares back, and how to fix it if not.
- Linking an installation through another server shows when that server still has to accept.

### Fixed

- An installation shared by another server is no longer hidden by a local copy of the same
  WebServer that this server cannot reach (e.g. Airzone account connected on both servers); the
  local copy still wins when it answers.

## [0.3.0] - 2026-11-07

### Added

- Reciprocal sharing: an invitation can ask the other server to share its installations too; the
  invited server chooses which ones, and both directions are linked when the request is accepted.
- Servers behind an HTTPS certificate that fails the usual checks: the certificate is shown (names,
  issuer, dates, SHA-256 fingerprint) and can be trusted; only that exact certificate is then
  accepted, in both directions.

### Fixed

- Clearer errors when another server cannot be reached (certificate not covering the name, unknown
  domain, refused connection).
- A server waiting for acceptance no longer shows a wrong permission and a raw English message.
- The fake WebServers of the demo have distinct MAC addresses.

### Documentation

- Screenshots, a guide to link two sites, the older Synology Docker package, the reverse proxy
  certificate, and a minimal `docker-compose.yml` using the published image.

## [0.2.1] - 2026-11-07

### Changed

- Default port is now 8427 instead of 8080, which is often taken by other applications. Set
  `BREEZONE_PORT` (and `BREEZONE_HTTP_PORT` with compose) to `8080` to keep the former address.

## [0.2.0] - 2026-11-07

### Added

- Secure pairing between Breezone servers: single-use invitation valid 15 minutes, access request
  to accept in Settings › Shares, every request signed with the server's Ed25519 key (time window
  and replay protection).
- Visual acknowledgement of commands (pending, applied, failed) in the web UI and the app.
- Synology NAS installation guide.

### Changed

- Invitations from 0.1.0 (`bz1.`) are no longer accepted: existing links between servers are
  removed on upgrade and must be paired again.

### Fixed

- Setpoint briefly jumping back to its previous value after a change.
- Zone names and settings kept from another WebServer when an installation is pointed at a new one.
- Android 17: request the local network permission needed to reach the WebServer.

## [0.1.0] - 2026-11-06

### Added

- Rust server driving Airzone WebServers through their local API: zones, groups, modes, history,
  activity feed, users and devices.
- Web UI (React) and Android / iOS app (Compose Multiplatform).
- Schedules of the Airzone app, synchronised hourly and editable from Breezone (Airzone Cloud).
- Routines: scenes with delayed steps and timers, run by the server.
- Federation between Breezone servers (sharing installations across sites without VPN).
- Optional read-only import of the Airzone account (names, city, groups).
- Docker image for `linux/amd64` and `linux/arm64` on GitHub Container Registry.

### Changed

- Project renamed from FreeZone to Breezone (former `FREEZONE_*` variables and `freezone.db` are
  still recognised).

[Unreleased]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1...HEAD
[0.17.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.14...v0.17.1
[0.17.1-beta.14]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.13...v0.17.1-beta.14
[0.17.1-beta.13]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.12...v0.17.1-beta.13
[0.17.1-beta.12]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.11...v0.17.1-beta.12
[0.17.1-beta.11]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.10...v0.17.1-beta.11
[0.17.1-beta.10]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.9...v0.17.1-beta.10
[0.17.1-beta.9]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.8...v0.17.1-beta.9
[0.17.1-beta.8]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.7...v0.17.1-beta.8
[0.17.1-beta.7]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.6...v0.17.1-beta.7
[0.17.1-beta.6]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.5...v0.17.1-beta.6
[0.17.1-beta.5]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.4...v0.17.1-beta.5
[0.17.1-beta.4]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.3...v0.17.1-beta.4
[0.17.1-beta.3]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.2...v0.17.1-beta.3
[0.17.1-beta.2]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.1-beta.1...v0.17.1-beta.2
[0.17.1-beta.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.0...v0.17.1-beta.1
[0.17.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.0-beta.2...v0.17.0
[0.17.0-beta.2]: https://github.com/EmmanuelVinas/breezone/compare/v0.17.0-beta.1...v0.17.0-beta.2
[0.17.0-beta.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.1...v0.17.0-beta.1
[0.16.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0...v0.16.1
[0.16.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.11...v0.16.0
[0.16.0-beta.11]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.10...v0.16.0-beta.11
[0.16.0-beta.10]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.9...v0.16.0-beta.10
[0.16.0-beta.9]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.8...v0.16.0-beta.9
[0.16.0-beta.8]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.7...v0.16.0-beta.8
[0.16.0-beta.7]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.6...v0.16.0-beta.7
[0.16.0-beta.6]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.5...v0.16.0-beta.6
[0.16.0-beta.5]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.4...v0.16.0-beta.5
[0.16.0-beta.4]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.3...v0.16.0-beta.4
[0.16.0-beta.3]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.2...v0.16.0-beta.3
[0.16.0-beta.2]: https://github.com/EmmanuelVinas/breezone/compare/v0.16.0-beta.1...v0.16.0-beta.2
[0.16.0-beta.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.15.1...v0.16.0-beta.1
[0.15.0-beta.10]: https://github.com/EmmanuelVinas/breezone/compare/v0.15.0-beta.9...v0.15.0-beta.10
[0.15.0-beta.9]: https://github.com/EmmanuelVinas/breezone/compare/v0.15.0-beta.8...v0.15.0-beta.9
[0.15.0-beta.8]: https://github.com/EmmanuelVinas/breezone/compare/v0.15.0-beta.7...v0.15.0-beta.8
[0.15.0-beta.7]: https://github.com/EmmanuelVinas/breezone/compare/v0.15.0-beta.6...v0.15.0-beta.7
[0.15.0-beta.6]: https://github.com/EmmanuelVinas/breezone/compare/v0.15.0-beta.5...v0.15.0-beta.6
[0.15.0-beta.5]: https://github.com/EmmanuelVinas/breezone/compare/v0.15.0-beta.4...v0.15.0-beta.5
[0.15.0-beta.4]: https://github.com/EmmanuelVinas/breezone/compare/v0.15.0-beta.3...v0.15.0-beta.4
[0.14.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.12.0...v0.13.0
[0.13.0-beta.10]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0-beta.9...v0.13.0-beta.10
[0.13.0-beta.9]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0-beta.8...v0.13.0-beta.9
[0.13.0-beta.8]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0-beta.7...v0.13.0-beta.8
[0.13.0-beta.7]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0-beta.6...v0.13.0-beta.7
[0.13.0-beta.6]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0-beta.5...v0.13.0-beta.6
[0.13.0-beta.5]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0-beta.4...v0.13.0-beta.5
[0.13.0-beta.4]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0-beta.3...v0.13.0-beta.4
[0.13.0-beta.3]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0-beta.2...v0.13.0-beta.3
[0.13.0-beta.2]: https://github.com/EmmanuelVinas/breezone/compare/v0.13.0-beta.1...v0.13.0-beta.2
[0.13.0-beta.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.12.0...v0.13.0-beta.1
[0.12.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.10.1...v0.11.0
[0.10.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.10.0...v0.10.1
[0.10.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.7.4...v0.8.0
[0.7.4]: https://github.com/EmmanuelVinas/breezone/compare/v0.7.3...v0.7.4
[0.7.3]: https://github.com/EmmanuelVinas/breezone/compare/v0.7.2...v0.7.3
[0.7.2]: https://github.com/EmmanuelVinas/breezone/compare/v0.7.1...v0.7.2
[0.7.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/EmmanuelVinas/breezone/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/EmmanuelVinas/breezone/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/EmmanuelVinas/breezone/releases/tag/v0.1.0
