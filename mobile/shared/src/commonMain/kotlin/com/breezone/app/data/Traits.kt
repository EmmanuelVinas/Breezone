// Generated from server/contracts/traits by `BREEZONE_WRITE_GENERATED=1 cargo test --test generated` (in server/): do not edit.

package com.breezone.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
enum class AudioDeckSource {
    @SerialName("music") Music,
    @SerialName("radio") Radio,
    @SerialName("tv") Tv,
    @SerialName("line_in") LineIn,
}

@Serializable
enum class AudioDeckLightEffect {
    @SerialName("fixed") Fixed,
    @SerialName("breathe") Breathe,
    @SerialName("cycle") Cycle,
    @SerialName("beat") Beat,
}

@Serializable
enum class AudioDeckLightSpeed {
    @SerialName("slow") Slow,
    @SerialName("medium") Medium,
    @SerialName("fast") Fast,
}

@Serializable
enum class AudioDeckEffect {
    @SerialName("fixed") Fixed,
    @SerialName("breathe") Breathe,
    @SerialName("cycle") Cycle,
    @SerialName("beat") Beat,
}

@Serializable
enum class AudioDeckSpeed {
    @SerialName("slow") Slow,
    @SerialName("medium") Medium,
    @SerialName("fast") Fast,
}

/** Deck (`audio.deck@1`): state. */
@Serializable
data class AudioDeckState(
    val playing: Boolean = false,
    val volume: Long = 0,
    val title: String? = null,
    val artist: String? = null,
    val station: String? = null,
    val source: AudioDeckSource? = null,
    val favorite: String? = null,
    val favorites: List<String>? = null,
    val favoriteArts: List<String>? = null,
    val favoriteServices: List<String>? = null,
    val zone: String? = null,
    val zoneSpeakers: List<String>? = null,
    val speaker: String? = null,
    val speakers: List<String>? = null,
    val trackPosition: Long? = null,
    val trackDuration: Long? = null,
    val bass: Long? = null,
    val treble: Long? = null,
    val loudness: Boolean? = null,
    val queue: List<String>? = null,
    val queueKinds: List<String>? = null,
    val track: Long? = null,
    val deckLights: List<String>? = null,
    val lights: List<String>? = null,
    val sync: Boolean? = null,
    val lightColor: String? = null,
    val lightBrightness: Long? = null,
    val trackColors: List<String>? = null,
    val trackUrl: String? = null,
    val lightEffect: AudioDeckLightEffect? = null,
    val lightSpeed: AudioDeckLightSpeed? = null,
    val lightColors: List<String>? = null,
    val lightOffset: Long? = null,
)

/** Deck (`audio.deck@1`): action `set`. */
@Serializable
data class AudioDeckSet(
    val playing: Boolean? = null,
    val volume: Long? = null,
)

/** Deck (`audio.deck@1`): action `previous`, without parameters. */
@Serializable
class AudioDeckPrevious

/** Deck (`audio.deck@1`): action `next`, without parameters. */
@Serializable
class AudioDeckNext

/** Deck (`audio.deck@1`): action `play_favorite`. */
@Serializable
data class AudioDeckPlayFavorite(
    val favorite: String? = null,
)

/** Deck (`audio.deck@1`): action `toggle_speaker`. */
@Serializable
data class AudioDeckToggleSpeaker(
    val speaker: String? = null,
)

/** Deck (`audio.deck@1`): action `set_pad`. */
@Serializable
data class AudioDeckSetPad(
    val pad: Long? = null,
    val name: String? = null,
    val color: String? = null,
)

/** Deck (`audio.deck@1`): action `seek`. */
@Serializable
data class AudioDeckSeek(
    val position: Long? = null,
)

/** Deck (`audio.deck@1`): action `tone`. */
@Serializable
data class AudioDeckTone(
    val bass: Long? = null,
    val treble: Long? = null,
    val loudness: Boolean? = null,
)

/** Deck (`audio.deck@1`): action `play_url`. */
@Serializable
data class AudioDeckPlayUrl(
    val url: String? = null,
    val title: String? = null,
)

/** Deck (`audio.deck@1`): action `queue_url`. */
@Serializable
data class AudioDeckQueueUrl(
    val url: String? = null,
    val title: String? = null,
)

/** Deck (`audio.deck@1`): action `play_track`. */
@Serializable
data class AudioDeckPlayTrack(
    val track: Long? = null,
)

/** Deck (`audio.deck@1`): action `insert_url`. */
@Serializable
data class AudioDeckInsertUrl(
    val url: String? = null,
    val title: String? = null,
    val position: Long? = null,
)

/** Deck (`audio.deck@1`): action `remove_track`. */
@Serializable
data class AudioDeckRemoveTrack(
    val track: Long? = null,
)

/** Deck (`audio.deck@1`): action `move_track`. */
@Serializable
data class AudioDeckMoveTrack(
    val track: Long? = null,
    val to: Long? = null,
)

/** Deck (`audio.deck@1`): action `clear_queue`, without parameters. */
@Serializable
class AudioDeckClearQueue

/** Deck (`audio.deck@1`): action `toggle_light`. */
@Serializable
data class AudioDeckToggleLight(
    val light: String? = null,
)

/** Deck (`audio.deck@1`): action `set_lights`. */
@Serializable
data class AudioDeckSetLights(
    val sync: Boolean? = null,
    val color: String? = null,
    val brightness: Long? = null,
    val effect: AudioDeckEffect? = null,
    val speed: AudioDeckSpeed? = null,
    val offsetMs: Long? = null,
)

/** Deck (`audio.deck@1`): action `set_track_color`. */
@Serializable
data class AudioDeckSetTrackColor(
    val title: String? = null,
    val color: String? = null,
)

/** Mixing desk (`audio.mixer@1`): state. */
@Serializable
data class AudioMixerState(
    val crossfader: Long = 0,
    val master: Long = 0,
    val fadeS: Long = 0,
    val scenarios: List<String>? = null,
    val scenarioBook: String? = null,
    val scenario: String? = null,
    val scenarioStep: Long? = null,
    val scenarioSteps: Long? = null,
    val scenarioNextIn: Long? = null,
    val scenarioPaused: Boolean? = null,
)

/** Mixing desk (`audio.mixer@1`): action `set`. */
@Serializable
data class AudioMixerSet(
    val crossfader: Long? = null,
    val master: Long? = null,
    val fadeS: Long? = null,
)

/** Mixing desk (`audio.mixer@1`): action `fade`. */
@Serializable
data class AudioMixerFade(
    val crossfader: Long? = null,
)

/** Mixing desk (`audio.mixer@1`): action `save_scenario`. */
@Serializable
data class AudioMixerSaveScenario(
    val definition: String? = null,
    val previous: String? = null,
)

/** Mixing desk (`audio.mixer@1`): action `delete_scenario`. */
@Serializable
data class AudioMixerDeleteScenario(
    val scenario: String? = null,
)

/** Mixing desk (`audio.mixer@1`): action `run_scenario`. */
@Serializable
data class AudioMixerRunScenario(
    val scenario: String? = null,
    val step: Long? = null,
)

/** Mixing desk (`audio.mixer@1`): action `scenario_next`, without parameters. */
@Serializable
class AudioMixerScenarioNext

/** Mixing desk (`audio.mixer@1`): action `scenario_previous`, without parameters. */
@Serializable
class AudioMixerScenarioPrevious

/** Mixing desk (`audio.mixer@1`): action `stop_scenario`, without parameters. */
@Serializable
class AudioMixerStopScenario

/** Mixing desk (`audio.mixer@1`): action `pause_scenario`, without parameters. */
@Serializable
class AudioMixerPauseScenario

/** Mixing desk (`audio.mixer@1`): action `resume_scenario`, without parameters. */
@Serializable
class AudioMixerResumeScenario

@Serializable
enum class ButtonLastPress {
    @SerialName("single") Single,
    @SerialName("double") Double,
    @SerialName("long") Long,
}

@Serializable
enum class ButtonPressValue {
    @SerialName("single") Single,
    @SerialName("double") Double,
    @SerialName("long") Long,
}

/** Remote or button (`button@1`): state. */
@Serializable
data class ButtonState(
    val buttons: Long = 0,
    val lastButton: Long? = null,
    val lastPress: ButtonLastPress? = null,
    val lastAt: Long? = null,
    val labels: List<String>? = null,
    val colors: List<String>? = null,
)

/** Remote or button (`button@1`): action `press`. */
@Serializable
data class ButtonPress(
    val button: Long? = null,
    val press: ButtonPressValue? = null,
)

/** Camera or doorbell (`camera@1`): state. */
@Serializable
data class CameraState(
    val online: Boolean = false,
    val motion: Boolean = false,
    val lastEvent: String? = null,
    val lastEventAt: Long? = null,
    val imageAt: Long? = null,
    val live: Boolean? = null,
)

@Serializable
enum class ClimateHeaterMode {
    @SerialName("schedule") Schedule,
    @SerialName("comfort") Comfort,
    @SerialName("comfort_1") Comfort1,
    @SerialName("comfort_2") Comfort2,
    @SerialName("eco") Eco,
    @SerialName("frost") Frost,
    @SerialName("off") Off,
}

/** Electric heater (`climate.heater@1`): state. */
@Serializable
data class ClimateHeaterState(
    val mode: ClimateHeaterMode? = null,
    val modes: List<String>? = null,
    val roomTemp: Double? = null,
    val power: Double? = null,
)

/** Electric heater (`climate.heater@1`): action `set`. */
@Serializable
data class ClimateHeaterSet(
    val mode: ClimateHeaterMode? = null,
)

@Serializable
enum class ClimateZoneMode {
    @SerialName("stop") Stop,
    @SerialName("cooling") Cooling,
    @SerialName("heating") Heating,
    @SerialName("fan") Fan,
    @SerialName("dry") Dry,
    @SerialName("aux_heating") AuxHeating,
    @SerialName("auto") Auto,
}

@Serializable
enum class ClimateZoneAirQuality {
    @SerialName("good") Good,
    @SerialName("regular") Regular,
    @SerialName("bad") Bad,
}

/** Heating & cooling (`climate.zone@1`): state. */
@Serializable
data class ClimateZoneState(
    val on: Boolean = false,
    val roomTemp: Double? = null,
    val humidity: Long? = null,
    val setpoint: Double? = null,
    val coolSetpoint: Double? = null,
    val heatSetpoint: Double? = null,
    val mode: ClimateZoneMode? = null,
    val speed: Long? = null,
    val sleep: Long? = null,
    val demand: Boolean = false,
    val airQuality: ClimateZoneAirQuality? = null,
    val battery: Double? = null,
)

/** Heating & cooling (`climate.zone@1`): action `set`. */
@Serializable
data class ClimateZoneSet(
    val on: Boolean? = null,
    val setpoint: Double? = null,
    val coolSetpoint: Double? = null,
    val heatSetpoint: Double? = null,
    val mode: ClimateZoneMode? = null,
    val speed: Long? = null,
    val sleep: Long? = null,
)

@Serializable
enum class CoverPositionMoving {
    @SerialName("opening") Opening,
    @SerialName("closing") Closing,
    @SerialName("stopped") Stopped,
}

/** Shutter, blind or window (`cover.position@1`): state. */
@Serializable
data class CoverPositionState(
    val position: Long = 0,
    val target: Long? = null,
    val moving: CoverPositionMoving? = null,
    val stoppable: Boolean? = null,
)

/** Shutter, blind or window (`cover.position@1`): action `set`. */
@Serializable
data class CoverPositionSet(
    val position: Long? = null,
)

/** Shutter, blind or window (`cover.position@1`): action `stop`, without parameters. */
@Serializable
class CoverPositionStop

@Serializable
enum class EnergyBatteryStatus {
    @SerialName("charging") Charging,
    @SerialName("discharging") Discharging,
    @SerialName("idle") Idle,
}

/** Battery (`energy.battery@1`): state. */
@Serializable
data class EnergyBatteryState(
    val soc: Long = 0,
    val status: EnergyBatteryStatus? = null,
    val capacity: Double? = null,
    val solarPower: Double? = null,
    val outputPower: Double? = null,
)

/** Energy meter (`energy.meter@1`): state. */
@Serializable
data class EnergyMeterState(
    val energyIn: Double = 0.0,
    val energyOut: Double? = null,
)

@Serializable
enum class EvChargerStatus {
    @SerialName("available") Available,
    @SerialName("plugged") Plugged,
    @SerialName("charging") Charging,
    @SerialName("fault") Fault,
}

/** EV charger (`ev.charger@1`): state. */
@Serializable
data class EvChargerState(
    val status: EvChargerStatus? = null,
    val vehicle: Boolean? = null,
    val paused: Boolean = false,
    val locked: Boolean = false,
    val sessionEnergy: Double = 0.0,
    val sessionSecs: Long = 0,
    val limit: Long? = null,
    val limitMin: Long? = null,
    val limitMax: Long? = null,
    val phases: Long? = null,
    val autoLimit: Boolean? = null,
    val energyGoal: Double? = null,
    val timer: Boolean? = null,
    val powerSchedule: Boolean? = null,
)

/** EV charger (`ev.charger@1`): action `set_limit`. */
@Serializable
data class EvChargerSetLimit(
    val limit: Long? = null,
)

/** EV charger (`ev.charger@1`): action `start`. */
@Serializable
data class EvChargerStart(
    val limit: Long? = null,
    val energy: Double? = null,
)

/** EV charger (`ev.charger@1`): action `stop`, without parameters. */
@Serializable
class EvChargerStop

/** EV charger (`ev.charger@1`): action `lock`. */
@Serializable
data class EvChargerLock(
    val locked: Boolean? = null,
)

/** EV charger (`ev.charger@1`): action `set_timer`. */
@Serializable
data class EvChargerSetTimer(
    val on: Boolean? = null,
)

/** EV charger (`ev.charger@1`): action `set_power_schedule`. */
@Serializable
data class EvChargerSetPowerSchedule(
    val on: Boolean? = null,
)

/** EV charger (`ev.charger@1`): action `set_auto_limit`. */
@Serializable
data class EvChargerSetAutoLimit(
    val on: Boolean? = null,
)

@Serializable
enum class FanDirection {
    @SerialName("forward") Forward,
    @SerialName("reverse") Reverse,
}

/** Fan (`fan@1`): state. */
@Serializable
data class FanState(
    val on: Boolean = false,
    val speed: Long? = null,
    val preset: String? = null,
    val presets: List<String>? = null,
    val oscillating: Boolean? = null,
    val direction: FanDirection? = null,
)

/** Fan (`fan@1`): action `set`. */
@Serializable
data class FanSet(
    val on: Boolean? = null,
    val speed: Long? = null,
    val preset: String? = null,
    val oscillating: Boolean? = null,
    val direction: FanDirection? = null,
)

/** Gateway (`gateway@1`): state. */
@Serializable
data class GatewayState(
    val online: Boolean = false,
    val devices: Long = 0,
    val unavailable: Long = 0,
)

@Serializable
enum class LightMode {
    @SerialName("white") White,
    @SerialName("color") Color,
}

/** Light (`light@1`): state. */
@Serializable
data class LightState(
    val on: Boolean = false,
    val brightness: Long? = null,
    val colorTemp: Long? = null,
    val colorTempMin: Long? = null,
    val colorTempMax: Long? = null,
    val color: String? = null,
    val mode: LightMode? = null,
    val reachable: Boolean? = null,
    val flashMinMs: Long? = null,
)

/** Light (`light@1`): action `set`. */
@Serializable
data class LightSet(
    val on: Boolean? = null,
    val brightness: Long? = null,
    val colorTemp: Long? = null,
    val color: String? = null,
    val transitionMs: Long? = null,
)

@Serializable
enum class LightShowEffect {
    @SerialName("fixed") Fixed,
    @SerialName("breathe") Breathe,
    @SerialName("cycle") Cycle,
    @SerialName("beat") Beat,
}

@Serializable
enum class LightShowSpeed {
    @SerialName("slow") Slow,
    @SerialName("medium") Medium,
    @SerialName("fast") Fast,
}

/** Entertainment area (`light.show@1`): state. */
@Serializable
data class LightShowState(
    val lights: List<String>? = null,
    val linked: Boolean = false,
    val streaming: Boolean = false,
    val effect: LightShowEffect? = null,
)

/** Entertainment area (`light.show@1`): action `link`, without parameters. */
@Serializable
class LightShowLink

/** Entertainment area (`light.show@1`): action `show`. */
@Serializable
data class LightShowShow(
    val color: String? = null,
    val brightness: Long? = null,
    val effect: LightShowEffect? = null,
    val speed: LightShowSpeed? = null,
    val colors: List<String>? = null,
    val url: String? = null,
    val positionMs: Long? = null,
    val atMs: Long? = null,
    val offsetMs: Long? = null,
)

/** Entertainment area (`light.show@1`): action `stop`, without parameters. */
@Serializable
class LightShowStop

@Serializable
enum class LockStatus {
    @SerialName("locked") Locked,
    @SerialName("unlocked") Unlocked,
    @SerialName("locking") Locking,
    @SerialName("unlocking") Unlocking,
    @SerialName("open") Open,
    @SerialName("opening") Opening,
    @SerialName("jammed") Jammed,
}

/** Lock (`lock@1`): state. */
@Serializable
data class LockState(
    val locked: Boolean = false,
    val status: LockStatus? = null,
    val openable: Boolean? = null,
    val battery: Double? = null,
)

/** Lock (`lock@1`): action `set`. */
@Serializable
data class LockSet(
    val locked: Boolean? = null,
)

/** Lock (`lock@1`): action `open`, without parameters. */
@Serializable
class LockOpen

@Serializable
enum class MediaPlayerSource {
    @SerialName("music") Music,
    @SerialName("radio") Radio,
    @SerialName("tv") Tv,
    @SerialName("line_in") LineIn,
}

/** Speaker (`media.player@1`): state. */
@Serializable
data class MediaPlayerState(
    val playing: Boolean = false,
    val volume: Long = 0,
    val muted: Boolean? = null,
    val title: String? = null,
    val artist: String? = null,
    val album: String? = null,
    val station: String? = null,
    val source: MediaPlayerSource? = null,
    val favorite: String? = null,
    val favorites: List<String>? = null,
    val favoriteArts: List<String>? = null,
    val favoriteServices: List<String>? = null,
    val group: String? = null,
    val grouped: Boolean? = null,
    val speakers: List<String>? = null,
    val trackPosition: Long? = null,
    val trackPositionMs: Long? = null,
    val trackPositionAt: Long? = null,
    val rate: Long? = null,
    val trackDuration: Long? = null,
    val bass: Long? = null,
    val treble: Long? = null,
    val loudness: Boolean? = null,
    val model: String? = null,
    val queue: List<String>? = null,
    val queueKinds: List<String>? = null,
    val track: Long? = null,
    val trackUrl: String? = null,
    val streams: Long? = null,
    val streamStates: List<kotlinx.serialization.json.JsonObject>? = null,
)

/** Speaker (`media.player@1`): action `set`. */
@Serializable
data class MediaPlayerSet(
    val playing: Boolean? = null,
    val volume: Long? = null,
    val muted: Boolean? = null,
    val rate: Long? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `previous`. */
@Serializable
data class MediaPlayerPrevious(
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `next`. */
@Serializable
data class MediaPlayerNext(
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `play_favorite`. */
@Serializable
data class MediaPlayerPlayFavorite(
    val favorite: String? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `join`. */
@Serializable
data class MediaPlayerJoin(
    val speaker: String? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `leave`. */
@Serializable
data class MediaPlayerLeave(
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `seek`. */
@Serializable
data class MediaPlayerSeek(
    val position: Long? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `tone`. */
@Serializable
data class MediaPlayerTone(
    val bass: Long? = null,
    val treble: Long? = null,
    val loudness: Boolean? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `play_url`. */
@Serializable
data class MediaPlayerPlayUrl(
    val url: String? = null,
    val title: String? = null,
    val startMs: Long? = null,
    val rate: Long? = null,
    val syncStream: Long? = null,
    val syncAtMs: Long? = null,
    val fadeMs: Long? = null,
    val volume: Long? = null,
    val otherVolume: Long? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `queue_url`. */
@Serializable
data class MediaPlayerQueueUrl(
    val url: String? = null,
    val title: String? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `play_track`. */
@Serializable
data class MediaPlayerPlayTrack(
    val track: Long? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `insert_url`. */
@Serializable
data class MediaPlayerInsertUrl(
    val url: String? = null,
    val title: String? = null,
    val position: Long? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `remove_track`. */
@Serializable
data class MediaPlayerRemoveTrack(
    val track: Long? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `move_track`. */
@Serializable
data class MediaPlayerMoveTrack(
    val track: Long? = null,
    val to: Long? = null,
    val stream: Long? = null,
)

/** Speaker (`media.player@1`): action `clear_queue`. */
@Serializable
data class MediaPlayerClearQueue(
    val stream: Long? = null,
)

@Serializable
enum class MediaTvKeyValue {
    @SerialName("up") Up,
    @SerialName("down") Down,
    @SerialName("left") Left,
    @SerialName("right") Right,
    @SerialName("ok") Ok,
    @SerialName("back") Back,
    @SerialName("home") Home,
    @SerialName("menu") Menu,
    @SerialName("play_pause") PlayPause,
    @SerialName("volume_up") VolumeUp,
    @SerialName("volume_down") VolumeDown,
    @SerialName("channel_up") ChannelUp,
    @SerialName("channel_down") ChannelDown,
    @SerialName("mute") Mute,
    @SerialName("info") Info,
}

/** TV (`media.tv@1`): state. */
@Serializable
data class MediaTvState(
    val on: Boolean = false,
    val volume: Long? = null,
    val muted: Boolean? = null,
    val input: String? = null,
    val inputs: List<String>? = null,
    val app: String? = null,
    val apps: List<String>? = null,
    val channel: String? = null,
    val title: String? = null,
    val playing: Boolean? = null,
    val model: String? = null,
)

/** TV (`media.tv@1`): action `set`. */
@Serializable
data class MediaTvSet(
    val on: Boolean? = null,
    val volume: Long? = null,
    val muted: Boolean? = null,
)

/** TV (`media.tv@1`): action `select_input`. */
@Serializable
data class MediaTvSelectInput(
    val input: String? = null,
)

/** TV (`media.tv@1`): action `launch_app`. */
@Serializable
data class MediaTvLaunchApp(
    val app: String? = null,
)

/** TV (`media.tv@1`): action `key`. */
@Serializable
data class MediaTvKey(
    val key: MediaTvKeyValue? = null,
)

/** Solar inverter (`solar.inverter@1`): state. */
@Serializable
data class SolarInverterState(
    val energyToday: Double = 0.0,
    val energyTotal: Double? = null,
    val temperature: Double? = null,
    val frequency: Double? = null,
    val panels: Long = 0,
)

/** Solar panel (`solar.panel@1`): state. */
@Serializable
data class SolarPanelState(
    val power: Double = 0.0,
    val voltage: Double? = null,
    val current: Double? = null,
    val energyToday: Double = 0.0,
    val energyTotal: Double? = null,
    val inverter: String? = null,
    val port: Long = 0,
)

/** Power (`energy.power@1`): state. */
@Serializable
data class EnergyPowerState(
    val power: Double = 0.0,
    val powerA: Double? = null,
    val powerB: Double? = null,
    val powerC: Double? = null,
    val voltage: Double? = null,
    val current: Double? = null,
    val measuredAt: Long? = null,
    val measuredOver: Long? = null,
)

/** Environment sensor (`environment.sensor@1`): state. */
@Serializable
data class EnvironmentSensorState(
    val temperature: Double? = null,
    val humidity: Double? = null,
    val pressure: Double? = null,
    val co2: Double? = null,
    val illuminance: Double? = null,
    val battery: Double? = null,
)

/** Button (`generic.button@1`): state, without values. */
@Serializable
class GenericButtonState

/** Button (`generic.button@1`): action `press`, without parameters. */
@Serializable
class GenericButtonPress

/** Number setting (`generic.number@1`): state. */
@Serializable
data class GenericNumberState(
    val value: Double = 0.0,
    val min: Double? = null,
    val max: Double? = null,
    val step: Double? = null,
    val unit: String? = null,
)

/** Number setting (`generic.number@1`): action `set`. */
@Serializable
data class GenericNumberSet(
    val value: Double? = null,
)

/** Choice from a list (`generic.select@1`): state. */
@Serializable
data class GenericSelectState(
    val value: String? = null,
    val options: List<String>? = null,
)

/** Choice from a list (`generic.select@1`): action `set`. */
@Serializable
data class GenericSelectSet(
    val value: String? = null,
)

@Serializable
enum class GenericSensorCode {
    @SerialName("yes") Yes,
    @SerialName("no") No,
    @SerialName("locked") Locked,
    @SerialName("unlocked") Unlocked,
    @SerialName("unsupported") Unsupported,
}

/** Measure (`generic.sensor@1`): state. */
@Serializable
data class GenericSensorState(
    val value: Double? = null,
    val text: String? = null,
    val code: GenericSensorCode? = null,
    val unit: String? = null,
)

/** On / off (`generic.switch@1`): state. */
@Serializable
data class GenericSwitchState(
    val on: Boolean = false,
)

/** On / off (`generic.switch@1`): action `set`. */
@Serializable
data class GenericSwitchSet(
    val on: Boolean? = null,
)

/** Contact sensor (`sensor.contact@1`): state. */
@Serializable
data class SensorContactState(
    val open: Boolean = false,
    val battery: Double? = null,
)

/** Leak sensor (`sensor.leak@1`): state. */
@Serializable
data class SensorLeakState(
    val leak: Boolean = false,
    val battery: Double? = null,
)

/** Motion sensor (`sensor.motion@1`): state. */
@Serializable
data class SensorMotionState(
    val motion: Boolean = false,
    val battery: Double? = null,
)

/** Presence sensor (`sensor.presence@1`): state. */
@Serializable
data class SensorPresenceState(
    val presence: Boolean = false,
    val battery: Double? = null,
)

/** Smoke detector (`sensor.smoke@1`): state. */
@Serializable
data class SensorSmokeState(
    val smoke: Boolean = false,
    val battery: Double? = null,
)

/** Vibration sensor (`sensor.vibration@1`): state. */
@Serializable
data class SensorVibrationState(
    val vibration: Boolean = false,
    val battery: Double? = null,
)

/** Solar forecast (`solar.forecast@1`): state. */
@Serializable
data class SolarForecastState(
    val power: Double = 0.0,
    val energyToday: Double? = null,
    val energyRemaining: Double? = null,
    val energyTomorrow: Double? = null,
)

/** Relay (`switch.relay@1`): state. */
@Serializable
data class SwitchRelayState(
    val on: Boolean = false,
)

/** Relay (`switch.relay@1`): action `set`. */
@Serializable
data class SwitchRelaySet(
    val on: Boolean? = null,
)

@Serializable
enum class VentilationRoomProfile {
    @SerialName("eco") Eco,
    @SerialName("health") Health,
    @SerialName("intense") Intense,
}

@Serializable
enum class VentilationRoomMainPollutant {
    @SerialName("humidity") Humidity,
    @SerialName("co2") Co2,
    @SerialName("voc") Voc,
    @SerialName("other") Other,
}

/** Ventilation valve (`ventilation.room@1`): state. */
@Serializable
data class VentilationRoomState(
    val flow: Double = 0.0,
    val nominal: Double? = null,
    val level: Long? = null,
    val profile: VentilationRoomProfile? = null,
    val boost: Boolean = false,
    val boostRemaining: Long? = null,
    val humidity: Double? = null,
    val temperature: Double? = null,
    val co2: Double? = null,
    val voc: Double? = null,
    val airQualityIndex: Double? = null,
    val mainPollutant: VentilationRoomMainPollutant? = null,
)

/** Ventilation valve (`ventilation.room@1`): action `boost`. */
@Serializable
data class VentilationRoomBoost(
    val minutes: Long? = null,
)

/** Ventilation valve (`ventilation.room@1`): action `stop_boost`, without parameters. */
@Serializable
class VentilationRoomStopBoost

/** Ventilation valve (`ventilation.room@1`): action `set_profile`. */
@Serializable
data class VentilationRoomSetProfile(
    val profile: VentilationRoomProfile? = null,
)

@Serializable
enum class VentilationUnitMainPollutant {
    @SerialName("humidity") Humidity,
    @SerialName("co2") Co2,
    @SerialName("voc") Voc,
    @SerialName("other") Other,
}

/** Ventilation unit (`ventilation.unit@1`): state. */
@Serializable
data class VentilationUnitState(
    val flow: Double = 0.0,
    val power: Double? = null,
    val airQualityIndex: Double? = null,
    val mainPollutant: VentilationUnitMainPollutant? = null,
    val worstRoom: String? = null,
    val boost: Boolean = false,
    val sensors: Boolean = false,
)

/** Ventilation unit (`ventilation.unit@1`): action `boost`. */
@Serializable
data class VentilationUnitBoost(
    val minutes: Long? = null,
)

/** Ventilation unit (`ventilation.unit@1`): action `stop_boost`, without parameters. */
@Serializable
class VentilationUnitStopBoost

/** Code remote (`remote.codes@1`): state. */
@Serializable
data class RemoteCodesState(
    val buttons: List<String>? = null,
)

/** Code remote (`remote.codes@1`): action `press`. */
@Serializable
data class RemoteCodesPress(
    val button: String? = null,
)

/** Code remote (`remote.codes@1`): action `rename`. */
@Serializable
data class RemoteCodesRename(
    val button: String? = null,
    val to: String? = null,
)

/** Code remote (`remote.codes@1`): action `delete`. */
@Serializable
data class RemoteCodesDelete(
    val button: String? = null,
)

@Serializable
enum class RemoteLearnerLearning {
    @SerialName("listening") Listening,
    @SerialName("sweeping") Sweeping,
    @SerialName("press") Press,
    @SerialName("received") Received,
    @SerialName("failed") Failed,
}

/** Code learning (`remote.learner@1`): state. */
@Serializable
data class RemoteLearnerState(
    val remotes: List<String>? = null,
    val learning: RemoteLearnerLearning? = null,
    val learningRemote: String? = null,
    val learningButton: String? = null,
)

/** Code learning (`remote.learner@1`): action `learn`. */
@Serializable
data class RemoteLearnerLearn(
    val remote: String? = null,
    val button: String? = null,
    val radio: Boolean? = null,
    val toggle: Boolean? = null,
)

/** Code learning (`remote.learner@1`): action `check`, without parameters. */
@Serializable
class RemoteLearnerCheck

/** Code learning (`remote.learner@1`): action `test`, without parameters. */
@Serializable
class RemoteLearnerTest

/** Code learning (`remote.learner@1`): action `save`, without parameters. */
@Serializable
class RemoteLearnerSave

/** Code learning (`remote.learner@1`): action `cancel`, without parameters. */
@Serializable
class RemoteLearnerCancel

@Serializable
enum class NetworkMeshAdding {
    @SerialName("no") No,
    @SerialName("running") Running,
    @SerialName("failed") Failed,
}

/** Mesh network (`network.mesh@1`): state. */
@Serializable
data class NetworkMeshState(
    val nodes: List<kotlinx.serialization.json.JsonObject>? = null,
    val links: List<kotlinx.serialization.json.JsonObject>? = null,
    val scanning: Boolean = false,
    val scannedAt: Long? = null,
    val adding: NetworkMeshAdding? = null,
    val addError: String? = null,
)

/** Mesh network (`network.mesh@1`): action `scan`, without parameters. */
@Serializable
class NetworkMeshScan

/** Mesh network (`network.mesh@1`): action `add`. */
@Serializable
data class NetworkMeshAdd(
    val code: String? = null,
)

/** Mesh network (`network.mesh@1`): action `ping`. */
@Serializable
data class NetworkMeshPing(
    val node: String? = null,
)

/** Mesh network (`network.mesh@1`): action `remove`. */
@Serializable
data class NetworkMeshRemove(
    val node: String? = null,
)

/** Zigbee bridge (`zigbee.bridge@1`): state. */
@Serializable
data class ZigbeeBridgeState(
    val pairing: Boolean = false,
    val devices: Long = 0,
)

/** Zigbee bridge (`zigbee.bridge@1`): action `pair`. */
@Serializable
data class ZigbeeBridgePair(
    val on: Boolean? = null,
)

@Serializable
enum class VacuumStatus {
    @SerialName("cleaning") Cleaning,
    @SerialName("returning") Returning,
    @SerialName("docked") Docked,
    @SerialName("paused") Paused,
    @SerialName("idle") Idle,
    @SerialName("error") Error,
}

@Serializable
enum class VacuumFanSpeed {
    @SerialName("gentle") Gentle,
    @SerialName("quiet") Quiet,
    @SerialName("standard") Standard,
    @SerialName("balanced") Balanced,
    @SerialName("medium") Medium,
    @SerialName("turbo") Turbo,
    @SerialName("max") Max,
    @SerialName("max_plus") MaxPlus,
    @SerialName("auto") Auto,
}

@Serializable
enum class VacuumError {
    @SerialName("lidar_blocked") LidarBlocked,
    @SerialName("bumper_stuck") BumperStuck,
    @SerialName("wheels_suspended") WheelsSuspended,
    @SerialName("cliff_sensor") CliffSensor,
    @SerialName("main_brush_jammed") MainBrushJammed,
    @SerialName("side_brush_jammed") SideBrushJammed,
    @SerialName("wheels_jammed") WheelsJammed,
    @SerialName("trapped") Trapped,
    @SerialName("no_dustbin") NoDustbin,
    @SerialName("low_battery") LowBattery,
    @SerialName("charging_error") ChargingError,
    @SerialName("no_water_tank") NoWaterTank,
    @SerialName("other") Other,
}

/** Robot vacuum (`vacuum@1`): state. */
@Serializable
data class VacuumState(
    val status: VacuumStatus? = null,
    val battery: Long? = null,
    val fanSpeed: VacuumFanSpeed? = null,
    val fanSpeeds: List<String>? = null,
    val error: VacuumError? = null,
    val errorCode: Long? = null,
    val area: Double? = null,
    val duration: Long? = null,
)

/** Robot vacuum (`vacuum@1`): action `start`, without parameters. */
@Serializable
class VacuumStart

/** Robot vacuum (`vacuum@1`): action `pause`, without parameters. */
@Serializable
class VacuumPause

/** Robot vacuum (`vacuum@1`): action `stop`, without parameters. */
@Serializable
class VacuumStop

/** Robot vacuum (`vacuum@1`): action `dock`, without parameters. */
@Serializable
class VacuumDock

/** Robot vacuum (`vacuum@1`): action `locate`, without parameters. */
@Serializable
class VacuumLocate

/** Robot vacuum (`vacuum@1`): action `set`. */
@Serializable
data class VacuumSet(
    val fanSpeed: VacuumFanSpeed? = null,
)

/** Traits described by this version (`trait@version`). */
val TRAITS = listOf("audio.deck@1", "audio.mixer@1", "button@1", "camera@1", "climate.heater@1", "climate.zone@1", "cover.position@1", "energy.battery@1", "energy.meter@1", "ev.charger@1", "fan@1", "gateway@1", "light@1", "light.show@1", "lock@1", "media.player@1", "media.tv@1", "solar.inverter@1", "solar.panel@1", "energy.power@1", "environment.sensor@1", "generic.button@1", "generic.number@1", "generic.select@1", "generic.sensor@1", "generic.switch@1", "sensor.contact@1", "sensor.leak@1", "sensor.motion@1", "sensor.presence@1", "sensor.smoke@1", "sensor.vibration@1", "solar.forecast@1", "switch.relay@1", "ventilation.room@1", "ventilation.unit@1", "remote.codes@1", "remote.learner@1", "network.mesh@1", "zigbee.bridge@1", "vacuum@1")

/** Highest revision of each trait known to this version. */
val TRAIT_REVISIONS = mapOf("audio.deck@1" to 8, "audio.mixer@1" to 2, "button@1" to 1, "camera@1" to 1, "climate.heater@1" to 0, "climate.zone@1" to 1, "cover.position@1" to 0, "energy.battery@1" to 0, "energy.meter@1" to 0, "ev.charger@1" to 2, "fan@1" to 0, "gateway@1" to 0, "light@1" to 2, "light.show@1" to 1, "lock@1" to 0, "media.player@1" to 9, "media.tv@1" to 0, "solar.inverter@1" to 0, "solar.panel@1" to 0, "energy.power@1" to 1, "environment.sensor@1" to 0, "generic.button@1" to 0, "generic.number@1" to 0, "generic.select@1" to 0, "generic.sensor@1" to 1, "generic.switch@1" to 0, "sensor.contact@1" to 0, "sensor.leak@1" to 0, "sensor.motion@1" to 0, "sensor.presence@1" to 0, "sensor.smoke@1" to 0, "sensor.vibration@1" to 0, "solar.forecast@1" to 0, "switch.relay@1" to 0, "ventilation.room@1" to 0, "ventilation.unit@1" to 0, "remote.codes@1" to 0, "remote.learner@1" to 0, "network.mesh@1" to 0, "zigbee.bridge@1" to 0, "vacuum@1" to 0)

/** Kind of device each trait makes (its `ui.kind`). */
val TRAIT_KINDS = mapOf("audio.deck" to "other", "audio.mixer" to "other", "button" to "remote", "camera" to "camera", "climate.heater" to "climate", "climate.zone" to "climate", "cover.position" to "shutter", "energy.battery" to "battery", "energy.meter" to "energy", "ev.charger" to "charger", "fan" to "other", "gateway" to "other", "light" to "light", "light.show" to "light", "lock" to "other", "media.player" to "speaker", "media.tv" to "tv", "solar.inverter" to "solar", "solar.panel" to "solar", "energy.power" to "energy", "environment.sensor" to "sensor", "generic.button" to "other", "generic.number" to "other", "generic.select" to "other", "generic.sensor" to "other", "generic.switch" to "other", "sensor.contact" to "sensor", "sensor.leak" to "sensor", "sensor.motion" to "sensor", "sensor.presence" to "sensor", "sensor.smoke" to "sensor", "sensor.vibration" to "sensor", "solar.forecast" to "solar", "switch.relay" to "switch", "ventilation.room" to "room-air", "ventilation.unit" to "ventilation", "remote.codes" to "remote", "remote.learner" to "other", "network.mesh" to "other", "zigbee.bridge" to "other", "vacuum" to "other")

/** Kinds of devices, in the order of lists (`contracts/ui.json`). */
val KIND_IDS = listOf("climate", "charger", "light", "shutter", "window", "door", "ventilation", "room-air", "switch", "solar", "battery", "energy", "sensor", "camera", "speaker", "tv", "remote", "other")
