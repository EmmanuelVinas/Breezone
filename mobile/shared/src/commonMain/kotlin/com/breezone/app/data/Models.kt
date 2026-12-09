package com.breezone.app.data

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNamingStrategy
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

@OptIn(ExperimentalSerializationApi::class)
val FzJson = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
    namingStrategy = JsonNamingStrategy.SnakeCase
    coerceInputValues = true
}

@Serializable
enum class Mode {
    @SerialName("stop") Stop,
    @SerialName("cooling") Cooling,
    @SerialName("heating") Heating,
    @SerialName("fan") Fan,
    @SerialName("dry") Dry,
    @SerialName("aux_heating") AuxHeating,
    @SerialName("auto") Auto,
}

/** What the signed-in user may change on an installation (everything with servers up to 0.7.0). */
@Serializable
data class InstallationUserRights(
    val zones: Boolean = true,
    val routines: Boolean = true,
    val schedules: Boolean = true,
    val admin: Boolean = false,
)

@Serializable
data class User(val id: Long, val username: String, val role: String) {
    val isAdmin get() = role == "admin"
}

/** « Quoi de neuf »: the news of the versions, newest first, in the phone's language. */
@Serializable
data class News(val version: String, val releases: List<NewsRelease> = emptyList())

@Serializable
data class NewsRelease(val version: String, val items: List<NewsItem> = emptyList())

@Serializable
data class NewsItem(val icon: String, val target: String? = null, val title: String, val text: String)

@Serializable
data class TokenPair(
    val accessToken: String,
    val refreshToken: String,
    val expiresIn: Long,
    val user: User,
)

@Serializable
data class Connection(
    val state: String = "unknown",
    val lastSeen: Long? = null,
    val lastError: String? = null,
    val latencyMs: Long? = null,
) {
    val online get() = state == "online"
}

@Serializable
data class Zone(
    val installationId: Long,
    val systemId: Long,
    val zoneId: Long,
    val name: String,
    val airzoneName: String? = null,
    val group: String? = null,
    val position: Long = 0,
    val on: Boolean = false,
    val roomTemp: Double? = null,
    val humidity: Long? = null,
    val setpoint: Double? = null,
    val minTemp: Double? = null,
    val maxTemp: Double? = null,
    val step: Double = 0.5,
    val units: String = "celsius",
    val mode: Mode? = null,
    val modes: List<Mode> = emptyList(),
    val isMaster: Boolean = false,
    val speed: Long? = null,
    val speeds: List<Long> = emptyList(),
    val sleep: Long? = null,
    val demand: Boolean = false,
    /** Thermostats with an air quality sensor only. */
    val airQuality: AirQuality? = null,
    val batteryLow: Boolean = false,
    val errors: List<String> = emptyList(),
) {
    fun sameAs(other: Zone) = installationId == other.installationId && systemId == other.systemId && zoneId == other.zoneId
}

@Serializable
data class Installation(
    val id: Long,
    val name: String,
    val location: String? = null,
    val host: String = "",
    val port: Long = 3000,
    val enabled: Boolean = true,
    /** "local" (WebServer on the server's network) or "node" (through another Breezone server). */
    val access: String = "local",
    val node: NodeRef? = null,
    /** False when read-only for this user, or shared read-only by its node. */
    val controllable: Boolean = true,
    val rights: InstallationUserRights = InstallationUserRights(),
    /** The time each zone spends in demand is recorded with the history. */
    val recordDemand: Boolean = false,
    /** False: a home of the server without an Airzone WebServer, whose devices come from the modules. */
    val airzone: Boolean = true,
    val connection: Connection = Connection(),
    val zones: List<Zone> = emptyList(),
)

@Serializable
data class NodeRef(
    val id: Long,
    val name: String,
    /** online | offline | revoked | expired | error | unknown */
    val state: String = "unknown",
)

@Serializable
data class ZoneCommand(
    val on: Boolean? = null,
    val setpoint: Double? = null,
    val mode: Mode? = null,
    val speed: Long? = null,
    val sleep: Long? = null,
)

@Serializable
data class Action(
    val installationId: Long? = null,
    val systemId: Long? = null,
    val zoneId: Long? = null,
    val on: Boolean? = null,
    val setpoint: Double? = null,
    val mode: Mode? = null,
    /** Run that many minutes after the routine starts (kept when editing elsewhere). */
    val delayMinutes: Long? = null,
    /** An action of a device of a module, edited on the web and kept as it is here. */
    val deviceId: Long? = null,
    val trait: String? = null,
    val action: String? = null,
    val params: JsonObject? = null,
    /** A light set for a moment, then put back or off: kept as it is here, like the device. */
    val forMs: Long? = null,
    val then: String? = null,
) {
    val isDevice get() = deviceId != null
}

@Serializable
data class Routine(
    val id: Long,
    val name: String,
    val enabled: Boolean = true,
    val actions: List<Action> = emptyList(),
    val lastRunAt: Long? = null,
)

/** "Minuterie": one action planned later; `target` as the server writes it (`kind`: zone, group, installation, all, device, scene). */
@Serializable
data class Timer(
    val id: Long,
    val label: String,
    val runAt: Long,
    val target: JsonObject,
    val createdBy: String? = null,
) {
    val kind get() = target["kind"]?.jsonPrimitive?.contentOrNull
    val sceneId get() = target["routine_id"]?.jsonPrimitive?.longOrNull?.takeIf { kind == "scene" }
    val installationId get() = target["installation_id"]?.jsonPrimitive?.longOrNull
    val deviceId get() = target["device_id"]?.jsonPrimitive?.longOrNull?.takeIf { kind == "device" }
    /** What a timer on a relay does: true switches it on, false off, null anything else. */
    val switchesOn get() = (target["params"] as? JsonObject)?.get("on")?.jsonPrimitive?.booleanOrNull
}

@Serializable
data class TimerInput(
    val delayMinutes: Long,
    val target: JsonObject,
    /** For the zones, groups, installations and everything. */
    val command: ZoneCommand? = null,
)

@Serializable
data class RoutineInput(
    val name: String,
    val enabled: Boolean,
    val actions: List<Action>,
)

@Serializable
data class Reading(
    val ts: Long,
    val roomTemp: Double? = null,
    val humidity: Long? = null,
    val setpoint: Double? = null,
    val isOn: Boolean? = null,
    /** Airzone operation mode: 1 stop, 2 cooling, 3 heating, 4 fan, 5 dry, 6 auxiliary heating, 7 auto. */
    val mode: Long? = null,
    val demandSecs: Long? = null,
    /** 1 good, 2 regular, 3 bad, 0 no measure; null: no sensor. */
    val airQuality: Long? = null,
)

/** A newer release of the Breezone server (administrators, servers from 0.9.0). */
@Serializable
data class ServerUpdate(
    val current: String = "",
    val latest: String? = null,
    val available: Boolean = false,
)

@Serializable
data class AirQuality(
    /** "good" | "regular" | "bad"; null while the sensor gives no measure. */
    val level: String? = null,
    val value: Long = 0,
    /** Air purification: "off" | "on" | "auto". */
    val mode: String? = null,
    val thresholdLow: Long? = null,
    val thresholdHigh: Long? = null,
)

@Serializable
data class AirQualitySecs(val good: Long = 0, val regular: Long = 0, val bad: Long = 0)

/** Room temperature of a zone over the last hours: `[ts, temperature]` points, oldest first. */
@Serializable
data class ZoneTrend(
    val systemId: Long,
    val zoneId: Long,
    val points: List<List<Double>> = emptyList(),
)

/** Comfort of a zone over one local day of the server (see docs/API.md). */
@Serializable
data class DayStats(
    val day: String,
    val minTemp: Double? = null,
    val maxTemp: Double? = null,
    val avgTemp: Double? = null,
    val avgHumidity: Double? = null,
    val recordedSecs: Long = 0,
    val onSecs: Long = 0,
    val comfortSecs: Long = 0,
    val comfort: Double? = null,
    val demandSecs: Long? = null,
    val airQualitySecs: AirQualitySecs? = null,
)

@Serializable
data class CloudInstallation(
    val cloudId: String,
    val name: String,
    val location: String? = null,
    val zones: Long = 0,
    val installationId: Long? = null,
    val reachable: Boolean = false,
    val access: CloudAccess? = null,
)

@Serializable
data class CloudAccess(val host: String, val port: Long = 0)

@Serializable
data class CloudStatus(
    val autoSync: Boolean = false,
    val email: String? = null,
    val lastSync: Long? = null,
    val lastError: String? = null,
    val installations: List<CloudInstallation> = emptyList(),
)

@Serializable
data class SyncReport(
    val created: List<String> = emptyList(),
    val updated: List<String> = emptyList(),
    val unreachable: List<String> = emptyList(),
    /** Why some installations were not reached (from the server, already localized). */
    val notes: List<String> = emptyList(),
)

@Serializable
data class CloudResult(val report: SyncReport, val status: CloudStatus)

@Serializable
data class ActionResult(val ok: Boolean, val error: String? = null)

@Serializable
data class RunResult(val results: List<ActionResult> = emptyList())

@Serializable
data class SetupStatus(val needsSetup: Boolean)

@Serializable
data class ServerAccount(
    val id: String,
    val url: String,
    val label: String,
    val username: String,
    val refreshToken: String? = null,
    /** HTTPS certificate trusted although it fails the usual checks (SHA-256), if any. */
    val certificate: String? = null,
)

/** Zone targeted by an Airzone schedule (the installation is the schedule's). */
@Serializable
data class ScheduleZone(val systemId: Long, val zoneId: Long)

/** Second step of some Airzone schedules ("on at 7:00, off at 9:00"): shown, edited in the Airzone app. */
@Serializable
data class ScheduleEnd(val time: String, val action: ZoneCommand = ZoneCommand())

@Serializable
data class AirzoneSchedule(
    val cloudId: String,
    val installation: String = "",
    val installationId: Long? = null,
    val id: String,
    val name: String,
    val enabled: Boolean = true,
    val kind: String = "",
    val days: List<Int> = emptyList(),
    val time: String? = null,
    val zones: List<ScheduleZone> = emptyList(),
    val action: ZoneCommand = ZoneCommand(),
    val end: ScheduleEnd? = null,
    /** False for the kinds Breezone cannot rewrite faithfully: edit them in the Airzone app. */
    val editable: Boolean = true,
    val note: String? = null,
)

@Serializable
data class SchedulesState(
    val lastSync: Long? = null,
    val lastError: String? = null,
    /** True when the server remembers an Airzone account (needed to read and edit schedules). */
    val account: Boolean = false,
    /** Breezone switched them all off, so that its own automations do not compete with them. */
    val paused: Boolean = false,
    val schedules: List<AirzoneSchedule> = emptyList(),
)

@Serializable
data class AirzoneScheduleInput(
    val cloudId: String? = null,
    val name: String,
    val enabled: Boolean,
    val days: List<Int>,
    val time: String,
    val zones: List<ScheduleZone>,
    val action: ZoneCommand,
)

fun Installation.zone(systemId: Long, zoneId: Long): Zone? = zones.firstOrNull { it.systemId == systemId && it.zoneId == zoneId }

/** An automation as the server tells it: its sentence and what it sees now (edited on the web). */
@Serializable
data class Automation(
    val id: Long,
    val name: String,
    val enabled: Boolean = true,
    val summary: AutomationSummary = AutomationSummary(),
    val status: AutomationStatus = AutomationStatus(),
    val conflicts: List<AutomationConflict> = emptyList(),
    val lastRunAt: Long? = null,
    val lastReason: String? = null,
    val triggers: List<JsonObject> = emptyList(),
    val conditions: List<JsonObject> = emptyList(),
    val actions: List<JsonObject> = emptyList(),
    @SerialName("else") val otherwise: List<JsonObject> = emptyList(),
    val over: List<JsonObject> = emptyList(),
)

@Serializable
data class AutomationSummary(
    val triggers: List<String> = emptyList(),
    val conditions: List<String> = emptyList(),
    /** "et" or "ou". */
    val joined: String = "",
    val actions: List<String> = emptyList(),
    @SerialName("else") val otherwise: List<String> = emptyList(),
    /** When the lasting trigger no longer holds. */
    val over: List<String> = emptyList(),
)

@Serializable
data class AutomationStatus(
    val value: Double? = null,
    val unit: String? = null,
    val conditions: List<Boolean?> = emptyList(),
    val nextAt: Long? = null,
    val running: Boolean = false,
)

@Serializable
data class AutomationConflict(val id: Long, val name: String, val what: String)

@Serializable
data class AutomationRunStep(val what: String, val ok: Boolean, val error: String? = null)

/** A run of an automation, or a time it did not run (and why). */
@Serializable
data class AutomationRun(
    val startedAt: Long,
    /** "then" | "else" | "skipped" | "busy" */
    val branch: String,
    val reason: String,
    /** "done" | "stopped" | "cancelled" | "interrupted"; null while it runs. */
    val ended: String? = null,
    val steps: List<AutomationRunStep> = emptyList(),
)

@Serializable
data class AutomationRunResult(val results: List<ActionResult> = emptyList(), val running: Boolean = false)

@Serializable
data class AutomationSettings(val pausedUntil: Long? = null)

/** A rule written by a newer version of the server: it does not run there. */
@Serializable
data class UnreadableAutomation(val id: Long, val name: String)

/** Who is at home, as each user told it. */
@Serializable
data class Presence(val me: Boolean? = null, val someoneHome: Boolean? = null)

@Serializable
data class EnabledBody(val enabled: Boolean)

@Serializable
data class PresenceBody(val home: Boolean)

/** A text of a module's manifest, in each language of Breezone. */
@Serializable
data class ModuleLabel(val fr: String = "", val en: String = "", val es: String = "") {
    /** In the phone's language (French when the manifest has none in it). */
    fun text(): String = when (phoneLanguage()) {
        "en" -> en
        "es" -> es
        else -> fr
    }.ifEmpty { fr }
}

@Serializable
data class ModuleManifestInfo(val name: ModuleLabel = ModuleLabel())

/** A module of a server (`GET /api/modules`, administrators): where it comes from and whether it runs. */
@Serializable
data class ModuleInfo(
    val id: String,
    val version: String = "",
    /** "native" | "builtin" | "library" | "file" | "dev" */
    val origin: String = "",
    val enabled: Boolean = true,
    /** "ok" | "incompatible" | "error"… */
    val state: String = "",
    val lastError: String? = null,
    val sources: Int = 0,
    val loaded: Boolean = false,
    val manifest: ModuleManifestInfo = ModuleManifestInfo(),
)

/** Another Breezone server linked to this one (its devices appear here while it answers). */
@Serializable
data class LinkedNode(
    val id: Long,
    val name: String,
    val status: LinkedNodeStatus = LinkedNodeStatus(),
    val certificatePinned: Boolean = false,
)

@Serializable
data class LinkedNodeStatus(val state: String = "unknown", val lastSeen: Long? = null)

/** The certificate a linked server presents, next to the one trusted so far. */
@Serializable
data class NodeCertificate(val pinned: String? = null, val certificate: PresentedCertificate)

@Serializable
data class PresentedCertificate(
    val fingerprint: String,
    val issuer: String? = null,
    val notAfter: Long? = null,
    val selfSigned: Boolean = false,
)
