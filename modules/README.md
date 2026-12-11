# Writing a module for Breezone

A module drives hardware (or reaches a service) for Breezone. It is a WebAssembly component
(`wasm32-wasip2`) with a manifest, packed in a `.bzm` and signed. Breezone loads it only when a
source uses it, in a sandbox: no files, no environment, and only the network its manifest allows.

## Start from the SDK

`modules/sdk` (`breezone-module-sdk`) does the plumbing: implement its `Driver` trait for your
source, in plain Rust and `serde_json`, and declare it with `module!`. The calls you do not need
answer « unsupported » by themselves; what you ask of Breezone goes through `sdk::host`
(`get_json`, `request`, `subscribe`, `store_get`, `account`, `pressed`, `changed`…).

```rust
use breezone_module_sdk::{device, host, module, Described, Driver, Error, Result, State, Value};

pub struct Plug { base: String }

impl Driver for Plug {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().ok_or_else(|| Error::Invalid("the address is required".into()))?;
        Ok(Plug { base: format!("http://{host}") })
    }
    fn describe(&self) -> Result<Described> {
        Ok(Described { model: "Plug".into(), firmware: None, identity: None,
                       devices: vec![device("relay", "switch.relay", &["switch.relay@1"], "Plug")] })
    }
    fn read(&self) -> Result<Vec<(String, State)>> {
        let (_, v) = host::get_json(&format!("{}/status", self.base), 5000)?;
        Ok(vec![("relay".into(), serde_json::json!({"on": v["on"]}).as_object().unwrap().clone())])
    }
    fn act(&self, _reference: &str, _trait_name: &str, _action: &str, params: &State) -> Result<()> {
        let on = params["on"].as_bool().unwrap_or(false);
        host::request("POST", &format!("{}/relay?on={on}", self.base), &[], None, 5000).map(|_| ())
    }
}

module!(Plug);
```

`Cargo.toml`: `crate-type = ["cdylib", "rlib"]`, and `breezone-module-sdk` as a dependency.

**Test it natively** with the bench of the SDK (`breezone_module_sdk::testing`): recorded HTTP
answers (`answer`, `answer_json`), answers computed from the request (`respond`, for a device
that proves something, as a handshake), TCP exchanges (`answer_exchange`, `queue_exchanges`), the time asked to wait (`waited_ms`), the
requests made (`requests`), and `check(&source, manifest)`,
which reads the source and checks it against the catalog of traits and your manifest (traits
provided, types, bounds, required fields). `modules/tasmota/src/lib.rs` has examples;
`cargo test -p breezone-module-<id>`.

## The pieces

- `server/contracts/wit/breezone-module.wit`: the interface. The host gives `log`, `now`, `wait`
  (time a device wants between two requests, 10 s at most), `http` (with `insecure` to accept a
  camera's own certificate, on the local network only: `host::request_insecure`), `exchange` (a
  question and its answer on TCP, read until a length the answer announces, a close, a number of
  bytes or a silence: binary protocols), `subscribe` / `send` / `receive` / `unsubscribe` (WebSocket or TCP
  kept open by the host, each message
  handed to `on-message`), `store-get` / `store-set` (small values of the source), `account`,
  `pressed`, `changed`. The module gives a `source` resource (`open`, `describe`, `read`, `act`,
  `on-message`, `diagnostic`, and the optional calls), `probe`, and `pair` (the steps of the
  appairage when the manifest's `pairing` is `button` or `code`: `Driver::pair` in the SDK,
  `modules/hue/` as an example). Subscriptions take `ws://`, `wss://` (a device of the local
  network may have its own certificate), `tcp://` and `tls://` (a protocol of its own over TLS, a
  service's real certificate checked; interface 1.9: `"api": "^1.9"`, `modules/hoben/` as an
  example). A `code` pairing asks HomeKit's 8 digits unless the manifest says which code:
  `"pairing_code": {"length": 6, "alphabet": "hex", "help": {"fr": …, "en": …, "es": …}}`.
- A device that knows its clients by their certificate (interface 1.11: `"api": "^1.11"`):
  `host::tls_identity(name)` makes a certificate of the module's own (RSA 2048, signed by itself,
  in PEM), which the module keeps in its source's secret; `host::subscribe_tls(url, certificate,
  key)` opens `tls://host:port` showing it, to a device of the local network only;
  `host::peer_rsa_key(subscription)` and `host::rsa_key(certificate)` give the RSA public keys
  (modulus, exponent) of the device and of that certificate. `modules/androidtv/` pairs so with the
  code the TV shows; the bench answers with `testing::set_rsa_keys`.
- An account that is an OAuth 2 one declares `"oauth": {"token_url": "https://…"}` in its
  manifest, with `client_id`, `client_secret` and `refresh_token` in its form: `host::access_token()`
  gives a valid access, which Breezone renews itself (one renewal at a time) and whose new refresh
  token it keeps. The module never writes its account. `modules/netatmo/` is an example; a module
  whose devices come with its account (roles `account` and `driver`) gets its source once the
  account is connected.
- An account that is not OAuth but keeps a session (EZVIZ) stores it with
  `host::account_update(&json!({...}))`: during `check`, it may also change what was typed (a
  password kept as its MD5, a one-time code removed); once kept, never the fields of its form.
  `permissions.network.hosts` takes `*.example.com` for a service whose regions and pictures live
  on subdomains. `modules/ezviz/` is an example.
- A WebSocket that wants headers when it opens (an `Authorization` computed from the Digest
  challenge of a first request), or frames always sent as binary, opens with
  `host::subscribe_with(url, headers, binary)` (interface 1.3: `"requires": {"api": "^1.3"}`); the
  headers of the handshake itself (`Host`, `Upgrade`, `Sec-WebSocket-*`) stay the host's.
  `modules/tydom/` is an example.
- A protocol of several questions and answers on a connection kept open (a handshake, then a
  listing) reads the answers during the call with `host::receive(subscription, timeout)`; what
  comes between calls still reaches `on_message`, in order. `modules/esphome/` is an example
  (Noise encryption with `snow` without its default features: they bring `ring`, which does not
  build for WebAssembly).
- A pairing in several steps (`pairing: "code"`: `start`, then `finish` with the code the
  hardware shows) keeps its state in the module's memory (a `thread_local!`): while a step answers
  `Paired::Next`, Breezone keeps the same instance for the next step on the same `host`, two
  minutes at most. Hardware that remembers its controllers lists `forget` in `optional_calls`:
  `Driver::forget(config, secret)` is called when the source is removed (in an instance of its
  own), so that it can be paired again.
  `modules/homekit/` is an example (HAP: SRP, Ed25519, X25519, ChaCha20-Poly1305 in pure Rust).
- Hardware that keeps schedules of its own lists `schedules` in `optional_calls` and implements
  `Driver::schedules`, `save_schedule` and `delete_schedule` (days, time, devices, an action of a
  trait with its parameters, an optional end; `editable: false` with a `note` for those only its
  app can change). Breezone checks the devices and the action against the catalog first.
- A module of the `service` role implements `Service` (`check` of its account, `query` of the
  contracts of its `provides.services`, as `server/contracts/services/` describes them) and ends
  with `module!(service: MyService)` (or `module!(driver: MyDriver, service: MyService)`). Its
  account's fields (the `config` of its manifest) come from `host::account("<its id>")`; Breezone
  checks each answer against the contract and keeps the caches. `modules/rte/` is an example.
- Conditions for the automations: a service module lists in its manifest `conditions`, fields
  like those of a trait's state (`bool`, `enum` with its `values` and `value_labels`, `integer`,
  `number` with its `unit`), adds `conditions@1.0` to `provides.services`, and answers
  `query("conditions@1", "read")` with an object of their values (a field it cannot tell now is
  left out). Breezone reads it every 5 minutes (`read_every_s` to change it) and offers its fields
  to the rules: the yes/no and the choices as conditions and triggers, the numbers as measures
  with a threshold. `modules/rte/` gives today's and tomorrow's Tempo colour and the days left.
- History Breezone missed (it was stopped, the hardware unreachable): a module whose hardware keeps
  its measures lists `history` in `optional_calls` (interface 1.2: `"api": "^1.2"`) and implements
  `Driver::history(config, secret, reference, since, until)`, which gives a `History`: points in
  time order, each number the mean over its `period`, a counter (kWh) what it rose by, and `more`
  to be asked the rest (keep each answer short). Only what the hardware measured: Breezone fills
  the gaps of its history with it, the counters counted back from the value after the gap.
  `modules/shelly/` is an example (`EM1Data.GetData`, a record a minute).
- Devices whose entities come one by one (a bridge announcing each value the first time it
  reports): `"describe_each_read": true` in the manifest makes Breezone describe the source again
  after each read, so a device gains the traits of its late entities. `modules/mqtt/` uses it.
- A bridge whose devices come and go (a Zigbee coordinator): when a reading gives the state of a
  reference it did not describe, Breezone describes the source again, once for that reference, so
  that a device just paired shows up by itself. `modules/tasmota/` is an example.
- A camera whose live video comes from its service or has an address of the moment lists
  `live_stream` in `optional_calls` (interface 1.13: `"api": "^1.13"`) and implements
  `Driver::live_stream(config, secret, reference)`: `{"url", "username"?, "password"?}`, an RTSP
  stream Breezone reads or an HLS playlist (`https://…m3u8`) it relays, on a host the manifest lets
  the module reach (checked by Breezone), never shown to the viewers. Its state says `live: true`
  when it can stream. `modules/netatmo/` (HLS), `modules/unifiprotect/` and `modules/ezviz/` (RTSP).
- Hardware that keeps the names of its devices lists `rename` in `optional_calls` (interface 1.4:
  `"api": "^1.4"`) and implements `Driver::rename(config, secret, reference, name)`: Breezone calls
  it, in an instance of its own, when a device is named in Breezone (the answer does not wait for
  it). `modules/tasmota/` gives the name to a Zigbee device (`ZbName`) and to a relay
  (`FriendlyName`).
- A module that orchestrates the devices of others (a table of ambience driving the speakers)
  names their kinds in `permissions.devices` (kinds of `contracts/ui.json`: `["speaker"]`, interface
  1.5: `"api": "^1.5"`): `host::devices()` lists those of other modules (id, traits, name, room,
  state) and `host::act(id, trait, action, params)` drives one, checked against the catalog as any
  action. Never its own devices, never a kind it does not name; the bench gives them with
  `testing::devices` and tells what it did with `testing::acted`. Only the devices of this home:
  never those another Breezone server shares.
- How loud a song Breezone serves to the speakers is along its length (interface 1.6:
  `"api": "^1.6"`): `host::media_profile(url)` gives ten values a second, 0 to 255, for the link a
  speaker plays (`track_url` of a `media.player`); `None` while Breezone works it out, the first
  time. The bench gives one with `testing::profile`, and `testing::set_now` sets its clock.
  Where its kicks are (interface 1.10: `"api": "^1.10"`): `host::media_kicks(url)` gives them in
  milliseconds from its start (the bench: `testing::kicks`).
- A stream of frames to a bridge of lights (interface 1.7: `"api": "^1.7"`): `host::dtls(url,
  identity, psk)` opens `dtls://host:port`, DTLS 1.2 keyed by a shared secret, each
  `host::send` one datagram; `host::ticks(ms)` gives a beat, `on_message` every `ms` (20 ms at
  least) with the time in milliseconds (`host::tick_ms(data)`), from which each frame is worked out.
  The Hue module streams its entertainment areas so (`light.show@1`, 25 frames a second).
- UDP (interface 1.10: `"api": "^1.10"`): `host::udp("udp://host:port")`, each `host::send` one
  datagram, each datagram received to `on_message` (or `host::receive` during a call). A broadcast
  address (`udp://255.255.255.255:port`, or the `.255` of a private network) needs
  `"permissions": {"network": {"udp_broadcast": true}}`; `host::wake_on_lan(mac, near)` sends the
  magic packet so (`modules/samsungtv/`, `modules/webos/`), to `255.255.255.255`, to the `.255`
  of the device's network and to the device itself. A broadcast reaches the local network only from
  the host's network (`network_mode: host`): from Docker's own network, only what is sent to an
  address gets through. The bench keeps the addresses opened (`testing::subscribed`).
- Announces broadcast by the devices on a fixed port (interface 1.12: `"api": "^1.12"`):
  `host::listen_udp(port)` listens on that port of the server, declared in
  `"permissions": {"network": {"udp_listen": [6667]}}` (1024 and up). Each datagram from the local
  network comes to `on_message`, after the 4 bytes of the address that sent it
  (`host::heard(data)`). Several sources may listen on one port: each gets every datagram. Nothing
  is sent on it. Like a broadcast, it works from the host's network only (`modules/tuya/`).
- Devices that announce themselves by mDNS, their state in their TXT (interface 1.12):
  `host::watch_mdns("_ewelink._tcp")`, the service declared in
  `"permissions": {"network": {"mdns": ["_ewelink._tcp"]}}`. Each instance comes to `on_message`
  as the device announces it (at each change of its TXT) or answers the question Breezone asks
  every minute: `host::announced(data)` gives its name, address, port and TXT. One watch per
  service, shared by the sources. Heard from the host's network only (`modules/sonoff/`).
- Hardware that answers only a UDP hello (Broadlink): `discovery.udp` of the manifest,
  `[{"port": 80, "hello": "<hex>"}]`. During a search Breezone sends the hello to the whole network
  and to each address of it (the way that works from a container), then asks `identify` of each
  one that answers from that port, with `announced` = `{"udp": {"port": 80, "reply": "<hex>"}}`.
- A folder of the server to offer, read only (the albums of a table of ambience):
  `permissions.folder` names the environment variable an administrator sets to it, always one of
  the module's own (`BREEZONE_<ID>_…`: `"BREEZONE_AMBIANCE_MUSIC"`). The module never opens it:
  Breezone lists it (`GET /api/media/folder?module=<id>&path=…`) and serves its audio files
  through signed paths (`/media/…`), which the page then plays with the module's actions
  (`play_url`).
- The address of a file Breezone serves on the local network (interface 1.8: `"api": "^1.8"`):
  `host::lan_url(path)` makes a signed path (`/media/…`) the address a device of the local network
  fetches (`http://<address>:<port>/media/…`), refused while Breezone does not know its address
  there. The Sonos module gives its speakers the songs so; a browser plays the path as it is. The
  bench sets that address with `testing::set_lan_base`.
- A page of its own in the web and the app: `pages` of its manifest, made of the blocks of
  `contracts/ui.json` (`devices`, `console`, `deck`, `mixer`, `pads`, `library`), which each client
  draws with its own components (`GET /api/ui/pages`). No HTML, no code of interface: a client that
  does not know a block says so in its place.
- Screens of its own in its detail of Settings › Modules: `settings` of its manifest, blocks drawn
  there with the devices of that source only. `items` lists the entries of a list field of each
  device with a trait (the buttons of a remote), with actions on each; `flow` is a step by step
  (an action starts it with its parameters asked in a form, an enum field says each step in the
  words of its values, `poll` is sent every two seconds while it waits for the user). Broadlink
  learns its codes so (`remote.learner@1`, `remote.codes@1`).
- The network scan: a module lists `identify` in `optional_calls` and implements
  `Driver::identify(host, announced)`, which gives a `Found` (model, note, device id, firmware,
  MAC, flags for its appairage, whether it is supported). It is asked for an address where one of
  the ports of `discovery.tcp` is open (`announced` is `None`: it may ask the hardware), or with
  what the hardware announced by mDNS (`discovery.mdns`: service, name, port, TXT; nothing to ask
  it). `modules/homekit/` (mDNS only) and `modules/esphome/` (both) are examples.
- An account may show what it reaches beside its fields: during `check`, the module keeps
  `{"shown": {...}}` with `host::account_update` (the homes of Netatmo, the devices of EZVIZ);
  it is shown with the account, never as part of its secret. A field of its form may also be kept
  as written (a meter number without the spaces typed: `modules/linky/`).
- A service the core uses by itself sets `"internal": true` in its manifest: never switched off,
  not listed in Settings › Accounts and services. `modules/airzone_local/` is one: the core keeps
  the installations and zones of Airzone, the module speaks to the WebServers
  (`airzone.webserver@1`, a document passed as it is: the type `json` of a contract).
- The configuration of a source gets what its manifest's `fills` ask (`server.timezone`) at each
  start, also for a source that came with its account.
- A call computes for 10 s at most; the time it waits in the host (the network, `host::wait`)
  is not counted, so that a slow device (a key checked in 12 s) is not cut.
- Versions of the interface: `driver` and `service` stay as in 1.0, so that a module built
  before still loads on a newer server; a call added later goes in `extras` (each one optional,
  looked up by the host only if the module exports it). A module that uses a function of `host`
  added later requires its version: `"requires": {"api": "^1.1"}` for `host::receive` (1.1),
  and an older server does not offer it. `modules/testing/contract-1-0` is built against the
  1.0 interface, kept as it was, and must keep loading.
- `server/contracts/module.schema.json`: the manifest (`manifest.json`), with
  `server/contracts/module.example.json` as an example. The traits a module provides are those
  of `server/contracts/traits/`. A value or a setting no trait fits (a mode, a level of the
  hardware) is a device of its own, of kind `other`, with a generic trait: `generic.switch`
  (on/off), `generic.number` (its `unit`, `min`, `max`, `step` in its state), `generic.select`
  (its `options` in its state), `generic.sensor` (a `value` and its `unit`, or a `text`) or
  `generic.button`. Its name is its label. They never replace a trait that fits (a light, a
  shutter, a battery).
- The tests of the server run the modules shipped with Breezone (`server/tests/support`): built
  once, packed as in the image, their requests to a service of the Internet sent to a local fake
  (`breezone_server::modules::wasm::redirect_for_tests("api.netatmo.com", "127.0.0.1:port")`,
  development builds only).
- `modules/tasmota/`: a complete module on the SDK, with its tests, to start from.
- `modules/testing/misbehave`: a module written on the raw interface (no SDK), which misbehaves
  on purpose for the tests of the host.

## Build, pack, try

```
cd modules
cargo build --release --target wasm32-wasip2 -p breezone-module-<id>
cargo run --manifest-path ../server/Cargo.toml --bin module-publish -- \
  pack <id>/manifest.json target/wasm32-wasip2/release/breezone_module_<id>.wasm /tmp/out
```

**In development**, without signing: start a development build of the server with
`BREEZONE_MODULES_DEV=/tmp/out` (for instance `BREEZONE_MODULES_DEV=/tmp/out ./scripts/dev.sh`):
the packages of that folder are installed at each start, marked « in development, not signed ».
A release build never reads that folder.

## Publish your own source of modules

1. A key, kept secret: `openssl genpkey -algorithm ed25519 -out my-modules.pem`; its public half in
   base64: `openssl pkey -in my-modules.pem -pubout -outform DER | tail -c 32 | base64`.
2. The index: `module-publish index <current index.json, or -> <out> <out>/*.bzm` (its number
   grows at each publication: Breezone refuses an older one).
3. Sign each `.message` written by `module-publish`:
   `openssl pkeyutl -sign -inkey my-modules.pem -rawin -in X.message -out sig && base64 -w0 sig > X.sig`.
4. Serve the folder (`index.json`, `index.json.sig`, the `.bzm` and their `.bzm.sig`) over HTTPS, or
   over HTTP on your local network.
5. In Breezone: Settings › Modules › Library › Sources of modules › Add: its address and the public
   key. Its modules show as « unofficial ». A module of another source never replaces a module of
   Breezone, nor a module installed from another source.

Breezone's own modules are published by `.github/workflows/modules.yml`, signed with the key of
Breezone's releases:

- **raise the `version` of a module's `manifest.json` and push it on `main`**: that module is built,
  tested, published and tagged (`module-<id>-v<version>`); a change of code without a new version
  is not published (installations would not see it as an update);
- or push a tag `module-<id>-v<version>` (one at a time: GitHub starts no workflow for more than
  three tags pushed at once);
- or run the workflow by hand (`gh workflow run modules.yml -f modules="shelly trydan"`), for
  several modules in one run.

A version already in the library is left as it is.
