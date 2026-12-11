# API Breezone

Base : `http(s)://<serveur>` — JSON, champs en `snake_case`. Erreurs : statut HTTP + `{"error": "…"}`.

Authentification : `Authorization: Bearer <access_token>`. Le jeton d'accès dure 15 min ; on en obtient
un nouveau avec le refresh token de l’appareil.
🔒 = authentifié, 👑 = administrateur du serveur, 🛠 = administrateur du serveur ou de l'installation.

## Versions de l'API

`/health` et `/api/version` annoncent `api_version` (version de l'API du serveur) et `min_client_api`
(plus ancienne version de client encore servie). L'application envoie la sienne dans l'en-tête
`Breezone-Api` ; un client plus ancien que `min_client_api` reçoit `426 Upgrade Required` sur `/api/*`.
Sans cet en-tête (navigateur, scripts, anciennes applications), la requête est servie.

Règles de compatibilité :
- Ajouter une route ou un champ ne change pas `api_version` : les clients ignorent les champs inconnus,
  et un champ absent garde sa valeur par défaut.
- Un changement incompatible (champ retiré ou renommé, sens modifié) augmente `api_version`. Le serveur
  continue de servir l'ancienne forme tant que possible ; `min_client_api` n'augmente que lorsqu'elle
  est vraiment abandonnée.
- L'application connaît la plus ancienne API serveur avec laquelle elle fonctionne : en dessous, elle
  demande de mettre le serveur à jour ; au-dessus de la sienne, elle propose de se mettre à jour.
- Un serveur qui n'annonce pas `api_version` (jusqu'à 0.4.x) parle l'API 1.
- `min_app_version` donne la plus ancienne version de l'application mobile (sa propre numérotation)
  qui sait piloter ce serveur. Elle monte quand le serveur a besoin d'un écran ou d'un comportement
  qu'une application plus ancienne n'a pas : en dessous, l'application demande à être mise à jour
  vers cette version pour ce serveur. Un serveur qui se met à jour seul peut ainsi dépasser les stores.

### Capacités (ADR 0012)

`GET 🔒 /api/capabilities` → ce que le serveur sait faire, fonction par fonction :
`{breezone, channel, protocol:{current, min}, traits:{"climate.zone":[1]}, features:{"federation.watch":1, …}, modules:[{id, version, provides}], host:{api:["1.0"], traits:{"climate.zone":{"1":0}}, services:{"tariff.day_color":{"1":0}}}, caps_rev}`.
`traits` liste tout le catalogue ; `host` dit ce que le serveur héberge pour les modules : versions de l'interface des modules, et pour chaque trait et contrat de service la révision la plus haute de chaque version majeure (absent chez un serveur plus ancien).
`caps_rev` (empreinte du document) figure aussi dans `/api/version` : un client relit les capacités
quand elle change, et n'active que les écrans des fonctions annoncées. Les serveurs fédérés
s'échangent ce même document (`POST /api/federation/hello`).

Une commande portant un champ que le serveur ne connaît pas n'est jamais appliquée en partie :
`422 {error, code:"unsupported", unsupported:[champs], breezone}`. L'émetteur sait ainsi qu'il faut
mettre ce serveur à jour.

## Langue des messages

Les textes écrits par le serveur pour les personnes (`error` des réponses, messages du journal,
erreurs de connexion et de synchronisation, notes) suivent l'en-tête `Accept-Language` de la requête
(`fr`, `en` ou `es` ; anglais par défaut). Sur le WebSocket, c'est `lang` dans le message
d'authentification. Le journal est enregistré dans les trois langues. Quelques messages lus par des
programmes restent en anglais : `invalid username or password` (le web et l'application affichent
leur propre texte), `share expired`, `share revoked` et `pairing pending approval` (lus par l'autre
serveur).

## Premier démarrage et sessions

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET | `/health` | `{"status":"ok","version":"…","api_version":1,"min_client_api":1,"min_app_version":"0.14.0"}` |
| GET | `/api/setup` | `{"needs_setup": bool}` — vrai tant qu'aucun compte n'existe |
| POST | `/api/setup` | `{username, password, device_name?}` → crée l'administrateur, renvoie un `TokenPair` |
| POST | `/api/auth/login` | `{username, password, device_name?}` → `TokenPair` (verrou 15 min après 5 échecs) |
| POST | `/api/auth/refresh` | `{refresh_token}` → nouveau `TokenPair` ; l'ancien refresh token reste valable 120 s |
| POST | `/api/auth/logout` | `{refresh_token}` → révoque l'appareil |
| GET 🔒 | `/api/me` | Utilisateur courant, avec `access` : installations visibles (`null` pour un administrateur), `rights` : ce qu'il peut modifier sur au moins une installation (pour les applications jusqu'à 0.7.0 ; chaque `Installation` porte ses propres `rights`), `language` : langue choisie dans le profil (`"fr"`, `"en"`, `"es"` ou `null` pour suivre le navigateur), `web_theme` : thème de l'interface web choisi dans le profil (`"classic"`, `"breezone"`, `"aurora"`, `"graphite"` ou `null` pour le thème d'origine), `news_seen` : dernière version dont l'utilisateur a vu les nouveautés (`null` : aucune à montrer) et `first_steps_hidden` : carte « Premiers pas » masquée |
| PUT 🔒 | `/api/me/language` | `{language: "fr"\|"en"\|"es"\|null}` — langue du profil, appliquée par l'interface web |
| PUT 🔒 | `/api/me/web-theme` | `{theme: "original"\|"classic"\|"breezone"\|"aurora"\|"graphite"\|null}` — thème de l'interface web (l'application mobile garde le sien sur le téléphone) |
| GET 🔒 | `/api/news` | Nouveautés (« Quoi de neuf ») des versions venues depuis `news_seen`, jusqu'à celle qui tourne, la plus récente d'abord, dans la langue de la requête : `{version, releases: [{version, items: [{icon, target, title, text}]}]}` ; `?all=true` : toutes jusqu'à la version qui tourne. `target` : écran à ouvrir (`"energy"`, `"routines"`, `"account"`, `"breezone"`… ou `null`) |
| PUT 🔒 | `/api/me/news-seen` | Les nouveautés jusqu'à la version qui tourne ont été vues |
| PUT 🔒 | `/api/me/first-steps` | `{hidden: bool}` — masque (ou remontre) la carte « Premiers pas » de l'utilisateur |
| PUT 🔒 | `/api/me/password` | `{current_password, new_password}` — déconnecte les autres appareils |
| GET 🔒 | `/api/sessions` | Appareils connectés (`current` = celui-ci) |
| DELETE 🔒 | `/api/sessions/{id}` | Déconnecte un appareil (immédiat, WebSocket compris) |

`TokenPair` : `{access_token, refresh_token, token_type, expires_in, refresh_expires_at, user}`.

### Jetons d'accès et serveur MCP

Un utilisateur crée des **jetons d'accès** pour ses outils (un assistant par MCP, un script) au lieu
de leur donner son mot de passe. Un jeton (`bzt_…`) s'envoie comme les autres :
`Authorization: Bearer bzt_…`. Il agit avec les droits de son utilisateur sur toute l'API, mais ne
crée pas d'autre jeton et ne change pas de mot de passe. Seule son empreinte est gardée : il ne
s'affiche qu'à sa création. Un changement ou une réinitialisation du mot de passe supprime les jetons
de l'utilisateur, comme ses sessions.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/tokens` | Jetons de l'utilisateur : `[{id, user_id, name, hint, created_at, last_used_at}]` (`hint` : le début du jeton) |
| POST 🔒 | `/api/tokens` | `{name}` (1 à 64 caractères) → 201 `{token, id, name, hint, …}` ; 20 jetons au plus (409) ; refusé à un jeton (403) |
| GET 👑 | `/api/tokens/certificate?url=https://…` | Certificat présenté à cette adresse : `{trusted, pin, certificate:{fingerprint, subject, names, issuer, not_before, not_after, self_signed}}` (`trusted` : il passe la vérification HTTPS habituelle ; `pin` : sa clé publique, au format `curl --pinnedpubkey`) ; 502 s'il ne peut être lu |
| DELETE 🔒 | `/api/tokens/{id}` | Révoque un de ses jetons (immédiat) |

`POST /mcp` est un serveur [MCP](https://modelcontextprotocol.io) (transport « Streamable HTTP »,
réponses JSON, sans flux SSE ni session ; versions 2025-06-18, 2025-03-26 et 2024-11-05), authentifié
par un jeton d'accès (sans jeton : `401` avec `WWW-Authenticate: Bearer`). Chaque outil est un appel de
cette API, fait avec les droits de l'utilisateur : état des installations et des appareils, pilotage
des zones et des appareils, routines, automatismes, programmations Airzone, minuteries, modules et
sources (administrateurs), bibliothèque musicale (`media_folder`) et scénarios de la page Ambiance
(`save_ambience_scenario`, qui décrit leur format). `api_reference` donne ce document section par section ; `api_request`
appelle une autre route, sauf l'authentification, les utilisateurs, les jetons, les sessions, les
comptes liés, le compte Airzone, la fédération, l'export de configuration et la mise à jour. Exemple
avec Claude Code :

```
claude mcp add --transport http breezone https://breezone.example.org/mcp --header "Authorization: Bearer bzt_…"
```

## Utilisateurs 👑

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET | `/api/users` | Liste, avec `access:[{installation_id, permission:"read"\|"control"\|"admin", rights:{zones, routines, schedules}}]` et `devices:[{scope:"all"\|"room"\|"type"\|"device", ref, permission:"read"\|"control"}]` |
| POST | `/api/users` | `{username, password, role: "admin"\|"user", access?, devices?}` (`rights` d'une entrée : tout autorisé par défaut ; rien n'est donné par défaut) |
| PUT | `/api/users/{id}` | `{role?, password?, access?, devices?}` — un nouveau mot de passe déconnecte l'utilisateur partout ; `access` remplace les installations données et leurs droits, `devices` les appareils des modules donnés |

Les **appareils des modules** (ceux d'aucune installation : Shelly, Hue, volets, VMC…) se donnent à
part, en lecture ou en pilotage : tous (`all`, `ref` vide), ceux d'une pièce (`room`, son id), d'un
type (`type` : `climate`, `charger`, `light`, `shutter`, `window`, `door`, `ventilation`,
`room-air`, `switch`, `solar`, `energy`, `remote`, `other`) ou un appareil (`device`, son id). Le
plus large l'emporte. Un appareil non donné n'apparaît pas dans `/api/devices` et répond 404 ; donné
en lecture, `can_control` est faux et le piloter répond 403. Leurs noms, pièces et rôles restent aux
administrateurs. L'énergie de la maison (`/api/energy/*`, `/api/surplus`) demande les types `energy`
ou `solar` (ou tous les appareils) ; sinon 403. Les comptes d'avant cette version gardent tous les
appareils en lecture seule.
| DELETE | `/api/users/{id}` | Impossible pour soi-même ou le dernier administrateur |

Un administrateur voit et pilote toutes les installations. Un utilisateur (`role: "user"`) ne voit
que celles de son `access` : les autres sont absentes de toutes les réponses et du WebSocket (404 si
on les demande), une installation en `read` est envoyée avec `controllable: false` et ses commandes
répondent 403. Les minuteries et routines ne peuvent viser que des installations pilotables par
l'utilisateur (la cible « toutes » est réservée aux administrateurs). Une installation ajoutée
ensuite (à la main, depuis le compte Airzone ou via un autre nœud) n'est donnée à personne.

Les droits se donnent par installation. `read` : consulter ; `control` : piloter, et modifier ce
que les `rights` de l'entrée autorisent (`{zones, routines, schedules}`, trois booléens, tous à
`true` par défaut) ; `admin` : tous les droits sur l'installation, y compris ses réglages (🛠 :
adresse, lien Airzone, suppression). Un administrateur du serveur a tous les droits partout.
`zones` : nom, groupe et ordre des zones (`…/meta`) ; `routines` :
créer, modifier et supprimer des routines (les lancer ne demande que le pilotage) ; `schedules` :
créer, modifier et supprimer des programmations Airzone (les activer ou désactiver ne demande que
le pilotage). Sans le droit, ces requêtes répondent 403. Chaque `Installation` renvoyée porte
`rights: {zones, routines, schedules, admin}`, ce que l'utilisateur qui la lit peut y modifier. Les
réglages du serveur (ajout d'installation, compte Airzone, recherche réseau, nœuds, partages,
utilisateurs : 👑) restent réservés aux administrateurs du serveur. Un changement d'accès ou de droits envoie un nouveau `snapshot` sur le WebSocket
de l'utilisateur ; les clients relisent alors `/api/me`.

## Installations et zones

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/status` | État complet : `[Installation]` |
| GET 🔒 | `/api/installations/{id}` | Une `Installation` |
| POST 🔒 | `/api/installations/{id}/refresh` | Interroge immédiatement le WebServer |
| GET 🔒 | `/api/installations` | Configuration (`host`, `port`, `mac`, `location`, `country`, `location_set`, `enabled`, `cloud_id`, `node_id`, `remote_id`, `record_demand`) |
| POST 👑 | `/api/installations` | `{name, host, port?=3000, enabled?=true, record_demand?=false, location?, country?}` : `location` la ville (« Annecy, Haute-Savoie »), `country` son code ISO à deux lettres ; une ville saisie n'est plus remplacée par celle du compte Airzone (vide : retour à celle du compte). La météo de la maison s'en sert |
| PUT 🛠 | `/api/installations/{id}` | Idem, `record_demand`, `location` et `country` inchangés s'ils sont absents (installation via un nœud : seuls `name` et `enabled` changent) |
| PUT 🛠 | `/api/installations/{id}/cloud` | `{cloud_id: string\|null}` : installation du compte Airzone à laquelle elle correspond (refusé si la MAC du WebServer prouve le contraire) → `Installation` |
| DELETE 🛠 | `/api/installations/{id}` | Supprime (historique et réglages Breezone compris) ; la dernière maison du serveur reste, seul son WebServer est retiré |
| POST 🛠 | `/api/installations/test` | `{host, port}` → `{ok, zones, webserver}` ou `{ok:false, error}` |
| POST 👑 | `/api/discovery/scan` | `{subnet?}` → `{subnet, found:[{host, port, mac, firmware, zones}]}` (seules les réponses portant la signature Airzone comptent) |
| GET 🔒 / PUT 👑 | `/api/discovery/settings` | Réseau local du serveur : `{subnet}` → `{subnet, effective, in_container}` |
| PATCH 🔒 | `/api/installations/{id}/zones/{system_id}/{zone_id}` | `ZoneCommand` → `Zone` mise à jour ; un champ inconnu → `422 unsupported` |
| PUT 🔒 | `/api/installations/{id}/zones/{system_id}/{zone_id}/meta` | `{display_name?, group?, position?}` |
| GET 🔒 | `/api/installations/{id}/zones/{system_id}/{zone_id}/history?hours=24` | `[{ts, room_temp, humidity, setpoint, is_on, mode, demand_secs, air_quality}]` (`hours` ≤ 2160) |
| GET 🔒 | `/api/installations/{id}/zones/{system_id}/{zone_id}/daily?days=14` | Confort jour par jour : `[DayStats]`, du plus ancien au plus récent (`days` ≤ 90) |
| GET 🔒 | `/api/installations/{id}/trends?hours=24&points=48` | Mini-courbes des cartes : `[{system_id, zone_id, points:[[ts, room_temp]]}]`, température moyenne par tranche (`hours` ≤ 168, `points` de 6 à 200) |
| POST 🔒 | `/api/control/batch` | `{actions:[Action]}` → `{results:[{ok, error}]}` |

`Installation` : `{id, name, location, host, port, enabled, access:"local"|"node", node?:{id, name, state},
controllable, rights:{zones, routines, schedules, admin}, record_demand, airzone, connection:{state:"online"|"offline"|"unknown", last_seen, last_error, latency_ms}, zones:[Zone]}`.
`access: "node"` : installation jointe via un autre serveur Breezone (`host` = son adresse) ;
`controllable: false` si ce serveur la partage en lecture seule.

`airzone` : Airzone est une intégration parmi d'autres. Le serveur a toujours une maison à lui
(« Maison », créée au démarrage s'il n'en a pas) ; `airzone: false` quand elle n'a pas de WebServer
(`host` vide, pas de zones) : ses appareils viennent des modules. Ajouter un WebServer
(`POST /api/installations`, import du compte Airzone) le rattache à cette maison tant qu'elle n'en a
pas ; un `host` vide dans `PUT` le retire.

`record_demand` : le temps que chaque zone passe en demande (chaud ou froid) est enregistré avec
l'historique, dans `demand_secs` (secondes en demande depuis le point précédent ; `null` quand il
n'est pas enregistré). Il se règle sur le serveur qui possède l'installation ; les serveurs à qui
elle est partagée suivent ce réglage.

`DayStats` : `{day:"AAAA-MM-JJ", min_temp, max_temp, avg_temp, avg_humidity, recorded_secs, on_secs,
comfort_secs, comfort, demand_secs, air_quality_secs}`, jours locaux du fuseau du serveur (`BREEZONE_TZ`). Chaque point
d'historique vaut jusqu'au suivant (au plus deux intervalles d'historique). `on_secs` : temps allumée
dans un mode qui régule la température (froid, chaud, appoint, auto) ; `comfort_secs` : la part de ce
temps à ±0,5° de la consigne ; `comfort` = `comfort_secs / on_secs` (0 à 1, `null` si la zone n'a pas
été allumée) ; `demand_secs` : `null` si la demande n'était pas enregistrée ; `air_quality_secs` :
`{good, regular, bad}` en secondes, `null` si la zone ne mesure pas la qualité de l'air.

Une installation ajoutée à la main (ou dont l'adresse change) est rattachée automatiquement à
l'installation du compte Airzone qui a le même WebServer (MAC), sans nouvelle connexion à Airzone.

`Zone` : `{installation_id, system_id, zone_id, name, airzone_name, group, position, on, room_temp, humidity,
setpoint, min_temp, max_temp, step, units, mode, modes, is_master, speed, speeds, sleep, double_setpoint,
cool_setpoint, heat_setpoint, demand, air_quality, battery_low, errors}`.

`air_quality` : `null` si le thermostat de la zone ne mesure pas la qualité de l'air (le WebServer
n'envoie alors pas les champs `aq_*`), sinon `{level:"good"|"regular"|"bad"|null, value, mode:"off"|"on"|"auto"|null,
threshold_low, threshold_high}`. `value` est la valeur lue (`aq_quality` : 1 bonne, 2 moyenne,
3 mauvaise, 0 pas de mesure, d'où `level: null`) ; `mode` est celui de la purification de l'air.
L'historique en garde la valeur dans `air_quality` (`null` : pas de capteur). L'endpoint `iaq` du
WebServer n'est jamais appelé : il bloque certains firmwares.

`ZoneCommand` (tous facultatifs) : `{on, setpoint, cool_setpoint, heat_setpoint, mode, speed, sleep}` avec
`mode` ∈ `stop | cooling | heating | fan | dry | aux_heating | auto` (appliqué au système via sa zone
maître) et `sleep` ∈ `0 | 30 | 60 | 90`.

`Action` : `ZoneCommand` + `{installation_id, system_id, zone_id}`.

## Pièces et appareils (ADR 0013)

Les zones Airzone sont aussi des **appareils** du trait `climate.zone@1`, enregistrés automatiquement
avec un identifiant stable. Les routes des zones restent celles qui les pilotent.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/traits` | Catalogue des traits : `[{trait, version, revision, since?, label{fr,en,es}, state:[champ], actions:[{name, label, params:[champ]}], forecast?, ui?}]`, champ = `{name, type (bool·integer·number·string·enum), unit?, values?, value_labels?, min?, max?, optional, label}` (`value_labels` : `{valeur: label}` pour chaque valeur d'un `enum`). Sert aussi de descripteur pour un trait inconnu du client | ; `revision` : ajouts facultatifs depuis la version majeure, `since` : révision d'apparition d'un champ ou d'une action, `ui` : `{kind, primary?, card:[widget], detail:[widget]}`, widget = `{widget, field?, action?, param?, params?, when?, forecast?}` (mots de `GET /api/ui`)
| GET 🔒 | `/api/ui` | Mots de la présentation des traits : `{kinds:[{id, icon, page?, label}], widgets:{nom: description}, blocks:{nom: description}, icons:[nom]}` (`contracts/ui.json`). Un client qui ne connaît pas un widget affiche le champ en `value` ; un genre inconnu va dans `other` ; un bloc inconnu laisse à sa place un message demandant une mise à jour. Les blocs `settings` du manifeste d'un module (`GET /api/modules`) se dessinent dans sa fiche de Réglages › Modules, avec les appareils de la source |
| GET 🔒 | `/api/ui/pages` | Pages ajoutées par les modules activés (`pages` de leur manifeste) : `[{module, id, label{fr,en,es}, icon, blocks:[{block, …paramètres}]}]`, seulement celles dont l'utilisateur voit un appareil du genre `when.kind` (sans `when`, pour un pilote : un appareil du module). Le web les montre à `/m/{module}/{id}`, l'app dans sa barre ; chacun les dessine avec ses propres composants (blocs de `GET /api/ui`) |
| GET 🔒 | `/api/services` | Catalogue des contrats de service : `[{service, version, revision, since?, label, queries:[{name, label, params:[champ], list?, result:[champ]}]}]` (`contracts/services/`) : ce que répond un module de service (couleur des jours Tempo, météo, relevés du compteur) |
| GET 🔒 | `/api/devices` | Appareils visibles par l'utilisateur : `[{id, kind, traits, source, source_id, installation_id, reference, name, room_id, role, measures:{device_id, room_id}, position, available, state, can_control}]` (`state` : valeurs décrites par le catalogue ; `available` faux si la source ne fournit plus l'appareil ; `can_control` : l'utilisateur peut le piloter — une zone selon ses droits sur l'installation, un appareil de module s'il est administrateur) |
| PUT 🔒 | `/api/devices/{id}` | `{name?, room_id?, position?, role?, measures_device_id?, measures_room_id?, energy_label?, usage?, keep_on?, auto_off?, favorite?, apart?}` : seuls les champs donnés changent (`null` efface). Pour une ouverture (`cover.position@1`, sinon `400`) : `apart` la tient hors des boutons « Ouvrir tous les… » et des groupes des automatismes, des minuteries et de l'agenda (une routine ou un automatisme qui la nomme la pilote toujours) ; `null` revient au défaut, vrai pour les portails et les portes de garage (sortes `gate` et `garage`), rendu dans `apart` de la vue. Pour une prise ou un relais (`switch.relay@1`, sinon `400`) : `usage` ce qui est branché (`light`, `heater`, `fan`, `appliance`, `media`, `pump`, `fridge`, `other` ; `light` la montre aussi parmi les lumières, sans changer son type), `keep_on` ne pas l'éteindre (les scènes, les minuteries de groupe et les automatismes la laissent allumée ; une commande manuelle passe), `auto_off` arrêt de sécurité en minutes (1 à 1440 : Breezone l'éteint quand elle est restée allumée aussi longtemps, compté depuis qu'il l'a vue allumée), `favorite` (bloc `favorites`). Les quatre sont rendus tels quels dans la vue de l'appareil. `energy_label` : nom d'une consommation sur la page Énergie, à la place de celui de ce qu'elle mesure (vide : comme avant), rendu dans `measures.label` ; `measures_device_id` désigne l'appareil mesuré par une consommation, ou l'onduleur mesuré par une production ; Nom personnalisé (vide = celui de la source), pièce, et pour une mesure d'énergie son **rôle** : `grid` (réseau, toute la maison), `solar`, `battery` ou `consumption` (consommation d'un appareil ou d'une pièce ; sans cible : autres usages). Même droit que pour renommer les zones de l'installation ; administrateurs pour les appareils des sources |
| GET 🔒 | `/api/rooms` | `[{id, name, position, created_at, icon}]` (`icon` : nom Lucide choisi, `null` : deviné d'après le nom par les clients) |
| POST 👑 | `/api/rooms` | `{name, position?, icon?}` → 201 |
| PUT 👑 · DELETE 👑 | `/api/rooms/{id}` | Renommer, réordonner, changer l'icône (`icon` absent : inchangée ; vide : devinée), supprimer (ses appareils restent, sans pièce) |

| POST 🔒 | `/api/devices/{id}/actions` | `{trait, action, params}` : action d'un trait de l'appareil, quelle que soit sa source (`climate.zone` / `set` pour une zone Airzone, avec les droits de l'installation ; `switch.relay` / `set` pour un relais Shelly, réservé aux administrateurs pour l'instant). Paramètre inconnu → `422 unsupported` ; manquant ou mal typé → `400` → appareil à jour |
| GET 🔒 | `/api/devices/{id}/history?hours=24&points=96` ou `?from=&until=&bucket=` | `{bucket, series:{field:[[ts, value]]}}` : chaque nombre de l'état d'un appareil d'une source (puissance, énergie, relais en 0/1…), moyenne par intervalle (dernière valeur pour un compteur `energy_in` / `energy_out`). Avec `from` et `until` (horodatages), sur cette période, par exemple un jour local, et `bucket` secondes par point. Un point est enregistré toutes les 5 min (`BREEZONE_HISTORY_INTERVAL_SECS`) : moyenne des lectures depuis le point précédent |
| GET 🔒 | `/api/devices/{id}/picture` | Image du dernier événement d'une caméra (`camera@1`), déchiffrée : `image/jpeg` ou `image/png` ; `409` sans image (ou chiffrée sans code de vérification) |
| POST 🔒 | `/api/devices/{id}/live` | Ouvre (ou rejoint) le direct d'une caméra (`camera@1`, `live: true`), avec les droits de l'appareil : l'URL de flux de sa source (caméra générique), sinon celle que son module donne à ce moment (`live_stream` : Netatmo, EZVIZ, UniFi Protect) ; attend ses premières secondes (15 s au plus) : `{url: "/live/{token}/index.m3u8", codec, width, height}` (`codec` en RFC 6381 ; `width` et `height` à 0 quand une caméra relayée ne les dit pas). `409` sans flux, `502` avec `code` : `unreachable` (aussi quand le module dit que la caméra ne peut pas filmer maintenant), `refused`, `no_video`, `codec` |
| GET | `/live/{token}/{index.m3u8 \| init.mp4 \| N.m4s \| rN.ext}` | Le direct en HLS (segments MP4 fragmentés, sans transcodage), lu par son jeton sans session. Un seul flux RTSP par caméra, partagé par les spectateurs, fermé une minute après la dernière requête ; le jeton ne vaut que tant que le flux est ouvert (`404` ensuite). Une caméra qui donne une liste de lecture HLS (Netatmo) est relayée : sa meilleure variante, ses segments sous des noms du serveur (`rN.ts`), l'adresse de la caméra jamais donnée au navigateur ; seuls les fichiers de la même origine que la liste sont lus (`502` si la caméra ne répond plus) |
| GET 🔒 | `/api/devices/{id}/forecast` | Courbes prévues par l'appareil (le `forecast` de ses traits, ex. `solar.forecast@1` → `power` en W) : `{series: {power: [[ts, valeur]…]}}`, aujourd'hui et demain ; `409` si l'appareil ne prévoit rien |

### Énergie

Calculée à partir des mesures d'énergie qui ont un rôle (`PUT /api/devices/{id}`), et de leur
historique. Toute valeur est `null` quand la maison n'a pas de mesure de ce rôle.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/energy/live` | `{roles:{grid, solar, battery, consumption}, linky?: "grid" | "grid_backup", grid, solar, battery, home, consumers:[{name, device_id, room_id, power, measured_at?}], other}` : puissances (W) à la dernière lecture ; `measured_at`, la fin de la mesure d'un consommateur que son appareil date de plus de 5 min (un compteur du cloud qui dit sa dernière demi-heure en retard) : il n'est alors pas retiré de `other` |
| GET 🔒 | `/api/energy/period?days=N&end=YYYY-MM-DD&bucket=S` | La puissance de la maison sur N jours (fin incluse, aujourd'hui par défaut), depuis les résumés horaires : pas de 2 h jusqu'à 7 jours, 6 h jusqu'à 31 jours, une semaine au-delà (avec `peak`, la pointe horaire de la semaine), ou `bucket` secondes (en heures entières). `{from, until, bucket, points:[{ts, grid, solar, battery, home, peak?, linky?, filled?}], lines}` : `filled`, la valeur réseau vient de Linky (pas de mesure réseau) ; `linky`, la puissance moyenne relevée par Linky ; `lines`, la consommation ligne par ligne (voir `/day`) |
| PUT 🔒 admin | `/api/energy/linky/role` | `{role: "grid" \| "grid_backup" \| "none"}` : ce que Linky représente sur la page Énergie. « grid » fait passer les mesures « Réseau (général) » en relève ; une mesure mise en « grid » fait passer Linky en relève |
| GET 🔒 | `/api/energy/day?date=YYYY-MM-DD` | `{date, bucket, points:[{ts, grid, solar, battery, home}], totals, lines:{consumers:[{name, device_id, room_id, power:[…]}], other:[…]}}` : puissance moyenne par quart d'heure d'un jour local (aujourd'hui par défaut), et son énergie (`totals`, comme un élément de `/days`). `lines` donne, point par point, la puissance de chaque mesure de consommation (la plus utilisée d'abord) et `other`, le reste de la maison (avec un compteur réseau) ; `null` sans relevé, vide un jour venu de Linky |
| GET 🔒 | `/api/energy/days?days=30` | `[{day, imported, exported, production, charged, discharged, consumption, self_consumed, consumers:[{name, device_id, room_id, energy}], other, devices:[{device_id, energy_in, energy_out}]}]` : énergie (kWh) par jour local, du plus ancien à aujourd'hui (1 jour à 5 ans) ; un jour dont le détail est effacé vient de ce qui a été gardé |
| GET 🔒 | `/api/energy/range` | `{first_day}` : premier jour local avec une mesure d'énergie (les périodes proposées s'arrêtent là) |

Conventions :
- `grid` est positif quand la maison tire du réseau. `energy_in` correspond à l'énergie importée, `energy_out` à l'énergie injectée.
- Pour `solar` et `consumption`, seule la valeur absolue compte, car le signe dépend du sens de la pince.
- `battery` est positif en charge.
- La maison consomme : réseau + production + décharge − charge. Sans compteur général, c'est la somme des mesures de consommation.
- `other` est la consommation de la maison qu'aucune mesure de consommation ne couvre.
- Un onduleur solaire (`solar.inverter@1`) est une production sans qu'on le dise. Une mesure de production peut désigner l'onduleur qu'elle mesure (`measures_device_id`, une pince sur sa ligne) : les deux ne comptent qu'une fois, par la mesure. Une mesure liée à un onduleur compte comme une production, quel que soit son rôle. Une mesure de production qui ne dit pas ce qu'elle mesure peut mesurer les onduleurs : ils sont alors laissés de côté, sauf s'ils ont reçu eux-mêmes le rôle `solar` (une autre installation).
- L'énergie vient des compteurs des appareils quand ils en ont, sinon de la puissance moyenne.
- Un trou de plus de deux intervalles (appareil non lu) ne compte pas.

### Prix de l'électricité

Chaque installation (un lieu : la maison, un bureau…) a son contrat d'électricité et ses prix ; il faut
pouvoir la voir pour les lire, l'administrer pour les changer. Ses tarifs sont datés : chacun s'applique à partir d'un jour local (`valid_from`), et changer les prix en
ajoute un, si bien que le passé garde les siens. Les prix sont ceux de la facture, taxes comprises,
par kWh.

Un tarif contient l'abonnement (par mois), le prix de rachat facultatif (`export_price`), des
**profils de jour** et un **calendrier** :
- un profil est découpé en **plages** (`slots`). La première commence à `00:00`, et chacune dure
  jusqu'à la suivante ;
- le calendrier donne le profil de chaque jour de la semaine (`weekdays`, lundi d'abord) ;
- il peut aussi donner un profil par couleur annoncée (`colors`: `blue`, `white`, `red`, pour Tempo),
  qui l'emporte sur le jour de la semaine ;
- `day_start` (Tempo : `06:00`) fait commencer le jour du tarif plus tard que minuit. La nuit garde
  alors le profil de la veille.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/installations/{id}/electricity` | `TariffView` : `{contract, versions:[{valid_from, tariff}], can_edit}` (`contract` vaut `null` tant qu'il n'est pas réglé) |
| PUT 🛠 | `/api/installations/{id}/electricity/contract` | `{country?, supplier?, offer?="custom", power_kva?, currency?="EUR", offpeak?:[{from, to}]}` → `TariffView`. `offer` `base`, `hc` ou `tempo` : les tarifs sont remplacés par ceux de la CRE pour `power_kva` (502 si elle est injoignable ou n'a pas de prix pour cette puissance) ; `offpeak` (heures creuses, à l'heure ou à la demi-heure ; 22:00 → 06:00 par défaut) découpe les prix de l'offre `hc` |
| PUT 🛠 | `/api/installations/{id}/electricity/prices/{YYYY-MM-DD}` | `Tariff` : `{subscription, export_price?, profiles:[{id, name, color?, slots:[{start, name, price}]}], calendar:{day_start?="00:00", weekdays:[7 profils], colors?:{blue?, white?, red?}}}`, le tarif à partir de ce jour (créé ou remplacé) → `TariffView` |
| DELETE 🛠 | `/api/installations/{id}/electricity/prices/{YYYY-MM-DD}` | → `TariffView` ; 404 s'il n'y en a pas |
| GET 🔒 | `/api/installations/{id}/electricity/price?hours=24` | `PriceView` : `{currency, now:{price, slot, profile, profile_name, color, day}, periods:[{start, end, price, slot, profile, profile_name, color}], tempo}`, le prix maintenant et les plages des heures qui viennent (1 h à 7 jours). Avec `today=true`, les plages couvrent toute la journée locale, de minuit à minuit, heures passées comprises (`hours` est alors ignoré). `now` vaut `null` sans tarif. Pour une installation qu'un autre serveur partage, le contrat, les tarifs et le prix sont demandés à ce serveur (partie `accounts` ; ni contrat ni prix sinon) et ne se modifient pas ici (`409`). `tempo` (`null` si aucun tarif ne suit les couleurs) : `{today, tomorrow, red_left, white_left}`, couleurs du jour et du lendemain et jours rouges et blancs restants de la saison (du 1er septembre au 31 août) |

Les offres réglementées d'EDF (`base`, `hc`, `tempo`) prennent les prix publiés en open data par la
CRE (historique du Tarif Bleu résidentiel : `Option_Base.csv`, `Option_HPHC.csv`,
`Option_Tempo.csv`) : un tarif par date de la CRE, aux prix TTC de la puissance souscrite,
l'abonnement annuel divisé par 12, le prix de rachat gardé. Ils sont relus chaque semaine et à chaque
enregistrement du contrat. `BREEZONE_CRE_URL` change l'adresse ; sans accès à internet, ces offres
sont refusées. Une offre `custom` garde les prix saisis.

Les couleurs Tempo viennent du relais public api-couleur-tempo.fr (données de RTE, sans compte). Elles
sont lues toutes les 30 minutes tant qu'un tarif suit les couleurs, avec la saison entière la
première fois. `BREEZONE_TEMPO_URL` change l'adresse ; sans accès à internet (`BREEZONE_WEATHER=0`,
build de développement), rien n'est demandé.

Chaque jour de `/api/energy/day` (`totals`) et de `/api/energy/days` a un `cost`, aux prix de
l'installation `installation_id` (paramètre facultatif ; par défaut la première installation de ce
serveur) (`null` si aucun
tarif ne le couvre) : `{energy, subscription, saved, earned}`. `energy` est l'énergie tirée du réseau,
chaque quart d'heure à son prix ; `subscription` est la part du jour de l'abonnement du mois ;
`saved` est ce qu'aurait coûté au réseau la production utilisée sur place ; `earned` est la revente au
prix de rachat. Sans compteur réseau, l'énergie achetée est la consommation moins la production.

Un tarif est refusé s'il a :
- aucun profil, ou plus de 10 ;
- des plages hors de l'ordre de la journée, ou une première plage qui ne commence pas à `00:00` ;
- un prix hors de 0 à 10 par kWh ;
- un jour du calendrier qui renvoie vers un profil inconnu.

### Historique long

Le détail (toutes les 5 min) est gardé quelques semaines ; chaque heure, le serveur le résume par
heure (gardé environ un an) et par jour local (gardé pour toujours). Une courbe lit le résumé qui
convient à sa période : jusqu'à 5 ans pour `/api/devices/{id}/history` (réponse avec `oldest`, le
plus ancien point) et pour l'historique d'une zone (un point par jour au-delà d'un mois). Les
réglages et valeurs fixes du matériel (`"history": false` dans le catalogue des traits) n'ont pas
d'historique.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/installations/{id}/zones/{system_id}/{zone_id}/history/range` | `{oldest}` : plus ancien point de la zone |

### Météo et soleil

Chaque installation a sa météo. Sa ville est convertie **une fois**, quand elle est réglée (à la
main, depuis le compte Airzone ou par un autre nœud), en coordonnées par le géocodage d'Open-Meteo ;
coordonnées, département et pays sont gardés sur l'installation (jamais envoyés aux clients). La
météo de chaque lieu est relevée toutes les 30 min (un seul relevé pour des installations voisines),
avec la vigilance de son département (MeteoAlarm). Le lever et le coucher du soleil sont calculés
par le serveur. Sans `installation_id` : la maison, c'est-à-dire la première installation de ce
serveur qui a une ville.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/weather?installation_id=` | `{weather:{place, temperature, apparent, humidity, code, precipitation, wind, today_min, today_max, tomorrow_min, tomorrow_max, tomorrow_code, hours:[{ts, temperature, code, precipitation_probability}], read_at, vigilance:{level, events, area} \| null, credit, credit_url} \| null, sun:{sunrise, sunset} \| null}` (`code` : code météo OMM ; `vigilance.level` : 0 vert … 3 rouge ; `credit` et `credit_url` : la source qui a donné les prévisions, à citer). `online` : faux quand ce serveur ne lit pas la météo (`BREEZONE_WEATHER`, coupée par défaut dans un build de développement) |
| GET 🔒 | `/api/weather/history?hours=24&installation_id=` | `[[ts, °C]]` : température extérieure de l'installation (un point par 30 min, par jour au-delà d'un mois) |
| PUT 👑 | `/api/weather/place` | `{place}` : la ville de la première installation de ce serveur (préférer la ville de chaque installation, `PUT /api/installations/{id}`) |

### Sources d'appareils 👑

`GET /api/sources/{id}/diagnostic` 👑 : ce que le matériel dit de lui-même, brut (base d'un accessoire HomeKit…), avec ce que Breezone en lit ; sans secret.

**Programmations du matériel** 👑 (modules dont le manifeste liste `schedules` dans `optional_calls`) : le
matériel les garde et les exécute lui-même ; Breezone les montre et les modifie.

| Méthode | Chemin | Description |
|---|---|---|
| GET 👑 | `/api/sources/{id}/schedules` | `[{id, name, enabled, days, time, references, trait, action, params, end:{time, params} \| null, editable, note}]` (`days` : jours ISO, 1 lundi … 7 dimanche ; `time` : `HH:MM` ; `editable` faux : seule l'application du fabricant peut la changer, `note` dit pourquoi) |
| POST 👑 | `/api/sources/{id}/schedules` | `{name, enabled?, days, time, references, trait, action, params, end?}` → la liste. Les appareils doivent être de la source et avoir le trait ; l'action et ses paramètres (et ceux de la fin) sont vérifiés contre le catalogue (400, 422 inconnue) |
| PUT 👑 | `/api/sources/{id}/schedules/{schedule_id}` | même corps → la liste ; 409 si elle n'est pas modifiable ici |
| DELETE 👑 | `/api/sources/{id}/schedules/{schedule_id}` | → la liste |

Une **source** est un matériel lu par un **pilote** (ADR 0013) : par exemple un Shelly à
192.168.1.40. Ses appareils apparaissent dans `/api/devices`.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 👑 | `/api/drivers` | Pilotes disponibles, tirés des manifestes des modules : `[{id, label, provides, models, config:[{name, type, optional, label}]}]` ; `type` : `string`, `integer`, `number`, `bool` ou `password` |
| GET 👑 | `/api/modules` | Modules de ce serveur : `[{id, version, origin (builtin : livré avec Breezone · library · file · dev), enabled, state, last_error, sources, loaded, manifest}]` ; `loaded` : il tourne (une source active, ou son compte ou service connecté et activé) ; `manifest` : voir `server/contracts/module.schema.json` |
| GET 👑 | `/api/modules/library?refresh=&repository=` | Bibliothèque de toutes les sources activées (ou d'une seule avec `repository`), triée pour ce serveur : `{modules:[{id, repository:{id, name, official}, manifest (de sa version la plus récente), installed, fits (la plus récente qui fonctionne ici), reasons:[{kind (api·breezone·trait·service·account), …}]}], unreadable:[{repository, error}]}`. L'index de chaque source (`index.json` + `.sig`) est vérifié avec la clé de cette source et relu une fois par jour ; un index plus ancien que le dernier vu, ou mal signé, met la source dans `unreadable` |
| GET 👑 | `/api/modules/repositories` | Sources de modules : `[{id, name, url (null : la bibliothèque de Breezone), official, enabled, modules (installés depuis elle)}]` |
| POST 👑 | `/api/modules/repositories` | `{name, url, public_key}` : ajoute une source (adresse du dossier de son `index.json`, en HTTPS ou en HTTP sur le réseau local ; clé publique Ed25519 en base64). Son index doit se lire et être signé par cette clé, sinon 422 → 201 la liste |
| PATCH 👑 | `/api/modules/repositories/{id}` | `{enabled}` : active ou coupe une source (ses modules restent, sans mises à jour) |
| DELETE 👑 | `/api/modules/repositories/{id}` | Retire une source dont aucun module n'est installé (409 sinon) ; la bibliothèque de Breezone reste (400) |
| POST 👑 | `/api/modules` | `{id, repository?, version?}` : installe ou met à jour un module (depuis la source d'où il a été installé, sinon `repository`, sinon la bibliothèque de Breezone, sinon la première source qui l'a ; la version la plus récente qui fonctionne ici si `version` manque). Ses sources repartent sur la nouvelle version ; si aucune ne lit son matériel, retour automatique à la version précédente (écartée ensuite) → 201 le module ; signature fausse → 403 ; incompatible → 422 (`detail.reasons`) ; module de Breezone visé par une autre source, module venu d'une autre source, version déjà en échec → 409 |
| POST 👑 | `/api/modules/upload` | `{package (base64 du .bzm), signature (contenu du .bzm.sig)}` : accepté s'il est signé par la clé d'une des sources activées (même contrôle, aucune exception pour un fichier) → 201 |
| POST 👑 | `/api/modules/{id}/rollback` | Revient à la version installée avant |
| DELETE 👑 | `/api/modules/{id}` | Retire un module qu'aucune source ni compte n'utilise (sinon 409) ; un module livré avec Breezone → 400 (il pilote le matériel et revient à chaque démarrage) |
| GET 👑 | `/api/modules/next?version=` | Avant une mise à jour : pour chaque module installé, s'il fonctionne avec cette version (son `host.json`, publié avec la release) et, sinon, la version de la bibliothèque qui le remplacera au redémarrage : `[{id, version, fits, reasons, replacement}]` |
| GET 👑 | `/api/modules/{id}/log` | Journal du module, les 200 dernières lignes : `[{at, level (debug·info·warn·error), message}]` — ce qu'il dit, ses arrêts (panique, délai, mémoire), les adresses que ses permissions refusent, une mise à jour annulée |
| GET 👑 | `/api/sources` | `[{id, driver, name, config, enabled, created_at, status:{state, last_seen, last_error, model, firmware}, devices}]` (`state` : `online`, `offline`, `error`, `disabled`, `unknown`) |
| POST 👑 | `/api/sources` | `{driver, name, config, enabled?}` : configuration vérifiée, source lue aussitôt → 201 |
| PUT 👑 · DELETE 👑 | `/api/sources/{id}` | Modifier (le pilote ne change pas) ; supprimer, avec ses appareils |

Les champs `password` d'un pilote (mot de passe d'une caméra Reolink, compte TP-Link, clé d'API
ESPHome, clé Forecast.Solar…) sont retirés de `config` et gardés chiffrés dans le secret de la source :
jamais renvoyés ; absents ou vides à la modification, ils restent tels quels. Pour Forecast.Solar, sans
`latitude`/`longitude`, celles de la ville de l'installation sont prises.

| POST 👑 | `/api/sources/{id}/refresh` | Relire maintenant |
| POST 👑 | `/api/sources/{id}/locate` | Chercher son matériel sur le réseau par son identité (`device_id`) et le suivre s'il a changé d'adresse (« Rechercher ») → la source et `moved` |
| POST 👑 | `/api/modules/{id}/pairing` | `{step, input, name?}` : une étape de l'appairage d'un module dont le manifeste dit `pairing` `button` ou `code` → `204` tant qu'il continue, `201` et la source ajoutée une fois fini. `button` (pont Philips Hue) : étape `link` `{host}`, bouton non pressé → 409 (`code` : `button`). `code` (accessoire HomeKit, `host` « ip:port ») : `start` `{host, flags?}` (un accessoire à écran montre son code), puis `finish` `{host, code, flags?}` (code à 8 chiffres, ou celui que dit `pairing_code` du manifeste : longueur, chiffres ou hexadécimal, texte d'aide ; un téléviseur Android TV affiche 6 caractères hexadécimaux ; incorrect, trop d'essais, déjà appairé ailleurs → 422 avec l'explication), ou `cancel` `{host}`. Module sans étapes → 400, inconnu → 404 |

| POST 👑 | `/api/discovery/products` | `{subnet?}` → `{subnet, duration_ms, products:[{brand, driver, model, host, port, mac, device_id, firmware, note, supported, added}]}` : tous les produits pris en charge du réseau (WebServers Airzone, Shelly…), identifiés jusqu'au modèle, et s'ils sont déjà ajoutés ; un produit dont le module n'est pas installé mais publié dans une source de modules (trouvé par les indices `discovery.http` de son manifeste, sans exécuter le module) porte `install:{repository, repository_name, official, version}` : l'installer (`POST /api/modules`) puis relancer la recherche |

Chaque source retient l'identité de son matériel (`device_id` : id du Shelly, `ID` de la Trydan,
numéro de série de la clé Hoymiles), apprise au premier relevé si elle a été ajoutée par son adresse.
Une source injoignable depuis plus de 3 minutes est cherchée sur le réseau par cette identité (au plus
une fois toutes les 15 minutes) : retrouvée ailleurs, son adresse est mise à jour et le changement est
noté dans le journal d'activité. Le mDNS n'est pas utilisé : sur les réseaux testés, ni le Shelly, ni
la Trydan, ni la clé Hoymiles n'y répondent.

Le scanner interroge chaque adresse pour toutes les marques à la fois (128 adresses en parallèle,
environ 3 s pour un /24) : port 3000 pour Airzone, `GET /shelly` sur le port 80 pour Shelly, `GET /RealTimeData` sur le port 80 pour la Trydan, `AppInfoData` sur le port 10081 pour une clé Hoymiles.

Pilote `shelly` (Plus, Pro, Gen3, Gen4 par l'API RPC locale ; première génération par son API HTTP) : `config: {host, device_id?, pilot_wire?}`. Avec
`device_id` (fourni par le scanner), un autre appareil qui répondrait à cette adresse est refusé. Avec
`pilot_wire` (2e génération et suivantes), les relais câblés avec des diodes sur le fil pilote de radiateurs
deviennent des radiateurs `climate.heater@1` (référence `pilot_wire:N`) : les relais 1 et 2 forment le
premier, 3 et 4 le suivant ; le premier relais d'une paire laisse passer l'alternance négative (`frost`),
le second la positive (`off`), les deux le signal entier (`eco`), aucun `comfort`. Un relais seul donne
`comfort` et `frost`. Au changement, le relais qui s'ouvre passe en premier.
Les modèles sont reconnus par leur application (`Shelly Pro 3EM`, en triphasé ou en monophasé à
3 voies, `Shelly Plus Plug S`…). La 1re génération est reconnue par le `type` de `/shelly` : `relay:N`
(`/relay/N`, avec la puissance et l'énergie de `meters[N]`), `roller:N` (Shelly 2 / 2.5 en mode volet,
`cover.position`), `emeter:N` (EM) ou `emeters` (3EM, trois phases), `light:N`, `color:0` et `white:N`
(Dimmer, Duo, Vintage, Bulb, RGBW2, `light`) ; ses modèles sur pile (H&T, Door/Window, Flood…) ne
parlent que CoIoT (UDP) et ne sont pas encore pris en charge, pas plus qu'un appareil protégé par mot de passe. Composants lus (2e génération et suivantes) :
`em:N` (Pro 3EM, `energy.power` + `energy.meter`), `em1:N` (Pro EM), `switch:N` (`switch.relay`,
avec puissance et énergie s'ils sont mesurés), `pm1:N`. Lecture toutes les 5 s.

Pilote `hue` (pont Philips Hue, API locale version 1 en HTTP) : `config: {host, device_id}` (le
`bridgeid`) ; la clé d'accès, donnée par le pont après l'appui sur son bouton, est le secret de la
source, chiffré, jamais renvoyé. Chaque lampe devient un appareil `light@1` : `on`, `brightness`
(1 à 100 %), `color_temp` (kelvins, avec `color_temp_min` et `color_temp_max`), `color` (« #rrggbb »),
`mode` (`white`, `color`), `reachable` ; seulement ce que la lampe gère. Action `set {on?, brightness?,
color_temp?, color?}` : régler l'intensité, le blanc ou la couleur allume la lampe. Lecture toutes les
5 s. Les lampes, pièces et scènes restent gérées par l'application Hue.

Pilote `webos` (téléviseurs LG sous webOS, API « second écran » en WebSocket : `wss://tv:3001`, ou
`ws://tv:3000` sur les plus anciens) : `config: {host, device_id?}` ; ajouté par `pairing: button`
(étape `link`) : le téléviseur demande sur son écran s'il accepte Breezone, puis donne une clé, secret
de la source, chiffré, jamais renvoyée. Un appareil `tv` (`media.tv@1`) : `on`, `volume`, `muted`,
`input`, `inputs`, `app`, `apps`, `channel` (sur la télévision en direct). Actions `set {on?, volume?,
muted?}` (allumage : par le réseau si seul l'écran est éteint, sinon par Wake-on-LAN, à l'adresse MAC
lue quand il était allumé ; réglage « Allumer via le Wi-Fi » du téléviseur), `select_input {input}`, `launch_app {app}`, `key {key}` (touches
par le socket de pointeur du téléviseur, à sa seule adresse). Éteint, le téléviseur ne répond plus : il
est lu `on: false`. Lecture toutes les 5 s ; listes des entrées et applications gardées dix minutes.

Pilote `samsungtv` (téléviseurs Samsung sous Tizen, 2016 et après) : `config: {host, device_id?}`
(l'adresse MAC Wi-Fi) ; ajouté par `pairing: button` (étape `link`) : le téléviseur demande sur son
écran s'il autorise Breezone, puis donne un jeton, secret de la source, chiffré, jamais renvoyé (le
réglage « Notification d'accès » du téléviseur doit être sur « Première fois seulement »). Un appareil
`tv` (`media.tv@1`) : `on`, `volume`, `muted` (UPnP `RenderingControl`, port 9197 : il ne répond plus
en veille, ce qui donne `on`), `app` (application en cours, par l'API REST du port 8001), `apps`,
`inputs` (TV, HDMI 1 à 4 ; l'entrée affichée n'est pas connue). Actions `set {on?, volume?, muted?}`
(extinction par la touche Power ; allumage par Wake-on-LAN à l'adresse MAC, réglage « Allumer avec
le mobile » du téléviseur), `select_input {input}`, `launch_app {app}`, `key {key}` (WebSocket `wss://tv:8002`).
Lecture toutes les 5 s ; liste des applications gardée dix minutes.

Pilote `androidtv` (téléviseurs et boîtiers sous Android TV ou Google TV : le service de
télécommande de l'application Google TV, ports 6466 et 6467) : `config: {host, device_id?}` ; ajouté
par `pairing: code` (`pairing_code` : 6 caractères hexadécimaux) : l'étape `start` fait afficher un
code au téléviseur, `finish {code}` l'appaire. Breezone se présente avec un certificat qui lui est
propre (RSA 2048), secret de la source, chiffré, jamais renvoyé. Un appareil `tv` (`media.tv@1`) :
`on`, `volume`, `muted`, `app` (l'application à l'écran, nommée quand elle est connue), `apps` (les
plus courantes : le téléviseur ne donne pas sa liste), `model`. Actions `set {on?, volume?, muted?}`
(marche et arrêt par la touche Power ; volume par pas, le protocole n'a pas de volume absolu),
`launch_app {app}` (par un lien), `key {key}`. En veille profonde le téléviseur ne répond plus : il
est lu `on: false`, et ne se rallume depuis Breezone que si son service réseau reste actif en veille.
Lecture toutes les 5 s.

Pilote `wled` (contrôleurs de LED WLED 0.13 et après, API JSON locale sans mot de passe) :
`config: {host, device_id?}` (l'adresse MAC). Appareils : `light` (`light@1`, tout le ruban : `on` et
`brightness` généraux, `color`, `color_temp`, `mode` du segment principal, selon ce que le ruban sait
faire : RGB, blanc, température de blanc), `seg:N` (une lumière par segment, s'il y en a plusieurs),
`effect`, `palette` et `preset` (`generic.select@1` : `value`, `options`). Actions `set` de `light`
(`transition_ms` devient la transition de WLED ; une couleur ou un blanc choisi allume) et `set {value}`
des choix. Lecture toutes les 5 s ; préréglages relus toutes les dix minutes.

Pilote `broadlink` (prises SP, multiprises MP1, capteurs A1, télécommandes RM mini 3, RM pro et
RM4 ; UDP port 80 chiffré en AES-128, sans compte) : `config: {host, device_id?, codes?}`
(`device_id` : l'adresse MAC ; `codes` : JSON `{appareil: {commande: code ou [codes]}}`, éventuellement
sous `data`, codes en base64, fusionnés une fois dans les appareils à chaque nouveau texte). Trouvé par
la recherche réseau, qui envoie son hello UDP. Appareils : `plug` (`switch.relay@1`, avec
`energy.power@1` pour les SP2, SP3S et SP4 qui la mesurent), `outlet:1` à `outlet:4` (MP1), `sensor`
(`environment.sensor@1` : `temperature`, `humidity` ; A1, RM pro, RM4 avec son câble). Sur une RM :
`learner` (`remote.learner@1` : `remotes`, `learning` ; actions `learn {remote, button, radio?,
toggle?}`, `check`, `test`, `save`, `cancel` ; la radio sur les RM pro et RM4 pro seulement, la
fréquence d'abord) et un `remote:<id>` par appareil piloté (`remote.codes@1` : `buttons` ; actions
`press {button}`, `rename {button, to}`, `delete {button}` ; un bouton à plusieurs codes envoie le
suivant à chaque appui ; l'appareil disparaît avec son dernier bouton). Codes gardés dans le stockage
de la source. Les écrans d'apprentissage sont les blocs `settings` du manifeste (`flow`, `items`).
Un appareil verrouillé dans l'application Broadlink refuse la session. Lecture toutes les 10 s.

**Roborock** (`roborock`, compte et pilote) : les aspirateurs de l'appli Roborock, en local. Le
compte donne la clé locale de chaque robot ; les robots s'annoncent sur le port UDP 58866 et sont
joints sur le port TCP 58867 (protocoles `1.0` et `L01`). Un appareil par robot, référence son
`duid` (`vacuum@1` : `status` (`cleaning`, `returning`, `docked`, `paused`, `idle`, `error`),
`battery`, `fan_speed`, `fan_speeds`, `error`, `error_code`, `area` (m²), `duration` (min) ; actions
`start`, `pause`, `stop`, `dock`, `locate`, `set {fan_speed}`). Lecture toutes les 15 s.

**Heatzy** (`heatzy`, compte et pilote) : les boîtiers fil pilote (Pilote, Pilote Pro) et radiateurs
(Glow, Onyx, Shine, Bloom) de l'appli Heatzy, par le cloud Gizwits (`euapi.gizwits.com`) : Heatzy n'a
pas d'interface locale. Compte `{email, password}` ; le jeton (une semaine) est gardé et refait seul à son
expiration. Un appareil `climate.heater@1` par boîtier, référence son `did` : `mode` (`comfort`, `eco`,
`frost`, `off`, et `comfort_1`, `comfort_2` pour ceux qui mesurent la pièce ; `schedule` quand le boîtier
suit son planning), `modes`, `room_temp`. Le premier Pilote reçoit une trame (`raw`), les autres le nom
du mode. Lecture toutes les minutes.

**Ecovacs** (`ecovacs`, compte et pilote) : les aspirateurs Deebot de l'appli Ecovacs Home, par le
cloud d'Ecovacs (les robots n'ont pas d'interface locale). Le compte se connecte comme l'appli ;
Ecovacs peut demander de confirmer le nouvel appareil par un code envoyé par e-mail. Seul le jeton
du compte est gardé, et l'empreinte MD5 du mot de passe : la session du portail (7 jours) en est
refaite. Un appareil par robot, référence son `did`, avec le même trait `vacuum@1` que Roborock.
Les commandes et les puissances de chaque modèle viennent d'une table par classe de modèle ; les
tondeuses et les plus anciens robots (XML) sont listés, pas pilotés. Lecture toutes les 30 s.

Pilote `homekit` (accessoires et ponts HomeKit en IP : passerelle Legrand Home + Control, VELUX App
Control…) : Breezone est un contrôleur HomeKit. Il s'appaire avec le code de l'accessoire (SRP-6a,
Ed25519), puis lit et pilote l'accessoire en local, par des sessions chiffrées (X25519,
ChaCha20-Poly1305), sans Apple Maison ni compte. Le scanner trouve les accessoires par mDNS
(`_hap._tcp`), en posant la question au groupe et à chaque adresse du réseau. `config: {host, device_id}`
(l'identifiant HomeKit de l'accessoire) ; l'appairage (la clé de Breezone) est le secret de la source,
chiffré, jamais renvoyé par l'API. Une source HomeKit ne s'ajoute que par son appairage (`/api/modules/homekit/pairing`). Volets,
fenêtres et portes deviennent des appareils `cover.position@1` (`position` 0 fermé à 100 ouvert,
`target`, `moving` ; actions `set {position}` et `stop`), prises, interrupteurs et lumières des
`switch.relay@1`. Lecture toutes les 10 s. Appairer Breezone ne change rien d'autre sur l'accessoire ;
supprimer la source retire l'appairage de Breezone, et seulement lui.

Pilote `hoymiles` (micro-onduleurs Hoymiles HM, HMS, HMT, par leur clé Wi-Fi DTU : DTU-W100,
DTU-Lite-S, DTU-WLite, DTU-Pro) : `config: {host, device_id?}` (`device_id` est le numéro de série de la
clé, fourni par le scanner). Protocole local de la clé sur le port TCP 10081, en lecture seule
(`AppInfoData`, `RealDataNew`) : Breezone n'envoie aucune commande. Lue toutes les 30 s seulement, avec
2 s au moins entre deux requêtes, car ces clés supportent mal les interrogations fréquentes. Chaque
micro-onduleur est un appareil `energy.power@1` + `solar.inverter@1` (puissance AC, production du jour
et totale, température, fréquence) qui peut être la production solaire de la page Énergie ; chacun de
ses panneaux est un appareil `solar.panel@1` (puissance, tension, intensité, production). Une clé au
firmware récent chiffre ses échanges, sauf `AppInfoData` : AES-128-GCM, la clé et les nonces tirés
d'`enc_rand` que donne `AppInfoData` ; Breezone les lit au premier relevé, avec l'écart de l'horloge de
la clé, et les relit si un échange échoue (clé redémarrée).

Pilote `enphase` (passerelle Enphase IQ Gateway, ou Envoy) : `config: {host, email?}`, secret
`{password?, token?}`. `GET /info` (XML, ouvert) donne le numéro de série et le micrologiciel. À partir du
micrologiciel 7, la passerelle répond en HTTPS (son propre certificat, accepté sur le réseau local
seulement) et demande un jeton : le compte Enlighten le donne (`login/login.json` puis
`entrez.enphaseenergy.com/tokens`), Breezone le garde dans la réserve de la source et le redemande une
fois s'il est refusé ; un jeton collé (`token`) passe avant, pour les comptes à double authentification.
Appareils : `production` (`energy.power@1` + `solar.inverter@1`, la pince de production si elle mesure,
les micro-onduleurs sinon), `inv:{série}` par micro-onduleur (`energy.power@1`), `grid` (pince de
consommation nette : `energy.power@1`, avec `energy.meter@1` quand `/ivp/meters/readings` donne
l'énergie importée et injectée), `consumption` (pince de consommation totale), `battery` (batteries IQ
d'`/ivp/ensemble/inventory` et `/ivp/ensemble/power`, ou AC Battery de `/production.json` :
`energy.battery@1` + `energy.power@1`, puissance positive en charge) et `battery/reserve`
(`generic.number@1`, `reserved_soc` d'`/admin/lib/tariff` ; `set {value}` de 0 à 100 renvoie ces
réglages avec la seule réserve changée). Lecture toutes les 15 s.

Pilote `sunspec` (onduleurs, compteurs et batteries SunSpec en Modbus TCP) : `config: {host, port?,
unit?, meter_unit?}` (502 et 1 par défaut ; `meter_unit` pour un compteur sur un autre numéro
d'esclave, 200 chez Fronius) ; le fuseau horaire du serveur est donné au module. La chaîne de modèles
est suivie depuis « SunS » (registre 40000, 0 ou 50000). Appareils : `inverter` (modèles 101 à 103 :
`energy.power@1` + `solar.inverter@1`), `pv:{n}` par entrée du modèle 160 (`solar.panel@1`), sauf les
entrées d'une batterie (« StCha », « StDisCha » du GEN24) qui donnent sa puissance, `meter` (modèles
201 à 204 : `energy.power@1` + `energy.meter@1`, l'énergie importée en `energy_in`), `battery`
(modèle 124 : charge, état ; `energy.power@1` quand les entrées de la batterie sont connues) et
`battery/reserve` (`MinRsvPct`, `generic.number@1` ; `set {value}` l'écrit, fonction Modbus 6). La
production du jour est l'énergie totale moins celle du début du jour (ou du premier relevé du jour),
gardée dans la réserve de la source. Lecture toutes les 15 s.

Pilote `hoben` (poêles à granulés Hoben d'Inovalp, et ceux qui en sont issus comme le Fondis Modbox
Granulés, par le service MyHoben : le poêle n'a pas d'accès local) : `config: {identifier, code?,
override_minutes?}`. `identifier` est l'identifiant MyHoben du poêle (son menu Wi-Fi, avec ou sans
tirets) ; `code` le code d'autorisation, si MyHoben en demande un pour un nouveau client ;
`override_minutes` la durée d'une consigne changée depuis Breezone (15 à 1440, 180 par défaut). Chaque
lecture, toutes les minutes, ouvre une connexion TLS à `myhoben.fr:465` et lit les 20 registres du
poêle (Modbus relayé par le service). Seuls les poêles du profil V4 de MyHoben sont lus ; un autre dit
son type dans l'erreur. Le poêle est un appareil `climate.zone@1` (`on`, `mode` `heating`/`stop`,
`demand` pendant la combustion, `room_temp`, `setpoint`), avec des `generic.sensor@1` : état,
puissance (%), température des fumées, défaut, mode et ventilation. `set` avec `setpoint` (5 à 30 °C,
au demi-degré) écrit une dérogation, comme l'application ; `on` et le mode ne sont pas encore pris en
charge (leur codage sur ces poêles n'est pas connu).

Pilote `trydan` (borne V2C Trydan, API HTTP locale sans mot de passe : une adresse fixe est conseillée) :
`config: {host, device_id?}` (`device_id` est l'`ID` de la borne, fourni par le scanner). La borne est un
appareil `ev.charger@1` + `energy.power@1` : elle peut donc être une consommation de la page Énergie.
Actions `ev.charger` :

| Action | Paramètres | Effet sur la Trydan |
|---|---|---|
| `start` | `{limit?, energy?}` | `limit` (6 à 32 A) : Breezone fixe l'intensité maximale et coupe le mode dynamique de la borne (`Dynamic=0`, `Intensity`) ; `energy` (kWh à ajouter) : Breezone arrête la charge une fois cette énergie ajoutée (`energy_goal` dans l'état ; gardé en mémoire, oublié au redémarrage, terminé quand la voiture est débranchée) ; puis `Paused=0` |
| `stop` | `{}` | `Paused=1` (efface l'objectif d'énergie) |
| `set_limit` | `{limit}` | `Intensity` |
| `lock` | `{locked}` | `Locked` |
| `set_auto_limit` | `{on}` | `Dynamic` : la borne règle elle-même l'intensité selon sa pince |

État : `status` (`available`, `plugged`, `charging`, `fault`), `vehicle` (véhicule branché ; absent pendant un défaut), `paused`, `locked`, `session_energy`,
`session_secs`, `limit`, `limit_min`, `limit_max`, `auto_limit`, `energy_goal`, et `power`, `voltage`,
`current` (`energy.power`).

Les types web et mobile sont générés depuis `server/contracts/traits/` :
`BREEZONE_WRITE_GENERATED=1 cargo test --test generated` (dans `server/`).

Les vues principales (`Installation`, `Zone`, `DeviceView`, `Room`…) sont décrites dans
`server/contracts/views.json` : `cargo test --test views` vérifie les vraies réponses du serveur
contre ce contrat, et en écrit les types web (`web/src/lib/api.generated.ts`) et un exemple de
chaque vue que les modèles de l'appli doivent savoir lire (`BREEZONE_WRITE_GENERATED=1`).

## Vue d'ensemble (tableau de bord)

La vue d'ensemble d'une installation est une liste de blocs. Un administrateur de l'installation
fixe celle que tout le monde voit ; chaque utilisateur peut s'en faire une, pour lui seul. Sans
l'une ni l'autre, les clients en composent une à partir des pièces et des appareils.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/installations/{id}/dashboard` | `{layout, source, has_default, can_set_default}` : `source` ∈ `mine` (la sienne) \| `installation` (celle de l'installation) \| `generated` (`layout` nul) |
| PUT 🔒 | `/api/installations/{id}/dashboard` | Enregistre la sienne (`Layout`) |
| DELETE 🔒 | `/api/installations/{id}/dashboard` | Supprime la sienne : retour à celle de l'installation |
| PUT 🔒 | `/api/installations/{id}/dashboard/default` | Celle de l'installation (administrateur de l'installation) ; la sienne est alors effacée |
| DELETE 🔒 | `/api/installations/{id}/dashboard/default` | Supprime celle de l'installation |

`Layout` : `{version: 1, blocks: [{id, type, size, config}]}`, au plus 60 blocs. `size` ∈
`quarter | half | full` (part d'une ligne sur un grand écran). `type` et `config` :
`energy` `{flow: solar|home|battery|grid}` · `surplus` · `group` `{room_id}` (une pièce, `null` :
sans pièce) ou `{type}` (un type d'appareil), avec `hidden` (appareils masqués) · `device`
`{device_id}` · `chart` `{device_id, field, hours: 24|168}` · `weather` · `scenes`
`{routine_ids?}` (aucune : toutes). Un client ignore un type qu'il ne connaît pas.

`?page=` choisit la page (vue d'ensemble par défaut) : `overview`, `energy`, `climate`, `lights`,
`ventilation`, `charging`, `shutters`, `plugs`, `solar` (les pages du web), `mobile`, l'accueil de l'app, et
`mobile_energy`, `mobile_solar`, `mobile_charging`, `mobile_lights`, `mobile_shutters`,
`mobile_plugs`, `mobile_ventilation`, `mobile_climate`, les pages de l'app, que chacun arrange dans l'app à part de
celles du web. Les pages du web ajoutent `light_room` `{room_id}` (les lumières d'une pièce, `null` :
sans pièce), `shutter_room` `{room_id}`, `favorites` (les prises en favori, avec leur interrupteur ; aussi sur l'accueil de l'app), `plug_summary`, `plug_room` `{room_id}`, `plug_buttons`,
`plug_remotes`, `plug_vacuums`, `plug_fans` (la page Prises et télécommandes), `ventilation_valves`, `solar_kpis`, `climate_zones`
`{group}` (un groupe de zones de l'installation, `null` : sans groupe), `climate_devices` `{source}`
(les chauffages d'un module, un poêle Hoben ; l'app les montre tous sans `source`) et `light_scenes` `{wide?}`
(les scènes sur plusieurs pièces seulement) ; l'app, `charger_page` `{device_id?}` (la borne de sa
page Recharge). L'app y ajoute ses propres types : `pages` (raccourcis des pages),
`presence`, `zones` `{group?}` (cartes des zones, toutes sans `group`), `energy_flow`,
`energy_curve`, `energy_breakdown` (les parties de son écran Énergie), et `chart`
`{device_id, fields, hours}`.

Les parties des autres pages se posent aussi sur un tableau de bord (web et app) : `zone_history`
et `air_quality` `{device_id}` (une zone), `light_scenes` (scènes Hue), `charger` et `charger_curve`
`{device_id?}` (la première borne sans `device_id`), `solar_today`, `solar_days`, `solar_panels`,
`ventilation_house`. `scenes` peut porter `routine_ids`, et `group` `hidden` (les appareils de la
pièce ou du type laissés hors de la carte).

`GET /api/devices/charted` 🔒 : `[{device_id, fields}]`, les appareils qui ont un historique et ses
champs (ce qu'un graphique peut montrer). L'historique d'une zone Airzone se lit aussi par
`/api/devices/{id}/history` (`room_temp`, `humidity`, `setpoint`). Un bloc `group` peut avoir
`charts` `{device_id: field}` : la courbe de la ligne d'un appareil.

## Routines (scènes, exécutées par Breezone)

Lancées à la demande seulement ; les programmations à heure fixe sont celles d'Airzone (voir
plus bas). Une action peut attendre (`delay_minutes`) : elle devient une minuterie.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/routines` | `[Routine]` |
| POST 🔒 | `/api/routines` | `RoutineInput` |
| GET / PUT / DELETE 🔒 | `/api/routines/{id}` | |
| POST 🔒 | `/api/routines/{id}/run` | Exécute maintenant → `{results}` |

`RoutineInput` : `{name, enabled?, actions:[RoutineAction]}` (un `time` est refusé).
`Routine` ajoute `{id, last_run_at, created_at, updated_at}`.

`RoutineAction` : une commande de zone `{installation_id, system_id, zone_id, …ZoneCommand,
delay_minutes?}`, ou une action d'appareil de n'importe quel module `{device_id, trait, action,
params, delay_minutes?}` (comme `POST /api/devices/{id}/actions`, vérifiée contre le catalogue à
l'enregistrement : 400 / 422 sinon). Le réglage d'une lumière (`trait: "light", action: "set"`)
peut durer un moment : `for_ms` (50 … 3 600 000 ms), puis `then: "restore"` (par défaut : la
lumière revient comme elle était juste avant) ou `"off"` (elle s'éteint). Une lumière tient au
plus court `flash_min_ms` de son état (1 s quand elle ne le dit pas) : une durée plus courte dure
ce minimum. Relancée pendant son moment, la durée repart et la lumière revient toujours à son état
d'avant le premier. Avec `delay_minutes`, le moment commence à la fin du délai. Droits : une zone demande le pilotage de son installation (et
le droit « routines » pour modifier la scène) ; un appareil de module, un administrateur. Les
scènes qui pilotent des appareils de modules sont visibles de tous, comme `/api/devices`.

## Pilotage sur surplus solaire (fonction `surplus@1`)

Ce qui repartirait au réseau fait tourner des appareils de la maison. Ce sont les **automatismes**
qui les y mettent : une prise pilotée (`switch.relay`, chauffe-eau, pompe… allumée quand sa
puissance tient dans le surplus) ou une zone de climatisation (`climate.zone` d'une installation de
ce serveur) par l'action `surplus` ; une borne par l'action `charger_profile` (`mode: "solar"`). Le
surplus est partagé dans l'ordre de la **priorité** des automatismes qui les y ont mis (ce qui
charge quoi qu'il arrive au soleil d'abord). Il faut un compteur avec le rôle `grid`. Seuls les
appareils de ce serveur peuvent suivre le surplus (le surplus est celui de ce site). Le serveur
regarde toutes les 10 s.

Un appareil démarre après 1 min de surplus suffisant, s'arrête après 3 min de manque, reste en
marche au moins `min_on_minutes`. Une zone chauffe (ou rafraîchit) à sa consigne quand son système
est en chauffage (ou en froid) ; Breezone ne l'allume que si elle était éteinte, et la remet comme
avant quand le surplus manque. Un appareil allumé, éteint ou réglé autrement à la main est laissé
tel quel (`manual`). Un appareil qui ne suit plus le surplus est remis comme avant (une prise que
Breezone avait allumée est éteinte, une zone retrouve son état). Tant qu'un automatisme de plus
haute priorité en cours pilote un appareil, le surplus le lui laisse (`held`).

La liste d'avant (réglée sur cette page) devient au démarrage des automatismes, en tête des
priorités : une prise suit le surplus tant qu'il fait jour, une zone chauffe sous sa température
extérieure et rafraîchit au-dessus (deux automatismes) ; le journal le dit.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/surplus` | `{meter, export, loads:[Load]}` (lecture seule ; dans l'ordre où le surplus est partagé) |

`meter` : la maison a un compteur réseau (`null` : pas encore regardé) ; `export` : ce qui part au
réseau (W, négatif : tiré). `Load` : `{device_id, name, kind: "charger"|"relay"|"climate",
automation_id, automation, priority, power, min_on_minutes, tolerance, mode: "heat"|"cool"|null,
setpoint, solar: {kw?, fixed?, start_kw?} | null, status: {state, amps, power, text} | null}`
(`automation` : le nom de l'automatisme qui l'y a mis, `null` pour la liste d'avant pas encore
convertie ; `solar` : une borne) ; `state` ∈ `solar` (tourne sur le surplus), `guarantee` (tourne
sur le réseau pour tenir la garantie), `waiting`, `no_car`, `unavailable`, `no_meter`, `idle` (une
zone : pas besoin, ou mode du système contraire), `manual` (réglée à la main, laissée ; une borne
jusqu'au débranchement), `held` (un automatisme de plus haute priorité la pilote), `no_charge`,
`charging`, `now` (une borne que les automatismes pilotent, voir ci-dessous).

## Profils de recharge

Un **profil** est une puissance : charger jusqu'à `kw` (le maximum de la borne sans `kw`), avec une
couleur pour les frises. **Quand** une borne charge, ce sont les automatismes qui le disent, par
l'action `charger_profile` : suivre un profil (`mode: "profile"`), ne pas charger (`off`), charger
sur le surplus solaire (`solar`, avec `solar: {kw?, fixed?, start_kw?}` : suivre le surplus jusqu'à
`kw`, ou charger à `kw` fixe ; démarrer quand le surplus dépasse `start_kw`, le minimum de la borne
sans), ou laisser la borne faire (`free` : Breezone ne la pilote plus et allume la programmation de
son appli). Dès que Breezone pilote une borne (un mode autre que `free`, ou une charge immédiate),
il coupe la programmation de son appli (`timer` de `ev.charger`) et ses profils de puissance
(`power_schedule`), qui que ce soit qui les ait allumés, et ne les rallume pas ; sa régulation
d'après sa pince (`auto_limit`) est gardée, sauf si l'option `takes_current` l'autorise à la couper. Les allumer par `POST /api/devices/{id}/actions` laisse
la borne à son appli (`free`, et fin de la charge immédiate). Une **charge immédiate** passe avant tout :
à `kw`, jusqu'au débranchement, jusqu'à `until` ou jusqu'à `kwh` de plus. Le pilotage sur surplus
applique le tout ; sans compteur réseau, `off` et un profil agissent quand même. Une action à la
main (Breezone, appli de la borne, bouton) l'emporte jusqu'au débranchement ; un automatisme ou une
charge immédiate la reprend.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/charging/profiles` | `[{id, name, kw, color, automations: [{id, name}]}]` (`automations` : les règles qui le donnent à une borne) |
| POST 👑 | `/api/charging/profiles` | `{name, kw?, color?}` (20 profils au plus) → 201, le profil |
| PUT 👑 | `/api/charging/profiles/{id}` | Même corps → le profil |
| DELETE 👑 | `/api/charging/profiles/{id}` | Les bornes qui le suivaient sont laissées à elles-mêmes → 204 |
| GET 🔒 | `/api/charging/automations` | Les automatismes qui pilotent une borne, avec leurs frises (ci-dessous) |
| GET 🔒 | `/api/devices/{id}/charging` | La vue de la borne (ci-dessous) |
| POST 🔒 | `/api/devices/{id}/charging/now` | `{kw?, until?, kwh?}` : charger maintenant (409 sans voiture branchée) → la vue |
| DELETE 🔒 | `/api/devices/{id}/charging/now` | Fin de la charge immédiate, retour aux automatismes → la vue |
| PUT 🔒 | `/api/devices/{id}/charging/current` | `{on}` : Breezone peut couper le délestage de la borne d'après sa pince (`auto_limit`) pour régler lui-même son courant (éteint par défaut : la borne garde son délestage, Breezone ne fait que démarrer et arrêter la charge, en solaire comme ailleurs) → la vue |

Les frises (`/api/charging/automations`) : `[{id, name, enabled, summary, devices: [{id, name}],
paused, placed, assumed, bars: [{device_id, kind, label, color, others, segments: [{start, end,
effect}]}]}]`. Chaque règle est rejouée sur une journée : ses déclencheurs à une heure (heure,
soleil, début et fin d'une plage du tarif, avec « sinon » et « ensuite »), ses conditions qu'on sait
d'avance (plages horaires, tarif, jour ou nuit) ; les autres sont supposées vraies (`assumed`). Une
barre par type de jour du tarif que la règle nomme, plus les autres jours (`others`) ; sinon une
seule. `start`/`end` en minutes depuis minuit ; `effect` : `{mode: "profile", profile_id} | {mode:
"off"} | {mode: "solar"} | {mode: "free"} | {mode: "now", kw}`, `null` : rien de dit encore.
`placed: false` : aucun déclencheur à une heure (mesure, appareil…), pas de frise. `paused` : toutes
ses bornes laissent leur appli décider.

Les droits sont ceux de l'appareil : le voir pour lire, le piloter pour changer. La vue de la borne :
`{mode: "profile"|"off"|"solar"|"free", profile_id, automation: {id, name} | null, profiles: [{id,
name, kw, color}], own_schedule, takes_current, now: {amps, kw, until, kwh, left_kwh} | null, status: {state,
reason} | null, next: {start, end, effect, kw, automation} | null, days: [{day, color, segments:
[{start, end, effect, automation_id}]}], automations: [{id, name}], can_control}` ; `automation` :
la règle qui a dit `mode` en dernier ; `days` : les 3 jours locaux à partir d'aujourd'hui, tous les
automatismes actifs de la borne rejoués ensemble (le dernier déclenché l'emporte) ; `next` : la
prochaine charge des 48 h (celle en cours si elle charge).

Régulation :
- budget = ce qui part au réseau + ce que tirent déjà les appareils pilotés (une prise qui ne mesure
  rien compte pour sa puissance) ; il est donné aux appareils dans l'ordre ;
- un appareil démarre après 1 min de surplus suffisant, s'arrête après 3 min de manque (une borne
  reste à son minimum entre-temps), ne redémarre pas moins de 2 min après un arrêt ; l'intensité
  d'une borne change au plus toutes les 20 s ; une prise reste allumée `min_on_minutes` au moins ;
  `tolerance` : ce qu'il peut tirer du réseau avant que Breezone ne réduise ;
- garantie d'une borne (`guarantee_kwh` avant `guarantee_by`, « HH:MM ») : quand le soleil ne peut
  plus suffire, elle charge à son maximum depuis le réseau, juste à temps (marge de 15 min) ;
- chaque démarrage et chaque arrêt est dans le journal (`kind: "automation"`).

## Automatismes « quand… si… alors… sinon… » (exécutés par Breezone)

Fonction `automations@1`. Une règle : 1 à 3 déclencheurs (un seul suffit), jusqu'à 8 conditions
(« et » ou « ou », avec des groupes), 1 à 8 étapes « alors » et 0 à 8 étapes « sinon ».

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/automations` | `[Automation]` (celles dont l'utilisateur voit toutes les installations) |
| POST 🔒 | `/api/automations` | `AutomationInput` |
| GET / PUT / DELETE 🔒 | `/api/automations/{id}` | Modifier ou supprimer arrête une exécution en cours |
| PUT 🔒 | `/api/automations/{id}/enabled` | `{enabled}` ; désactiver arrête une exécution en cours |
| POST 🔒 | `/api/automations/{id}/run` | Lance les étapes « alors » maintenant, sans regarder déclencheurs ni conditions → `{results, running}` (`running` : elle attend encore après 10 s ; `409` si elle tourne déjà en mode `single`) |
| GET 🔒 | `/api/automations/{id}/runs` | Les 20 derniers passages : `[{started_at, finished_at, branch, reason, ended, steps:[{what, ok, error}]}]` |
| GET 🔒 | `/api/automations/settings` | `{paused_until, ntfy_url?}` : pause vacances (`null` : pas de pause ; `0` : jusqu'à la reprise ; sinon un instant) ; `ntfy_url` aux administrateurs seulement |
| PUT 👑 | `/api/automations/order` | `{ids}` : les priorités, la première d'abord (celles qui manquent après, dans leur ordre) → 204 |
| GET 👑 | `/api/automations/unreadable` | `[{id, name, enabled, updated_at}]` : les règles écrites par une version plus récente, que celle-ci ne sait pas lire (elles ne s'exécutent pas ; un administrateur peut les supprimer par `DELETE /api/automations/{id}`) |
| PUT 👑 | `/api/automations/settings` | `{paused_until?, ntfy_url?}` (seuls les champs donnés changent ; `null` efface) |
| POST 👑 | `/api/automations/notify-test` | Envoie une notification de test (journal et ntfy) |
| GET 🔒 | `/api/presence` | `{me, someone_home, people:[{user_id, username, home, changed_at}]}` (fonction `presence@1`) |
| PUT 🔒 | `/api/presence` | `{home}` : l'utilisateur dit s'il est à la maison |

`AutomationInput` : `{name, enabled?, triggers: [Trigger], match?: "all"|"any", conditions?: [Condition], actions: [Step], else?: [Step], mode?: "single"|"restart", over?: [Step]}`.
`over` (« quand ce n'est plus vrai ») : les étapes lancées quand le déclencheur qui dure (mesure, état,
façade, présence) et qui a démarré « alors » ne tient plus — repassé de l'autre côté du seuil avec la
marge, aussi longtemps que `for_minutes`. Les étapes de « alors » encore en cours s'arrêtent alors ;
`restore` y remet ce que « alors » a changé. Un appareil que « alors » a piloté et qu'une autre
action a touché depuis (à la main, un autre automatisme, une routine, une minuterie, le surplus),
même pour le laisser comme « alors » l'avait mis, est laissé tel quel par ces étapes, et
l'historique le dit. Refusé (`400`) sans déclencheur qui dure ; rien pour
« Essayer » ni pour « sinon ».
`when: Trigger` (un seul déclencheur, forme de 0.11.0-beta.18) est encore accepté à la place de `triggers`.

`Trigger` :
- `{kind:"measure", measure: Measure, op:"above"|"below", value, for_minutes? (0 … 1440)}` ;
- `{kind:"state", device_id, field, value, for_minutes?}` : un oui/non ou un choix de l'état d'un
  appareil **devient** `value` (« la borne commence à charger ») ;
- `{kind:"time", time:"HH:MM", days?:[1 … 7]}` (1 = lundi ; vide : tous les jours) ;
- `{kind:"sun", event:"sunrise"|"sunset"|"dawn"|"dusk", offset_minutes? (−180 … 180), days?}`
  (aube et crépuscule civils : le soleil à 6° sous l'horizon) ;
- `{kind:"facade", facing}` : le soleil arrive sur une façade orientée à `facing` degrés (0 nord,
  180 sud) : à plus de 3° de hauteur et à moins de 80° de son orientation ;
- `{kind:"button", device_id, button?, press?: "single"|"double"|"long"}` : un bouton d'une
  télécommande (`button@1`) ; tout bouton, tout appui quand ils manquent ;
- `{kind:"presence", home}` : le premier arrive à la maison (`true`) ou le dernier part (`false`) ;
- `{kind:"daylight", day}` : le soleil se lève (`true`) et cela dure jusqu'à son coucher (« tant
  qu'il fait jour »), ou l'inverse ;
- `{kind:"module", module, field, value, for_minutes?}` : un oui/non ou un choix qu'un module dit
  prend cette valeur (et la garde `for_minutes`) ;
- `{kind:"tariff", profile?, slot?}` : le tarif de la maison passe dans un type de jour (`profile`,
  l'id d'un profil du tarif : « Jour bleu ») et/ou une plage (`slot`, son nom : « HC ») ; l'un des
  deux au moins.

`Measure` : `{kind:"energy", flow:"export"|"import"|"solar"|"home"}` (W ; `export` = puissance
injectée au réseau) | `{kind:"device", device_id, field}` | `{kind:"outdoor"}` |
`{kind:"weather", field:"precipitation"|"wind"|"rain_next_hour"|"humidity"|"tomorrow_min"|"tomorrow_max"|"vigilance"}`
(mm, km/h, %, %, °C ; relevé météo de moins de 3 h ; `humidity` : humidité extérieure) |
`{kind:"price"}` (le prix de l'électricité maintenant, par kWh, d'après le tarif ; aucune valeur sans
tarif) | `{kind:"module", module, field}` (un nombre qu'un module dit) | `{kind:"tempo", day:"today"|"tomorrow"}` (couleur Tempo : 1 bleu, 2 blanc, 3 rouge ; aucune
valeur tant qu'elle n'est pas annoncée : « demain rouge » = `tomorrow` `above` 2). La
météo, la température extérieure et le soleil d'une règle sont ceux de l'installation de la première
zone qu'elle pilote, sinon qu'elle lit ; à défaut, ceux de la maison. `vigilance` : l'avertissement en cours pour
le département de la maison, 0 vert, 1 jaune, 2 orange, 3 rouge (vigilance Météo-France relayée par
MeteoAlarm, flux public sous licence CC BY 4.0 ; France, Belgique, Suisse, Espagne, Italie,
Allemagne, Portugal, Luxembourg, Pays-Bas, Autriche).

`Condition` : `{kind:"measure", measure, op, value}` | `{kind:"state", device_id, field, value}` |
`{kind:"months", from, to}` (1 … 12 ; `from` > `to` passe par le nouvel an) | `{kind:"hours",
from:"HH:MM", to:"HH:MM"}` | `{kind:"days", days}` | `{kind:"daylight", day}` | `{kind:"facade",
facing}` | `{kind:"presence", home}` (quelqu'un est à la maison, ou personne) |
`{kind:"module", module, field, value}` (un oui/non ou un choix qu'un module dit : un champ des
`conditions` de son manifeste, voir `GET /api/automations/conditions`) |
`{kind:"tariff", day?: "today"|"tomorrow", profile?, slot?}` (le tarif est dans ce type de jour
et/ou cette plage ; demain : un type de jour seulement, connu une fois sa couleur annoncée pour un
calendrier qui suit les couleurs) |
`{kind:"group", match, conditions}` (2 conditions ou plus, un seul niveau). `match` dit
comment les conditions sont réunies : `all` (et, par défaut) ou `any` (ou) ; une condition qu'on ne
peut pas lire (appareil injoignable) ne décide que si les autres ne le font pas.

`Step` : `{kind:"device", device_id, trait, action, params}` (comme `POST /api/devices/{id}/actions`) |
`{kind:"group", device_type, room_id?, trait, action, params}` (la même action sur chaque appareil
des modules de ce type — voir `devices::TYPES` — dans la pièce, ou partout sans `room_id` ; les
appareils sont cherchés à chaque exécution, un appareil ajouté plus tard suit ; refusé sans appareil ;
pour un utilisateur, il faut le pilotage de tout le type ou de toute la pièce, pas appareil par
appareil ; un appareil en échec n'empêche pas les autres) |
`{kind:"scene", routine_id}` | `{kind:"wait", seconds}` (1 … 86400) | `{kind:"wait_until",
condition, for_seconds?, timeout_seconds, on_timeout?: "continue"|"stop"}` (attend que la condition
soit vraie, `for_seconds` d'affilée, au plus `timeout_seconds`) | `{kind:"restore"}` (remet les
appareils pilotés plus haut dans la même exécution comme ils étaient : réglages changés, charge,
boost ; vient après une action sur un appareil ; un appareil qu'une autre action de Breezone a
touché depuis, ou dont un de ces réglages a changé hors de Breezone, est laissé tel quel, et
l'historique le dit) | `{kind:"notify", message}` (1 à 200 caractères : écrit dans
le journal, `kind: "notification"`, que les applis ouvertes affichent aussitôt ; envoyé aussi au
sujet ntfy réglé, avec le titre « Breezone · nom de la règle ») |
`{kind:"surplus", device_id, enabled, power?, min_on_minutes?, tolerance?, mode?, setpoint?}` (une
prise pilotée ou une zone suit le surplus solaire, dans l'ordre de la priorité de cet automatisme,
jusqu'à ce qu'un automatisme lui dise autre chose : `power` en W, 1 … 20 000, requis pour la
mettre sur le surplus ; `min_on_minutes` 0 … 240 ; `tolerance` 0 … 5 000 W ; une zone : `mode`
`heat`|`cool` et `setpoint` 10 … 32 °C ; sans `power`, un appareil déjà sur le surplus le suit de
nouveau comme il était réglé. `enabled: false` : il ne le suit plus, et il est remis comme avant) | `{kind:"charger_profile", device_id, mode, profile_id?, solar?}` (ce que fait la borne : `profile`
suit le profil `profile_id`, `off` ne charge pas, `solar` charge sur le surplus avec `solar: {kw?,
fixed?, start_kw?}`, `free` laisse la borne faire ; sans `mode`, l'ancienne forme : un profil, ou
`free` ; coupe la programmation de l'appli de la borne, sauf `free`) | `{kind:"charger_now", device_id, kw?, until?, kwh?}` (charger maintenant : jusqu'à `kw`,
son maximum sans ; jusqu'à `until` « HH:MM », la prochaine fois que cette heure vient, ou `kwh` de
plus, sinon jusqu'au débranchement ; refusé sans voiture branchée).

`GET /api/automations/conditions` 🔒 : ce que les modules apportent aux règles,
`[{module, name, fields: [Field], values: {champ: valeur}}]`. Un module de rôle `service` les déclare
dans les `conditions` de son manifeste (avec le contrat `conditions@1.0`) ; le serveur lit leurs
valeurs toutes les 5 minutes (`query read`) et écarte ce qui n'est pas déclaré.

`Automation` ajoute `{id, when` (le premier déclencheur)`, summary:{when, triggers, conditions,
joined, actions, else, over}` (la règle en phrases, dans la langue de la requête ; `joined` = « et » ou
« ou »)`, status:{value, unit, holds, conditions:[true|false|null], next_at, running}, last_run_at,
last_reason, conflicts:[{id, name, what}], priority, surplus:[texte], created_at, updated_at}`
(`conflicts` : les règles activées qui peuvent donner au même appareil un autre réglage au même
moment ; `priority` : 1 d'abord, une nouvelle règle vient en dernier ; `surplus` : les appareils
qu'elle pilote et qu'un automatisme de plus haute priorité tient sur le surplus, avec son nom).

**Priorité** : l'ordre des automatismes (`PUT /api/automations/order`) partage le surplus solaire,
et départage deux automatismes qui pilotent le même appareil en même temps. Une étape sur un appareil
qu'un automatisme de plus haute priorité tient (une exécution en cours de lui l'a piloté, ou il
l'a mis sur le surplus ; une borne : il lui a dit de charger sur le surplus) n'est pas faite : le
passage le dit (« … laissé à « Nom », de priorité plus haute »).

`branch` d'un passage : `then`, `else`, `skipped` (déclenchée, conditions fausses, pas de « sinon » :
`reason` dit lesquelles et ce qu'elles valaient) ou `busy` (elle tournait déjà). `ended` : `done`,
`stopped` (une attente a expiré avec `on_timeout: stop`), `cancelled` (recommencée, modifiée ou
désactivée), `interrupted` (arrêt du serveur) ; `null` tant qu'elle tourne.

Comportement :
- un déclencheur qui dure (mesure, état, façade) démarre la règle **une fois par épisode** : quand il
  a tenu `for_minutes` et que les conditions sont vraies (réessayées tant qu'il tient), ou aussitôt
  avec « sinon » s'il y en a. Il se réarme quand il ne tient plus (une mesure : repassée de l'autre
  côté du seuil avec une marge : 10 % et au moins 50 W ; 0,5 °C ; 2 points de % ; 5 km/h). Un état ou
  la façade ne déclenche que sur un changement : déjà vrai au démarrage du serveur, il ne compte pas ;
- au plus un démarrage par règle et par minute ; une heure fixe manquée pendant un arrêt de moins de
  15 min est rattrapée ;
- les étapes s'exécutent en arrière-plan ; redéclenchée pendant qu'elle attend, la règle ignore ce
  nouveau départ (`single`, noté `busy`) ou recommence (`restart`) ; un arrêt du serveur termine les
  exécutions en cours ;
- chaque exécution est dans le journal (`kind: "automation"`) avec sa raison ;
- en pause vacances, aucune règle ne démarre d'elle-même (« Essayer » reste possible) et rien n'est
  rattrapé à la reprise.

Droits : piloter une zone demande le pilotage de son installation et le droit « routines » ; les
appareils des modules (borne, relais, lumières…) sont réservés aux administrateurs.

## Compte Airzone (import, lecture seule)

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/cloud` | `{auto_sync, email (admins), last_sync, last_error, installations:[{cloud_id, name, location, zones, installation_id, reachable}]}` |
| PUT 👑 | `/api/cloud` | `{email, password, remember?=true}` → importe maintenant → `{report:{created, updated, unreachable}, status}` |
| POST 👑 | `/api/cloud/sync` | Resynchronise avec les identifiants mémorisés (n'écrase pas les personnalisations) |
| DELETE 👑 | `/api/cloud` | Oublie le compte |
| PUT 👑 | `/api/cloud/installations/{cloud_id}/access` | `{host: string\|null, port?}` : adresse locale fixe du WebServer (vide = recherche réseau) ; vérifie la MAC et rattache l'installation → `{result:{attached, installation_id, message, report}, status}` |

Le rapport de synchronisation contient `notes` : pourquoi une installation n'a pas été jointe.

## Comptes et services liés 👑

Un compte relie Breezone à un service en ligne, toujours en plus de ce qu'il lit en local. Les
secrets (mot de passe, secret client, jetons) sont chiffrés avec la clé du serveur et ne sont
jamais renvoyés. Types : `airzone` (Airzone Cloud, connecté depuis le module Airzone, voir plus
bas), `rte` (couleur Tempo officielle), `linky` (Conso API, ce qu'Enedis a mesuré), `netatmo`
(Legrand Home + Control), `ezviz` (caméras et sonnettes, compte de l'application EZVIZ), `meross_cloud` (compte de l'application Meross : la clé des appareils et leurs noms, jamais le mot de passe), `switchbot` (jeton et clé secrète de l'appli SwitchBot), `roborock` (e-mail du compte de l'appli Roborock, puis le code envoyé par e-mail : la clé locale et le nom des aspirateurs ; le jeton est gardé pour les relire), `ecovacs` (e-mail, mot de passe et pays du compte de l'appli Ecovacs Home, code envoyé par e-mail s'il est demandé : le jeton du compte et les aspirateurs, jamais le mot de passe en clair), `homeconnect` (application Home Connect du compte : ID client, secret, puis le code d'une autorisation échangé contre un refresh token), `xiaomi_cloud` (compte de l'application Mi Home : le jeton, l'adresse et le nom des appareils, jamais le mot de passe), et les services `weather` (Open-Meteo, MeteoAlarm) et `met` (Met.no) : sans identifiants,
toujours `connected`, `service: true`. `openweathermap` (OpenWeather) donne aussi les prévisions, avec une clé d'API (`api_key`).

Quand plusieurs modules donnent un même service (les prévisions météo), l'un est la source principale et les autres sont en relève :
ils ne sont interrogés que si la principale ne répond pas. Leur vue a alors `services: [{contract, label, primary}]`.

Chacun se désactive sans être oublié : ce qui s'en sert fait comme s'il n'était pas là (Tempo par
le relais public, le module Netatmo arrêté, plus de synchronisation Airzone ; plus de météo quand
aucun service de prévisions n'est actif : `/api/weather` répond `online: false`).

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 👑 | `/api/accounts` | `[{kind, connected, enabled, service, state, last_error, last_ok, expires_at, config}]`, tous les types ; `state` ∈ `ok \| error \| expired \| unknown \| none` ; `config` : ce qui n'est pas secret (`email`, `client_id`, `prm`, `homes` de Netatmo, `devices` d'EZVIZ), dans l'ordre : le compte Airzone, puis les modules par nom |
| PUT 👑 | `/api/accounts/{kind}` | Connecte après vérification par son module (`400` si le service refuse ce qui a été saisi, `502` s'il ne répond pas ; rien n'est gardé) : `rte` `{client_id, client_secret}` ; `linky` `{token, prm}` (lit l'année passée) ; `netatmo` `{client_id, client_secret, refresh_token}` (jeton du « Token generator », droits `read_magellan write_magellan` ; Breezone garde le nouveau refresh token donné à chaque renouvellement) ; `ezviz` `{account, password, code?, image_code?}` (le MD5 du mot de passe est gardé ; un compte à double authentification répond d'abord `400` après avoir fait envoyer un code, à redonner dans `code` ; `image_code` : code de vérification des caméras, pour leurs images chiffrées) ; `forecast_solar` `{kwp, declination?, azimuth?, api_key?}` (les panneaux, une clé facultative ; la prévision est demandée une fois pour vérifier, à la position de la ville de l'installation, et le module Forecast.Solar est ajouté ou réglé de nouveau) |
| POST 👑 | `/api/accounts/{kind}/test` | Utilise le compte une fois de plus → la vue, avec son état et sa dernière erreur |
| PUT 👑 | `/api/accounts/{kind}/enabled` | `{enabled}` : l'active ou le désactive → la vue |
| PUT 👑 | `/api/accounts/{kind}/primary` | `{contract, primary}` : en fait la source principale du contrat (l'ancienne passe en relève) ou le met en relève (le suivant devient la source principale) → la vue ; `404` si aucun autre module ne donne ce contrat |
| DELETE 👑 | `/api/accounts/{kind}` | Oublie le compte (`airzone` : comme `DELETE /api/cloud` ; un service sans identifiants (`weather`, `met`) : `400`, il se désactive ; `forecast_solar` : son module est retiré avec lui) |
| GET 🔒 | `/api/energy/linky?days=30&installation_id=` | `{prm, days: [{day, consumption, production, cost, estimated, measured}]}` (kWh) : `cost` au tarif de l'installation, chaque demi-heure à son prix quand la courbe est connue (`estimated` sinon : le total du jour au prix de midi) ; `measured`, ce que les modules ont mesuré tiré du réseau ce jour-là. Pour ceux qui voient l'énergie. Une installation qu'un autre serveur partage : ses relevés sont demandés à ce serveur (partie `accounts`), `prm` n'en donne que les 4 derniers chiffres et `role` vaut `none` ; rien (`prm: null`) s'il ne les partage pas |

Avec un compte `netatmo`, le module `netatmo` (« Netatmo · Legrand », cloud) est ajouté seul aux
sources. Il lit les maisons du compte toutes les minutes : volets, lumières, prises, et lignes de
l'Écocompteur (`energy.power@1`) ; le chauffage par pièce, thermostat et vannes Netatmo (`climate.zone@1`, référence
`{maison}/room:{pièce}` : une consigne dure ce que la maison prévoit, `on: false` l'arrête, `on: true` revient au
planning) ; la station météo et le Home Coach (`environment.sensor@1`, bruit, vent, rafales et pluie en
`generic.sensor@1`) ; les caméras et la sonnette (`camera@1`, image en direct par `picture`, mouvement et ce qui a
été vu par les événements) et les détecteurs d'ouverture (`sensor.contact@1`) ; l'éclairage de la caméra extérieure (`light@1`, éteint : de nouveau
sur détection) ; les détecteurs de fumée (`sensor.smoke@1`) et de CO (`generic.sensor@1`, `code` `yes` / `no`), d'après
leurs événements, gardés d'une lecture à l'autre ; les radiateurs à fil pilote Legrand d'une pièce
(`climate.heater@1`, référence `{maison}/room:{pièce}/pilot_wire`, modes `schedule`, `comfort`, `comfort_1`,
`comfort_2`, `eco`, `frost`, `off`, et la température de la pièce). Les pièces de l'appli Netatmo
sont proposées (`rooms`). Chaque famille demande ses droits dans le « Token generator » ; un droit non coché
laisse seulement ses appareils de côté.
Legrand ne donne les lignes de l'Écocompteur que par demi-heure, avec une heure de retard environ :
leur puissance est la moyenne des dernières demi-heures dites, avec leur fin et leur durée (`measured_at`,
`measured_over`), et leur historique s'écrit à l'heure qu'elles décrivent.
Un appareil qu'une source locale a déjà (même nom, même famille :
volet, marche-arrêt…) n'est pas ajouté une seconde fois : il reste celui de la source locale, et
le cloud ne sert qu'aux actions que le local refuse ou quand il ne répond plus (arrêt d'un volet
Legrand : `target_position: -1`). Un volet local qui a un tel jumeau se dit `stoppable`.
Le rapprochement se fait par les mots du nom (sans les mots qui ne disent que le type : volet,
roulant…), d'abord les noms identiques puis ceux contenus l'un dans l'autre, ou à la main :
`GET /api/sources/{id}/twins` 👑 → `{devices: [{reference, name, kind, status: own|linked|ignored,
chosen, twin_of: [source_id, reference] | null, state?}], locals: [{source_id, reference, name, kind,
source}]}` (`state` : son dernier relevé, pour le reconnaître) ; `PUT /api/sources/{id}/twins` 👑
`{reference, choice: auto|link|own|ignore, source_id?, local?}` → idem. Un appareil relié ou ignoré
n'est plus un appareil (sa ligne est supprimée).

Les mêmes routes servent à tout module, local compris : `status` y vaut `own` ou `ignored`, `locals`
est vide, et seuls `choice: ignore` (le laisser de côté) et `auto` (le rétablir) sont admis. Les
choix sont gardés dans la configuration du module (`ignored`, `links`, `own`) ; un `PUT
/api/sources/{id}` qui ne les donne pas les conserve.

Avec un compte `rte`, la couleur des jours Tempo vient de RTE (la saison une fois, puis aujourd'hui
et demain) ; sans lui, ou si RTE échoue, du relais public. Le compte `linky` est relu toutes les
6 h (les journées arrivent le lendemain). Bloc de tableau de bord : `linky` `{days}`.

## Fédération entre serveurs Breezone

Administration (jeton utilisateur) :

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 / PUT 👑 | `/api/node` | Ce serveur : `{node_id, name, public_url}` ; PUT `{name, public_url}` |
| GET 👑 | `/api/shares` | Partages exposés : `[{id, label, parts:[{part, permission}], rooms:[id]\|null, permission, installations:[{id,name}], status, pairing_expires_at, pairing_expired, requested_at, reciprocal, remote_shares_back, reverse, expires_at, expired, remote_name, last_seen, last_address, connected}]` |
| POST 👑 | `/api/shares` | `{label, parts:[{part, permission:"read"\|"control"}], rooms?:[id], expires_in_days?, url?, reciprocal?}` → `{share, token}` (jeton à usage unique, valable 15 minutes, affiché une seule fois). `part` : `climate` (toutes les installations de ce serveur, et les appareils de climatisation), `energy` (énergie, batterie), `solar`, `lights`, `shutters` (volets, fenêtres, portes), `ventilation`, `charging`, `cameras`, `other` (prises et le reste), `accounts` (aucun appareil : les relevés Linky et le prix de l'électricité des installations partagées, toujours en lecture seule, `control` y devient `read`). `rooms` absent : toutes les pièces. Sans `parts` (clients jusqu'à 0.14.0) : `{installation_ids, permission}` comme avant |
| POST 👑 | `/api/shares/{id}/approve` | Accepte la demande d'accès d'un partage `pending` → `active` |
| PUT 👑 | `/api/shares/{id}` | Idem sans `url` : change parties, pièces, validité (même clé) |
| DELETE 👑 | `/api/shares/{id}` | Révoque (ou refuse une demande) : le nœud perd l'accès immédiatement |
| GET 🔒 | `/api/nodes` | Nœuds consommés : `[{id, name, url, status:{state, last_seen, last_error, latency_ms, permission}, installations, offered:[{remote_id, name, location, included}], shared:{parts:[{part, permission, count, shown}], rooms:[{id, name, devices, choice}]}\|null, source_id, certificate_pinned}]`. `shared` : `null` pour un nœud qui ne partage que des installations (0.14.0 ou avant) ; `source_id` : la source qui porte ses appareils ici |
| POST 👑 | `/api/nodes` | `{token, url?, reciprocal?:{installation_ids, permission, url?}, certificate?}` : s'appaire au nœud avec son jeton ; il reste `pending` jusqu'à acceptation. `reciprocal` (jeton réciproque seulement) crée en retour un partage lié à la clé de l'autre nœud |
| PUT 👑 | `/api/nodes/{id}` | `{url}` : change l'adresse du nœud |
| POST 🔒 | `/api/nodes/{id}/refresh` | Interroge le nœud maintenant |
| PUT 👑 | `/api/nodes/{id}/received` | `{hidden_parts:[part], rooms:{"<id de la pièce là-bas>": "new"\|"hidden"\|{"room": id}}}` : parties du nœud à ne pas afficher ici, et où va chaque pièce reçue (`new`, par défaut : une pièce « Nœud · Pièce » créée au besoin). Masquer `climate` masque ses installations |
| PUT 👑 | `/api/nodes/{id}/installations` | `{included:[remote_id]}` : installations partagées par ce nœud à afficher ici (les autres sont masquées ; celles qu'il partagera ensuite sont affichées) |
| GET 👑 | `/api/nodes/{id}/certificate` | Certificat HTTPS présenté : `{pinned, certificate:{fingerprint, subject, names, issuer, not_before, not_after, self_signed}}` |
| PUT 👑 | `/api/nodes/{id}/certificate` | `{fingerprint}` : fait confiance à ce certificat (doit être celui présenté, sinon 409) ; seul lui est ensuite accepté |
| DELETE 👑 | `/api/nodes/{id}/certificate` | Rétablit la vérification HTTPS habituelle |
| DELETE 👑 | `/api/nodes/{id}` | Retire le nœud et ses installations |

`state` d'un nœud : `online | pending | certificate | offline | revoked | expired | error | unknown`.

`status` d'un partage : `invited` (jeton pas encore utilisé) → `pending` (demande d'accès reçue) → `active`.

Jeton d'invitation : `bz2.<base64url(JSON {v:2, node_id, name, url, code, reciprocal?})>`. Le code est à usage unique
et expire après 15 minutes ; il ne donne aucun accès par lui-même. Les jetons `bz1.` (ancienne version)
sont refusés. HTTP n'est accepté que vers une adresse locale (IP privée, `*.local`, nom sans point) ;
sinon `https://`.

Certificat refusé par la vérification HTTPS habituelle : `POST /api/nodes` répond 502 avec, en plus
de `error`, `certificate` (comme ci-dessus) et `certificate_error` ; renvoyez la requête avec
`certificate: <empreinte>` pour lui faire confiance (épinglage : seul ce certificat est accepté).

Chaque serveur possède une clé Ed25519 (stockée chiffrée). Toute requête entre serveurs est signée :

| En-tête | Contenu |
|---------|---------|
| `X-Breezone-Node` | `node_id` du serveur appelant |
| `X-Breezone-Timestamp` | Heure Unix (secondes), tolérance ±300 s |
| `X-Breezone-Nonce` | Valeur aléatoire, refusée si déjà vue (rejeu) |
| `X-Breezone-Signature` | Signature Ed25519 (base64url) de `METHODE\nchemin\ntimestamp\nnonce\nsha256hex(corps)` |

Routes entre serveurs — limitées aux installations du partage :

| Méthode | Chemin | Description |
|---------|--------|-------------|
| POST | `/api/federation/pair` | `{code, node_id, name, public_key, shares_back_from?}` signé avec la clé présentée → `{status:"pending", node_id, name, public_key}` ; le code est consommé. `shares_back_from` (adresse du demandeur) n'est retenu que si l'invitation est réciproque : à l'acceptation, ce nœud ajoute le demandeur comme nœud |
| POST | `/api/federation/hello` | Capacités du nœud qui lit (même format que `/api/capabilities`) → capacités de ce nœud. Appelé à l'ouverture du lien et dès que le `caps_rev` de l'un ou de l'autre change. `404` : nœud de 0.10.0 ou avant, traité avec le profil « legacy » |
| GET | `/api/federation/installations?wait=&since=` | `FedSnapshot` : `{node_id, name, permission, installations:[{id, name, location, mac, connection, zones (format Airzone), meta}], parts:[{part, permission}], devices:[{id, name, kind, traits, room_id, part, control, available, state}], rooms:[{id, name}], revision, caps_rev}` (`parts`, `devices`, `rooms` : absents d'un partage fait avant les parties ; seuls les appareils des modules propres à ce serveur y figurent, jamais ceux qu'il reçoit). Avec `since` (la `revision` déjà reçue) et `wait` (secondes, 45 au plus), la réponse attend qu'une installation partagée change ; sans changement à la fin de l'attente : `304`, sans contenu |
| PATCH | `/api/federation/installations/{id}/zones/{system_id}/{zone_id}` | `ZoneCommand` (droit `control`), en-tête `X-Breezone-Actor` pour le journal → installation à jour ; un champ inconnu → `422 unsupported` |
| POST | `/api/federation/devices/{id}/actions` | `{trait, action, params}` (fonction `federation.devices@1`), en-tête `X-Breezone-Actor` : applique l'action à un appareil partagé en pilotage, vérifiée comme sur ce serveur → `{ok, state}` ; appareil non partagé : `404` ; en lecture seule : `403` |
| POST | `/api/federation/installations/{id}/schedules` | `{op:"create", input}` \| `{op:"update", schedule_id, input}` \| `{op:"enable", schedule_id, enabled}` \| `{op:"delete", schedule_id}` : modifie les programmations Airzone de l'installation partagée avec le compte Airzone de ce serveur (partage en pilotage). Un serveur qui joint une installation via un autre nœud lui transmet ainsi ces modifications : son propre compte Airzone peut ne pas avoir le droit de les écrire (abonnement) |
| GET | `/api/federation/accounts/linky?days=30&installation_id=` | (fonction `federation.accounts@1`, partie `accounts`) les relevés Linky de ce serveur, coûtés au tarif de l'installation partagée demandée, `prm` réduit à `…` et ses 4 derniers chiffres → `LinkyView` ; partie non partagée : `403` ; installation non partagée : `404` |
| GET | `/api/federation/accounts/electricity/{id}` | le contrat et les tarifs de l'installation partagée (`can_edit: false`) → `TariffView` |
| GET | `/api/federation/accounts/electricity/{id}/price?hours=24&today=` | le prix maintenant et les plages qui viennent de l'installation partagée → `PriceView` |

Le serveur consommateur suit chaque nœud en direct : il redemande l'état « depuis la dernière
révision » dès qu'il reçoit une réponse (longue attente, comme un GitLab Runner). Au repos, un
échange de quelques centaines d'octets toutes les 45 s ; l'état complet ne circule qu'à chaque
changement. Si le nœud ne répond pas, nouvel essai après 10 s, puis 1, 2 et 4 min, puis toutes les 5 min jusqu'à son retour ;
au démarrage, chaque serveur rouvre le lien vers tous ses nœuds. Un nœud qui ne connaît pas
l'attente (jusqu'à 0.5.x, sans `revision`) est lu au rythme de lecture des WebServers. Le
consommateur garde sa propre copie de l'historique. Tant que le partage n'est pas accepté, ces routes répondent
403 ; une signature invalide, un rejeu ou un partage révoqué donnent 401.

## Minuteries

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/timers` | `[{id, label, run_at, target, command, created_by, created_at}]` |
| POST 🔒 | `/api/timers` | `{delay_minutes (1 … 10080), target, command?: ZoneCommand, label?}` |
| DELETE 🔒 | `/api/timers/{id}` | Annule |
| GET 🔒 | `/api/airzone/routines` | Routines du compte Airzone lues à la synchronisation (`{cloud_id, installation, id, name, enabled, raw}`) |

`target` : `{kind:"zone", installation_id, system_id, zone_id}` | `{kind:"group", installation_id, group}` |
`{kind:"installation", installation_id}` | `{kind:"all"}` (avec `command`, résolue au déclenchement) ;
`{kind:"device", device_id, trait, action, params}` (une action du catalogue, vérifiée à la création) ;
`{kind:"devices", device_type, room_id?, trait, action, params}` (la même action sur tous les appareils
d'un type, dans une pièce ou partout, trouvés au déclenchement : « les volets du salon », sans les ouvertures mises à part) ;
`{kind:"scene", routine_id}` (lance la scène telle qu'elle est au déclenchement). Sans `label`, il est
écrit d'après la cible (« Lancer la scène « Je pars » »). Une minuterie sur un appareil ou une scène demande
le droit de piloter l'appareil ou tout ce que la scène pilote (un groupe : le droit sur tous les appareils,
le type ou la pièce) ; supprimer une scène annule ses minuteries.
Une action de routine peut avoir `delay_minutes` : lancée avec la routine, elle devient une minuterie.

## Frise du jour

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/agenda?date=YYYY-MM-DD&days=1` | Ce que font les automatismes, les minuteries et les programmations Airzone de `date` (aujourd'hui par défaut, heure locale) sur `days` jours (1 à 7) : `{from, to, items}` |

Chaque élément : `{source: "automation"|"timer"|"airzone", id, name, at, until, done, trigger, types, scene, devices, installations}`.
Les automatismes actifs donnent leurs déclenchements à venir à heure fixe ou au soleil (`trigger`
`time` ou `sun`) et les heures où le soleil est sur la façade qu'ils surveillent (`facade`, avec
`until`) ; leurs exécutions du jour sont `done: true` (`until` quand elles ont duré). Les minuteries en
attente ont `trigger: "timer"`, les programmations Airzone actives `trigger: "airzone"` (`done` une fois
l'heure passée, `until` à l'heure de fin). `types` : les types des appareils pilotés (`climate` pour les
zones), `scene` : le nom de la scène lancée, `devices` : les appareils lus ou pilotés (zones comprises),
`installations` : les installations dont il pilote les zones sans nommer d'appareil (scène, minuterie,
programmation Airzone) ; de quoi n'afficher que l'installation choisie. Seul ce que l'utilisateur voit est listé. Trié par `at`.

## Fichiers audio (table d'ambiance)

| Méthode | Chemin | Description |
|---------|--------|-------------|
| POST 🔒 | `/api/media?name=…` | Un fichier audio (le corps tel quel, 500 Mo au plus), gardé un jour : `{url, title}`, `url` son chemin signé sur le serveur (`/media/…`), qu'un navigateur lit tel quel et que le module d'une enceinte change en adresse du réseau local |
| GET 🔒 | `/api/media/settings` | `{lan_url, guessed, in_container}` : où les enceintes joignent Breezone |
| PUT 👑 | `/api/media/settings` | `{lan_url}` (null : trouvée seule), vérifiée avant d'être gardée |
| GET 🔒 | `/api/media/folder?module=…&path=…` | Le dossier qu'offre un module (`permissions.folder` de son manifeste, la variable réglée sur le serveur, ex. `BREEZONE_AMBIANCE_MUSIC`), en lecture seule : `{configured, path, folders: [nom], tracks: [{name, title, url}], truncated}`. `url` : le chemin signé du morceau sur le serveur (`/media/folder/…`) ; `configured: false` sans dossier |
| GET 🔒 | `/api/media/profile?url=…` | Le profil sonore d'un morceau que sert ce serveur (son lien, `track_url` d'une enceinte) : dix valeurs par seconde, 0 à 255, en octets (`application/octet-stream`). `202` le temps du calcul, la première fois ; `404` pour un autre lien. La page Ambiance en anime ses spots en temps réel |
| GET 🔒 | `/api/media/kicks?url=…` | Les kicks d'un morceau que sert ce serveur (quand ses basses frappent) : `[ms]` depuis son début, dans l'ordre. `202` le temps du calcul ; `404` pour un autre lien. Les spots de la page Ambiance s'allument dessus |
| GET 🔒 | `/api/media/boost?url=…` | De combien le navigateur remonte un morceau trop faible que sert ce serveur (une vidéo, un vieil enregistrement) : un nombre de dB, `0` pour la plupart, au plus `12`, jamais négatif (les volumes d'un scénario restent justes). `202` le temps du calcul ; `404` pour un autre lien |
| GET | `/media/{sig}/{fichier}`, `/media/folder/{sig}/{module}/{chemin}` | Le fichier, pour une enceinte ou un navigateur (lien signé, sans session, requêtes partielles) |

## Programmations Airzone (miroir d'Airzone Cloud)

Airzone reste maître de ses programmations et les exécute ; Breezone les affiche et les modifie
sur Airzone Cloud (l'API locale du WebServer n'en a pas). Nécessite le compte Airzone mémorisé.
Synchronisation toutes les heures, à la demande et après la liaison d'une installation.

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET 🔒 | `/api/airzone/schedules` | `{last_sync, last_error, account, paused, schedules:[AirzoneSchedule]}` : `paused` : Breezone les a toutes désactivées, et aucune n'a été réactivée depuis (ici ou dans l'application Airzone) |
| POST 🔒 | `/api/airzone/schedules/sync` | Relit tout sur Airzone Cloud → idem |
| POST 🔒 | `/api/airzone/schedules` | `{cloud_id, name, enabled?, days, time, zones:[{system_id, zone_id}], action}` → crée chez Airzone |
| PUT 🔒 | `/api/airzone/schedules/{cloud_id}/{id}` | Idem sans `cloud_id` → modifie chez Airzone (champs inconnus conservés) |
| PUT 🔒 | `/api/airzone/schedules/{cloud_id}/{id}/enabled` | `{enabled}` |
| PUT 🔒 | `/api/airzone/schedules/enabled` | `{enabled}` (administrateur) : `false` désactive chez Airzone toutes celles qui sont actives et retient lesquelles, pour que les automatismes et programmations de Breezone ne leur fassent pas concurrence ; `true` réactive celles-là seulement |
| DELETE 🔒 | `/api/airzone/schedules/{cloud_id}/{id}` | Supprime chez Airzone |

`AirzoneSchedule` : `{cloud_id, installation, installation_id, id, name, enabled, kind, days (ISO,
1 = lundi), time, zones, action: ZoneCommand ({on:false} | {on:true, setpoint?} | {mode, setpoint?}),
end, editable, note}`. Appels Airzone utilisés (comme l'application officielle, sur
`prodctrl.airzonecloud.com`) : `GET|POST installations/{id}/schedules`,
`PATCH|DELETE installations/{id}/schedule/{schedule id}` ; jours Airzone 0 = lundi … 6 = dimanche.

## Mise à jour de Breezone 👑

Issue #40. Les versions viennent du dépôt officiel seulement, signées par la clé du projet ; une
version qui ne démarre pas est annulée au démarrage suivant (base restaurée, version précédente).

| Méthode | Chemin | Description |
|---------|--------|-------------|
| GET | `/api/system/update` | `UpdateView` (le serveur cherche une version une fois par jour, toutes les heures si `auto`) |
| POST | `/api/system/update/check` | Cherche une version maintenant → `UpdateView` (502 si GitHub ne répond pas) |
| POST | `/api/system/update` | Installe la dernière version puis redémarre dessus → 202 `UpdateView` ; 409 s'il n'y a rien à installer ou si une installation est en cours |
| PUT | `/api/system/update/channel` | `{beta}` : rejoint ou quitte le canal bêta → `UpdateView` (la version trouvée sur l'autre canal est oubliée : relancer `check`) |
| PUT | `/api/system/update/auto` | `{auto}` : installe seul les nouvelles versions, cherchées toutes les heures (sauvegarde de la base et retour en arrière comme une mise à jour manuelle) → `UpdateView` |
| GET | `/api/system/history` | `HistoryView` : durées de conservation et taille de la base |
| PUT | `/api/system/history` | `{history_days, events_days}` (détail : 7 à 1825 jours, journal : 7 à 730) → `HistoryView` ; 400 hors bornes. Une durée plus courte supprime le plus ancien au nettoyage suivant (toutes les heures) |

Canal bêta : les préversions (`x.y.z-alpha.n`, `-beta.n`, `-rc.n`) sont des pré-releases GitHub,
ignorées par `/releases/latest`. Un serveur inscrit au canal bêta lit toutes les releases et prend
la plus récente, préversions comprises (ordre semver : `1.0.0-beta.2 < 1.0.0`). Quitter le canal ne
fait pas revenir en arrière : le serveur reste sur sa bêta jusqu'à une version plus récente.

`HistoryView` : `{history_days, events_days, defaults: {history_days, events_days}, hourly_days,
size: {file_bytes, free_bytes, wal_bytes}}`. Sans réglage, les durées viennent de
`BREEZONE_HISTORY_RETENTION_DAYS` / `BREEZONE_EVENTS_RETENTION_DAYS` (`defaults`) ; une valeur égale
à celle de l'environnement n'est pas gardée. Les moyennes horaires restent 5 ans (1825 jours), les journalières sans limite. `free_bytes` : pages libérées par les
suppressions, réutilisées ensuite (le fichier ne rétrécit pas).

`UpdateView` : `{current, latest, notes, published_at, url, available, can_install, reason, state,
progress, error, checked_at, rolled_back, beta, prerelease}` (`beta` : inscrit au canal bêta ;
`prerelease` : `latest` est une préversion). `reason` (pourquoi `can_install` est faux) :
`disabled` (`BREEZONE_SELF_UPDATE=false`), `platform` (pas de version pour ce système),
`development` (build de développement), `assets` (fichiers pas encore publiés), `failed` (cette
version n'a pas démarré ici). `state` : `idle`, `downloading` (`progress` de 0 à 1), `installing`,
`restarting`, `failed` (`error`). Pendant `restarting`, le serveur s'arrête quelques secondes puis
revient avec sa nouvelle version (`GET /api/version`). `rolled_back` : `{version, to}` si la dernière
mise à jour n'a pas démarré et a été annulée.

Le binaire répond à `breezone-server --version` (« Breezone x.y.z ») sans démarrer le serveur.

## Journal

`GET 🔒 /api/events?limit=100&before=<id>&installation_id=` → `[{id, ts, kind, level, installation_id, actor, message, data}]`
avec `kind` ∈ `connection | command | routine | automation | notification | presence | system | auth` et `level` ∈ `info | warn | error`.

## Temps réel (WebSocket)

`GET /api/ws`, puis envoyer dans les 10 s : `{"type":"auth","token":"<access_token>","lang":"fr"}` (jamais dans l'URL ; `lang` facultatif, sinon `Accept-Language` de la requête).

Messages reçus :

| `type` | Contenu |
|--------|---------|
| `hello` | `{user}` |
| `snapshot` | `{installations:[Installation]}` (aussi renvoyé après un retard de lecture) |
| `installation` | `{installation}` — à chaque changement |
| `installation_removed` | `{id}` |
| `event` | `{event}` — nouvelle entrée du journal |
| `routines_changed` | — (scènes, minuteries ou automatismes ont changé) |
| `error` | `{error}` puis fermeture (non authentifié, appareil révoqué) |

Le serveur envoie un ping toutes les 25 s ; le client peut envoyer le texte `ping` (réponse `pong`).
