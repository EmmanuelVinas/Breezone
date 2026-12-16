package com.breezone.app.data

import io.ktor.client.HttpClient
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put
import com.breezone.app.resources.Res
import com.breezone.app.resources.common_failure
import com.breezone.app.resources.hub_command_refused
import com.breezone.app.resources.hub_read_only
import com.breezone.app.resources.hub_zones_no_answer
import com.breezone.app.resources.hub_zones_switched_off
import com.breezone.app.resources.hub_zones_switched_on
import com.breezone.app.resources.installation_group_default
import org.jetbrains.compose.resources.getPluralString
import org.jetbrains.compose.resources.getString
import kotlin.random.Random

enum class Live { Connecting, Live, Offline }

data class ServerState(
    val account: ServerAccount,
    val user: User? = null,
    val installations: List<Installation> = emptyList(),
    val remote: List<CloudInstallation> = emptyList(),
    val live: Live = Live.Connecting,
    val loaded: Boolean = false,
    /** The refresh token was refused or lost: the password must be typed again. */
    val authRequired: Boolean = false,
    /** Signed out by the user, not by an expired session. */
    val signedOut: Boolean = false,
    /** The app and this server are too far apart in version: which one must be updated. */
    val update: UpdateNeeded? = null,
    /** The app version this server asks for, when [update] is [UpdateNeeded.App] and it tells. */
    val minAppVersion: String? = null,
    val serverVersion: String? = null,
    /** The server speaks a newer API: still compatible, an app update would bring its new features. */
    val appUpdateAvailable: Boolean = false,
    val error: String? = null,
    /** The other Breezone servers linked to this one, and whether they answer. */
    val nodes: List<LinkedNode> = emptyList(),
)


fun List<ServerState>.installation(serverId: String, installationId: Long): Installation? =
    firstOrNull { it.account.id == serverId }?.installations?.firstOrNull { it.id == installationId }

private const val SERVERS_KEY = "servers"
private const val CURRENT_KEY = "current_installation"

/** The installation the app shows: its pages make the bottom bar. */
@kotlinx.serialization.Serializable
data class CurrentInstallation(val serverId: String, val installationId: Long)

class Hub(
    private val http: HttpClient,
    private val store: SecureStore,
    private val scope: CoroutineScope,
) {
    private val _servers = MutableStateFlow<List<ServerState>>(emptyList())
    val servers: StateFlow<List<ServerState>> = _servers.asStateFlow()

    private val _messages = MutableSharedFlow<String>(extraBufferCapacity = 8)
    val messages: SharedFlow<String> = _messages

    private val apis = mutableMapOf<String, BreezoneApi>()
    private val demoHttp by lazy { demoHttpClient() }
    private fun httpFor(account: ServerAccount) = if (isDemo(account.url)) demoHttp else http
    private val jobs = mutableMapOf<String, Job>()
    val discovery = BreezoneDiscovery(http)

    init {
        val saved = store.get(SERVERS_KEY)?.let {
            runCatching { FzJson.decodeFromString(ListSerializer(ServerAccount.serializer()), it) }.getOrNull()
        } ?: emptyList()
        saved.forEach { a -> a.certificate?.let { TlsTrust.pin(a.url, it) } }
        _servers.value = saved.map { ServerState(it, authRequired = it.refreshToken == null) }
        saved.filter { it.refreshToken != null }.forEach { start(it) }
    }

    private val _current = MutableStateFlow(
        store.get(CURRENT_KEY)?.let { runCatching { FzJson.decodeFromString(CurrentInstallation.serializer(), it) }.getOrNull() },
    )
    /** The installation chosen last (kept from one launch to the next), if any. */
    val current: StateFlow<CurrentInstallation?> = _current.asStateFlow()

    fun select(serverId: String, installationId: Long) {
        val chosen = CurrentInstallation(serverId, installationId)
        _current.value = chosen
        store.set(CURRENT_KEY, FzJson.encodeToString(CurrentInstallation.serializer(), chosen))
    }

    fun api(serverId: String): BreezoneApi? = apis[serverId]

    /** The catalog of traits of each server, with the version of the server it was read from. */
    private val catalogs = mutableMapOf<String, Pair<String?, List<CatalogTrait>>>()

    /**
     * The catalog of traits of a server: read again when the server changed version, or when a
     * device has a trait it does not hold (a module installed since).
     */
    suspend fun catalog(serverId: String, wanted: Collection<String> = emptyList()): List<CatalogTrait> {
        val version = server(serverId)?.serverVersion
        catalogs[serverId]?.takeIf { (at, list) -> at == version && wanted.all { list.traitOf(it) != null } }?.let { return it.second }
        val read = runCatching { apis[serverId]?.traits() }.getOrNull().orEmpty()
        if (read.isNotEmpty()) catalogs[serverId] = version to read
        return read.ifEmpty { catalogs[serverId]?.second.orEmpty() }
    }

    fun server(serverId: String): ServerState? = _servers.value.firstOrNull { it.account.id == serverId }

    private fun persist() {
        val accounts = _servers.value.map { it.account }
        store.set(SERVERS_KEY, FzJson.encodeToString(ListSerializer(ServerAccount.serializer()), accounts))
    }

    private fun updateServer(id: String, transform: (ServerState) -> ServerState) {
        _servers.update { list -> list.map { if (it.account.id == id) transform(it) else it } }
    }

    private fun updateAccount(id: String, transform: (ServerAccount) -> ServerAccount) {
        updateServer(id) { it.copy(account = transform(it.account)) }
        persist()
    }

    /**
     * Signs in to a server (or creates its first administrator when `setup`) and starts
     * following it. Re-signing to an already known server replaces its session.
     */
    suspend fun signIn(url: String, username: String, password: String, setup: Boolean = false, certificate: String? = null): ServerAccount {
        val base = normalizeUrl(url)
        val pair = discovery.login(base, username, password, setup)
        val existing = _servers.value.firstOrNull { normalizeUrl(it.account.url) == base && it.account.username.equals(username.trim(), true) }
        val label = base.removePrefix("https://").removePrefix("http://").substringBefore('/')
        val account = ServerAccount(
            id = existing?.account?.id ?: Random.nextLong().toULong().toString(16),
            url = base,
            label = existing?.account?.label ?: label,
            username = pair.user.username,
            refreshToken = pair.refreshToken,
            certificate = certificate ?: existing?.account?.certificate,
        )
        jobs.remove(account.id)?.cancel()
        _servers.update { list ->
            if (existing != null) list.map { if (it.account.id == account.id) ServerState(account, user = pair.user) else it }
            else list + ServerState(account, user = pair.user)
        }
        persist()
        start(account, pair)
        return account
    }

    /**
     * Adds the built-in demonstration server (simulated installations, nothing leaves the
     * phone): to try the app without a server, and for store reviews.
     */
    suspend fun startDemo(label: String): ServerAccount {
        _servers.value.firstOrNull { isDemo(it.account.url) }?.let { return it.account }
        val pair = BreezoneDiscovery(demoHttp).login(DEMO_URL, "demo", "demo")
        val account = ServerAccount(id = "demo", url = DEMO_URL, label = label, username = pair.user.username, refreshToken = pair.refreshToken)
        _servers.update { it + ServerState(account, user = pair.user) }
        persist()
        start(account, pair)
        return account
    }

    fun removeServer(id: String) {
        val api = apis.remove(id)
        jobs.remove(id)?.cancel()
        _servers.update { list -> list.filterNot { it.account.id == id } }
        _devices.update { it - id }
        CameraPictures.forget(id)
        if (_current.value?.serverId == id) {
            _current.value = null
            store.remove(CURRENT_KEY)
        }
        persist()
        scope.launch { api?.logout() }
    }

    /** Ends the session of this phone on the server; the server stays in the list, to sign in again. */
    fun signOut(id: String) {
        val api = apis.remove(id)
        jobs.remove(id)?.cancel()
        _devices.update { it - id }
        CameraPictures.forget(id)
        updateAccount(id) { it.copy(refreshToken = null) }
        updateServer(id) { it.copy(authRequired = true, signedOut = true, live = Live.Offline, user = null, installations = emptyList()) }
        scope.launch { api?.logout() }
    }

    fun rename(id: String, label: String) {
        if (label.isNotBlank()) updateAccount(id) { it.copy(label = label.trim()) }
    }

    private fun start(account: ServerAccount, pair: TokenPair? = null) {
        val api = BreezoneApi(httpFor(account), account) { rotated -> updateAccount(account.id) { it.copy(refreshToken = rotated) } }
        pair?.let(api::seed)
        apis[account.id] = api
        jobs[account.id] = scope.launch { follow(account.id, api) }
    }

    private suspend fun follow(id: String, api: BreezoneApi) {
        var attempt = 0
        while (true) {
            try {
                updateServer(id) { it.copy(live = Live.Connecting) }
                val health = api.health()
                updateServer(id) { it.copy(serverVersion = health.version, appUpdateAvailable = appUpdateAvailable(health)) }
                checkCompatible(health)
                val user = api.me()
                val installations = api.status()
                val remote = runCatching { api.cloud().installations.filter { !it.reachable && it.access != null } }.getOrDefault(emptyList())
                updateServer(id) { it.copy(user = user, installations = installations, remote = remote, loaded = true, error = null, authRequired = false, update = null, minAppVersion = null) }
                // What the server's modules provide: the screens of an installation depend on it.
                scope.launch { refreshDevices(id) }
                // A linked server that stops answering is told on the pages (its certificate changed…).
                val nodes = scope.launch {
                    while (true) {
                        refreshNodes(id)
                        delay(60_000)
                    }
                }
                try {
                    api.live().collect { msg ->
                        attempt = 0
                        handle(id, msg)
                    }
                } finally {
                    nodes.cancel()
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: IncompatibleException) {
                // Retrying will not help: wait for an update (checked again when the app comes back).
                updateServer(id) { it.copy(update = e.update, minAppVersion = e.minAppVersion, live = Live.Offline, error = e.message) }
                return
            } catch (e: AuthRequiredException) {
                updateAccount(id) { it.copy(refreshToken = null) }
                updateServer(id) { it.copy(authRequired = true, live = Live.Offline) }
                return
            } catch (e: Exception) {
                val message = explain(e, api.account.url) ?: e.message
                updateServer(id) { it.copy(live = Live.Offline, error = message) }
            }
            updateServer(id) { it.copy(live = Live.Offline) }
            delay(minOf(30_000L, 1_000L shl minOf(attempt++, 5)))
        }
    }

    private fun handle(id: String, msg: JsonObject) {
        when (msg["type"]?.jsonPrimitive?.content) {
            "hello" -> updateServer(id) { it.copy(live = Live.Live) }
            "snapshot" -> {
                val list = FzJson.decodeFromJsonElement(ListSerializer(Installation.serializer()), msg["installations"]!!.jsonArray)
                updateServer(id) { it.copy(installations = list, live = Live.Live, loaded = true) }
                scope.launch {
                    runCatching { apis[id]?.me() }.getOrNull()?.let { user -> updateServer(id) { it.copy(user = user) } }
                }
            }
            "installation" -> {
                val inst = FzJson.decodeFromJsonElement(Installation.serializer(), msg["installation"]!!)
                updateServer(id) { s ->
                    val exists = s.installations.any { it.id == inst.id }
                    s.copy(installations = if (exists) s.installations.map { if (it.id == inst.id) inst else it } else (s.installations + inst).sortedBy { it.id })
                }
            }
            "installation_removed" -> {
                val removed = msg["id"]!!.jsonPrimitive.long
                updateServer(id) { s -> s.copy(installations = s.installations.filterNot { it.id == removed }) }
            }
            "event" -> {
                // A rule that notifies: shown at once while the app is open.
                val event = msg["event"] as? JsonObject ?: return
                if (event["kind"]?.jsonPrimitive?.content == "notification") {
                    event["message"]?.jsonPrimitive?.content?.let { notify(it) }
                }
            }
            "error" -> updateServer(id) { it.copy(live = Live.Offline) }
        }
    }

    fun refresh() {
        _servers.value.forEach { s ->
            val api = apis[s.account.id] ?: return@forEach
            if (s.live != Live.Live && !s.authRequired) {
                jobs.remove(s.account.id)?.cancel()
                jobs[s.account.id] = scope.launch { follow(s.account.id, api) }
            }
        }
    }

    /**
     * Reads everything again now (pull to refresh): the installations, the devices of the modules
     * and their scenes, of one server or of all, and the live channel where it was lost.
     */
    suspend fun reload(serverId: String? = null) {
        refresh()
        coroutineScope {
            _servers.value.filter { (serverId == null || it.account.id == serverId) && !it.authRequired }.forEach { s ->
                launch { resync(s.account.id) }
                launch { refreshDevices(s.account.id, withScenes = true) }
                launch { refreshNodes(s.account.id) }
            }
        }
    }

    suspend fun refreshNodes(serverId: String) {
        val nodes = runCatching { apis[serverId]?.nodes() }.getOrNull() ?: return
        updateServer(serverId) { it.copy(nodes = nodes) }
    }

    /** Trusts the certificate a linked server now presents (the one the user reviewed). */
    suspend fun trustNodeCertificate(serverId: String, nodeId: Long, fingerprint: String) {
        val api = apis[serverId] ?: return
        api.trustNodeCertificate(nodeId, fingerprint)
        refreshNodes(serverId)
    }

    private fun applyLocally(serverId: String, zone: Zone, cmd: ZoneCommand) {
        updateServer(serverId) { s ->
            s.copy(installations = s.installations.map { inst ->
                if (inst.id != zone.installationId) inst
                else inst.copy(zones = inst.zones.map { z ->
                    when {
                        z.sameAs(zone) -> z.copy(
                            on = cmd.on ?: z.on,
                            setpoint = cmd.setpoint ?: z.setpoint,
                            mode = cmd.mode ?: z.mode,
                            speed = cmd.speed ?: z.speed,
                            sleep = cmd.sleep ?: z.sleep,
                        )
                        cmd.mode != null && z.systemId == zone.systemId -> z.copy(mode = cmd.mode)
                        else -> z
                    }
                })
            })
        }
    }

    private suspend fun resync(serverId: String) {
        val api = apis[serverId] ?: return
        runCatching { api.status() }.onSuccess { list -> updateServer(serverId) { it.copy(installations = list) } }
    }

    /** Installation of a zone this user can only look at (read-only access, or shared read-only by its node): commands are not sent. */
    private fun readOnly(serverId: String, zones: List<Zone>): Installation? =
        server(serverId)?.installations?.firstOrNull { inst -> zones.any { it.installationId == inst.id && (!inst.controllable || !it.controllable) } }

    private val _devices = MutableStateFlow<Map<String, ServerDevices>>(emptyMap())
    /** The devices of each server's modules, by server id (read by [refreshDevices]). */
    val devices: StateFlow<Map<String, ServerDevices>> = _devices.asStateFlow()

    /** The estimated moves of shutters, by "server/device". */
    val coverMotions = CoverMotions()

    private val expectedStates = ExpectedStates()

    private fun List<DeviceView>.withExpected(serverId: String) = map { it.copy(state = expectedStates.view("$serverId/${it.id}", it.state)) }

    private val _deviceStatus = MutableStateFlow<Map<String, CommandStatus>>(emptyMap())
    /** Commands sent to devices of modules, by "server/device". */
    val deviceStatus: StateFlow<Map<String, CommandStatus>> = _deviceStatus.asStateFlow()

    private fun updateDevices(serverId: String, transform: (ServerDevices) -> ServerDevices) {
        _devices.update { it + (serverId to transform(it[serverId] ?: ServerDevices())) }
    }

    /** Reads the devices, rooms and scenes of a server; a server without modules gives none. */
    suspend fun refreshDevices(serverId: String, withScenes: Boolean = false) {
        val api = apis[serverId] ?: return
        val devices = runCatching { api.devices() }.getOrNull()
        val rooms = runCatching { api.rooms() }.getOrNull()
        val scenes = if (withScenes) runCatching { api.scenes() }.getOrNull() else null
        val pages = runCatching { api.uiPages() }.getOrNull()
        // Asked only of a home without any energy measure: Linky may then stand for the grid.
        val linkyGrid = if (devices != null && devices.none { it.role != null }) runCatching { api.energyLive() }.getOrNull()?.linky == "grid" else null
        updateDevices(serverId) { d ->
            d.copy(
                devices = devices?.withExpected(serverId) ?: d.devices,
                rooms = rooms ?: d.rooms,
                scenes = scenes ?: d.scenes,
                pages = pages ?: d.pages,
                loaded = d.loaded || devices != null,
                linkyGrid = linkyGrid ?: (devices == null && d.linkyGrid),
            )
        }
    }

    /** Reads the devices every [everyMs] while the caller (a screen) is active. */
    suspend fun followDevices(serverId: String, everyMs: Long = 5_000, withScenes: Boolean = false) {
        var first = true
        while (true) {
            refreshDevices(serverId, withScenes = withScenes && first)
            first = false
            delay(everyMs)
        }
    }

    /** A call to a server whose failure is said in [messages] (null then). */
    suspend fun <T> attempt(serverId: String, call: suspend BreezoneApi.() -> T): T? {
        val api = apis[serverId] ?: return null
        return try {
            api.call()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            _messages.tryEmit(getString(Res.string.hub_command_refused, e.message.orEmpty()))
            null
        }
    }

    /**
     * Changes what a charger follows (its profile, a charge asked now): the new view, or null when
     * the server refused it (said in [messages]).
     */
    suspend fun changeCharging(serverId: String, change: suspend BreezoneApi.() -> ChargingView): ChargingView? {
        val api = apis[serverId] ?: return null
        return try {
            api.change().also { refreshDevices(serverId) }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            _messages.tryEmit(getString(Res.string.hub_command_refused, e.message.orEmpty()))
            null
        }
    }

    /** Songs on a deck of the table of ambience: the first played at once, the others queued after it. */
    fun playSongs(serverId: String, deck: DeviceView, songs: List<MediaTrack>) {
        val api = apis[serverId] ?: return
        val key = "$serverId/${deck.id}"
        _deviceStatus.update { it + (key to CommandStatus.Pending) }
        scope.launch {
            try {
                songs.filter { it.url != null }.forEachIndexed { i, s ->
                    val params = buildJsonObject {
                        put("url", s.url)
                        put("title", s.title)
                    }
                    val after = api.act(deck.id, DeviceActionInput("audio.deck", if (i == 0) "play_url" else "queue_url", params))
                    updateDevices(serverId) { d -> d.copy(devices = d.devices.map { if (it.id == after.id) after else it }) }
                }
                _deviceStatus.update { it - key }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _deviceStatus.update { it + (key to CommandStatus.Error) }
                _messages.tryEmit(getString(Res.string.hub_command_refused, e.message.orEmpty()))
                refreshDevices(serverId)
                delay(3_000)
                _deviceStatus.update { it - key }
            }
        }
    }

    /**
     * Applies an action of a trait to a device of a module: [optimistic] is shown at once and kept
     * until the device says it (see [ExpectedStates]); on failure the devices are read again.
     */
    fun act(serverId: String, device: DeviceView, trait: String, action: String, params: JsonObject, optimistic: JsonObject? = null) {
        val api = apis[serverId] ?: return
        val key = "$serverId/${device.id}"
        if (optimistic != null) {
            expectedStates.expect(key, optimistic)
            updateDevices(serverId) { d ->
                d.copy(devices = d.devices.map { if (it.id == device.id) it.copy(state = JsonObject((it.state ?: JsonObject(emptyMap())) + optimistic)) else it })
            }
        }
        _deviceStatus.update { it + (key to CommandStatus.Pending) }
        scope.launch {
            try {
                val after = listOf(api.act(device.id, DeviceActionInput(trait, action, params))).withExpected(serverId).first()
                updateDevices(serverId) { d -> d.copy(devices = d.devices.map { if (it.id == after.id) after else it }) }
                _deviceStatus.update { it - key }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                coverMotions.stop(key)
                expectedStates.forget(key)
                _deviceStatus.update { it + (key to CommandStatus.Error) }
                _messages.tryEmit(getString(Res.string.hub_command_refused, e.message.orEmpty()))
                refreshDevices(serverId)
                delay(3_000)
                _deviceStatus.update { it - key }
            }
        }
    }

    fun activateScene(serverId: String, scene: SceneView) {
        val api = apis[serverId] ?: return
        scope.launch {
            attempt { api.activateScene(scene.sourceId, scene.id) }
            refreshDevices(serverId)
        }
    }

    private val _commandStatus = MutableStateFlow<Map<String, CommandStatus>>(emptyMap())
    val commandStatus: StateFlow<Map<String, CommandStatus>> = _commandStatus.asStateFlow()
    private val statusJobs = mutableMapOf<String, Job>()

    private fun setStatus(serverId: String, zones: List<Zone>, status: CommandStatus) {
        val keys = zones.map { commandKey(serverId, it) }
        keys.forEach { statusJobs.remove(it)?.cancel() }
        _commandStatus.update { it + keys.associateWith { status } }
        if (status == CommandStatus.Pending) return
        keys.forEach { key ->
            statusJobs[key] = scope.launch {
                delay(if (status == CommandStatus.Done) 1_500 else 3_000)
                _commandStatus.update { it - key }
            }
        }
    }

    /**
     * Sends a command to one zone. [successMessage] is shown once the server confirmed it (for
     * actions whose effect is not visible on the card, e.g. a system-wide mode).
     */
    fun control(serverId: String, zone: Zone, cmd: ZoneCommand, successMessage: (suspend () -> String)? = null) {
        val api = apis[serverId] ?: return
        readOnly(serverId, listOf(zone))?.let { inst ->
            scope.launch { _messages.tryEmit(getString(Res.string.hub_read_only, inst.name)) }
            return
        }
        applyLocally(serverId, zone, cmd)
        setStatus(serverId, listOf(zone), CommandStatus.Pending)
        scope.launch {
            try {
                api.control(zone, cmd)
                setStatus(serverId, listOf(zone), CommandStatus.Done)
                successMessage?.let { _messages.tryEmit(it()) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                setStatus(serverId, listOf(zone), CommandStatus.Error)
                _messages.tryEmit(getString(Res.string.hub_command_refused, e.message.orEmpty()))
                resync(serverId)
            }
        }
    }

    fun setPower(serverId: String, zones: List<Zone>, on: Boolean, label: String? = null) {
        val api = apis[serverId] ?: return
        readOnly(serverId, zones)?.let { inst ->
            scope.launch { _messages.tryEmit(getString(Res.string.hub_read_only, inst.name)) }
            return
        }
        zones.forEach { applyLocally(serverId, it, ZoneCommand(on = on)) }
        setStatus(serverId, zones, CommandStatus.Pending)
        scope.launch {
            try {
                val result = api.batch(zones.map { Action(it.installationId, it.systemId, it.zoneId, on = on) })
                zones.forEachIndexed { i, z ->
                    setStatus(serverId, listOf(z), if (result.results.getOrNull(i)?.ok == false) CommandStatus.Error else CommandStatus.Done)
                }
                val failed = result.results.count { !it.ok }
                val ok = zones.size - failed
                if (failed > 0) {
                    _messages.tryEmit(getPluralString(Res.plurals.hub_zones_no_answer, failed, failed))
                } else {
                    val group = label ?: getString(Res.string.installation_group_default)
                    val text = if (on) Res.plurals.hub_zones_switched_on else Res.plurals.hub_zones_switched_off
                    _messages.tryEmit(getPluralString(text, ok, group, ok))
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                setStatus(serverId, zones, CommandStatus.Error)
                notifyFailure(e)
                resync(serverId)
            }
        }
    }

    fun notify(message: String) {
        _messages.tryEmit(message)
    }

    suspend fun notifyFailure(e: Throwable) = notify(getString(Res.string.common_failure, e.message.orEmpty()))

    /** Runs [block]; a failure is shown as a message and gives null. Cancellation goes through. */
    suspend fun <T> attempt(block: suspend () -> T): T? = try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        notifyFailure(e)
        null
    }

    fun launchAttempt(scope: CoroutineScope, block: suspend () -> Unit) = scope.launch { attempt(block) }
}

enum class CommandStatus { Pending, Done, Error }

fun commandKey(serverId: String, zone: Zone): String = "$serverId/${zone.installationId}/${zone.systemId}/${zone.zoneId}"
