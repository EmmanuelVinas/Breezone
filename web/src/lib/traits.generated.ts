// Generated from server/contracts/traits by `BREEZONE_WRITE_GENERATED=1 cargo test --test generated` (in server/): do not edit.

/** Deck (`audio.deck@1`): state. */
export type AudioDeckState = {
  /** Playing */
  playing: boolean
  /** Volume (%) */
  volume: number
  /** Title */
  title: string | null
  /** Artist */
  artist: string | null
  /** Station */
  station: string | null
  /** Source */
  source: "music" | "radio" | "tv" | "line_in" | null
  /** Load a favourite */
  favorite: string | null
  /** Favourites */
  favorites: string[] | null
  /** Cover of each favourite */
  favorite_arts: string[] | null
  /** Service of each favourite */
  favorite_services: string[] | null
  /** Plays on */
  zone: string | null
  /** Speakers of the deck */
  zone_speakers: string[] | null
  /** Add or remove a speaker */
  speaker: string | null
  /** Speakers */
  speakers: string[] | null
  /** Position in the track (s) */
  track_position: number | null
  /** Length of the track (s) */
  track_duration: number | null
  /** Bass */
  bass: number | null
  /** Treble */
  treble: number | null
  /** Loudness */
  loudness: boolean | null
  /** Queue */
  queue: string[] | null
  /** Kind of each track of the queue (audio, video) */
  queue_kinds: string[] | null
  /** Track playing in the queue */
  track: number | null
  /** Lights of the deck */
  deck_lights: string[] | null
  /** Lights */
  lights: string[] | null
  /** Lights in sync */
  sync: boolean | null
  /** Colour of the lights */
  light_color: string | null
  /** Brightness of the lights (%) */
  light_brightness: number | null
  /** Colour of each track of the queue */
  track_colors: string[] | null
  /** Address of the track playing */
  track_url: string | null
  /** Effect of the lights */
  light_effect: "fixed" | "breathe" | "cycle" | "beat" | null
  /** Speed of the effect */
  light_speed: "slow" | "medium" | "fast" | null
  /** Other colours of the lights */
  light_colors: string[] | null
  /** Offset of the real-time lights (ms) */
  light_offset: number | null
}

/** Deck (`audio.deck@1`): action `set`. */
export type AudioDeckSet = {
  playing?: boolean
  volume?: number
}

/** Deck (`audio.deck@1`): action `previous`, without parameters. */
export type AudioDeckPrevious = Record<string, never>

/** Deck (`audio.deck@1`): action `next`, without parameters. */
export type AudioDeckNext = Record<string, never>

/** Deck (`audio.deck@1`): action `play_favorite`. */
export type AudioDeckPlayFavorite = {
  favorite: string
}

/** Deck (`audio.deck@1`): action `toggle_speaker`. */
export type AudioDeckToggleSpeaker = {
  speaker: string
}

/** Deck (`audio.deck@1`): action `set_pad`. */
export type AudioDeckSetPad = {
  pad: number
  name?: string
  color?: string
}

/** Deck (`audio.deck@1`): action `seek`. */
export type AudioDeckSeek = {
  position: number
}

/** Deck (`audio.deck@1`): action `tone`. */
export type AudioDeckTone = {
  bass?: number
  treble?: number
  loudness?: boolean
}

/** Deck (`audio.deck@1`): action `play_url`. */
export type AudioDeckPlayUrl = {
  url: string
  title?: string
}

/** Deck (`audio.deck@1`): action `queue_url`. */
export type AudioDeckQueueUrl = {
  url: string
  title?: string
}

/** Deck (`audio.deck@1`): action `play_track`. */
export type AudioDeckPlayTrack = {
  track: number
}

/** Deck (`audio.deck@1`): action `insert_url`. */
export type AudioDeckInsertUrl = {
  url: string
  title?: string
  position: number
}

/** Deck (`audio.deck@1`): action `remove_track`. */
export type AudioDeckRemoveTrack = {
  track: number
}

/** Deck (`audio.deck@1`): action `move_track`. */
export type AudioDeckMoveTrack = {
  track: number
  to: number
}

/** Deck (`audio.deck@1`): action `clear_queue`, without parameters. */
export type AudioDeckClearQueue = Record<string, never>

/** Deck (`audio.deck@1`): action `toggle_light`. */
export type AudioDeckToggleLight = {
  light: string
}

/** Deck (`audio.deck@1`): action `set_lights`. */
export type AudioDeckSetLights = {
  sync?: boolean
  color?: string
  brightness?: number
  effect?: "fixed" | "breathe" | "cycle" | "beat"
  speed?: "slow" | "medium" | "fast"
  offset_ms?: number
}

/** Deck (`audio.deck@1`): action `set_track_color`. */
export type AudioDeckSetTrackColor = {
  title: string
  color: string
}

/** Mixing desk (`audio.mixer@1`): state. */
export type AudioMixerState = {
  /** Crossfader (A → B) (%) */
  crossfader: number
  /** Main volume (%) */
  master: number
  /** Fade time (s) */
  fade_s: number
  /** Scenarios */
  scenarios: string[] | null
  /** Scenarios (JSON) */
  scenario_book: string | null
  /** Scenario playing */
  scenario: string | null
  /** Step playing */
  scenario_step: number | null
  /** Steps */
  scenario_steps: number | null
  /** Next step in (s) */
  scenario_next_in: number | null
  /** Scenario paused */
  scenario_paused: boolean | null
}

/** Mixing desk (`audio.mixer@1`): action `set`. */
export type AudioMixerSet = {
  crossfader?: number
  master?: number
  fade_s?: number
}

/** Mixing desk (`audio.mixer@1`): action `fade`. */
export type AudioMixerFade = {
  crossfader: number
}

/** Mixing desk (`audio.mixer@1`): action `save_scenario`. */
export type AudioMixerSaveScenario = {
  definition: string
  previous?: string
}

/** Mixing desk (`audio.mixer@1`): action `delete_scenario`. */
export type AudioMixerDeleteScenario = {
  scenario: string
}

/** Mixing desk (`audio.mixer@1`): action `run_scenario`. */
export type AudioMixerRunScenario = {
  scenario: string
  step?: number
}

/** Mixing desk (`audio.mixer@1`): action `scenario_next`, without parameters. */
export type AudioMixerScenarioNext = Record<string, never>

/** Mixing desk (`audio.mixer@1`): action `scenario_previous`, without parameters. */
export type AudioMixerScenarioPrevious = Record<string, never>

/** Mixing desk (`audio.mixer@1`): action `stop_scenario`, without parameters. */
export type AudioMixerStopScenario = Record<string, never>

/** Mixing desk (`audio.mixer@1`): action `pause_scenario`, without parameters. */
export type AudioMixerPauseScenario = Record<string, never>

/** Mixing desk (`audio.mixer@1`): action `resume_scenario`, without parameters. */
export type AudioMixerResumeScenario = Record<string, never>

/** Remote or button (`button@1`): state. */
export type ButtonState = {
  /** Buttons */
  buttons: number
  /** Last button pressed */
  last_button: number | null
  /** Last press */
  last_press: "single" | "double" | "long" | null
  /** Time of the last press (s) */
  last_at: number | null
  /** Names of the buttons */
  labels: string[] | null
  /** Colours of the buttons (#rrggbb) */
  colors: string[] | null
}

/** Remote or button (`button@1`): action `press`. */
export type ButtonPress = {
  button: number
  press?: "single" | "double" | "long"
}

/** Camera or doorbell (`camera@1`): state. */
export type CameraState = {
  /** Online */
  online: boolean
  /** Motion */
  motion: boolean
  /** Last event */
  last_event: string | null
  /** Time of the last event (s) */
  last_event_at: number | null
  /** Time of the last picture (s) */
  image_at: number | null
  /** Live view available */
  live: boolean | null
}

/** Electric heater (`climate.heater@1`): state. */
export type ClimateHeaterState = {
  /** Mode */
  mode: "schedule" | "comfort" | "comfort_1" | "comfort_2" | "eco" | "frost" | "off"
  /** Available modes */
  modes: string[] | null
  /** Temperature (°C) */
  room_temp: number | null
  /** Power (W) */
  power: number | null
}

/** Electric heater (`climate.heater@1`): action `set`. */
export type ClimateHeaterSet = {
  mode: "schedule" | "comfort" | "comfort_1" | "comfort_2" | "eco" | "frost" | "off"
}

/** Heating & cooling (`climate.zone@1`): state. */
export type ClimateZoneState = {
  /** On */
  on: boolean
  /** Temperature (°C) */
  room_temp: number | null
  /** Humidity (%) */
  humidity: number | null
  /** Setpoint (°C) */
  setpoint: number | null
  /** Cooling setpoint (°C) */
  cool_setpoint: number | null
  /** Heating setpoint (°C) */
  heat_setpoint: number | null
  /** Mode */
  mode: "stop" | "cooling" | "heating" | "fan" | "dry" | "aux_heating" | "auto" | null
  /** Fan speed */
  speed: number | null
  /** Sleep (min) */
  sleep: number | null
  /** In demand */
  demand: boolean
  /** Air quality */
  air_quality: "good" | "regular" | "bad" | null
  /** Battery (%) */
  battery: number | null
}

/** Heating & cooling (`climate.zone@1`): action `set`. */
export type ClimateZoneSet = {
  on?: boolean
  setpoint?: number
  cool_setpoint?: number
  heat_setpoint?: number
  mode?: "stop" | "cooling" | "heating" | "fan" | "dry" | "aux_heating" | "auto"
  speed?: number
  sleep?: number
}

/** Shutter, blind or window (`cover.position@1`): state. */
export type CoverPositionState = {
  /** Opening (%) */
  position: number
  /** Opening asked (%) */
  target: number | null
  /** Moving */
  moving: "opening" | "closing" | "stopped" | null
  /** Can be stopped on the way */
  stoppable: boolean | null
}

/** Shutter, blind or window (`cover.position@1`): action `set`. */
export type CoverPositionSet = {
  position: number
}

/** Shutter, blind or window (`cover.position@1`): action `stop`, without parameters. */
export type CoverPositionStop = Record<string, never>

/** Battery (`energy.battery@1`): state. */
export type EnergyBatteryState = {
  /** Charge (%) */
  soc: number
  /** Status */
  status: "charging" | "discharging" | "idle" | null
  /** Capacity (kWh) */
  capacity: number | null
  /** Panels connected (W) */
  solar_power: number | null
  /** To the home (W) */
  output_power: number | null
}

/** Energy meter (`energy.meter@1`): state. */
export type EnergyMeterState = {
  /** Energy consumed (kWh) */
  energy_in: number
  /** Energy returned (kWh) */
  energy_out: number | null
}

/** EV charger (`ev.charger@1`): state. */
export type EvChargerState = {
  /** Status */
  status: "available" | "plugged" | "charging" | "fault"
  /** Vehicle plugged in */
  vehicle: boolean | null
  /** Paused */
  paused: boolean
  /** Locked */
  locked: boolean
  /** Session energy (kWh) */
  session_energy: number
  /** Session duration (s) */
  session_secs: number
  /** Charging current (A) */
  limit: number | null
  /** Minimum current (A) */
  limit_min: number | null
  /** Maximum current (A) */
  limit_max: number | null
  /** Phases */
  phases: number | null
  /** Current set by the charger */
  auto_limit: boolean | null
  /** Stops at (kWh) */
  energy_goal: number | null
  /** Charger timer */
  timer: boolean | null
  /** Power profiles of the charger */
  power_schedule: boolean | null
}

/** EV charger (`ev.charger@1`): action `set_limit`. */
export type EvChargerSetLimit = {
  limit: number
}

/** EV charger (`ev.charger@1`): action `start`. */
export type EvChargerStart = {
  limit?: number
  energy?: number
}

/** EV charger (`ev.charger@1`): action `stop`, without parameters. */
export type EvChargerStop = Record<string, never>

/** EV charger (`ev.charger@1`): action `lock`. */
export type EvChargerLock = {
  locked: boolean
}

/** EV charger (`ev.charger@1`): action `set_timer`. */
export type EvChargerSetTimer = {
  on: boolean
}

/** EV charger (`ev.charger@1`): action `set_power_schedule`. */
export type EvChargerSetPowerSchedule = {
  on: boolean
}

/** EV charger (`ev.charger@1`): action `set_auto_limit`. */
export type EvChargerSetAutoLimit = {
  on: boolean
}

/** Fan (`fan@1`): state. */
export type FanState = {
  /** On */
  on: boolean
  /** Speed (%) */
  speed: number | null
  /** Mode */
  preset: string | null
  /** Modes */
  presets: string[] | null
  /** Oscillating */
  oscillating: boolean | null
  /** Direction */
  direction: "forward" | "reverse" | null
}

/** Fan (`fan@1`): action `set`. */
export type FanSet = {
  on?: boolean
  speed?: number
  preset?: string
  oscillating?: boolean
  direction?: "forward" | "reverse"
}

/** Gateway (`gateway@1`): state. */
export type GatewayState = {
  /** Connected */
  online: boolean
  /** Devices */
  devices: number
  /** Unreachable devices */
  unavailable: number
}

/** Light (`light@1`): state. */
export type LightState = {
  /** On */
  on: boolean
  /** Brightness (%) */
  brightness: number | null
  /** White temperature (K) */
  color_temp: number | null
  /** Warmest white (K) */
  color_temp_min: number | null
  /** Coolest white (K) */
  color_temp_max: number | null
  /** Color */
  color: string | null
  /** Mode */
  mode: "white" | "color" | null
  /** Reachable */
  reachable: boolean | null
  /** Shortest moment (ms) */
  flash_min_ms: number | null
}

/** Light (`light@1`): action `set`. */
export type LightSet = {
  on?: boolean
  brightness?: number
  color_temp?: number
  color?: string
  transition_ms?: number
}

/** Entertainment area (`light.show@1`): state. */
export type LightShowState = {
  /** Lights of the area */
  lights: string[]
  /** Linked for real time */
  linked: boolean
  /** Streaming */
  streaming: boolean
  /** Effect playing */
  effect: "fixed" | "breathe" | "cycle" | "beat" | null
}

/** Entertainment area (`light.show@1`): action `link`, without parameters. */
export type LightShowLink = Record<string, never>

/** Entertainment area (`light.show@1`): action `show`. */
export type LightShowShow = {
  color: string
  brightness: number
  effect: "fixed" | "breathe" | "cycle" | "beat"
  speed?: "slow" | "medium" | "fast"
  colors?: string[]
  url?: string
  position_ms?: number
  at_ms?: number
  offset_ms?: number
}

/** Entertainment area (`light.show@1`): action `stop`, without parameters. */
export type LightShowStop = Record<string, never>

/** Lock (`lock@1`): state. */
export type LockState = {
  /** Locked */
  locked: boolean
  /** State */
  status: "locked" | "unlocked" | "locking" | "unlocking" | "open" | "opening" | "jammed" | null
  /** Can open the door */
  openable: boolean | null
  /** Battery (%) */
  battery: number | null
}

/** Lock (`lock@1`): action `set`. */
export type LockSet = {
  locked: boolean
}

/** Lock (`lock@1`): action `open`, without parameters. */
export type LockOpen = Record<string, never>

/** Speaker (`media.player@1`): state. */
export type MediaPlayerState = {
  /** Playing */
  playing: boolean
  /** Volume (%) */
  volume: number
  /** Muted */
  muted: boolean | null
  /** Title */
  title: string | null
  /** Artist */
  artist: string | null
  /** Album */
  album: string | null
  /** Station */
  station: string | null
  /** Source */
  source: "music" | "radio" | "tv" | "line_in" | null
  /** Favourite */
  favorite: string | null
  /** Favourites */
  favorites: string[] | null
  /** Cover of each favourite */
  favorite_arts: string[] | null
  /** Service of each favourite */
  favorite_services: string[] | null
  /** Plays with */
  group: string | null
  /** Grouped */
  grouped: boolean | null
  /** Other speakers */
  speakers: string[] | null
  /** Position in the track (s) */
  track_position: number | null
  /** Precise position in the track (ms) */
  track_position_ms: number | null
  /** Time of the precise position (ms) */
  track_position_at: number | null
  /** Playback speed (%) */
  rate: number | null
  /** Length of the track (s) */
  track_duration: number | null
  /** Bass */
  bass: number | null
  /** Treble */
  treble: number | null
  /** Loudness */
  loudness: boolean | null
  /** Model */
  model: string | null
  /** Queue */
  queue: string[] | null
  /** Kind of each track of the queue (audio, video) */
  queue_kinds: string[] | null
  /** Track playing in the queue */
  track: number | null
  /** Address of the track playing */
  track_url: string | null
  /** Streams played at once */
  streams: number | null
  /** State of each stream */
  stream_states: Record<string, unknown>[] | null
}

/** Speaker (`media.player@1`): action `set`. */
export type MediaPlayerSet = {
  playing?: boolean
  volume?: number
  muted?: boolean
  rate?: number
  stream?: number
}

/** Speaker (`media.player@1`): action `previous`. */
export type MediaPlayerPrevious = {
  stream?: number
}

/** Speaker (`media.player@1`): action `next`. */
export type MediaPlayerNext = {
  stream?: number
}

/** Speaker (`media.player@1`): action `play_favorite`. */
export type MediaPlayerPlayFavorite = {
  favorite: string
  stream?: number
}

/** Speaker (`media.player@1`): action `join`. */
export type MediaPlayerJoin = {
  speaker: string
  stream?: number
}

/** Speaker (`media.player@1`): action `leave`. */
export type MediaPlayerLeave = {
  stream?: number
}

/** Speaker (`media.player@1`): action `seek`. */
export type MediaPlayerSeek = {
  position: number
  stream?: number
}

/** Speaker (`media.player@1`): action `tone`. */
export type MediaPlayerTone = {
  bass?: number
  treble?: number
  loudness?: boolean
  stream?: number
}

/** Speaker (`media.player@1`): action `play_url`. */
export type MediaPlayerPlayUrl = {
  url: string
  title?: string
  start_ms?: number
  rate?: number
  sync_stream?: number
  sync_at_ms?: number
  fade_ms?: number
  volume?: number
  other_volume?: number
  stream?: number
}

/** Speaker (`media.player@1`): action `queue_url`. */
export type MediaPlayerQueueUrl = {
  url: string
  title?: string
  stream?: number
}

/** Speaker (`media.player@1`): action `play_track`. */
export type MediaPlayerPlayTrack = {
  track: number
  stream?: number
}

/** Speaker (`media.player@1`): action `insert_url`. */
export type MediaPlayerInsertUrl = {
  url: string
  title?: string
  position: number
  stream?: number
}

/** Speaker (`media.player@1`): action `remove_track`. */
export type MediaPlayerRemoveTrack = {
  track: number
  stream?: number
}

/** Speaker (`media.player@1`): action `move_track`. */
export type MediaPlayerMoveTrack = {
  track: number
  to: number
  stream?: number
}

/** Speaker (`media.player@1`): action `clear_queue`. */
export type MediaPlayerClearQueue = {
  stream?: number
}

/** TV (`media.tv@1`): state. */
export type MediaTvState = {
  /** On */
  on: boolean
  /** Volume (%) */
  volume: number | null
  /** Muted */
  muted: boolean | null
  /** Input */
  input: string | null
  /** Inputs */
  inputs: string[] | null
  /** App */
  app: string | null
  /** Apps */
  apps: string[] | null
  /** Channel */
  channel: string | null
  /** Programme */
  title: string | null
  /** Playing */
  playing: boolean | null
  /** Model */
  model: string | null
}

/** TV (`media.tv@1`): action `set`. */
export type MediaTvSet = {
  on?: boolean
  volume?: number
  muted?: boolean
}

/** TV (`media.tv@1`): action `select_input`. */
export type MediaTvSelectInput = {
  input: string
}

/** TV (`media.tv@1`): action `launch_app`. */
export type MediaTvLaunchApp = {
  app: string
}

/** TV (`media.tv@1`): action `key`. */
export type MediaTvKey = {
  key: "up" | "down" | "left" | "right" | "ok" | "back" | "home" | "menu" | "play_pause" | "volume_up" | "volume_down" | "channel_up" | "channel_down" | "mute" | "info"
}

/** Solar inverter (`solar.inverter@1`): state. */
export type SolarInverterState = {
  /** Production today (kWh) */
  energy_today: number
  /** Total production (kWh) */
  energy_total: number | null
  /** Temperature (°C) */
  temperature: number | null
  /** Grid frequency (Hz) */
  frequency: number | null
  /** Panels */
  panels: number
}

/** Solar panel (`solar.panel@1`): state. */
export type SolarPanelState = {
  /** Power (W) */
  power: number
  /** Voltage (V) */
  voltage: number | null
  /** Current (A) */
  current: number | null
  /** Production today (kWh) */
  energy_today: number
  /** Total production (kWh) */
  energy_total: number | null
  /** Inverter */
  inverter: string
  /** Input */
  port: number
}

/** Power (`energy.power@1`): state. */
export type EnergyPowerState = {
  /** Power (W) */
  power: number
  /** Phase A (W) */
  power_a: number | null
  /** Phase B (W) */
  power_b: number | null
  /** Phase C (W) */
  power_c: number | null
  /** Voltage (V) */
  voltage: number | null
  /** Current (A) */
  current: number | null
  /** End of the measure (s) */
  measured_at: number | null
  /** Length of the measure (s) */
  measured_over: number | null
}

/** Environment sensor (`environment.sensor@1`): state. */
export type EnvironmentSensorState = {
  /** Temperature (°C) */
  temperature: number | null
  /** Humidity (%) */
  humidity: number | null
  /** Pressure (hPa) */
  pressure: number | null
  /** CO₂ (ppm) */
  co2: number | null
  /** Illuminance (lx) */
  illuminance: number | null
  /** Battery (%) */
  battery: number | null
}

/** Button (`generic.button@1`): state, without values. */
export type GenericButtonState = Record<string, never>

/** Button (`generic.button@1`): action `press`, without parameters. */
export type GenericButtonPress = Record<string, never>

/** Number setting (`generic.number@1`): state. */
export type GenericNumberState = {
  /** Value */
  value: number
  /** Minimum */
  min: number | null
  /** Maximum */
  max: number | null
  /** Step */
  step: number | null
  /** Unit */
  unit: string | null
}

/** Number setting (`generic.number@1`): action `set`. */
export type GenericNumberSet = {
  value: number
}

/** Choice from a list (`generic.select@1`): state. */
export type GenericSelectState = {
  /** Choice */
  value: string
  /** Possible choices */
  options: string[]
}

/** Choice from a list (`generic.select@1`): action `set`. */
export type GenericSelectSet = {
  value: string
}

/** Measure (`generic.sensor@1`): state. */
export type GenericSensorState = {
  /** Value */
  value: number | null
  /** Value */
  text: string | null
  /** State */
  code: "yes" | "no" | "locked" | "unlocked" | "unsupported" | null
  /** Unit */
  unit: string | null
}

/** On / off (`generic.switch@1`): state. */
export type GenericSwitchState = {
  /** On */
  on: boolean
}

/** On / off (`generic.switch@1`): action `set`. */
export type GenericSwitchSet = {
  on: boolean
}

/** Contact sensor (`sensor.contact@1`): state. */
export type SensorContactState = {
  /** Open */
  open: boolean
  /** Battery (%) */
  battery: number | null
}

/** Leak sensor (`sensor.leak@1`): state. */
export type SensorLeakState = {
  /** Leak */
  leak: boolean
  /** Battery (%) */
  battery: number | null
}

/** Motion sensor (`sensor.motion@1`): state. */
export type SensorMotionState = {
  /** Motion */
  motion: boolean
  /** Battery (%) */
  battery: number | null
}

/** Presence sensor (`sensor.presence@1`): state. */
export type SensorPresenceState = {
  /** Presence */
  presence: boolean
  /** Battery (%) */
  battery: number | null
}

/** Smoke detector (`sensor.smoke@1`): state. */
export type SensorSmokeState = {
  /** Smoke */
  smoke: boolean
  /** Battery (%) */
  battery: number | null
}

/** Vibration sensor (`sensor.vibration@1`): state. */
export type SensorVibrationState = {
  /** Vibration */
  vibration: boolean
  /** Battery (%) */
  battery: number | null
}

/** Solar forecast (`solar.forecast@1`): state. */
export type SolarForecastState = {
  /** Power expected now (W) */
  power: number
  /** Production expected today (kWh) */
  energy_today: number | null
  /** Still to produce today (kWh) */
  energy_remaining: number | null
  /** Production expected tomorrow (kWh) */
  energy_tomorrow: number | null
}

/** Relay (`switch.relay@1`): state. */
export type SwitchRelayState = {
  /** On */
  on: boolean
}

/** Relay (`switch.relay@1`): action `set`. */
export type SwitchRelaySet = {
  on: boolean
}

/** Ventilation valve (`ventilation.room@1`): state. */
export type VentilationRoomState = {
  /** Air flow (m³/h) */
  flow: number
  /** Nominal flow (m³/h) */
  nominal: number | null
  /** Ventilation level (%) */
  level: number | null
  /** Profile */
  profile: "eco" | "health" | "intense" | null
  /** Boosting */
  boost: boolean
  /** Boost ends in (s) */
  boost_remaining: number | null
  /** Humidity (%) */
  humidity: number | null
  /** Temperature at the unit (extract air) (°C) */
  temperature: number | null
  /** CO₂ (ppm) */
  co2: number | null
  /** VOC (ppm) */
  voc: number | null
  /** Air quality index */
  air_quality_index: number | null
  /** Main cause */
  main_pollutant: "humidity" | "co2" | "voc" | "other" | null
}

/** Ventilation valve (`ventilation.room@1`): action `boost`. */
export type VentilationRoomBoost = {
  minutes: number
}

/** Ventilation valve (`ventilation.room@1`): action `stop_boost`, without parameters. */
export type VentilationRoomStopBoost = Record<string, never>

/** Ventilation valve (`ventilation.room@1`): action `set_profile`. */
export type VentilationRoomSetProfile = {
  profile: "eco" | "health" | "intense"
}

/** Ventilation unit (`ventilation.unit@1`): state. */
export type VentilationUnitState = {
  /** Air flow (m³/h) */
  flow: number
  /** Power (W) */
  power: number | null
  /** Air quality index */
  air_quality_index: number | null
  /** Main cause */
  main_pollutant: "humidity" | "co2" | "voc" | "other" | null
  /** Room most in demand */
  worst_room: string | null
  /** Boosting */
  boost: boolean
  /** Room measures */
  sensors: boolean
}

/** Ventilation unit (`ventilation.unit@1`): action `boost`. */
export type VentilationUnitBoost = {
  minutes: number
}

/** Ventilation unit (`ventilation.unit@1`): action `stop_boost`, without parameters. */
export type VentilationUnitStopBoost = Record<string, never>

/** Code remote (`remote.codes@1`): state. */
export type RemoteCodesState = {
  /** Buttons */
  buttons: string[]
}

/** Code remote (`remote.codes@1`): action `press`. */
export type RemoteCodesPress = {
  button: string
}

/** Code remote (`remote.codes@1`): action `rename`. */
export type RemoteCodesRename = {
  button: string
  to: string
}

/** Code remote (`remote.codes@1`): action `delete`. */
export type RemoteCodesDelete = {
  button: string
}

/** Code learning (`remote.learner@1`): state. */
export type RemoteLearnerState = {
  /** Devices */
  remotes: string[]
  /** Learning */
  learning: "listening" | "sweeping" | "press" | "received" | "failed" | null
  /** Device being learnt */
  learning_remote: string | null
  /** Button being learnt */
  learning_button: string | null
}

/** Code learning (`remote.learner@1`): action `learn`. */
export type RemoteLearnerLearn = {
  remote: string
  button: string
  radio?: boolean
  toggle?: boolean
}

/** Code learning (`remote.learner@1`): action `check`, without parameters. */
export type RemoteLearnerCheck = Record<string, never>

/** Code learning (`remote.learner@1`): action `test`, without parameters. */
export type RemoteLearnerTest = Record<string, never>

/** Code learning (`remote.learner@1`): action `save`, without parameters. */
export type RemoteLearnerSave = Record<string, never>

/** Code learning (`remote.learner@1`): action `cancel`, without parameters. */
export type RemoteLearnerCancel = Record<string, never>

/** Mesh network (`network.mesh@1`): state. */
export type NetworkMeshState = {
  /** Devices of the network */
  nodes: Record<string, unknown>[]
  /** Links */
  links: Record<string, unknown>[]
  /** Survey in progress */
  scanning: boolean
  /** Last survey (s) */
  scanned_at: number | null
  /** Adding a device */
  adding: "no" | "running" | "failed" | null
  /** Why it failed */
  add_error: string | null
}

/** Mesh network (`network.mesh@1`): action `scan`, without parameters. */
export type NetworkMeshScan = Record<string, never>

/** Mesh network (`network.mesh@1`): action `add`. */
export type NetworkMeshAdd = {
  code: string
}

/** Mesh network (`network.mesh@1`): action `ping`. */
export type NetworkMeshPing = {
  node: string
}

/** Mesh network (`network.mesh@1`): action `remove`. */
export type NetworkMeshRemove = {
  node: string
}

/** Zigbee bridge (`zigbee.bridge@1`): state. */
export type ZigbeeBridgeState = {
  /** Searching for Zigbee devices (60 s) */
  pairing: boolean
  /** Zigbee devices */
  devices: number
}

/** Zigbee bridge (`zigbee.bridge@1`): action `pair`. */
export type ZigbeeBridgePair = {
  on: boolean
}

/** Robot vacuum (`vacuum@1`): state. */
export type VacuumState = {
  /** State */
  status: "cleaning" | "returning" | "docked" | "paused" | "idle" | "error"
  /** Battery (%) */
  battery: number | null
  /** Suction power */
  fan_speed: "gentle" | "quiet" | "standard" | "balanced" | "medium" | "turbo" | "max" | "max_plus" | "auto" | null
  /** Possible powers */
  fan_speeds: string[] | null
  /** Error */
  error: "lidar_blocked" | "bumper_stuck" | "wheels_suspended" | "cliff_sensor" | "main_brush_jammed" | "side_brush_jammed" | "wheels_jammed" | "trapped" | "no_dustbin" | "low_battery" | "charging_error" | "no_water_tank" | "other" | null
  /** Error code */
  error_code: number | null
  /** Area cleaned (m²) */
  area: number | null
  /** Cleaning time (min) */
  duration: number | null
}

/** Robot vacuum (`vacuum@1`): action `start`, without parameters. */
export type VacuumStart = Record<string, never>

/** Robot vacuum (`vacuum@1`): action `pause`, without parameters. */
export type VacuumPause = Record<string, never>

/** Robot vacuum (`vacuum@1`): action `stop`, without parameters. */
export type VacuumStop = Record<string, never>

/** Robot vacuum (`vacuum@1`): action `dock`, without parameters. */
export type VacuumDock = Record<string, never>

/** Robot vacuum (`vacuum@1`): action `locate`, without parameters. */
export type VacuumLocate = Record<string, never>

/** Robot vacuum (`vacuum@1`): action `set`. */
export type VacuumSet = {
  fan_speed: "gentle" | "quiet" | "standard" | "balanced" | "medium" | "turbo" | "max" | "max_plus" | "auto"
}

/** Traits described by this version (`trait@version`). */
export const TRAITS = ["audio.deck@1", "audio.mixer@1", "button@1", "camera@1", "climate.heater@1", "climate.zone@1", "cover.position@1", "energy.battery@1", "energy.meter@1", "ev.charger@1", "fan@1", "gateway@1", "light@1", "light.show@1", "lock@1", "media.player@1", "media.tv@1", "solar.inverter@1", "solar.panel@1", "energy.power@1", "environment.sensor@1", "generic.button@1", "generic.number@1", "generic.select@1", "generic.sensor@1", "generic.switch@1", "sensor.contact@1", "sensor.leak@1", "sensor.motion@1", "sensor.presence@1", "sensor.smoke@1", "sensor.vibration@1", "solar.forecast@1", "switch.relay@1", "ventilation.room@1", "ventilation.unit@1", "remote.codes@1", "remote.learner@1", "network.mesh@1", "zigbee.bridge@1", "vacuum@1"] as const

/** Highest revision of each trait known to this version. */
export const TRAIT_REVISIONS: Record<string, number> = { "audio.deck@1": 8, "audio.mixer@1": 2, "button@1": 1, "camera@1": 1, "climate.heater@1": 0, "climate.zone@1": 1, "cover.position@1": 0, "energy.battery@1": 0, "energy.meter@1": 0, "ev.charger@1": 2, "fan@1": 0, "gateway@1": 0, "light@1": 2, "light.show@1": 1, "lock@1": 0, "media.player@1": 9, "media.tv@1": 0, "solar.inverter@1": 0, "solar.panel@1": 0, "energy.power@1": 1, "environment.sensor@1": 0, "generic.button@1": 0, "generic.number@1": 0, "generic.select@1": 0, "generic.sensor@1": 1, "generic.switch@1": 0, "sensor.contact@1": 0, "sensor.leak@1": 0, "sensor.motion@1": 0, "sensor.presence@1": 0, "sensor.smoke@1": 0, "sensor.vibration@1": 0, "solar.forecast@1": 0, "switch.relay@1": 0, "ventilation.room@1": 0, "ventilation.unit@1": 0, "remote.codes@1": 0, "remote.learner@1": 0, "network.mesh@1": 0, "zigbee.bridge@1": 0, "vacuum@1": 0 }

/** Kind of device each trait makes (its `ui.kind`). */
export const TRAIT_KINDS: Record<string, string> = { "audio.deck": "other", "audio.mixer": "other", "button": "remote", "camera": "camera", "climate.heater": "climate", "climate.zone": "climate", "cover.position": "shutter", "energy.battery": "battery", "energy.meter": "energy", "ev.charger": "charger", "fan": "other", "gateway": "other", "light": "light", "light.show": "light", "lock": "other", "media.player": "speaker", "media.tv": "tv", "solar.inverter": "solar", "solar.panel": "solar", "energy.power": "energy", "environment.sensor": "sensor", "generic.button": "other", "generic.number": "other", "generic.select": "other", "generic.sensor": "other", "generic.switch": "other", "sensor.contact": "sensor", "sensor.leak": "sensor", "sensor.motion": "sensor", "sensor.presence": "sensor", "sensor.smoke": "sensor", "sensor.vibration": "sensor", "solar.forecast": "solar", "switch.relay": "switch", "ventilation.room": "room-air", "ventilation.unit": "ventilation", "remote.codes": "remote", "remote.learner": "other", "network.mesh": "other", "zigbee.bridge": "other", "vacuum": "other" }

/** Kinds of devices, in the order of lists (`contracts/ui.json`). */
export const KINDS = ["climate", "charger", "light", "shutter", "window", "door", "ventilation", "room-air", "switch", "solar", "battery", "energy", "sensor", "camera", "speaker", "tv", "remote", "other"] as const
export type KindId = (typeof KINDS)[number]
