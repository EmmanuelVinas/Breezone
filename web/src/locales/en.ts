// English texts of the web UI, keyed by the French text (src/lib/i18n.ts).
const en: Record<string, string> = {
  "API locale des lumières Elgato : sans compte":
    "Local API of Elgato lights: no account",
  "marche et arrêt, intensité, blanc des Key Light, couleur du Light Strip":
    "on and off, brightness, white of the Key Lights, colour of the Light Strip",
  "marche et arrêt, intensité, blanc, couleur":
    "on and off, brightness, white, colour",
  "Key Light, Key Light Air, Key Light Mini, Ring Light et Light Strip déjà connectés au Wi-Fi avec l'appli Control Center.":
    "Key Light, Key Light Air, Key Light Mini, Ring Light and Light Strip already on the Wi-Fi with the Control Center app.",
  "API locale du module Wi-Fi Gree (UDP chiffré) : sans compte":
    "Local API of the Gree Wi-Fi module (encrypted UDP): no account",
  "marche, mode, consigne, température de la pièce, ventilation":
    "on, mode, setpoint, room temperature, fan",
  "marche, mode, consigne, ventilation": "on, mode, setpoint, fan",
  "Climatiseurs Gree et marques au même module Wi-Fi (Cooper & Hunter, Sinclair, Tosot, Ekokai…), déjà connectés au Wi-Fi avec l'appli Gree+ ou EWPE Smart. Donnez une adresse fixe à l'unité dans la box.":
    "Gree air conditioners and brands with the same Wi-Fi module (Cooper & Hunter, Sinclair, Tosot, Ekokai…), already on the Wi-Fi with the Gree+ or EWPE Smart app. Give the unit a fixed address in the router.",
  "API locale du Bond Bridge, appairé après l'avoir rebranché":
    "Local API of the Bond Bridge, paired after plugging it back in",
  "marche, vitesse et sens des ventilateurs, lumières et leur intensité, ouverture des stores, marche des cheminées":
    "on, speed and direction of fans, lights and their brightness, opening of shades, on of fireplaces",
  "marche, vitesse et sens des ventilateurs, lumières, ouverture et arrêt des stores, cheminées":
    "on, speed and direction of fans, lights, opening and stop of shades, fireplaces",
  "Les appareils doivent déjà être ajoutés dans l'appli Bond. Le Bridge suit les ordres qu'il envoie et ceux de la télécommande qu'il entend : un appareil commandé autrement peut être affiché à tort.":
    "The devices must already be added in the Bond app. The Bridge follows the orders it sends and those of the remote it hears: a device controlled another way may be shown wrongly.",
  "API locale des appareils WeMo (UPnP) : sans compte":
    "Local API of WeMo devices (UPnP): no account",
  "marche et arrêt, intensité des variateurs, puissance et énergie de l'Insight":
    "on and off, brightness of dimmers, power and energy of the Insight",
  "marche et arrêt, intensité des variateurs":
    "on and off, brightness of dimmers",
  "Prises, interrupteurs et variateurs Belkin WeMo déjà installés avec l'appli WeMo. Les cafetières, humidificateurs, détecteurs et le pont de lampes ne sont pas pris en charge.":
    "Belkin WeMo plugs, light switches and dimmers already set up with the WeMo app. Coffee makers, humidifiers, motion sensors and the light bridge are not handled.",
  "API locale des appareils Magic Home (TCP) : sans compte":
    "Local API of Magic Home devices (TCP): no account",
  "marche et arrêt, intensité, couleur, blancs chaud et froid, effet en cours, état des prises":
    "on and off, brightness, colour, warm and cool whites, current effect, state of plugs",
  "marche et arrêt, intensité, couleur, température de blanc, effets intégrés":
    "on and off, brightness, colour, white temperature, built-in effects",
  "Contrôleurs de rubans, ampoules et prises vendus avec l'appli Magic Home (LEDENET, Zengge, et beaucoup d'autres marques). Les rubans adressables et les ampoules les plus récentes ne sont pas encore pris en charge. Donnez une adresse fixe à l'appareil dans la box.":
    "Strip controllers, bulbs and plugs sold with the Magic Home app (LEDENET, Zengge, and many other brands). Addressable strips and the newest bulbs are not handled yet. Give the device a fixed address in the router.",
  "API locale de l'adaptateur Wi-Fi BRP069 : sans compte":
    "Local API of the BRP069 Wi-Fi adapter: no account",
  "marche, mode, consigne, température et humidité de la pièce, ventilation, compresseur en marche":
    "on, mode, setpoint, room temperature and humidity, fan, compressor running",
  "marche et arrêt, mode, consigne, ventilation":
    "on and off, mode, setpoint, fan",
  "Les climatiseurs reliés à l'application Daikin Onecta (adaptateurs depuis 2021) n'ont plus d'API locale.":
    "Air conditioners linked to the Daikin Onecta app (adapters since 2021) no longer have a local API.",
  "API locale Yamaha Extended Control : sans compte":
    "Yamaha Extended Control local API: no account",
  "marche et veille, volume, sourdine, entrée et morceau en cours, zone par zone":
    "on and standby, volume, mute, input and track playing, zone by zone",
  "marche et veille, volume, sourdine, entrée, lecture et pause, morceau suivant ou précédent":
    "on and standby, volume, mute, input, play and pause, next or previous track",
  "Les noms d'entrées donnés dans l'application MusicCast sont repris.":
    "The input names given in the MusicCast app are used.",
  "API locale du Wall Connector (Wi-Fi) : sans compte Tesla":
    "Local API of the Wall Connector (Wi-Fi): no Tesla account",
  "puissance par phase, énergie totale, état de la charge, véhicule branché, énergie de la session":
    "power per phase, total energy, state of the charge, vehicle plugged in, energy of the session",
  "La charge se pilote depuis la voiture ou l'application Tesla : le Wall Connector ne la laisse pas piloter sur le réseau local.":
    "The charge is driven from the car or the Tesla app: the Wall Connector does not let it be driven on the local network.",
  "API locale du contrôleur (port 16021) : appairage par le bouton marche, sans compte":
    "Local API of the controller (port 16021): paired with the power button, no account",
  "marche et arrêt, intensité, blanc, couleur, effet en cours parmi ceux enregistrés":
    "on and off, brightness, white, colour, effect playing among those saved",
  "marche et arrêt, intensité avec fondu, blanc, couleur, effet enregistré":
    "on and off, brightness with a fade, white, colour, saved effect",
  "Pour l'ajouter : maintenir le bouton marche du contrôleur 5 à 7 secondes, puis cliquer sur « Ajouter » dans les 30 secondes.":
    "To add it: hold the controller's power button for 5 to 7 seconds, then click « Add » within 30 seconds.",
  "API locale des lumières Twinkly : sans compte":
    "Local API of Twinkly lights: no account",
  "toutes les 15 s": "every 15 s",
  "marche et arrêt, intensité, couleur, effet en cours parmi ceux enregistrés":
    "on and off, brightness, colour, effect playing among those saved",
  "marche et arrêt, intensité, une couleur pour toute la guirlande, effet enregistré":
    "on and off, brightness, one colour for the whole string, saved effect",
  "Les effets se créent et s'enregistrent dans l'application Twinkly ; Breezone les rejoue.":
    "Effects are made and saved in the Twinkly app; Breezone plays them.",
  "Protocole local LIFX (UDP 56700) : sans compte LIFX":
    "LIFX local protocol (UDP 56700): no LIFX account",
  "marche et arrêt, intensité, blanc et couleur des lumières, état des relais des interrupteurs":
    "on and off, brightness, white and colour of the lights, state of the switches' relays",
  "marche et arrêt, intensité, blanc et couleur avec fondu, relais des interrupteurs":
    "on and off, brightness, white and colour with a fade, switches' relays",
  "Rubans, Beam et Tile prennent une seule couleur pour toute leur longueur.":
    "Strips, Beam and Tile take one colour along their whole length.",
  "Solar API locale de l'onduleur ou du Datamanager : aucun compte Solar.web nécessaire":
    "Local Solar API of the inverter or Datamanager: no Solar.web account needed",
  "puissance et production de chaque onduleur, puissance échangée avec le réseau, charge et puissance de la batterie":
    "power and production of each inverter, power exchanged with the grid, charge and power of the battery",
  "Sur un GEN24 ou un Tauro, la Solar API doit être activée dans l'interface web de l'onduleur (Communication › Solar API).":
    "On a GEN24 or a Tauro, the Solar API must be switched on in the inverter's web interface (Communication › Solar API).",
  "API locale Yeelight (« Contrôle LAN » à activer dans l'application) : sans compte":
    "Yeelight local API (« LAN Control » to switch on in the app): no account",
  "marche et arrêt, intensité, blanc et couleur, lumière d'ambiance des plafonniers":
    "on and off, brightness, white and colour, ambient light of ceiling lights",
  "marche et arrêt, intensité, blanc et couleur":
    "on and off, brightness, white and colour",
  "Dans l'application Yeelight : l'appareil › Réglages › Contrôle LAN. Donnez-lui une adresse fixe dans la box.":
    "In the Yeelight app: the device › Settings › LAN Control. Give it a fixed address in the router.",
  "API locale du Roku (ECP, port 8060) : sans compte":
    "Local API of the Roku (ECP, port 8060): no account",
  "allumé ou en veille (téléviseurs), chaîne ou entrée en cours, listes des chaînes et des entrées":
    "on or standby (TVs), current channel or input, lists of channels and inputs",
  "allumage et extinction des téléviseurs, chaîne à lancer, entrée, touches de la télécommande":
    "power of TVs, channel to launch, input, remote keys",
  "Si le Roku refuse : Paramètres › Système › Paramètres système avancés › Contrôle par les applications mobiles › Accès réseau : Par défaut. Le volume se règle par les touches.":
    "If the Roku refuses: Settings › System › Advanced system settings › Control by mobile apps › Network access: Default. The volume changes by its keys.",
  "API locale de l'ampli-tuner : sans compte":
    "Local API of the receiver: no account",
  "marche ou veille, volume, son coupé, entrée en cours et entrées utilisées (avec leurs noms)":
    "on or standby, volume, mute, current input and inputs in use (with their names)",
  "marche et veille, volume, son coupé, entrée":
    "on and standby, volume, mute, input",
  "Zone principale seulement. L'ampli apparaît avec les téléviseurs, avec sa télécommande.":
    "Main zone only. The receiver shows with the TVs, with its remote.",
  "API locale de HomeWizard Energy : à activer dans l'application, sans compte":
    "Local API of HomeWizard Energy: to switch on in the app, no account",
  "puissance par phase, énergie importée et exportée, gaz et eau du compteur communicant, consommation d'eau, état de l'Energy Socket":
    "power per phase, energy imported and exported, gas and water of the smart meter, water use, state of the Energy Socket",
  "marche et arrêt de l'Energy Socket": "on and off of the Energy Socket",
  "Dans l'application HomeWizard Energy : Réglages › Compteurs › le compteur › API locale.":
    "In the HomeWizard Energy app: Settings › Meters › the meter › Local API.",
  "API locale des appareils WiZ (UDP) : sans compte":
    "Local API of WiZ devices (UDP): no account",
  "marche et arrêt, intensité, blanc et couleur des ampoules, scène en cours, puissance des prises, vitesse et sens des ventilateurs":
    "on and off, brightness, white and colour of bulbs, current scene, power of plugs, speed and direction of fans",
  "marche et arrêt, intensité, blanc, couleur et scène, vitesse et sens des ventilateurs":
    "on and off, brightness, white, colour and scene, speed and direction of fans",
  "Les ampoules Philips Smart Wi-Fi et les autres marques équipées de WiZ fonctionnent aussi. Donnez une adresse fixe à l'appareil dans la box.":
    "Philips Smart Wi-Fi bulbs and the other brands with WiZ inside work too. Give the device a fixed address in the router.",
  "API ThinQ Connect de LG, avec un jeton d'accès personnel du compte ThinQ":
    "LG's ThinQ Connect API, with a personal access token of the ThinQ account",
  "climatiseurs, purificateurs, ventilateurs et déshumidificateurs ; programme et temps restant des lave-linge, sèche-linge, lave-vaisselle, fours et robots ; températures et portes des réfrigérateurs":
    "air conditioners, purifiers, fans and dehumidifiers; cycle and time left of washers, dryers, dishwashers, ovens and robots; temperatures and doors of refrigerators",
  "marche et arrêt, mode et consigne des climatiseurs, vitesse et mode des purificateurs, ventilateurs et déshumidificateurs":
    "on and off, mode and setpoint of air conditioners, speed and mode of purifiers, fans and dehumidifiers",
  "Sur connect-pat.lgthinq.com, connectez-vous avec le compte de l'application LG ThinQ, créez un jeton avec toutes les autorisations et collez-le ici. Les appareils que Breezone ne sait pas encore piloter sont listés dans le diagnostic du module.":
    "On connect-pat.lgthinq.com, sign in with the account of the LG ThinQ app, create a token with every permission and paste it here. The appliances Breezone cannot drive yet are listed in the module's diagnostic.",
  "Réseau Thread": "Thread network",
  "Les appareils Thread passent par le routeur de bordure de la maison.":
    "Thread devices go through the home's border router.",
  Joignable: "Reachable",
  "Aucune route": "No route",
  "Service arrêté": "Service stopped",
  "Réseau Thread {n}": "Thread network {n}",
  "Sans fin": "No end",
  "Valable encore {n} s": "Valid for {n} more s",
  "Valable encore {n} min": "Valid for {n} more min",
  "Par le routeur de bordure {router} · interface {name}":
    "Through the border router {router} · interface {name}",
  "Plusieurs réseaux Thread distincts : les appareils de chacun ne se voient pas entre eux. Mieux vaut n'en garder qu'un.":
    "Several separate Thread networks: the devices of one do not see those of another. Better keep only one.",
  "Aucun routeur de bordure Thread ne s'est annoncé sur le réseau local. Vérifiez qu'une enceinte, un boîtier TV ou un coordinateur faisant routeur de bordure est allumé sur le même réseau que Breezone, et que l'IPv6 est activé sur la box.":
    "No Thread border router has announced itself on the local network. Check that a smart speaker, a TV box or a coordinator acting as a border router is on, on the same network as Breezone, and that IPv6 is enabled on the router.",
  "Le service Thread n'est pas lancé. Sur certains serveurs, les appareils Thread restent injoignables sans lui : il pose les routes que les routeurs de bordure annoncent. Il démarre avec le profil Matter du fichier docker-compose.":
    "The Thread service is not running. On some servers, Thread devices stay out of reach without it: it sets the routes that border routers announce. It starts with the Matter profile of the docker-compose file.",
  "Ouvrir le guide": "Open the guide",
  "Coordinateur Zigbee": "Zigbee coordinator",
  "Si le coordinateur a changé d'adresse, donnez la nouvelle : le réseau Zigbee et ses appareils sont gardés.":
    "If the coordinator's address changed, give the new one: the Zigbee network and its devices are kept.",
  "Changer l'adresse": "Change the address",
  "Le Zigbee redémarre avec la nouvelle adresse.":
    "Zigbee is starting again with the new address.",
  "Activer le Zigbee": "Turn Zigbee on",
  "Démarrage du Zigbee… cela peut prendre une minute.":
    "Starting Zigbee… this may take a minute.",
  "Le coordinateur ne répond pas. Vérifiez son adresse et qu'aucun autre logiciel ne l'utilise.":
    "The coordinator does not answer. Check its address and that no other software is using it.",
  "Coordinateur (la radio Zigbee)": "Coordinator (the Zigbee radio)",
  "Adresse du coordinateur": "Address of the coordinator",
  "Appareil ajouté": "Device added",
  "Ajouter un appareil": "Add a device",
  "Ajouter un appareil Matter": "Add a Matter device",
  "Ajout en cours… cela peut prendre jusqu'à trois minutes. Laissez l'appareil allumé.":
    "Adding… this may take up to three minutes. Leave the device on.",
  "L'appareil doit déjà être sur votre réseau. Ajoutez-le d'abord avec l'application de sa marque, puis choisissez « Partager » ou « Lier à un autre service ».":
    "The device must already be on your network. Add it first with its maker's app, then choose “Share” or “Link another service”.",
  "L'appareil n'a pas été ajouté. Vérifiez qu'il est sur le même réseau et que le partage est encore ouvert.":
    "The device was not added. Check that it is on the same network and that sharing is still open.",
  "Code d'appairage": "Pairing code",
  "Les 11 chiffres donnés par l'application, ou le texte du QR code (MT:…).":
    "The 11 digits given by the app, or the text of the QR code (MT:…).",
  "Bon signal": "Good signal",
  "Signal moyen": "Fair signal",
  "Signal faible": "Weak signal",
  "Signal inconnu": "Unknown signal",
  Coordinateur: "Coordinator",
  "Routeur de bordure Thread": "Thread border router",
  "Point d'accès Wi-Fi": "Wi-Fi access point",
  "Autre appareil": "Other device",
  relais: "relay",
  injoignable: "unreachable",
  Maillage: "Mesh",
  "Interrogation du réseau… cela peut prendre une minute.":
    "Surveying the network… this may take a minute.",
  "Relevé {when}": "Surveyed {when}",
  "Pas encore de relevé.": "Not surveyed yet.",
  "Trait plein : bon signal. Tirets : moyen. Pointillés : faible. Cercle coloré : relaie le réseau.":
    "Solid line: good signal. Dashes: fair. Dots: weak. Coloured circle: relays the network.",
  "passe par {name}": "through {name}",
  "Tester la connexion": "Test the connection",
  "Retirer « {name} » de Matter ?": "Remove “{name}” from Matter?",
  "L'appareil quitte le réseau Matter de Breezone. Pour le retrouver, il faudra l'ajouter de nouveau avec un code.":
    "The device leaves Breezone's Matter network. To get it back, add it again with a code.",
  "Retirer de Matter": "Remove from Matter",
  "Application Android sur Google Play": "Android app on Google Play",
  "Application Android": "Android app",
  " · dont certaines différées": " · some of them delayed",
  " depuis {address}": " from {address}",
  "« {name} » : {failed} action(s) en échec":
    "“{name}”: {failed} action(s) failed",
  "« {name} » activée chez Airzone": "“{name}” enabled on Airzone",
  "« {name} » désactivée chez Airzone": "“{name}” disabled on Airzone",
  "« {name} » est pilotée par ce serveur ({local})":
    "“{name}” is driven by this server ({local})",
  "« {name} » est reliée": "“{name}” is linked",
  "« {name} » exécutée": "“{name}” run",
  "« {name} » ne partage pas ses installations en retour. Pour les voir ici : sur ce serveur-là, Réglages › Serveurs › Nouveau partage, puis ajoutez le jeton dans Réglages › Serveurs.":
    "“{name}” does not share its installations back. To see them here: on that server, Settings › Servers › New share, then add the token in Settings › Servers.",
  "« {name} » vous partage aussi ses installations : choisissez celles à afficher dans Réglages › Serveurs.":
    "“{name}” also shares its installations with you: choose which ones to show in Settings › Servers.",
  "(vous)": "(you)",
  "{days} à {time}": "{days} at {time}",
  "{h} h": "{h} h",
  "{h} h {m}": "{h} h {m}",
  "{label} : ": "{label}: ",
  "{n} action": "{n} action",
  "{n} actions": "{n} actions",
  "{n} en administration": "{n} as administrator",
  "{n} en lecture seule": "{n} read-only",
  "{n} en pilotage": "{n} with control",
  "{n} installation": "{n} installation",
  "{n} installations": "{n} installations",
  "{n} jours": "{n} days",
  "{n} min": "{n} min",
  "{n} WebServer(s) trouvé(s) sur {subnet}.":
    "{n} WebServer(s) found on {subnet}.",
  "{n} zone": "{n} zone",
  "{n} zone allumée": "{n} zone switched on",
  "{n} zone éteinte": "{n} zone switched off",
  "{n} zone(s) : {names}": "{n} zone(s): {names}",
  "{n} zones": "{n} zones",
  "{n} zones allumées": "{n} zones switched on",
  "{n} zones éteintes": "{n} zones switched off",
  "{n}/{total} allumée": "{n}/{total} on",
  "{n}/{total} allumées": "{n}/{total} on",
  "{n}/{total} zone allumée": "{n}/{total} zone on",
  "{n}/{total} zones allumées": "{n}/{total} zones on",
  "{name} (toute l'installation)": "{name} (whole installation)",
  "{name} actualisée": "{name} refreshed",
  "{ok} zone(s) allumée(s), {failed} sans réponse":
    "{ok} zone(s) switched on, {failed} without answer",
  "{ok} zone(s) éteinte(s), {failed} sans réponse":
    "{ok} zone(s) switched off, {failed} without answer",
  "{subnet} · détecté": "{subnet} · detected",
  "{zone} : {actions}": "{zone}: {actions}",
  "1 an": "1 year",
  "1 jour": "1 day",
  "24 h": "24 h",
  "30 j": "30 d",
  "7 j": "7 d",
  "8 caractères minimum": "8 characters minimum",
  "à {time}": "at {time}",
  "À faire quand l'autre serveur a un certificat valide. S'il n'en a pas, la connexion sera de nouveau refusée.":
    "To do once the other server has a valid certificate. If it has none, the connection will be refused again.",
  "à l'instant": "just now",
  "À quelle installation de votre compte Airzone correspond-elle ?":
    "Which installation of your Airzone account is it?",
  "À qui ce serveur est partagé": "Who this server is shared with",
  "Absente du compte Airzone": "Not in the Airzone account",
  Accepter: "Accept",
  Accès: "Access",
  "Accès · {name}": "Access · {name}",
  "Accès accordé au serveur « {name} »": "Access granted to server “{name}”",
  "Accès de {name}": "Access of {name}",
  "Accès et droits": "Access and rights",
  Action: "Action",
  Actions: "Actions",
  "Activée (interrogée régulièrement)": "Enabled (polled regularly)",
  Activer: "Enable",
  Activité: "Activity",
  Actualiser: "Refresh",
  Administrateur: "Administrator",
  "Administrateur de l'installation": "Installation administrator",
  Adresse: "Address",
  "Adresse (facultatif)": "Address (optional)",
  "Adresse {address}": "Address {address}",
  "Adresse de ce serveur pour l'autre":
    "Address of this server for the other one",
  "Adresse du WebServer": "WebServer address",
  "Adresse du WebServer Airzone sur le réseau local (API locale, port 3000).":
    "Address of the Airzone WebServer on the local network (local API, port 3000).",
  "Adresse enregistrée": "Address saved",
  "Adresse IP": "IP address",
  "Adresse IP ou nom": "IP address or name",
  "Adresse publique": "Public address",
  Ajouter: "Add",
  "Ajouter un serveur": "Add a server",
  "Ajouter un serveur Breezone": "Add a Breezone server",
  "Ajouter un utilisateur": "Add a user",
  "Ajouter un WebServer": "Add a WebServer",
  "Ajouter une installation": "Add an installation",
  "Ajoutez au moins une zone ou un appareil à piloter.":
    "Add at least one zone or device to drive.",
  "Alertes Airzone": "Airzone alerts",
  "Allumage inchangé": "On/off unchanged",
  Allumée: "On",
  Allumer: "Switch on",
  allumer: "switch on",
  "Ambiante {temp}": "Room {temp}",
  "{action} « {entry} » ?": "{action} “{entry}”?",
  Annuler: "Cancel",
  "Appareil déconnecté": "Device signed out",
  Appareil: "Device",
  Appareils: "Devices",
  "Appareils connectés": "Connected devices",
  Appliqué: "Applied",
  Appoint: "Auxiliary",
  "Après {h} h": "After {h} h",
  "après {n} min": "after {n} min",
  "Après {n} min": "After {n} min",
  Arrêt: "Stop",
  "au {date}": "to {date}",
  "Aucun accès": "No access",
  "Aucun autre serveur pour l'instant.": "No other server yet.",
  "Aucune installation": "No installation",
  "Aucune installation dans ce compte.": "No installation in this account.",
  "Aucune installation libre sur ce serveur : choisissez une autre façon.":
    "No free installation on this server: choose another way.",
  "Aucune installation locale à partager.": "No local installation to share.",
  "Aucune installation partagée": "No shared installation",
  "Aucune installation.": "No installation.",
  "Aucune programmation dans l'application Airzone.":
    "No schedule in the Airzone app.",
  "Aucune scène. Exemple : « Je pars » — tout éteindre sauf la chambre, qui s'éteint après 1 h.":
    "No scene. Example: “Leaving” — switch everything off except the bedroom, which goes off after 1 h.",
  Auto: "Auto",
  "Automatique ({name})": "Automatic ({name})",
  Baisser: "Lower",
  "Bienvenue 👋": "Welcome 👋",
  "Breezone pilote vos installations Airzone en local, sans abonnement ni cloud.":
    "Breezone drives your Airzone installations locally, with no subscription and no cloud.",
  Bureau: "Office",
  "C'est une installation déjà présente ici":
    "It is an installation already here",
  "C'est une installation déjà présente sur ce serveur":
    "It is an installation already on this server",
  "Ce qu'il voit dans le web et l'application, ce qu'il peut piloter et modifier. Le changement s'applique aussitôt sur ses appareils.":
    "What they see in the web UI and the app, what they may drive and change. The change applies at once on their devices.",
  "Ce serveur": "This server",
  "Ce serveur n'est partagé avec aucun autre.":
    "This server is not shared with any other.",
  "Ce serveur propose un partage réciproque. Il verra les installations cochées dès qu'il aura accepté votre demande ; vous pourrez révoquer ce partage dans Réglages › Serveurs.":
    "This server offers a reciprocal share. It will see the checked installations once it has accepted your request; you can revoke this share in Settings › Servers.",
  "Celle de l'interface web et des messages du serveur. L'application mobile suit la langue du téléphone.":
    "The one of the web UI and of the server messages. The mobile app follows the phone's language.",
  "Celle du jeton, sinon par ex. http://192.168.1.20:8427":
    "The token's, otherwise e.g. http://192.168.1.20:8427",
  "Celles de votre compte Airzone. Leur import en scènes Breezone arrive bientôt.":
    "Those of your Airzone account. Importing them as Breezone scenes is coming soon.",
  "Certificat accepté": "Certificate accepted",
  "Certificat de « {name} » accepté": "Certificate of “{name}” accepted",
  "Certificat HTTPS accepté manuellement":
    "HTTPS certificate accepted manually",
  "Certificat HTTPS non valide": "Invalid HTTPS certificate",
  "Certificat refusé": "Certificate refused",
  "Ces automatismes viennent d'une version plus récente de Breezone : ils ne s'exécutent pas sur ce serveur. Mettez-le à jour pour les retrouver, ou supprimez-les.":
    "These automations come from a newer version of Breezone: they do not run on this server. Update it to get them back, or delete them.",
  "Ces réglages sont propres à Breezone. Nom Airzone d'origine : « {name} ».":
    "These settings belong to Breezone. Original Airzone name: “{name}”.",
  "Cet appareil": "This device",
  "Breezone prépare cet appareil…": "Breezone is getting this device ready…",
  "Cet appareil n'est pas relié à Breezone.":
    "This device is not linked to Breezone.",
  "La lecture est passée dans un autre onglet": "Playback moved to another tab",
  "Jouer ici": "Play here",
  "Touchez la page pour laisser jouer cet appareil":
    "Touch the page to let this device play",
  "Muette : poussez le crossfader vers {deck} ou montez son volume":
    "Silent: move the crossfader towards {deck} or raise its volume",
  "Ce serveur Breezone ne joint pas le WebServer de cette installation à l'adresse indiquée ({address}). Vérifiez qu'il est allumé et sur le même réseau, ou corrigez son adresse.":
    "This Breezone server does not reach the WebServer of this installation at the address entered ({address}). Check that it is on and on the same network, or correct its address.",
  "Cette scène ne pourra plus être lancée.": "This scene can no longer be run.",
  "Changer de compte": "Change account",
  "Changer de thème": "Change theme",
  "Chaque appareil reste connecté sans redemander le mot de passe. Déconnectez ici un téléphone perdu : il est coupé immédiatement.":
    "Each device stays signed in without asking for the password again. Sign out a lost phone here: it is cut off at once.",
  "Charger plus": "Load more",
  Chaud: "Heating",
  "Chercher et relier": "Search and link",
  "Cherchez le WebServer sur le réseau du serveur (port 3000), ou saisissez son adresse.":
    "Search for the WebServer on the server's network (port 3000), or enter its address.",
  Choisir: "Choose",
  "Choisir l'installation correspondante": "Choose the matching installation",
  "Choisir les installations ({n}/{total})":
    "Choose the installations ({n}/{total})",
  "Clé révoquée": "Key revoked",
  "Commande refusée": "Command refused",
  Commandes: "Commands",
  "Comment ce serveur joint le WebServer Airzone de cette installation (MAC {mac}).":
    "How this server reaches the Airzone WebServer of this installation (MAC {mac}).",
  "Comment ce serveur joint le WebServer Airzone de cette installation.":
    "How this server reaches the Airzone WebServer of this installation.",
  "Comment ce serveur joint-il cette installation de votre compte Airzone ?":
    "How does this server reach this installation of your Airzone account?",
  "Comment ce serveur joint-il cette installation de votre compte Airzone (WebServer {mac}) ?":
    "How does this server reach this installation of your Airzone account (WebServer {mac})?",
  "Comment les autres serveurs Breezone le voient et le joignent. L'adresse publique est celle de votre tunnel Cloudflare (https://…), ou son adresse locale si les deux serveurs sont sur le même réseau.":
    "How other Breezone servers see and reach it. The public address is the one of your Cloudflare tunnel (https://…), or its local address if both servers are on the same network.",
  "Compte :": "Account:",
  "Compte Airzone": "Airzone account",
  "Configurer l'accès local": "Set up local access",
  Confirmation: "Confirmation",
  Confirmer: "Confirm",
  Connecté: "Connected",
  "Connecté le {date} · actif {when}": "Signed in on {date} · active {when}",
  "Connecté maintenant": "Connected now",
  Connectée: "Connected",
  "Connecter et importer": "Connect and import",
  "Connectez votre compte Airzone pour tout importer automatiquement, ou recherchez les WebServers Airzone sur votre réseau.":
    "Connect your Airzone account to import everything automatically, or search for the Airzone WebServers on your network.",
  Connexion: "Connection",
  "Connexion…": "Connecting…",
  Consigne: "Setpoint",
  "Consigne (°)": "Setpoint (°)",
  "Consigne °": "Setpoint °",
  Copier: "Copy",
  "créé le {date}": "created on {date}",
  "Créée(s) automatiquement : {list}": "Created automatically: {list}",
  Créer: "Create",
  "Créer et modifier les programmations Airzone":
    "Create and change Airzone schedules",
  "Créer et modifier les routines": "Create and change routines",
  "Créer le compte": "Create the account",
  "Créer le jeton": "Create the token",
  "Créez le compte administrateur de ce serveur Breezone.":
    "Create the administrator account of this Breezone server.",
  Dans: "In",
  "dans {h} h {m}": "in {h} h {m}",
  "dans {m} min": "in {m} min",
  "dans un instant": "in a moment",
  Déconnecter: "Sign out",
  "Déduit de l'adresse du serveur ; enregistrez-le pour le fixer.":
    "Deduced from the server address; save it to fix it.",
  "Déjà ajouté": "Already added",
  "Déjà pilotée ici": "Already driven here",
  Délier: "Unlink",
  "Délivré à": "Issued to",
  "Demande d'accès": "Access request",
  "Dernière : {when}": "Last: {when}",
  "Dernière connexion {when}": "Last connection {when}",
  "Dernière réponse {when}": "Last answer {when}",
  "Dernière synchro : {when}": "Last sync: {when}",
  "Dernière synchronisation en échec": "Last synchronisation failed",
  Désactivée: "Disabled",
  Déshumidification: "Dry",
  Dimanche: "Sunday",
  Droit: "Permission",
  "droits limités": "limited rights",
  "du {date}": "from {date}",
  "E-mail Airzone": "Airzone e-mail",
  Échec: "Failed",
  "Émis par": "Issued by",
  "Empreinte SHA-256": "SHA-256 fingerprint",
  "En attente": "Waiting",
  "En attente d'acceptation": "Waiting for approval",
  "En attente de votre réponse": "Waiting for your answer",
  "En attente des données du WebServer…": "Waiting for WebServer data…",
  "En demande": "Demanding",
  "En retour de l'invitation de « {name} ».":
    "In return for the invitation of “{name}”.",
  "En semaine": "Weekdays",
  "Enregistré dans les réglages.": "Saved in the settings.",
  "Enregistrée dans votre compte Airzone, qui l'exécute — comme si vous l'aviez créée dans l'application Airzone.":
    "Saved in your Airzone account, which runs it — as if you had created it in the Airzone app.",
  Enregistrer: "Save",
  "Enregistrer et tester": "Save and test",
  "Enregistrer l'adresse": "Save the address",
  "Envoi à Airzone…": "Sending to Airzone…",
  "Envoi en cours": "Sending",
  Erreur: "Error",
  "et {n} autre": "and {n} other",
  "et {n} autres": "and {n} others",
  "État des centrales Airzone et journal en temps réel.":
    "State of the Airzone units and live log.",
  Éteindre: "Switch off",
  éteindre: "switch off",
  Éteinte: "Off",
  "ex. 192.168.1.0/24": "e.g. 192.168.1.0/24",
  "ex. Étage": "e.g. Upstairs",
  "ex. Je pars": "e.g. Leaving",
  "ex. Réveil": "e.g. Wake-up",
  "Examiner le certificat": "Review the certificate",
  Expiré: "Expired",
  "expire le {date}": "expires on {date}",
  "Facultatif. Le pilotage n'utilise jamais le cloud : Breezone y lit seulement vos installations (nom, ville), vos groupes de zones et leur ordre, crée automatiquement les installations trouvées sur ce réseau, puis resynchronise chaque jour sans écraser vos personnalisations.":
    "Optional. Driving never uses the cloud: Breezone only reads your installations there (name, city), your zone groups and their order, creates the installations found on this network automatically, then synchronises again every day without overwriting your customisations.",
  "Faire confiance à ce certificat": "Trust this certificate",
  "Faites confiance à ce certificat seulement si vous savez pourquoi il n'est pas valide (par exemple un certificat du NAS qui ne couvre pas ce nom). Pour en être sûr, comparez l'empreinte avec celle affichée par votre navigateur sur cette adresse. Breezone n'acceptera ensuite que ce certificat précis et vous redemandera votre accord s'il change.":
    "Only trust this certificate if you know why it is not valid (for example a NAS certificate that does not cover this name). To be sure, compare the fingerprint with the one your browser shows for this address. Breezone will then accept only this exact certificate and will ask you again if it changes.",
  Fermer: "Close",
  "firmware {v}": "firmware {v}",
  Froid: "Cooling",
  "Groupe (étage, pièce…)": "Group (floor, room…)",
  "Groupe {name}": "Group {name}",
  Heure: "Time",
  Historique: "History",
  "Hors ligne": "Offline",
  "https://breezone.mondomaine.fr ou http://192.168.1.20:8427":
    "https://breezone.mydomain.com or http://192.168.1.20:8427",
  Humidité: "Humidity",
  Identifiant: "User name",
  "Identifiant ou mot de passe incorrect": "Wrong user name or password",
  "Identifiants non mémorisés": "Credentials not remembered",
  "Il n'a pas accepté le partage réciproque.":
    "It did not accept the reciprocal share.",
  "Il vous partage aussi ses installations : elles apparaîtront dans « Quels serveurs partagent avec celui-ci » dès que vous accepterez.":
    "It also shares its installations with you: they will show under “Which servers share with this one” as soon as you accept.",
  "Importées de votre compte Airzone, avec la façon dont ce serveur joint leur WebServer.":
    "Imported from your Airzone account, with the way this server reaches their WebServer.",
  "Importer depuis Airzone": "Import from Airzone",
  "Inchangée ({date})": "Unchanged ({date})",
  "Indiquez-le (ex. 192.168.1.0/24).": "Enter it (e.g. 192.168.1.0/24).",
  Injoignable: "Unreachable",
  Installation: "Installation",
  "Installation ajoutée": "Installation added",
  "Installation de ce serveur": "Installation of this server",
  "Installation jointe": "Installation joined",
  "Installation modifiée": "Installation changed",
  "Installation non jointe": "Installation not joined",
  "Installation supprimée": "Installation deleted",
  Installations: "Installations",
  "Installations affichées mises à jour": "Shown installations updated",
  "Installations que « {name} » partage avec ce serveur : cochez celles à afficher ici. Celles qu'il partagera plus tard seront affichées jusqu'à ce que vous les décochiez.":
    "Installations “{name}” shares with this server: check the ones to show here. Those it shares later will be shown until you uncheck them.",
  "Invitation expirée : supprimez-la et créez-en une nouvelle":
    "Invitation expired: delete it and create a new one",
  "Invitation non utilisée": "Unused invitation",
  "Invitation valable jusqu'à {date}": "Invitation valid until {date}",
  jamais: "never",
  "Jamais connecté": "Never connected",
  "Jamais joint": "Never reached",
  "Jeton copié": "Token copied",
  "Jeton d'invitation": "Invitation token",
  "Jeton d'invitation · {label}": "Invitation token · {label}",
  Jeudi: "Thursday",
  "Joint par ce serveur": "Reached by this server",
  "Jointe via le serveur {name}": "Joined through server {name}",
  Jours: "Days",
  "Jusqu'à révocation": "Until revoked",
  "L'autre serveur perd l'accès à ces installations immédiatement.":
    "The other server loses access to these installations at once.",
  "L'autre serveur pourra aussi vous partager ses installations : elles apparaîtront dans « Quels serveurs partagent avec celui-ci » une fois la demande acceptée.":
    "The other server may also share its installations with you: they will show under “Which servers share with this one” once the request is accepted.",
  "L'installation est sur un autre site, pilotée par le serveur Breezone installé là-bas. Sur ce serveur : Réglages › Serveurs › Nouveau partage, puis ajoutez son jeton ici. Les installations partagées sont reconnues automatiquement (même WebServer).":
    "The installation is on another site, driven by the Breezone server installed there. On that server: Settings › Servers › New share, then add its token here. Shared installations are recognised automatically (same WebServer).",
  "La programmation est supprimée de votre compte Airzone.":
    "The schedule is deleted from your Airzone account.",
  "La synchronisation s'arrête. Vos installations et groupes restent dans Breezone.":
    "Synchronisation stops. Your installations and groups stay in Breezone.",
  "Lancée à la demande et exécutée par le serveur Breezone. Chaque action peut attendre (« après 2 h »). Pour une heure fixe, créez une programmation.":
    "Started on demand and run by the Breezone server. Each action can wait (“after 2 h”). For a fixed time, create a schedule.",
  Lancer: "Run",
  Langue: "Language",
  "Le mode s'applique à toutes les zones du système (réglé sur la zone maître).":
    "The mode applies to every zone of the system (set on the master zone).",
  "Le mode s'applique à toutes les zones du système.":
    "The mode applies to every zone of the system.",
  "Le mot de passe n'est pas mémorisé : saisissez-le pour synchroniser.":
    "The password is not remembered: enter it to synchronise.",
  "le réseau": "the network",
  "Le réseau du serveur n'est pas défini : indiquez l'adresse du WebServer, ou définissez le réseau en haut de la page.":
    "The server's network is not set: enter the WebServer address, or set the network at the top of the page.",
  "Le serveur « {name} » demande l'accès{from}{when}. Acceptez seulement si c'est bien vous qui venez d'utiliser l'invitation.":
    "Server “{name}” asks for access{from}{when}. Only accept if you just used the invitation yourself.",
  "Le serveur {node} ne transmet pas cette installation : {error}":
    "Server {node} does not relay this installation: {error}",
  "Le serveur tourne dans un conteneur et ne peut pas le deviner : indiquez-le (ex. 192.168.1.0/24).":
    "The server runs in a container and cannot guess it: enter it (e.g. 192.168.1.0/24).",
  "Le WebServer {address} ne répond pas : {error}":
    "WebServer {address} does not answer: {error}",
  "Le WebServer est sur le même réseau que ce serveur. Breezone vérifie qu'il s'agit bien de celui de cette installation (adresse MAC).":
    "The WebServer is on the same network as this server. Breezone checks that it is the one of this installation (MAC address).",
  "Le week-end": "Weekends",
  "Lecture et pilotage": "Read and control",
  "Lecture seule": "Read-only",
  "Lecture seule : vous pouvez consulter cette installation, pas la piloter.":
    "Read-only: you can view this installation, not drive it.",
  "Les installations ajoutées plus tard ne sont données à personne : revenez ici pour les attribuer.":
    "Installations added later are given to nobody: come back here to give them.",
  "Les mots de passe ne correspondent pas": "The passwords do not match",
  "Les serveurs d'autres sites qui partagent une partie d'eux-mêmes avec celui-ci : vous la pilotez d'ici, sans VPN. Les serveurs se parlent entre eux ; la clé n'arrive jamais sur les téléphones.":
    "The servers of other sites that share part of themselves with this one: you drive it from here, without a VPN. The servers talk to each other; the key never reaches the phones.",
  "Les WebServers Airzone que ce serveur Breezone joint directement (un WebServer = une installation).":
    "The Airzone WebServers this Breezone server reaches directly (one WebServer = one installation).",
  "Lien retiré": "Link removed",
  "lui-même (auto-signé)": "itself (self-signed)",
  Lundi: "Monday",
  Maison: "Home",
  "Maison de Camille": "Camille's house",
  Mardi: "Tuesday",
  "Mémoriser (chiffré) pour la synchro quotidienne":
    "Remember (encrypted) for the daily sync",
  Mercredi: "Wednesday",
  "Mes installations": "My installations",
  "Minuterie : {label}": "Timer: {label}",
  "Minuterie annulée": "Timer cancelled",
  Minuteries: "Timers",
  "Mise(s) à jour : {list}": "Updated: {list}",
  Mode: "Mode",
  "Mode {mode} appliqué": "{mode} mode applied",
  "Mode {mode} appliqué à tout le système":
    "{mode} mode applied to the whole system",
  "Mode {mode} appliqué au système {id}": "{mode} mode applied to system {id}",
  "Mode inchangé": "Mode unchanged",
  Modifier: "Edit",
  "Modifier l'installation": "Edit the installation",
  "Modifier la programmation": "Edit the schedule",
  "Modifier la scène": "Edit the scene",
  "Modifier le partage": "Edit the share",
  "Mon compte": "My account",
  Monter: "Raise",
  "Mot de passe": "Password",
  "Mot de passe (8 caractères min.)": "Password (8 characters min.)",
  "Mot de passe actuel": "Current password",
  "Mot de passe Airzone": "Airzone password",
  "Mot de passe modifié — vos autres appareils ont été déconnectés":
    "Password changed — your other devices were signed out",
  Nom: "Name",
  "Nom affiché": "Displayed name",
  Non: "No",
  "Non défini": "Not set",
  "Non jointe": "Not joined",
  "Non jointe(s) depuis ce serveur : {list}":
    "Not joined from this server: {list}",
  "Nouveau mot de passe": "New password",
  "Nouveau mot de passe pour {name}": "New password for {name}",
  "Nouveau partage": "New share",
  "Nouvel utilisateur": "New user",
  Nouvelle: "New",
  "Nouvelle programmation": "New schedule",
  "Nouvelle scène": "New scene",
  "Ordre dans le groupe": "Order in the group",
  Oublier: "Forget",
  "Oublier le compte Airzone ?": "Forget the Airzone account?",
  "Par dates": "By dates",
  "Partage expiré": "Share expired",
  "Partage modifié": "Share changed",
  "Partage réciproque": "Reciprocal share",
  "Partage révoqué": "Share revoked",
  "Partager aussi mes installations avec « {name} »":
    "Also share my installations with “{name}”",
  "Pas de réponse": "No answer",
  "Pas encore assez de relevés : ils s'accumulent toutes les 5 minutes.":
    "Not enough readings yet: they accumulate every 5 minutes.",
  "Passer en mode {mode} ?": "Switch to {mode} mode?",
  Personnaliser: "Customise",
  "Personnaliser la zone": "Customise the zone",
  Pilotage: "Control",
  "Pilotée ici": "Driven here",
  "Plusieurs actions lancées d'un geste ; chacune peut attendre (ex. éteindre le salon tout de suite, l'étage après 2 h).":
    "Several actions started at once; each one can wait (e.g. switch the living room off right away, upstairs after 2 h).",
  Port: "Port",
  "Pour qui": "For whom",
  "Programmation enregistrée chez Airzone": "Schedule saved on Airzone",
  "Programmation supprimée chez Airzone": "Schedule deleted on Airzone",
  Programmations: "Schedules",
  "Programmations Airzone": "Airzone schedules",
  Programmer: "Schedule",
  "Proposer à l'autre serveur de partager aussi ses installations avec celui-ci. Il choisira lesquelles en ajoutant le jeton ; elles apparaîtront ici quand vous accepterez sa demande.":
    "Offer the other server to share its installations with this one too. It will choose which ones when adding the token; they will show here when you accept its request.",
  Quand: "When",
  "Recherche sur {subnet}": "Searching {subnet}",
  Rechercher: "Search",
  "Rechercher sur le réseau": "Search the network",
  Réciproque: "Reciprocal",
  "Reconnexion…": "Reconnecting…",
  Refusé: "Refused",
  "Refusé si son WebServer (adresse MAC) n'est pas celui de cette installation.":
    "Refused if its WebServer (MAC address) is not the one of this installation.",
  Refuser: "Refuse",
  "Refuser la demande de « {name} » ?": "Refuse the request of “{name}”?",
  Réglages: "Settings",
  Serveurs: "Servers",
  "Quels serveurs partagent avec celui-ci": "Which servers share with this one",
  "Réglages de l'installation": "Installation settings",
  Relier: "Link",
  "Relier « {name} »": "Link “{name}”",
  "Relier « {name} » à Airzone": "Link “{name}” to Airzone",
  "Renommer et regrouper les zones": "Rename and regroup the zones",
  "Renseignez d'abord l'adresse publique de ce serveur (Réglages › Serveurs › Ce serveur) : l'autre serveur en a besoin pour le joindre.":
    "First set the public address of this server (Settings › Servers › This server): the other server needs it to reach it.",
  "Réseau de ce serveur": "This server's network",
  "Réseau du serveur : {subnet}": "Server network: {subnet}",
  "Réseau du serveur : automatique": "Server network: automatic",
  "Réseau local à renseigner": "Local network to set",
  "Rétablir la vérification habituelle": "Restore the usual check",
  "Rétablir la vérification HTTPS habituelle ?":
    "Restore the usual HTTPS check?",
  Retirer: "Remove",
  "Retirer « {name} » ?": "Remove “{name}”?",
  Retour: "Back",
  Révoquer: "Revoke",
  "Révoquer « {name} » ?": "Revoke “{name}”?",
  "Rien pour le moment.": "Nothing yet.",
  Rôle: "Role",
  Routines: "Routines",
  "Routines Airzone": "Airzone routines",
  "Saisir l'adresse": "Enter the address",
  Samedi: "Saturday",
  "Scène créée": "Scene created",
  "Scène modifiée": "Scene changed",
  Scènes: "Scenes",
  "Se connecter": "Sign in",
  "Se déconnecter": "Sign out",
  Sécurité: "Security",
  "serveur « {name} »": "server “{name}”",
  "Serveur « {name} » ajouté : acceptez la demande sur ce serveur pour voir ses installations":
    "Server “{name}” added: accept the request on that server to see its installations",
  "Serveur Breezone {version}": "Breezone server {version}",
  "Serveur enregistré": "Server saved",
  "Ses installations apparaîtront quand « {name} » aura accepté la demande (Réglages › Serveurs sur ce serveur)":
    "Its installations will show when “{name}” has accepted the request (Settings › Servers on that server)",
  "Ses installations disparaîtront de ce serveur (historique local compris). Pensez à révoquer le partage sur l'autre serveur.":
    "Its installations will disappear from this server (local history included). Remember to revoke the share on the other server.",
  "Son historique et ses réglages Breezone seront supprimés.":
    "Its history and Breezone settings will be deleted.",
  "Son historique et ses réglages Breezone seront supprimés. Le WebServer n'est pas modifié.":
    "Its history and Breezone settings will be deleted. The WebServer is not changed.",
  "Son WebServer est sur le même réseau":
    "Its WebServer is on the same network",
  Supprimer: "Delete",
  "Supprimer « {name} » ?": "Delete “{name}”?",
  "Supprimer {name} ?": "Delete {name}?",
  Sur: "On",
  "Sur l'autre serveur Breezone : Réglages › Serveurs › Ajouter, puis collez ce jeton (ou scannez le QR code avec l'application). Il est utilisable une seule fois, pendant 15 minutes, et ne contient aucune clé d'accès. Vous devrez ensuite accepter la demande ici, dans « À qui ce serveur est partagé ».":
    "On the other Breezone server: Settings › Servers › Add, then paste this token (or scan the QR code with the app). It can be used only once, for 15 minutes, and holds no access key. You will then have to accept the request here, in “Who this server is shared with”.",
  "Sur le serveur de l'autre site : Réglages › Serveurs › Nouveau partage. Collez ici le jeton obtenu (valable 15 minutes, une seule fois), puis acceptez la demande sur ce serveur-là. Ses installations apparaîtront alors ici. Les deux serveurs se reconnaissent ensuite par une signature : aucune clé ne circule.":
    "On the server of the other site: Settings › Servers › New share. Paste the token here (valid 15 minutes, once), then accept the request on that server. Its installations will then show here. Both servers then recognise each other by a signature: no key travels.",
  "Synchro quotidienne": "Daily sync",
  "Synchronisation terminée": "Synchronisation done",
  "Synchroniser maintenant": "Synchronise now",
  Système: "System",
  "Système {id}": "System {id}",
  Température: "Temperature",
  "Temps réel": "Live",
  Terminé: "Done",
  Tester: "Test",
  "Tous les droits sur cette installation, y compris ses réglages (adresse, lien Airzone, suppression).":
    "Every right on this installation, including its settings (address, Airzone link, deletion).",
  "Tous les jours": "Every day",
  "Tous ses appareils seront déconnectés.":
    "All their devices will be signed out.",
  Tout: "All",
  "Tout allumer": "Switch all on",
  "Tout de suite": "Right away",
  "Tout éteindre": "Switch all off",
  "Toutes les installations": "All installations",
  "Toutes les installations du compte Airzone sont déjà reliées.":
    "All the installations of the Airzone account are already linked.",
  "Toutes les zones": "All zones",
  "Un administrateur doit d'abord ajouter une installation.":
    "An administrator must first add an installation.",
  "Un administrateur voit et pilote toutes les installations.":
    "An administrator sees and drives every installation.",
  Utilisateur: "User",
  "Utilisateur créé": "User created",
  "Utilisateur modifié": "User changed",
  Utilisateurs: "Users",
  Valable: "Valid",
  "Valable pour": "Valid for",
  Validité: "Validity",
  Veille: "Sleep",
  Vendredi: "Friday",
  Ventilation: "Fan",
  "Vérification HTTPS habituelle rétablie": "Usual HTTPS check restored",
  "via {name}": "via {name}",
  "Via {name}": "Via {name}",
  "Via un autre serveur": "Through another server",
  "via un autre serveur Breezone": "through another Breezone server",
  "Vide = l'adresse publique de ce serveur. HTTP n'est accepté que vers une adresse locale.":
    "Empty = the public address of this server. HTTP is only accepted towards a local address.",
  "vide = recherche": "empty = search",
  "vide = recherche sur {subnet}": "empty = search {subnet}",
  "Vos installations": "Your installations",
  "Vos installations Airzone": "Your Airzone installations",
  "Vos installations et groupes restent dans Breezone.":
    "Your installations and groups stay in Breezone.",
  "Vous resterez connecté sur cet appareil.":
    "You will stay signed in on this device.",
  "vue {when}": "seen {when}",
  "WebServer joignable": "WebServer reachable",
  "WebServers sur le réseau de ce serveur":
    "WebServers on this server's network",
  Zone: "Zone",
  "Zone {id}": "Zone {id}",
  "Zone introuvable.": "Zone not found.",
  "Zone mise à jour": "Zone updated",
  Zones: "Zones",
  "Min – max": "Min – max",
  Confort: "Comfort",
  "Confort jour par jour": "Comfort day by day",
  "Part du temps allumée où la température est à ±0,5° de la consigne":
    "Share of the time on with the temperature within ±0.5° of the setpoint",
  "Allumée, par jour": "On, per day",
  "En demande, par jour": "In demand, per day",
  "Enregistrer le temps de demande des zones":
    "Record the demand time of the zones",
  "Durée pendant laquelle chaque zone demande du chaud ou du froid, gardée avec l'historique. Les serveurs à qui l'installation est partagée suivent ce réglage.":
    "How long each zone asks for heat or cold, kept with the history. The servers the installation is shared with follow this setting.",
  "Température sur 24 h : de {min} à {max}":
    "Temperature over 24 h: {min} to {max}",
  Moyenne: "Moderate",
  "Température moyenne": "Mean temperature",
  "Qualité de l'air": "Air quality",
  "Purification arrêtée": "Purification off",
  "Purification en marche": "Purification on",
  "Purification automatique": "Automatic purification",
  Maintenant: "Now",
  "Pas de mesure": "No measure",
  "Air de bonne qualité": "Good air quality",
  "du temps mesuré sur la période": "of the measured time over the period",
  "Qualité de l'air : {level}": "Air quality: {level}",
  Bonne: "Good",
  Mauvaise: "Poor",
  "Humidité moyenne": "Mean humidity",
  "Mesurée par le thermostat de la zone ; heure par heure dans l'historique":
    "Measured by the zone's thermostat; hour by hour in the history",
  "Glissez les poignées sous le graphique pour zoomer, touchez la légende pour masquer une courbe":
    "Drag the handles under the chart to zoom, tap the legend to hide a curve",
  Périodes: "Periods",
  Période: "Period",
  Chauffage: "Heating",
  Refroidissement: "Cooling",
  "Chauffage et refroidissement estimés d'après l'écart à la consigne : enregistrez le temps de demande de l'installation pour les mesurer.":
    "Heating and cooling estimated from the gap to the setpoint: record the demand time of the installation to measure them.",
  "Breezone {version} disponible": "Breezone {version} available",
  "Les mises à jour depuis l'interface sont désactivées sur ce serveur (BREEZONE_SELF_UPDATE=false).":
    "Updates from the web UI are turned off on this server (BREEZONE_SELF_UPDATE=false).",
  "Breezone ne publie pas de version pour ce système : mettez à jour l'image Docker.":
    "Breezone publishes no build for this system: update the Docker image.",
  "Ce serveur est une version de développement : mettez-le à jour depuis les sources.":
    "This server is a development build: update it from the sources.",
  "Les fichiers de cette version ne sont pas encore publiés : réessayez dans quelques minutes.":
    "The files of this version are not published yet: try again in a few minutes.",
  "Cette version n'a pas démarré sur ce serveur : elle n'est plus proposée. Mettez à jour l'image Docker, ou attendez la suivante.":
    "This version did not start on this server: it is no longer offered. Update the Docker image, or wait for the next one.",
  "Breezone {version} est installé": "Breezone {version} is installed",
  "Breezone est à jour": "Breezone is up to date",
  bêta: "beta",
  "confort thermique": "heating & cooling",
  volets: "shutters",
  "orientation des lames": "slat tilt",
  lumières: "lights",
  énergie: "energy",
  recharge: "charging",
  piscine: "pool",
  "suivi en direct": "live updates",
  pilotage: "control",
  "programmations Airzone": "Airzone schedules",
  "échange des versions": "version exchange",
  "Fonctions limitées": "Limited features",
  "À mettre à jour": "Needs an update",
  "Les deux serveurs ne se comprennent plus : mettez à jour le plus ancien.":
    "The two servers no longer understand each other: update the older one.",
  "Pas encore sur « {name} » : {list}. Mettez-le à jour.":
    "Not on “{name}” yet: {list}. Update it.",
  "« {name} » sait aussi : {list}. Mettez à jour ce serveur pour en profiter.":
    "“{name}” can also do: {list}. Update this server to use it.",
  "Réseau (général)": "Grid (whole home)",
  "Production solaire": "Solar production",
  Batterie: "Battery",
  "Consommation de…": "Consumption of…",
  Désactivé: "Disabled",
  allumé: "on",
  éteint: "off",
  "{value} consommés": "{value} consumed",
  "{value} injectés": "{value} returned",
  Indisponible: "Unavailable",
  Mesure: "Measures",
  "Autres usages": "Other uses",
  "Libellé dans Énergie": "Name on the Energy page",
  "Pièce : {name}": "Room: {name}",
  "« {name} » retiré": "“{name}” removed",
  "Ses appareils disparaissent de Breezone, avec leurs réglages. Le matériel n'est pas modifié.":
    "Its devices leave Breezone, with their settings. The hardware is not changed.",
  "Aucun appareil lu pour l'instant.": "No device read yet.",
  "« {name} » ajouté": "“{name}” added",
  "« {name} » ajouté, mais ne répond pas pour l'instant":
    "“{name}” added, but it does not answer for now",
  "Non pris en charge": "Not supported",
  "Ajouter un module": "Add a module",
  Réseau: "Network",
  "Recherche sur le réseau… (quelques secondes)":
    "Searching the network… (a few seconds)",
  "Aucun produit trouvé sur {subnet}.": "No product found on {subnet}.",
  Modules: "Modules",
  "Mettre à jour automatiquement": "Update automatically",
  "Breezone cherche une nouvelle version toutes les heures et l'installe seul, avec une sauvegarde de la base. Les modules incompatibles sont remplacés ou désactivés.":
    "Breezone looks for a new version every hour and installs it on its own, after backing up the database. Incompatible modules are replaced or disabled.",
  "Breezone cherche une nouvelle version toutes les heures, sur son dépôt officiel.":
    "Breezone looks for a new version every hour, on its official repository.",
  "Recevoir les versions bêta": "Receive beta versions",
  "Les nouveautés avant tout le monde, avec un risque de défauts. Si une bêta ne démarre pas, Breezone revient seul à la version d'avant.":
    "New features before everyone else, with a risk of bugs. If a beta does not start, Breezone goes back to the previous version on its own.",
  "Ce serveur reste sur cette bêta jusqu'à la prochaine version stable : revenir en arrière n'est pas possible, la base de données a pu évoluer.":
    "This server stays on this beta until the next stable version: going back is not possible, the database may have changed.",
  "C'est une version bêta : une fois installée, ce serveur ne pourra revenir qu'à une version plus récente.":
    "This is a beta version: once installed, this server can only move to a newer version.",
  "La mise à jour vers Breezone {version} a été annulée":
    "The update to Breezone {version} was undone",
  "Cette version n'a pas démarré : Breezone est revenu à la version {to}, avec la base de données d'avant la mise à jour.":
    "This version did not start: Breezone went back to version {to}, with the database from before the update.",
  "Version de Breezone": "Breezone version",
  "Dernière recherche de mise à jour : {when}":
    "Last check for updates: {when}",
  "Breezone cherche une nouvelle version une fois par jour, sur son dépôt officiel.":
    "Breezone looks for a new version once a day, on its official repository.",
  "Version installée": "Installed version",
  "Dernière version publiée": "Latest release",
  "Rechercher une mise à jour": "Check for updates",
  "Breezone {version} est disponible": "Breezone {version} is available",
  "Le serveur et l'interface web sont mis à jour ensemble. Les applications mobiles se mettent à jour par leur magasin.":
    "The server and the web UI are updated together. The mobile apps update through their store.",
  "Téléchargement…": "Downloading…",
  "Vérification de la signature, installation et sauvegarde de la base…":
    "Checking the signature, installing and backing up the database…",
  "Le serveur ne répond pas encore. S'il ne revient pas, redémarrez le conteneur : la version précédente reprendra automatiquement.":
    "The server does not answer yet. If it does not come back, restart the container: the previous version will resume on its own.",
  "Redémarrage sur la nouvelle version : la page se rechargera d'elle-même.":
    "Restarting on the new version: the page will reload by itself.",
  "La mise à jour a échoué": "The update failed",
  "Breezone n'a pas changé de version.": "Breezone did not change version.",
  "Avec Docker, vous pouvez aussi mettre à jour l'image : « docker compose pull && docker compose up -d », ou depuis votre gestionnaire de conteneurs.":
    "With Docker, you can also update the image: “docker compose pull && docker compose up -d”, or from your container manager.",
  "Mettre à jour vers {version}": "Update to {version}",
  "Notes de version": "Release notes",
  "Mettre à jour vers Breezone {version} ?": "Update to Breezone {version}?",
  "Breezone télécharge cette version depuis son dépôt officiel, vérifie sa signature, sauvegarde la base de données puis redémarre : quelques secondes d'interruption. Si la nouvelle version ne démarre pas, Breezone revient seul à la version actuelle.":
    "Breezone downloads this version from its official repository, checks its signature, backs up the database, then restarts: a few seconds of interruption. If the new version does not start, Breezone goes back to the current one by itself.",
  Énergie: "Energy",
  "Réseau (toute la maison)": "Grid (whole home)",
  Consommation: "Consumption",
  Production: "Production",
  "dont {kwh} solaires": "of which {kwh} solar",
  "{kwh} injectés": "{kwh} returned",
  "tirés du réseau": "drawn from the grid",
  Autoconsommation: "Self-consumption",
  "de la production utilisée sur place": "of the production used on site",
  Autonomie: "Self-sufficiency",
  "de la consommation couverte": "of the consumption covered",
  "restitués · {kwh} chargés": "released · {kwh} charged",
  Solaire: "Solar",
  "au repos": "idle",
  "en charge": "charging",
  restitue: "discharging",
  injectés: "returned",
  "En ce moment": "Right now",
  "Mis à jour toutes les 5 s · les points vont dans le sens de l'énergie":
    "Updated every 5 s · the dots move the way the energy goes",
  "Surplus {power}": "Surplus {power}",
  "{share} couverts": "{share} covered",
  "Réseau (+ tiré / − injecté)": "Grid (+ drawn / − returned)",
  "Batterie (+ charge / − restitue)": "Battery (+ charging / − discharging)",
  "Aujourd'hui": "Today",
  "Puissance toutes les 15 minutes": "Power every 15 minutes",
  "Jour précédent": "Previous day",
  "Jour suivant": "Next day",
  "Pas encore de relevés ce jour-là : ils s'accumulent toutes les 5 minutes.":
    "No readings that day yet: they build up every 5 minutes.",
  Injecté: "Returned",
  "Par jour": "Per day",
  "Où va l'énergie": "Where the energy goes",
  "Consommation du jour par usage": "Today's consumption by use",
  "Consommation de la période par usage": "Consumption over the period by use",
  "Rien de mesuré sur la période.": "Nothing measured over the period.",
  "Non affectée": "Not assigned",
  "Consommation de {name}": "Consumption of {name}",
  "Appareils mesurés": "Measured devices",
  "Affecter les voies": "Assign the channels",
  "Phase {p}": "Phase {p}",
  Usage: "Use",
  Puissance: "Power",
  Relais: "Relay",
  "Relais de {name}": "Relay of {name}",
  "Aucune mesure d'énergie": "No energy measure",
  "Ajoutez un compteur (Shelly Pro 3EM, Pro EM, prise…) dans Réglages › Modules, puis dites ce que mesure chaque voie : le réseau, la production solaire, ou la consommation d'un appareil.":
    "Add a meter (Shelly Pro 3EM, Pro EM, plug…) in Settings › Modules, then say what each channel measures: the grid, the solar production, or the consumption of a device.",
  "Ouvrir Réglages › Modules": "Open Settings › Modules",
  Jour: "Day",
  "7 jours": "7 days",
  "30 jours": "30 days",
  "{n} mesure": "{n} measure",
  "{n} mesures": "{n} measures",
  "Réseau électrique": "Grid",
  Recharge: "Charging",
  "{value} cette session": "{value} this session",
  "Ou par son adresse": "Or by its address",
  Produit: "Product",
  Disponible: "Available",
  "Câble branché": "Cable plugged in",
  "En charge": "Charging",
  Défaut: "Fault",
  "En pause": "Paused",
  Intensité: "Current",
  "Intensité maximale": "Maximum current",
  "La borne adapte l'intensité selon sa propre pince (mode dynamique).":
    "The charger adapts the current from its own clamp (dynamic mode).",
  "Énergie à ajouter": "Energy to add",
  "Puissance de charge": "Charging power",
  "Dernières 24 heures": "Last 24 hours",
  "Session : {duration}": "Session: {duration}",
  "Aucune session en cours": "No session in progress",
  Verrouillée: "Locked",
  Arrêter: "Stop",
  "Énergie ajoutée": "Energy added",
  "arrêt à {kwh}": "stops at {kwh}",
  "réglée par la borne": "set by the charger",
  "maximum fixé par Breezone": "maximum set by Breezone",
  "Aucune borne": "No charger",
  "Ajoutez votre borne (V2C Trydan) dans Réglages › Modules : Breezone la trouve sur le réseau.":
    "Add your charger (V2C Trydan) in Settings › Modules: Breezone finds it on the network.",
  "Véhicule branché": "Vehicle plugged in",
  "Aucun véhicule branché": "No vehicle plugged in",
  "{value} aujourd'hui": "{value} today",
  "{kwh} aujourd'hui": "{kwh} today",
  "{n} panneau": "{n} panel",
  "{n} panneaux": "{n} panels",
  "Aucune installation : connectez votre compte Airzone (onglet « Compte Airzone » ci-dessus), ou ajoutez-en une.":
    "No installation: connect your Airzone account (“Airzone account” tab above), or add one.",
  "1 appareil": "1 device",
  "{n} appareils": "{n} devices",
  "1 installation": "1 installation",
  "« {name} » répond": "“{name}” answers",
  "API HTTP locale de la borne : aucun compte ni réglage dans V2C Cloud":
    "Local HTTP API of the charger: no account or setting in V2C Cloud",
  "API RPC locale du Shelly : aucun compte Shelly Cloud nécessaire":
    "Local RPC API of the Shelly: no Shelly Cloud account needed",
  "Breezone désactive le mode dynamique de la borne et règle lui-même l'intensité.":
    "Breezone turns the charger's dynamic mode off and sets the current itself.",
  "Breezone ne fait que lire : utile si la borne a déjà sa pince de mesure et que ses réglages vous conviennent.":
    "Breezone only reads: useful if the charger already has its clamp and its settings suit you.",
  "Ce que fait le module": "What the module does",
  "Confort thermique · intégré à Breezone":
    "Heating & cooling · built into Breezone",
  "Dernier relevé": "Last reading",
  Écrit: "Writes",
  "état, véhicule branché, puissance, énergie et durée de la session, intensité, pause, verrou":
    "state, vehicle plugged in, power, session energy and duration, current, pause, lock",
  État: "State",
  Firmware: "Firmware",
  "intensité (6 à 32 A), lancement et arrêt de la charge, verrou, mode dynamique":
    "current (6 to 32 A), start and stop of the charge, lock, dynamic mode",
  "L'API locale de la Trydan n'a pas de mot de passe : tout appareil du réseau local peut la piloter. Réservez-lui une adresse IP fixe (bail DHCP) ; si elle change, « Rechercher » retrouve la borne.":
    "The Trydan's local API has no password: any device on the local network can drive it. Reserve it a fixed IP address (DHCP lease); if it changes, “Search” finds the charger again.",
  "La borne (mode dynamique V2C)": "The charger (V2C dynamic mode)",
  "La Trydan a son propre mode solaire (« dynamique ») : un seul des deux doit piloter.":
    "The Trydan has its own solar mode (“dynamic”): only one of the two must drive it.",
  Lu: "Reads",
  "marche et arrêt des relais": "relays on and off",
  "Nommez chaque appareil et dites ce que mesure chaque voie : la page Énergie s'en sert.":
    "Name each device and say what each channel measures: the energy page uses it.",
  "Protocole local de la clé Wi-Fi (port 10081) : aucun compte S-Miles Cloud nécessaire":
    "Local protocol of the Wi-Fi stick (port 10081): no S-Miles Cloud account needed",
  "puissance, tension, fréquence, température et production de chaque micro-onduleur ; puissance et production de chaque panneau":
    "power, voltage, frequency, temperature and production of each micro-inverter; power and production of each panel",
  "puissance, tension, intensité, énergie consommée et injectée de chaque voie ; état des relais":
    "power, voltage, current, energy consumed and returned on each channel; relay state",
  "Qui règle l'intensité ?": "Who sets the current?",
  Relevé: "Reading",
  "rien : lecture seule": "nothing: read only",
  "toutes les 30 s (la clé supporte mal les relevés fréquents)":
    "every 30 s (the stick copes badly with frequent readings)",
  "toutes les 5 s": "every 5 s",
  "Service de télécommande d'Android TV (ports 6466 et 6467, comme l'application Google TV) : appairé avec le code affiché sur le téléviseur, sans compte Google":
    "Android TV's remote service (ports 6466 and 6467, as the Google TV app): paired with the code the TV shows, without a Google account",
  "allumé ou en veille, volume, son coupé, application en cours":
    "on or in standby, volume, muted, current app",
  "marche et arrêt, volume, son coupé, application à lancer, touches de la télécommande":
    "on and off, volume, mute, app to launch, remote keys",
  "Le téléviseur ne dit pas quelle entrée il affiche, ni la liste de ses applications : Breezone propose les plus courantes. En veille profonde il n'est plus joignable : pour le rallumer depuis Breezone, gardez son service réseau actif en veille (TCL : Réglages › Système › Alimentation › « Service sans écran »).":
    "The TV tells neither the input it shows nor the list of its apps: Breezone offers the most common ones. In deep standby it can no longer be reached: to turn it on from Breezone, keep its network service on in standby (TCL: Settings › System › Power › « Screenless service »).",
  "Surplus solaire": "Solar surplus",
  "Puissance de charge et surplus solaire disponible":
    "Charging power and available solar surplus",
  "Réglages de la borne": "Charger settings",
  "Intensité maximale demandée par Breezone pendant la charge":
    "Maximum current Breezone asks for while charging",
  "Plage de la borne : {min}–{max} A": "Charger range: {min}–{max} A",
  "Réglages du module ›": "Module settings ›",
  "États de la borne": "Charger states",
  "Vocabulaire commun à toutes les bornes, quel que soit le protocole":
    "Shared by every charger, whatever its protocol",
  Objectif: "Goal",
  restants: "left",
  aucun: "none",
  "Fin estimée": "Estimated end",
  "au rythme actuel": "at the current rate",
  "{kw} kW max": "{kw} kW max",
  "relevé {when}": "read {when}",
  Autoconsommée: "Self-consumed",
  "Par mois": "Per month",
  "Production : autoconsommée et injectée":
    "Production: self-consumed and returned",
  "Énergie consommée": "Energy used",
  Année: "Year",
  "Exporter CSV": "Export CSV",
  Automatismes: "Automations",
  Serveur: "Server",
  "comptée par « {name} »": "counted by “{name}”",
  "comptée d'office": "counted by default",
  "Production de": "Production of",
  "Une autre production": "Another production",
  "Production de {name}": "Production of {name}",
  "Production solaire, comptée par « {name} »":
    "Solar production, counted by “{name}”",
  "Production et consommation toutes les 15 minutes":
    "Production and consumption every 15 minutes",
  Injectée: "Returned",
  "30 derniers jours": "Last 30 days",
  "{kwh} produits · autoconsommés ou injectés":
    "{kwh} produced · self-consumed or returned",
  "{kwh} au total": "{kwh} in total",
  "Aucun onduleur solaire": "No solar inverter",
  "Ajoutez la clé Wi-Fi de vos micro-onduleurs (Hoymiles) dans Réglages › Modules : Breezone la trouve sur le réseau.":
    "Add the Wi-Fi stick of your micro-inverters (Hoymiles) in Settings › Modules: Breezone finds it on the network.",
  "rendue au réseau aujourd'hui": "given back to the grid today",
  "{n} micro-onduleur": "{n} micro-inverter",
  "{n} micro-onduleurs": "{n} micro-inverters",
  "toujours comptée": "always counted",
  "non comptée : « {name} » mesure déjà la production":
    "not counted: “{name}” already measures the production",
  Automatique: "Automatic",
  "Toujours compter": "Always count",
  "Non comptée : « {name} » mesure déjà la production":
    "Not counted: “{name}” already measures the production",
  "Total des panneaux": "All panels",
  "Production par panneau": "Production per panel",
  "Puissance de chaque panneau toutes les 15 minutes":
    "Power of each panel every 15 minutes",
  maintenant: "now",
  "« {name} » retrouvé à {host}": "“{name}” found again at {host}",
  "« {name} » répond à la même adresse": "“{name}” answers at the same address",
  "« {name} » introuvable sur le réseau": "“{name}” not found on the network",
  "« {name} » s'annonce comme non appairé : il a été réinitialisé. Retirez ce module, puis appairez-le de nouveau avec son code.":
    "“{name}” announces it is not paired: it was reset. Remove this module, then pair it again with its code.",
  "« {name} » s'annonce bien à {host} mais refuse les connexions : redémarrez-le (coupure de courant), puis réessayez.":
    "“{name}” announces itself at {host} but refuses connections: restart it (unplug it), then try again.",
  "HomeKit en local : appairé avec le code de l'accessoire, sans Apple Maison ni compte":
    "Local HomeKit: paired with the accessory's code, without Apple Home or an account",
  "toutes les 10 s": "every 10 s",
  "position et mouvement des volets et fenêtres, état des prises, interrupteurs et lumières, appuis sur les boutons des télécommandes":
    "position and movement of shutters and windows, state of plugs, switches and lights, presses on the buttons of remotes",
  "ouverture et arrêt des volets, marche et arrêt des prises et lumières":
    "opening and stopping shutters, outlets and lights on and off",
  "Ce que font les boutons des télécommandes se règle dans l'application du fabricant (Legrand…) : Breezone montre les appuis, sans rien déclencher de son côté. Retirer ce module supprime l'appairage de Breezone sur l'accessoire, et rien d'autre : ce que l'application du fabricant a configuré ne change pas.":
    "What the buttons of remotes do is set in the maker's app (Legrand…): Breezone shows the presses, without triggering anything itself. Removing this module removes Breezone's pairing on the accessory, and nothing else: what the maker's app set up does not change.",
  "« {name} » appairé": "“{name}” paired",
  "Module Airzone": "Airzone module",
  "Appairé ailleurs": "Paired elsewhere",
  Appairer: "Pair",
  "Appairer « {name} » avec Breezone": "Pair “{name}” with Breezone",
  "Saisissez le code HomeKit à 8 chiffres : celui qui vient de s'afficher sur l'écran de l'appareil s'il en a un, sinon celui imprimé sur l'appareil ou sa notice. Rien ne change dans l'application du fabricant : vos équipements restent configurés comme aujourd'hui.":
    "Type the 8-digit HomeKit code: the one just shown on the device's screen if it has one, else the one printed on the device or its manual. Nothing changes in the manufacturer's app: your equipment stays set up as it is.",
  "Démarrage de l'appairage…": "Starting the pairing…",
  Lumières: "Lights",
  "ne répond pas": "not answering",
  éteinte: "off",
  "allumée · {n} %": "on · {n}%",
  allumée: "on",
  "API locale du pont Hue : ajouté avec son bouton, sans compte Philips Hue":
    "Local API of the Hue bridge: added with its button, without a Philips Hue account",
  "état, intensité, température de blanc et couleur de chaque lumière, et si elle répond":
    "state, brightness, white temperature and color of each light, and whether it answers",
  "marche et arrêt, intensité, température de blanc et couleur":
    "on and off, brightness, white temperature and color",
  "Les lampes, pièces et scènes restent gérées par l'application Hue : Breezone les lit et les pilote, sans rien y changer.":
    "Lamps, rooms and scenes stay managed by the Hue app: Breezone reads and drives them without changing anything there.",
  "Ajouter « {name} »": "Add “{name}”",
  "Appuyez sur le bouton rond, au centre du pont Hue, puis cliquez sur « Ajouter » dans les 30 secondes. Vos lampes, pièces et scènes restent comme dans l'application Hue.":
    "Press the round button in the middle of the Hue bridge, then click “Add” within 30 seconds. Your lamps, rooms and scenes stay as in the Hue app.",
  "Ne répond pas": "Not answering",
  Couleur: "Color",
  "Blanc chaud": "Warm white",
  "Blanc neutre": "Neutral white",
  "Blanc froid": "Cool white",
  "Intensité de {name}": "Brightness of {name}",
  "Température de blanc": "White temperature",
  Couleurs: "Colors",
  "Couleur {c}": "Color {c}",
  "{lit} allumée(s) sur {total}": "{lit} on out of {total}",
  "Aucune lumière": "No light",
  "Ajoutez votre pont Philips Hue dans Réglages › Modules : Breezone le trouve sur le réseau.":
    "Add your Philips Hue bridge in Settings › Modules: Breezone finds it on the network.",
  "Sans pièce": "No room",
  "{n} allumée": "{n} on",
  "{n} allumées": "{n} on",
  Configuration: "Configuration",
  "Configuration importée": "Configuration imported",
  "Ce fichier n'est pas une configuration Breezone.":
    "This file is not a Breezone configuration.",
  "Saisissez à nouveau le mot de passe du compte Airzone (Réglages › Modules › Airzone).":
    "Type the password of the Airzone account again (Settings › Modules › Airzone).",
  "Appairez à nouveau « {name} » (Réglages › Modules).":
    "Pair “{name}” again (Settings › Modules).",
  "Donnez un mot de passe à « {name} » (Réglages › Utilisateurs).":
    "Give “{name}” a password (Settings › Users).",
  "Un fichier avec tout ce qui a été réglé : installations, modules, appareils et pièces, automatismes, utilisateurs et leurs droits. Pour restaurer ce serveur ou passer sur une autre machine.":
    "A file with everything set up: installations, modules, devices and rooms, automations, users and their rights. To restore this server or move to another machine.",
  "Il ne contient aucun secret ni historique : ni mots de passe, ni clés des modules, ni partages entre serveurs, ni relevés. Importé sur ce même serveur, ce qu'il a déjà est gardé ; ailleurs, il faudra les ressaisir.":
    "It holds no secret and no history: no passwords, no module keys, no sharing between servers, no readings. Imported on this same server, what it already has is kept; elsewhere, they will have to be typed again.",
  "Configuration importée : reste à faire":
    "Configuration imported: still to do",
  "Configuration importée : rien d'autre à faire":
    "Configuration imported: nothing else to do",
  Exporter: "Export",
  "Importer…": "Import…",
  "Remplacer la configuration de ce serveur ?":
    "Replace the configuration of this server?",
  "Les installations, modules, appareils, pièces, automatismes et droits de ce serveur sont remplacés par ceux de « {name} ». Les utilisateurs du fichier sont ajoutés ou mis à jour, aucun n'est supprimé. Les partages entre serveurs ne changent pas.":
    "The installations, modules, devices, rooms, automations and rights of this server are replaced with those of “{name}”. The users of the file are added or updated, none is deleted. Sharing between servers does not change.",
  "Appairez votre passerelle Legrand ou VELUX dans Réglages › Modules, avec son code HomeKit.":
    "Pair your Legrand or VELUX gateway in Settings › Modules, with its HomeKit code.",
  "Fenêtre de toit": "Roof window",
  Fermé: "Closed",
  "Ouvert à {n} %": "Open {n} %",
  Ouvert: "Open",
  "Ouverture de {name}": "Opening of {name}",
  Ouvrir: "Open",
  Pièce: "Room",
  Porte: "Door",
  Position: "Position",
  "S'ouvre… {n} %": "Opening… {n} %",
  "S'ouvre…": "Opening…",
  "Se ferme… {n} %": "Closing… {n} %",
  "Se ferme…": "Closing…",
  Stop: "Stop",
  "Volet roulant": "Roller shutter",
  Volets: "Shutters",
  "Toutes les lumières ont déjà une pièce": "Every light already has a room",
  "{placed} lumière(s) rangée(s), {created} pièce(s) créée(s)":
    "{placed} light(s) placed, {created} room(s) created",
  "Nommez chaque appareil et choisissez sa pièce.":
    "Name each device and choose its room.",
  "Reprendre les pièces Hue": "Take the Hue rooms",
  "Scène « {name} » activée": "Scene “{name}” on",
  "Nouvelle pièce…": "New room…",
  "Nouvelle pièce": "New room",
  "L'appareil y est rangé dès sa création.":
    "The device goes in it as soon as it is created.",
  "Salon, Chambre parents…": "Living room, Main bedroom…",
  "Nom de la pièce": "Room name",
  "« {name} » supprimée": "“{name}” deleted",
  "Ses objets restent, sans pièce : vous pourrez les ranger ailleurs.":
    "Its objects stay, without a room: you can put them elsewhere.",
  "Airzone · {name}": "Airzone · {name}",
  "Pièces de la maison": "Rooms of the house",
  "Les mêmes pièces pour tous les modules : climatisation, lumières, volets… L'ordre est celui des pages.":
    "The same rooms for every module: air conditioning, lights, shutters… The order is the one of the pages.",
  "Aucune pièce pour l'instant.": "No rooms yet.",
  "Objets des modules": "Objects of the modules",
  "Chaque module a ses propres objets, et parfois ses propres pièces : rangez-les dans celles de la maison.":
    "Each module has its own objects, and sometimes its own rooms: put them in the rooms of the house.",
  "Sans pièce seulement": "Without a room only",
  "Tous les objets ont une pièce.": "Every object has a room.",
  "Aucun objet pour l'instant : ajoutez un module.":
    "No objects yet: add a module.",
  "{n} objet": "{n} object",
  "{n} objets": "{n} objects",
  Pièces: "Rooms",
  "Monter dans la liste": "Move up the list",
  "Descendre dans la liste": "Move down the list",
  "Température de blanc · {k} K": "White temperature · {k} K",
  "Installation choisie": "Chosen installation",
  "Pièces de « {name} »": "Rooms of “{name}”",
  "Cette installation est reliée par un autre serveur Breezone : ses pièces et leurs objets se règlent sur ce serveur-là. Choisissez une installation de ce serveur dans « Mes installations » pour régler les siennes.":
    "This installation is reached through another Breezone server: its rooms and their objects are set on that server. Choose an installation of this server in “My installations” to set its own.",
  "Confort thermique": "Heating & cooling",
  "Masquer les détails": "Hide the details",
  Détails: "Details",
  Erreurs: "Errors",
  "Aucune erreur récente.": "No recent errors.",
  "Erreur du serveur : {message}": "Server error: {message}",
  "{n} m³/h": "{n} m³/h",
  boost: "boost",
  "Clé acceptée : les mesures des pièces arrivent":
    "Key accepted: the room measures are coming",
  "La Healthbox refuse cette clé (expirée ou fausse ?)":
    "The Healthbox refuses this key (expired or wrong?)",
  "Mesures des pièces": "Room measures",
  "La clé API est active : l'humidité, le CO₂, les COV et la température de chaque pièce sont lus.":
    "The API key is active: the humidity, CO₂, VOC and temperature of each room are read.",
  "Sans clé, la Healthbox donne les débits et la qualité de l'air globale. Renson fournit gratuitement, sur demande à son support, une clé API qui ajoute l'humidité, le CO₂, les COV et la température de chaque pièce.":
    "Without a key, the Healthbox gives the air flows and the overall air quality. Renson gives a free API key on request to its support, which adds the humidity, CO₂, VOC and temperature of each room.",
  "Clé active": "Key active",
  "Clé API Renson": "Renson API key",
  "La clé est donnée à la Healthbox, qui la garde : Breezone ne l'enregistre pas.":
    "The key is given to the Healthbox, which keeps it: Breezone does not store it.",
  "API locale de la Healthbox : aucun compte Renson nécessaire":
    "Local API of the Healthbox: no Renson account needed",
  "toutes les 30 s": "every 30 s",
  "débit d'air de la maison et de chaque bouche, profil, boost en cours, qualité de l'air et pièce la plus en demande ; avec la clé API : humidité, CO₂, COV et température de chaque pièce":
    "air flow of the house and of each valve, profile, current boost, air quality and the room most in demand; with the API key: humidity, CO₂, VOC and temperature of each room",
  "boost d'une pièce ou de toute la maison, profil de chaque pièce":
    "boost of a room or of the whole house, profile of each room",
  "Les bouches, pièces et profils restent réglés dans l'application Renson : Breezone les lit et lance les boosts, sans rien changer d'autre.":
    "Valves, rooms and profiles stay set in the Renson app: Breezone reads them and starts boosts, without changing anything else.",
  "Tous les objets ont déjà une pièce": "Every object already has a room",
  "{placed} objet(s) rangé(s), {created} pièce(s) créée(s)":
    "{placed} object(s) placed, {created} room(s) created",
  Eco: "Eco",
  Health: "Health",
  Intense: "Intense",
  "l'humidité": "humidity",
  "le CO₂": "CO₂",
  "les COV": "VOC",
  "la qualité de l'air": "the air quality",
  "Air bon": "Good air",
  "Air moyen": "Fair air",
  "Air mauvais": "Bad air",
  "CO₂": "CO₂",
  COV: "VOC",
  "Demande de l'air": "Asks for air",
  "Débit d'air": "Air flow",
  "Débit des dernières 24 h": "Air flow over the last 24 h",
  "Profil {p}": "{p} profile",
  "Boost · {n} min": "Boost · {n} min",
  Boost: "Boost",
  "Boost 30 min": "Boost 30 min",
  "Boost en cours, encore {n} min.": "Boosting, {n} min left.",
  "La qualité de l'air est mauvaise. La ventilation est active.":
    "The air quality is bad. The ventilation is active.",
  "C'est la pièce qui demande le plus d'air, à cause de {cause}.":
    "This room asks for the most air, because of {cause}.",
  "La ventilation est active.": "The ventilation is active.",
  "La ventilation est au repos.": "The ventilation is at rest.",
  "Pièce Breezone : {name}": "Breezone room: {name}",
  "{flow} m³/h sur {nominal} m³/h nominaux":
    "{flow} m³/h of {nominal} m³/h nominal",
  "Niveau de ventilation": "Ventilation level",
  "Arrêter le boost": "Stop the boost",
  "1 h": "1 h",
  "2 h": "2 h",
  Profil: "Profile",
  "{room} demande le plus d'air, à cause de {cause}":
    "{room} asks for the most air, because of {cause}",
  "boost en cours": "boosting",
  "mode automatique": "automatic mode",
  "Arrêter les boosts": "Stop the boosts",
  "Boost maison 1 h": "Boost the house 1 h",
  "API locale": "local API",
  "Aucune VMC": "No ventilation unit",
  "Ajoutez votre Renson Healthbox dans Réglages › Modules : Breezone la trouve sur le réseau.":
    "Add your Renson Healthbox in Settings › Modules: Breezone finds it on the network.",
  "{n} bouche": "{n} valve",
  "{n} bouches": "{n} valves",
  "{n} en boost": "{n} boosting",
  "{n} boutons": "{n} buttons",
  "dernier appui : bouton {n}": "last press: button {n}",
  "Sans la clé API Renson, la Healthbox ne donne que les débits : l'humidité, le CO₂ et la température de chaque pièce viennent avec la clé.":
    "Without the Renson API key, the Healthbox only gives the air flows: the humidity, CO₂ and temperature of each room come with the key.",
  "Ajouter la clé": "Add the key",
  "Simple mesure, non comptée": "Plain measure, not counted",
  "Consommation, comptée d'office": "Consumption, counted by default",
  "5 ans": "5 years",
  "Courbe sur {period}": "Curve over {period}",
  "Par mois, sur {period}": "By month, over {period}",
  "max {max} · min {min}": "max {max} · min {min}",
  "{n} km/h": "{n} km/h",
  "ressenti {t}": "feels like {t}",
  Extérieur: "Outdoor",
  Ensoleillé: "Sunny",
  Éclaircies: "Sunny spells",
  Couvert: "Overcast",
  Brouillard: "Fog",
  Bruine: "Drizzle",
  Pluie: "Rain",
  Neige: "Snow",
  Orage: "Storm",
  "Ce que le matériel dit de lui-même, pour comprendre un comportement : sans aucun secret":
    "What the hardware says about itself, to understand a behaviour: without any secret",
  Diagnostic: "Diagnostic",
  Ville: "City",
  "Annecy, Haute-Savoie": "Annecy, Haute-Savoie",
  Pays: "Country",
  "Pour la météo et le soleil. Ajoutez le département ou la région s'il y a plusieurs villes du même nom. Vide : celle du compte Airzone.":
    "For the weather and the sun. Add the county or region if several cities have the same name. Empty: the one of the Airzone account.",
  "Icône de « {name} »": "Icon of “{name}”",
  "Deviner d'après le nom": "Guess from the name",
  "Injection au réseau": "Grid export",
  "Soutirage du réseau": "Grid import",
  "Consommation de la maison": "Home consumption",
  "Température extérieure": "Outdoor temperature",
  "Mesure indisponible": "Measure unavailable",
  "au-dessus de": "above",
  "en dessous de": "below",
  "Une mesure passe un seuil": "A measure crosses a threshold",
  "À heure fixe": "At a fixed time",
  "pendant {n} min": "for {n} min",
  "tout de suite": "at once",
  "Lever du soleil": "Sunrise",
  "Coucher du soleil": "Sunset",
  "à ce moment": "at that time",
  "{n} min avant": "{n} min before",
  "{n} min après": "{n} min after",
  "Aucun jour choisi : tous les jours.": "No day chosen: every day.",
  Oui: "Yes",
  de: "from",
  à: "to",
  entre: "between",
  et: "and",
  "Il fait jour": "It is daytime",
  "Il fait nuit": "It is night",
  "{label} : inchangé": "{label}: unchanged",
  "{label} : oui": "{label}: yes",
  "{label} : non": "{label}: no",
  "Appareil indisponible": "Device unavailable",
  "Automatisme modifié": "Automation changed",
  "Automatisme créé": "Automation created",
  "Une mesure": "A measure",
  "L'état d'un appareil": "The state of a device",
  "Une période de l'année": "A period of the year",
  "Une plage horaire": "A time range",
  "Des jours de la semaine": "Days of the week",
  "Le jour ou la nuit": "Day or night",
  "Modifier l'automatisme": "Edit the automation",
  "Nouvel automatisme": "New automation",
  "Une règle se lit comme une phrase : quand quelque chose se produit, si certaines choses sont vraies, alors Breezone agit. Tout se passe sur votre serveur.":
    "A rule reads like a sentence: when something happens, if some things are true, then Breezone acts. Everything runs on your server.",
  "ex. Surplus solaire : chauffer le salon":
    "e.g. Solar surplus: heat the living room",
  Si: "If",
  "Ajouter une condition…": "Add a condition…",
  Alors: "Then",
  "Ce que Breezone fait, dans l'ordre.": "What Breezone does, in order.",
  "Cette règle vise un appareil supprimé (« Appareil indisponible ») : retirez ce qui le concerne pour l'enregistrer.":
    "This rule names a deleted device (“Device unavailable”): remove what concerns it to save it.",
  "Cette règle pilote une zone de climatisation : vérifiez qu'une programmation Airzone ne fait pas le contraire au même moment.":
    "This rule drives an air conditioning zone: check that no Airzone schedule does the opposite at the same time.",
  "Activer « {name} »": "Switch “{name}” on",
  "maintenant : {value}": "now: {value}",
  "pas maintenant": "not now",
  inconnu: "unknown",
  "Dernier : {when}": "Last: {when}",
  "Jamais déclenché": "Never run",
  "Prochain : {when}": "Next: {when}",
  Essayer: "Try",
  "Cet automatisme ne se déclenchera plus.":
    "This automation will no longer run.",
  Fenêtres: "Windows",
  Portes: "Doors",
  "Ventilation des pièces": "Room ventilation",
  "Prises et télécommandes": "Plugs and remotes",
  Télécommandes: "Remotes",
  Autres: "Others",
  Nord: "North",
  "Nord-est": "North-east",
  Est: "East",
  "Sud-est": "South-east",
  Sud: "South",
  "Sud-ouest": "South-west",
  Ouest: "West",
  "Nord-ouest": "North-west",
  Aube: "Dawn",
  Crépuscule: "Dusk",
  "Risque de pluie dans l'heure": "Chance of rain within the hour",
  Vent: "Wind",
  "Minimale de demain": "Tomorrow's low",
  "Maximale de demain": "Tomorrow's high",
  "Un appareil change d'état": "A device changes state",
  "Le soleil (lever, coucher…)": "The sun (sunrise, sunset…)",
  "Le soleil arrive sur une façade": "The sun reaches a façade",
  "façade {name}": "{name} façade",
  "Le soleil sur une façade": "The sun on a façade",
  "le soleil est sur la": "the sun is on the",
  "Toutes (et)": "All (and)",
  "Au moins une (ou)": "At least one (or)",
  ou: "or",
  "Un groupe « {word} » (2 conditions ou plus)":
    "A group “{word}” (2 conditions or more)",
  "Groupe : ": "Group: ",
  "Ajouter au groupe…": "Add to the group…",
  Attendre: "Wait",
  "Attendre que": "Wait until",
  "au plus {d}": "{d} at most",
  "puis continuer": "then go on",
  "sinon s'arrêter": "else stop",
  "Remettre comme avant les appareils pilotés plus haut dans cette liste":
    "Put back the devices driven above in this list as they were",
  "Agir sur un appareil": "Act on a device",
  "Lancer une scène": "Start a scene",
  "Attendre que…": "Wait until…",
  "Remettre comme avant": "Put back as before",
  "Ajouter une action…": "Add an action…",
  "Ce qui déclenche la règle ; un seul suffit.":
    "What starts the rule; any one is enough.",
  "Ajouter un déclencheur (ou)": "Add a trigger (or)",
  "Une mesure, un état ou le soleil sur une façade déclenche une fois, puis attend que ce ne soit plus vrai avant de pouvoir déclencher de nouveau.":
    "A measure, a state or the sun on a façade starts the rule once, then waits until it is no longer true before it can start it again.",
  "Facultatif : ce qui doit être vrai à ce moment.":
    "Optional: what must be true at that time.",
  Sinon: "Else",
  "Ce que Breezone fait quand les conditions sont fausses.":
    "What Breezone does when the conditions are false.",
  Ensuite: "Afterwards",
  "{max} actions au plus : pour en faire davantage, regroupez-les dans une routine ou une scène et lancez-la d'ici.":
    "{max} actions at most: to do more, group them in a routine or a scene and start it from here.",
  "Pas d'« Ensuite » ici : une heure, un lever ou un coucher du soleil est un instant, il ne cesse pas d'être vrai. Pour revenir en arrière, créez une autre règle au moment voulu.":
    "No “Afterwards” here: a time, a sunrise or a sunset is a moment, it does not stop being true. To undo it, create another rule at the time you want.",
  "Le compte que demande le module {name}.":
    "The account the {name} module asks for.",
  "Désactivé : le module ne s'en sert plus.":
    "Switched off: the module no longer uses it.",
  oui: "yes",
  non: "no",
  "Programmation enregistrée dans l'appareil": "Schedule saved in the device",
  "Enregistrée dans l'appareil, qui l'exécute lui-même, même sans Breezone.":
    "Saved in the device, which runs it itself, even without Breezone.",
  "Choisir une action": "Choose an action",
  "Choisissez d'abord les appareils": "Choose the devices first",
  "Et à une heure de fin": "And at an end time",
  "Heure de fin": "End time",
  "Envoi à l'appareil…": "Sending to the device…",
  "Programmation supprimée de l'appareil": "Schedule deleted from the device",
  "La programmation est supprimée de l'appareil.":
    "The schedule is deleted from the device.",
  "Programmations de l'appareil": "Schedules of the device",
  "Gardées et exécutées par l'appareil lui-même : elles continuent même quand Breezone est arrêté.":
    "Kept and run by the device itself: they go on even when Breezone is stopped.",
  "Aucune programmation dans l'appareil.": "No schedule in the device.",
  "{label} : {value}": "{label}: {value}",
  Moins: "Less",
  Plus: "More",
  "version {version} · livré avec Breezone":
    "version {version} · shipped with Breezone",
  "Rechercher un module ou un appareil": "Search for a module or a device",
  "Aucun module ne correspond à « {query} ».": "No module matches « {query} ».",
  "Ne rien faire": "Do nothing",
  "Faire…": "Do…",
  "quand ce n'est plus vrai :": "when it is no longer true:",
  "Quand ce n'est plus vrai : le déclencheur ne tient plus (repassé de l'autre côté du seuil avec une marge, aussi longtemps qu'il a fallu pour démarrer). Les étapes de « Alors » encore en cours s'arrêtent.":
    "When it is no longer true: the trigger no longer holds (back past the threshold with a margin, for as long as it took to start). The “Then” steps still under way stop.",
  "Chaque appareil reprend son réglage d'avant, sauf si quelqu'un l'a changé entre-temps.":
    "Each device gets its previous setting back, unless someone changed it in the meantime.",
  facultatif: "optional",
  "Retirer « Sinon »": "Remove “Else”",
  "Ajouter « Sinon »": "Add “Else”",
  "Si la règle se redéclenche pendant qu'elle attend":
    "If the rule starts again while it waits",
  "Ignorer le nouveau déclenchement": "Ignore the new start",
  "Tout recommencer": "Start over",
  "Surplus solaire : charger la voiture": "Solar surplus: charge the car",
  "Surplus solaire : chauffer une pièce": "Solar surplus: heat a room",
  "Surplus solaire : rafraîchir une pièce": "Solar surplus: cool a room",
  "Surplus solaire : rafraîchir le salon":
    "Solar surplus: cool the living room",
  "Surplus solaire : chauffer le salon": "Solar surplus: heat the living room",
  "Fermer les volets au coucher du soleil": "Close the shutters at sunset",
  "Chaque soir, au coucher du soleil, fermer les volets (à ajuster).":
    "Every evening at sunset, close the shutters (to adjust).",
  "Fermer les volets le soir": "Close the shutters in the evening",
  "Ouvrir les volets le matin, pas avant 7 h":
    "Open the shutters in the morning, not before 7",
  "Au lever du soleil ou à 7 h, au plus tard des deux : ouvrir les volets.":
    "At sunrise or at 7, whichever is later: open the shutters.",
  "Ouvrir les volets le matin": "Open the shutters in the morning",
  "Protéger de la chaleur": "Keep the heat out",
  "Quand le soleil arrive sur la façade sud et qu'il fait plus de 26 °C dehors, fermer les volets à 20 %.":
    "When the sun reaches the south façade and it is above 26 °C outside, close the shutters to 20 %.",
  "Fenêtre ouverte : couper la clim, puis la remettre":
    "Window open: switch the air conditioning off, then back",
  "Quand la fenêtre est ouverte depuis 2 min, éteindre la zone ; quand elle se referme, la remettre comme avant.":
    "When the window has been open for 2 min, switch the zone off; when it closes, put it back as before.",
  "Fenêtre ouverte : couper la clim":
    "Window open: switch the air conditioning off",
  "Pluie annoncée : fermer les fenêtres de toit":
    "Rain coming: close the roof windows",
  "Quand le risque de pluie dans l'heure dépasse 70 %, fermer les fenêtres.":
    "When the chance of rain within the hour is above 70 %, close the windows.",
  "Pluie annoncée : fermer les fenêtres": "Rain coming: close the windows",
  "Allumer une lumière au crépuscule": "Switch a light on at dusk",
  "Chaque soir au crépuscule, allumer la lumière choisie.":
    "Every evening at dusk, switch the chosen light on.",
  "Lumière au crépuscule": "Light at dusk",
  "Salle de bains humide : boost de la VMC":
    "Humid bathroom: ventilation boost",
  "Quand l'humidité de la pièce dépasse 75 % pendant 2 min, lancer un boost de 30 min.":
    "When the room's humidity is above 75 % for 2 min, start a 30 min boost.",
  "Boost VMC à la douche": "Ventilation boost at shower time",
  "Gel annoncé : garder la maison hors gel":
    "Frost coming: keep the home frost-free",
  "À 22 h, si la minimale de demain est sous 0 °C, chauffer les zones à 16°.":
    "At 10 pm, if tomorrow's low is below 0 °C, heat the zones to 16°.",
  "Gel annoncé": "Frost coming",
  Recettes: "Recipes",
  "Des règles toutes prêtes, faites avec vos appareils : choisissez-en une, ajustez 2 ou 3 valeurs, enregistrez.":
    "Ready-made rules, built with your devices: pick one, adjust 2 or 3 values, save.",
  "Aucune recette ne correspond encore à vos appareils (borne, volets, lumières, VMC, mesure d'énergie).":
    "No recipe fits your devices yet (charger, shutters, lights, ventilation, energy meter).",
  Exécuté: "Ran",
  "Pas déclenché": "Did not run",
  "Déjà en cours": "Already running",
  "arrêté : attente écoulée": "stopped: the wait ran out",
  recommencé: "started over",
  "interrompu par un arrêt du serveur": "cut short by a server stop",
  "Rien encore : l'historique garde les 20 derniers passages.":
    "Nothing yet: the history keeps the last 20 runs.",
  "En cours": "Running",
  "« {name} » a démarré ; elle continue en attendant.":
    "“{name}” started; it goes on while it waits.",
  Dupliquer: "Duplicate",
  "{name} (copie)": "{name} (copy)",
  "Aucun automatisme. Partez d'une recette, ou par exemple : quand l'injection au réseau dépasse 500 W pendant 5 min, si le salon est sous 18 °C de novembre à mars, alors allumer le salon à 21°.":
    "No automation. Start from a recipe, or for example: when the grid export is above 500 W for 5 min, if the living room is below 18 °C from November to March, then switch the living room on at 21°.",
  Météo: "Weather",
  verte: "green",
  jaune: "yellow",
  orange: "orange",
  rouge: "red",
  "tout appui": "any press",
  appui: "press",
  "double appui": "double press",
  "appui long": "long press",
  "Vigilance météo": "Weather warning",
  "Quelqu'un arrive ou part": "Someone arrives or leaves",
  "Un bouton de télécommande": "A button of a remote",
  "Le premier arrive à la maison": "The first one gets home",
  "Le dernier part de la maison": "The last one leaves home",
  "n'importe quel bouton": "any button",
  "bouton {n}": "button {n}",
  "Quelqu'un à la maison, ou personne": "Someone home, or nobody",
  "Quelqu'un est à la maison": "Someone is home",
  "Personne n'est à la maison": "Nobody is home",
  Prévenir: "Notify",
  "ex. Le surplus solaire charge la voiture":
    "e.g. The solar surplus is charging the car",
  "Tout le monde est parti : éteindre la climatisation":
    "Everyone left: switch the air conditioning off",
  "Quand le dernier quitte la maison, éteindre les zones et prévenir.":
    "When the last one leaves home, switch the zones off and notify.",
  "Maison vide": "Empty home",
  "Tout le monde est parti : la climatisation est éteinte.":
    "Everyone left: the air conditioning is off.",
  "Vigilance orange ou rouge : prévenir": "Orange or red warning: notify",
  "Quand Météo-France passe le département en vigilance orange ou rouge, prévenir.":
    "When Météo-France puts the area on orange or red warning, notify.",
  "Vigilance météo orange ou rouge dans le département.":
    "Orange or red weather warning in the area.",
  Enregistré: "Saved",
  "Notification de test envoyée": "Test notification sent",
  Notifications: "Notifications",
  "L'action « Prévenir » écrit dans Activité et s'affiche dans Breezone ouvert. Pour la recevoir aussi sur votre téléphone, installez l'application ntfy (gratuite, sans compte) et abonnez-vous à un sujet que vous seul connaissez ; collez son adresse ici.":
    "The “Notify” action writes to Activity and shows in Breezone when it is open. To get it on your phone too, install the ntfy app (free, no account) and subscribe to a topic only you know; paste its address here.",
  "Adresse du sujet ntfy": "Address of the ntfy topic",
  "Un sujet sur ntfy.sh est public pour qui connaît son nom : choisissez un nom long et difficile à deviner, ou votre propre serveur ntfy.":
    "A topic on ntfy.sh is public to whoever knows its name: choose a long name that is hard to guess, or your own ntfy server.",
  "Envoyer un test": "Send a test",
  "Je suis à la maison": "I am home",
  "{name} : à la maison": "{name}: at home",
  "{name} : absent": "{name}: away",
  "Pause vacances": "Holiday pause",
  "Aucun automatisme ne se déclenche": "No automation starts",
  Présence: "Presence",
  "« {name} »": "“{name}”",
  "Humidité extérieure": "Outdoor humidity",
  "Pour « et », ajoutez une condition dans Si : la règle part quand le déclencheur et ses conditions sont vrais ensemble.":
    "For “and”, add a condition under If: the rule starts when the trigger and its conditions are true together.",
  "{n} min au moins": "{n} min at least",
  "Il faut un compteur au tableau (une voie « réseau ») pour connaître le surplus.":
    "A meter at the panel (a “grid” channel) is needed to know the surplus.",
  "Par ordre de priorité · {kw} repartent au réseau en ce moment":
    "In order of priority · {kw} going back to the grid right now",
  Descendre: "Move down",
  Manuel: "Manual",
  "Vue d'ensemble": "Overview",
  indisponible: "unavailable",
  "{temp} moy.": "{temp} avg.",
  "Aucun appareil.": "No device.",
  "{n} % solaire": "{n} % solar",
  "en décharge": "discharging",
  injecte: "returning",
  soutire: "drawing",
  "Surplus solaire de {kw}": "Solar surplus of {kw}",
  "Pas de surplus solaire": "No solar surplus",
  "Voir l'énergie": "See the energy",
  "7 derniers jours": "Last 7 days",
  "24 dernières heures": "Last 24 hours",
  "Aucune scène.": "No scene.",
  "{n} appareil": "{n} device",
  "Mesure d'énergie": "Energy figure",
  Graphique: "Chart",
  "Pleine largeur": "Full width",
  "Ce que la carte rassemble": "What the card gathers",
  "24 heures": "24 hours",
  "Scènes montrées (aucune cochée : toutes)": "Scenes shown (none ticked: all)",
  "Ce bloc n'a pas de réglage.": "This block has no settings.",
  "Réglages du bloc": "Block settings",
  "Ajouter un bloc": "Add a block",
  Appliquer: "Apply",
  Déplacer: "Move",
  "Vue enregistrée pour vous": "Overview saved for you",
  "Vue enregistrée pour tous": "Overview saved for everyone",
  "Vue par défaut rétablie": "Default overview restored",
  "Votre vue": "Your overview",
  "Vue de l'installation": "The installation's overview",
  "Vue proposée": "Suggested overview",
  "Enregistrer pour tous": "Save for everyone",
  "Enregistrer pour moi": "Save for me",
  "Par pièce": "By room",
  "Par type": "By type",
  "Revenir à la vue de l'installation": "Back to the installation's overview",
  "Ajoutez un bloc pour composer la vue.":
    "Add a block to compose the overview.",
  "{n} pièce": "{n} room",
  "{n} pièces": "{n} rooms",
  "Météo (pas encore de données)": "Weather (no data yet)",
  "Pas encore d'historique.": "No history yet.",
  "Pièce ou type d'appareils (affichage)": "Room or type of devices (display)",
  "Appareil, avec ses commandes": "Device, with its controls",
  "Types d'appareils": "Types of devices",
  "Appareils montrés, et leur courbe": "Devices shown, and their curve",
  "Sans courbe": "No curve",
  "Aucun appareil n'a encore d'historique.": "No device has a history yet.",
  Affichage: "Display",
  "Une mesure, avec sa courbe du jour": "One figure, with its curve of the day",
  "Plusieurs mesures côte à côte": "Several figures side by side",
  Mesures: "Figures",
  "Confort · {name}": "Comfort · {name}",
  "Courbes des mesures": "Curves of the measures",
  Courbes: "Curves",
  "Retirer {name}": "Remove {name}",
  "Ajouter une courbe": "Add a curve",
  Hauteur: "Height",
  Compacte: "Compact",
  "Grande, comme sur la page de la zone": "Tall, as on the zone's page",
  Grande: "Tall",
  France: "France",
  Belgique: "Belgium",
  Suisse: "Switzerland",
  Espagne: "Spain",
  Luxembourg: "Luxembourg",
  Bleu: "Blue",
  Blanc: "White",
  Rouge: "Red",
  "Prix maintenant": "Price now",
  "{slot} à {time} ({price})": "{slot} at {time} ({price})",
  changement: "change",
  "Les 24 prochaines heures": "The next 24 hours",
  Calendrier: "Calendar",
  "Quel profil suit chaque jour": "Which profile each day follows",
  "Le jour du tarif commence à": "The tariff day starts at",
  "06:00 pour Tempo : la nuit garde le profil de la veille.":
    "06:00 for Tempo: the night keeps the profile of the day before.",
  "Par jour de la semaine": "By day of the week",
  "Selon la couleur annoncée (Tempo)": "By the announced colour (Tempo)",
  "La couleur du jour l'emporte sur le jour de la semaine, dès qu'elle est connue.":
    "The colour of the day prevails over the day of the week, as soon as it is known.",
  "Jour {color}": "{color} day",
  "Prix de l'électricité enregistrés": "Electricity prices saved",
  Contrat: "Contract",
  Fournisseur: "Supplier",
  "Puissance souscrite": "Subscribed power",
  Offre: "Offer",
  "Aucun prix pour l'instant. Choisissez votre offre ci-dessus pour partir de sa grille, ou une grille personnalisée.":
    "No prices yet. Choose your offer above to start from its grid, or a custom grid.",
  Prix: "Prices",
  "À partir du {day}": "From {day}",
  "nouveaux prix": "new prices",
  "Abonnement ({currency} par mois)": "Subscription ({currency} per month)",
  "Rachat du surplus ({currency} / kWh, facultatif)":
    "Surplus buy-back ({currency} / kWh, optional)",
  "Profils de jour": "Day profiles",
  "Nouveau profil": "New profile",
  "Ajouter un profil": "Add a profile",
  "Historique des prix": "Price history",
  "Chaque changement de prix commence un jour : les coûts passés gardent leurs prix.":
    "Each price change starts on a day: past costs keep their prices.",
  "Du {from} au {until}": "From {from} to {until}",
  "Depuis le {from}": "Since {from}",
  "abonnement {price} par mois": "subscription {price} per month",
  "en cours": "current",
  Affichés: "Shown",
  "Voir et modifier": "View and edit",
  "Supprimer ces prix ?": "Delete these prices?",
  "Les jours qu'ils couvraient prendront les prix d'avant.":
    "The days they covered will take the prices before them.",
  "Supprimer ces prix": "Delete these prices",
  "Nouveaux prix à partir du": "New prices from",
  "Partir des prix affichés": "Start from the prices shown",
  Base: "Base",
  "Heures creuses": "Off-peak hours",
  Personnalisée: "Custom",
  Normal: "Normal",
  "Ajoutez au moins un profil.": "Add at least one profile.",
  "Chaque profil a besoin d'un nom.": "Each profile needs a name.",
  "« {name} » : un prix au-delà de 10 par kWh.":
    "“{name}”: a price above 10 per kWh.",
  "{name}, de {from} à {to}, {price}": "{name}, from {from} to {to}, {price}",
  Plage: "Slot",
  "Début de « {name} »": "Start of “{name}”",
  "Nom du profil": "Profile name",
  "1 plage": "1 slot",
  "{n} plages": "{n} slots",
  "Supprimer le profil": "Delete the profile",
  "Nom de la plage": "Slot name",
  "HP, HC…": "Peak, off-peak…",
  De: "From",
  À: "To",
  "Prix ({currency} / kWh)": "Price ({currency} / kWh)",
  Couper: "Split",
  Fusionner: "Merge",
  "Touchez une plage pour son nom et son prix, glissez une limite pour la déplacer (par demi-heure).":
    "Tap a slot for its name and price, drag a limit to move it (by half hour).",
  Électricité: "Electricity",
  Coût: "Cost",
  "sur {n} jour": "over {n} day",
  "sur {n} jours": "over {n} days",
  "dont {price} d'abonnement": "of which {price} of subscription",
  "Gagné grâce au solaire": "Earned thanks to solar",
  "{saved} économisés · {earned} de revente":
    "{saved} saved · {earned} from resale",
  "électricité non achetée": "electricity not bought",
  Demain: "Tomorrow",
  "pas encore annoncé": "not announced yet",
  "annoncé dans la matinée": "announced in the morning",
  "Jours rouges restants": "Red days left",
  "sur 22": "out of 22",
  "Jours blancs restants": "White days left",
  "sur 43": "out of 43",
  "est rouge": "is red",
  "est blanc ou rouge": "is white or red",
  "est bleu": "is blue",
  "est bleu ou blanc": "is blue or white",
  "Prix de l'électricité": "Electricity price",
  "Couleur Tempo du jour": "Today's Tempo colour",
  "Couleur Tempo de demain": "Tomorrow's Tempo colour",
  "Demain jour rouge : prévenir": "Tomorrow a red day: notify",
  "Dès que demain est annoncé rouge (Tempo), prévenir pour décaler ce qui peut l'être.":
    "As soon as tomorrow is announced red (Tempo), notify to shift what can be.",
  "Demain jour rouge": "Tomorrow a red day",
  "Demain est un jour rouge Tempo : l'électricité sera chère de 6 h à 22 h.":
    "Tomorrow is a Tempo red day: electricity will be expensive from 6 am to 10 pm.",
  "Choisissez la puissance souscrite.": "Choose the subscribed power.",
  "Prix du tarif réglementé d'EDF publiés par la CRE (TTC), pour votre puissance, relus chaque semaine : une nouvelle grille s'ajoute à sa date.":
    "Prices of EDF's regulated tariff published by the CRE (taxes included), for your power, read again every week: a new grid is added on its date.",
  "Des prix à vous, réglés ci-dessous. « Personnalisée » part des prix affichés.":
    "Prices of your own, set below. “Custom” starts from the prices shown.",
  "Fixées par le gestionnaire du réseau pour chaque logement : elles sont sur votre facture.":
    "Set by the grid operator for each home: they are on your bill.",
  Début: "Start",
  Fin: "End",
  "Retirer cette plage": "Remove this stretch",
  "Ajouter une plage": "Add a stretch",
  "Lecture des prix de la CRE…": "Reading the prices of the CRE…",
  "Afficher les plus récents": "Show the latest",
  "Tout afficher ({n})": "Show all ({n})",
  "vaut {price}": "worth {price}",
  "achetés {price}": "bought {price}",
  "Chiffres de la période": "Figures of the period",
  "Flux en direct": "Live flows",
  "Courbe de la journée": "Curve of the day",
  "Énergie jour par jour": "Energy day by day",
  "Répartition par usage": "Breakdown by use",
  "Pilotage sur le surplus": "Surplus steering",
  "Celle choisie sur la page": "The one chosen on the page",
  "Courbe dans les tuiles": "Curve in the tiles",
  "La production, la consommation, le réseau et le coût le long de la période.":
    "Production, consumption, grid and cost along the period.",
  "Montants en euros": "Amounts in euros",
  "Le coût, les gains du solaire et ce que vaut chaque énergie, avec un tarif (Réglages › Électricité).":
    "The cost, the solar gains and what each energy is worth, with a tariff (Settings › Electricity).",
  "Choisissez une installation : chacune a son contrat d'électricité.":
    "Choose an installation: each has its own electricity contract.",
  "Contrat de {name}": "Contract of {name}",
  "Chaque installation a le sien : changez d'installation pour régler celui d'un autre lieu. Prix TTC, comme sur la facture.":
    "Each installation has its own: switch installation to set that of another place. Prices including taxes, as on the bill.",
  "Aucun appareil de module sur ce serveur.":
    "No device of a module on this server.",
  "Tous les appareils des modules": "All the devices of the modules",
  "Appareil par appareil": "Device by device",
  "Le plus large l'emporte : « Lumières en pilotage » et « Salon en lecture seule » laissent piloter les lumières du salon. Les noms, les pièces et les réglages des appareils restent aux administrateurs. L'énergie de la maison est visible avec les types Énergie ou Solaire.":
    "The widest wins: “Lights with control” and “Living room read-only” let one drive the living room lights. Names, rooms and settings of the devices stay with the administrators. The energy of the home is visible with the Energy or Solar types.",
  "aucun appareil de module": "no device of a module",
  "tous les appareils en pilotage": "all the devices with control",
  "tous les appareils en lecture": "all the devices read-only",
  "{n} type": "{n} type",
  "{n} types": "{n} types",
  "Les administrateurs voient et pilotent tout, et configurent le serveur. Un utilisateur ne voit que ce que vous lui donnez : des installations, et des appareils des modules (tous, par type, par pièce ou un à un), en lecture seule ou avec le pilotage.":
    "Administrators see and drive everything, and set up the server. A user only sees what you give them: installations, and devices of the modules (all, by type, by room or one by one), read-only or with control.",
  "Appareils des modules": "Devices of the modules",
  Afficher: "Show",
  "À gauche, votre compte Airzone ; à droite, le WebServer par lequel ce serveur joint chaque installation, sur son réseau.":
    "On the left, your Airzone account; on the right, the WebServer through which this server reaches each installation on its network.",
  "Ouvrir à {n} %": "Open to {n} %",
  "Ajoutez au moins un appareil à piloter.":
    "Add at least one device to drive.",
  "{type} · toutes les zones ({n})": "{type} · all the zones ({n})",
  "{type} · toute la maison ({n})": "{type} · whole home ({n})",
  "{type} · {room} ({n})": "{type} · {room} ({n})",
  "Groupe sans appareil": "Group with no device",
  "Historique d'une zone": "A zone's history",
  "Qualité de l'air d'une zone": "A zone's air quality",
  "Scènes des lumières": "Light scenes",
  "Borne, avec ses commandes": "Charger, with its controls",
  "Puissance de la borne": "Charger power",
  "Production de la journée": "Today's production",
  "Production jour par jour": "Production day by day",
  "Micro-onduleurs et panneaux": "Micro-inverters and panels",
  "Ventilation de la maison": "Home ventilation",
  Borne: "Charger",
  "Chiffres montrés, dans l'ordre": "Figures shown, in their order",
  Graphiques: "Charts",
  "Retour aux composants": "Back to the components",
  "Rien à ajouter pour l'instant.": "Nothing to add yet.",
  "Espace vide": "Empty space",
  "Coût réseau / gain solaire": "Grid cost / solar gain",
  "achetés au réseau / économisés ou revendus":
    "bought from the grid / saved or sold",
  "Programmations Airzone actives": "Airzone schedules on",
  "Désactivées par Breezone, sur toutes les installations : seuls les automatismes et les programmations de Breezone pilotent la climatisation. Réactivez-les pour qu'Airzone les exécute à nouveau, comme elles étaient.":
    "Switched off by Breezone, on every installation: only Breezone's automations and schedules drive the climate. Switch them on for Airzone to run them again, as they were.",
  "Avec son port HomeKit : l'adresse IP, deux-points, puis le port (souvent dans l'application du fabricant, ou trouvé par la recherche).":
    "With its HomeKit port: the IP address, a colon, then the port (often in the maker's app, or found by the search).",
  "Autoconsommation / autonomie": "Self-consumption / autonomy",
  "de la production utilisée sur place / de la consommation couverte":
    "of the production used on site / of the consumption covered",
  "Les noms, les groupes et les programmations de vos installations Airzone. La climatisation, elle, se pilote toujours en local.":
    "The names, groups and schedules of your Airzone installations. The climate itself is always driven locally.",
  "Gérer dans Modules › Airzone": "Manage in Modules › Airzone",
  "La couleur officielle des jours Tempo, publiée par RTE, pour les prix et les automatismes. Sans compte, Breezone lit un relais public.":
    "The official colour of the Tempo days, published by RTE, for the prices and automations. Without an account, Breezone reads a public relay.",
  "Créez un compte gratuit sur data.rte-france.com.":
    "Create a free account on data.rte-france.com.",
  "Créez une application, puis abonnez-la à l'API « Tempo Like Supply Contract ».":
    "Create an application, then subscribe it to the “Tempo Like Supply Contract” API.",
  "Copiez l'ID client et l'ID secret de l'application ici.":
    "Copy the application's client ID and secret ID here.",
  "ID client": "Client ID",
  "ID secret": "Secret ID",
  "Votre consommation relevée par Enedis, jour par jour et à la demi-heure, et ce qu'elle a coûté à votre tarif, sans boîtier. Les journées arrivent le lendemain.":
    "Your consumption as Enedis measured it, day by day and per half hour, and what it cost at your tariff, without any box. The days arrive the next day.",
  "Sur conso.boris.sh, donnez votre accord à Enedis : vous recevez un jeton personnel.":
    "On conso.boris.sh, give your consent to Enedis: you get a personal token.",
  "Le numéro du compteur (PRM, 14 chiffres) est sur votre facture, ou sur le compteur (touche +).":
    "The meter number (PRM, 14 digits) is on your bill, or on the meter (+ key).",
  "Pour les demi-heures, activez la collecte de la courbe de charge dans votre espace Enedis.":
    "For the half hours, turn on the load curve collection in your Enedis account.",
  "Jeton Conso API": "Conso API token",
  "Numéro du compteur (PRM)": "Meter number (PRM)",
  "Sur dev.netatmo.com, créez une application (« Create »).":
    "On dev.netatmo.com, create an application (“Create”).",
  "Copiez ici l'ID client, le secret et le refresh token : Breezone renouvelle l'accès lui-même.":
    "Copy the client ID, the secret and the refresh token here: Breezone renews the access itself.",
  "Secret client": "Client secret",
  "Refresh token": "Refresh token",
  "Non connecté": "Not connected",
  "En erreur": "Failing",
  "Compteur {prm}": "Meter {prm}",
  "{name} : {rooms} pièces, {modules} modules":
    "{name}: {rooms} rooms, {modules} modules",
  "Application {id}": "Application {id}",
  "Compte {name} connecté": "{name} account connected",
  "Le compte répond": "The account answers",
  "Le compte ne répond pas": "The account does not answer",
  "Compte {name} retiré": "{name} account removed",
  "A fonctionné {when}": "Worked {when}",
  "Pas encore utilisé": "Not used yet",
  Connecter: "Connect",
  "{n} jours relus chez Enedis": "{n} days read again from Enedis",
  "Fichier importé : {n} demi-heures du {from} au {until}":
    "File imported: {n} half hours from {from} to {until}",
  "Fichier importé : rien de nouveau": "File imported: nothing new",
  "Enedis publie la veille chaque matin : Breezone la lit vers 6 h 30, puis de nouveau si elle tarde. Pour remonter plus loin qu'un an, importez l'export CSV de votre espace client Enedis (courbe de charge ou consommation par jour).":
    "Enedis publishes the day before each morning: Breezone reads it around 6:30, then again if it is late. To go back further than a year, import the CSV export of your Enedis customer area (load curve or daily consumption).",
  "Relire les derniers jours": "Read the last days again",
  "Tout relire": "Read everything again",
  "Importer un fichier Enedis": "Import an Enedis file",
  "Tout relire chez Enedis ?": "Read everything again from Enedis?",
  "Breezone oublie les relevés Linky qu'il a gardés, y compris ceux des fichiers importés, puis relit la dernière année. Ils restent tant qu'Enedis n'a pas répondu.":
    "Breezone forgets the Linky readings it kept, those of imported files too, then reads the last year again. They stay until Enedis has answered.",
  "L'URL du flux RTSP et/ou de l'image fixe de la caméra, sur le réseau local, avec son identifiant (Basic ou Digest, selon ce que la caméra demande)":
    "The URL of the camera's RTSP stream and/or still image, on the local network, with its user (Basic or Digest, as the camera asks)",
  "l'image de la caméra, si elle répond, et le direct quand un flux est donné (ouvert seulement pendant qu'on le regarde)":
    "the picture of the camera, whether it answers, and the live view when a stream is given (open only while someone watches)",
  "Une source par caméra, avec au moins une des deux URL. Hikvision : rtsp://…:554/Streaming/Channels/101 et /ISAPI/Streaming/channels/101/picture ; Dahua : /cgi-bin/snapshot.cgi ; Axis : /axis-cgi/jpg/image.cgi. Créez de préférence un utilisateur en lecture seule sur la caméra.":
    "One source per camera, with at least one of the two URLs. Hikvision: rtsp://…:554/Streaming/Channels/101 and /ISAPI/Streaming/channels/101/picture; Dahua: /cgi-bin/snapshot.cgi; Axis: /axis-cgi/jpg/image.cgi. Preferably create a read-only user on the camera.",
  "La vidéo s'est interrompue.": "The video stopped.",
  "Direct de « {name} »": "Live view of “{name}”",
  DIRECT: "LIVE",
  "Connexion à la caméra…": "Connecting to the camera…",
  "Ce flux est en H.265 : ce navigateur ne sait pas le lire. Réglez la caméra en H.264.":
    "This stream is in H.265: this browser cannot play it. Set the camera to H.264.",
  Réessayer: "Try again",
  "Un seul flux par caméra, partagé par tous ceux qui regardent ; il se ferme une minute après le dernier.":
    "One stream per camera, shared by everyone watching; it closes a minute after the last one.",
  "Image fixe": "Still image",
  "Pas d'image fixe : ouvrez le direct.": "No still image: open the live view.",
  Direct: "Live",
  "L'image de chaque caméra et sonnette, et leur dernier événement ; le direct pour celles qui ont un flux.":
    "The picture of each camera and doorbell, and their last event; the live view for those with a stream.",
  "Aucune caméra : ajoutez une caméra générique ou Reolink dans Réglages › Modules, ou connectez un compte EZVIZ dans Réglages › Comptes et services.":
    "No camera: add a generic or Reolink camera in Settings › Modules, or connect an EZVIZ account in Settings › Accounts and services.",
  "Caméras génériques": "Generic cameras",
  caméra: "camera",
  Flux: "Stream",
  Image: "Image",
  Replier: "Fold",
  Déplier: "Unfold",
  "Retirer cette caméra": "Remove this camera",
  "Ses {n} {item}(s) disparaissent de Breezone, avec leurs réglages. Le matériel n'est pas modifié.":
    "Its {n} {item}(s) leave Breezone, with their settings. The hardware is not changed.",
  "Une caméra par ligne : son flux pour le direct, son image fixe pour les cartes. Chacune garde son identifiant et son mot de passe (chiffré).":
    "One camera per line: its stream for the live view, its still image for the cards. Each keeps its user and its password (encrypted).",
  "Ajouter une caméra": "Add a camera",
  Caméra: "Camera",
  "Nom du module": "Name of the module",
  "Renommer « {name} »": "Rename “{name}”",
  "{n} {item}(s)": "{n} {item}(s)",
  "Réseau, en relève (comble les jours manquants)":
    "Grid, as backup (fills the missing days)",
  "Non compté (seulement le bloc Linky)": "Not counted (only the Linky block)",
  "Sur la page Énergie": "On the Energy page",
  "« Réseau (général) » : Linky fait foi pour la maison, sans direct ; un compteur local mis en « Réseau (général) » le fait passer en relève. « En relève » : il comble les jours où le compteur local n'a rien.":
    "“Grid (main)”: Linky is the reference for the home, without a live view; a local meter set as “Grid (main)” makes it the backup. “As backup”: it fills the days the local meter has nothing.",
  "écart avec Linky {gap}": "gap with Linky {gap}",
  "Linky (Enedis)": "Linky (Enedis)",
  "Linky donne la veille : cette journée arrive demain matin, relevée par Enedis.":
    "Linky gives the day before: this day arrives tomorrow morning, read by Enedis.",
  "Pas de mesure du compteur ce jour-là : les demi-heures viennent de Linky (pointillés).":
    "No reading of the meter that day: the half hours come from Linky (dashed).",
  "Puissance moyenne de chaque semaine, et sa pointe":
    "Mean power of each week, and its peak",
  "Puissance moyenne toutes les 6 heures": "Mean power every 6 hours",
  "Puissance moyenne toutes les 2 heures": "Mean power every 2 hours",
  "Relevé par Linky (heures sans mesure du compteur)":
    "Read by Linky (hours without the meter)",
  Pointe: "Peak",
  "{series} (Linky)": "{series} (Linky)",
  "Relevé par Linky (jours sans mesure du compteur)":
    "Read by Linky (days without the meter)",
  "dont {n} jour relevé par Linky": "of which {n} day read by Linky",
  "dont {n} jours relevés par Linky": "of which {n} days read by Linky",
  "« {name} » passe en relève du réseau": "“{name}” becomes the grid's backup",
  "Pas encore de données": "No data yet",
  "Les mesures d'énergie apparaîtront ici dès le premier jour relevé.":
    "Energy readings will show here from the first day measured.",
  "Pas de mesure en direct.": "No live reading.",
  "Linky donne la veille, relevée par Enedis chaque matin : la page montre les jours passés et leurs demi-heures. Ajoutez un compteur sur le tableau électrique (Shelly 3EM…) pour le direct.":
    "Linky gives the day before, read by Enedis each morning: the page shows the past days and their half hours. Add a meter on the electrical panel (Shelly 3EM…) for the live view.",
  "12 derniers mois": "Last 12 months",
  "Les jours relevés par Linky n'ont que le total de la maison : leur consommation compte dans « Autres usages ».":
    "The days read by Linky only have the whole home: their consumption counts in “Other uses”.",
  "Réseau, en relève": "Grid, as backup",
  "Changer les identifiants": "Change the credentials",
  Synchroniser: "Synchronise",
  "Retirer le compte {name} ?": "Remove the {name} account?",
  "Breezone oublie ses identifiants. Ce qu'il a déjà lu reste ; ce qui en dépend s'arrête.":
    "Breezone forgets its credentials. What it already read stays; what depends on it stops.",
  "Pas encore de relevé Linky.": "No Linky reading yet.",
  "Linky · Enedis": "Linky · Enedis",
  "Consommation jour par jour": "Consumption day by day",
  "Consommation mois par mois": "Consumption month by month",
  "Relevé par Enedis, le lendemain. Vos modules en mesurent {n} %.":
    "Read by Enedis, the next day. Your modules measure {n} % of it.",
  "Relevé par Enedis, le lendemain.": "Read by Enedis, the next day.",
  "Consommation Linky": "Linky consumption",
  "90 jours": "90 days",
  "Comptes et services": "Accounts and services",
  "Surplus solaire : chauffer ou rafraîchir la maison":
    "Solar surplus: heat or cool the home",
  "Plutôt que de rendre le surplus au réseau, chauffer les pièces choisies quand il fait froid dehors, ou les rafraîchir quand il fait chaud, jusqu'à la température voulue ; tout remettre comme avant quand le surplus s'arrête.":
    "Rather than give the surplus back to the grid, heat the chosen rooms when it is cold outside, or cool them when it is warm, up to the temperature wanted; put everything back as it was when the surplus stops.",
  "Surplus solaire : chauffer la maison": "Solar surplus: heat the home",
  "Surplus solaire : rafraîchir la maison": "Solar surplus: cool the home",
  "{n} automatismes créés": "{n} automations created",
  "Pièces à chauffer ou rafraîchir": "Rooms to heat or cool",
  "Chauffer quand il fait froid dehors": "Heat when it is cold outside",
  "Jusqu'à": "Up to",
  "Si la température extérieure est sous":
    "If the outdoor temperature is below",
  "Rafraîchir quand il fait chaud dehors": "Cool when it is warm outside",
  "Si la température extérieure dépasse": "If the outdoor temperature is above",
  "Créer les {n} automatismes": "Create the {n} automations",
  "Créer l'automatisme": "Create the automation",
  "Retour aux recettes": "Back to the recipes",
  "Cloud de Netatmo, par le compte lié (Réglages › Comptes et services) : en complément du local":
    "Netatmo's cloud, through the linked account (Settings › Accounts and services): on top of the local",
  "toutes les minutes (le cloud limite les appels)":
    "every minute (the cloud limits the calls)",
  "lignes de l'Écocompteur, et ce que le local n'a pas : volets, prises, lumières absents de HomeKit":
    "the Ecometer's lines, and what the local lacks: shutters, plugs, lights missing from HomeKit",
  "position et arrêt des volets, marche et arrêt, intensité":
    "position and stop of the shutters, on and off, brightness",
  "Un appareil déjà présent en local (même nom et même type, par HomeKit) n'est pas ajouté une seconde fois : il reste piloté en local, et passe par le cloud seulement pour ce que le local ne sait pas faire (arrêter un volet Legrand en cours de route) ou quand le local ne répond plus.":
    "A device already there locally (same name and type, through HomeKit) is not added a second time: it stays driven locally, and goes through the cloud only for what the local cannot do (stopping a Legrand shutter midway) or when the local does not answer.",
  Compte: "Account",
  "Réglages › Comptes et services": "Settings › Accounts and services",
  "Rapprochement avec vos appareils": "Matching with your devices",
  "Un appareil déjà présent en local n'est pas ajouté une seconde fois : reliez-le à son appareil local (il reste piloté en local, le cloud ne sert qu'à ce que le local ne sait pas faire), ou ignorez-le. {n} relié(s) sur {total}.":
    "A device already there locally is not added a second time: link it to its local device (it stays driven locally, the cloud only does what the local cannot), or ignore it. {n} linked out of {total}.",
  "Même appareil que « {name} » ({source}){how}":
    "Same device as “{name}” ({source}){how}",
  ", trouvé par son nom": ", found by its name",
  Ignoré: "Ignored",
  "Appareil à part": "A device of its own",
  "Automatique (par le nom)": "Automatic (by the name)",
  "Même que « {name} »": "Same as “{name}”",
  Ignorer: "Ignore",
  "Ignorer « {name} » ?": "Ignore “{name}”?",
  "Il disparaît de Breezone avec son historique et ses réglages. Vous pourrez le rétablir depuis « Appareils ignorés ».":
    "It leaves Breezone with its history and settings. You can bring it back from “Ignored devices”.",
  "Ignorer cet appareil": "Ignore this device",
  "Appareils ignorés": "Ignored devices",
  "Le module les voit toujours, Breezone les laisse de côté. Rétablis, ils reviennent sans leur ancien historique.":
    "The module still sees them, Breezone leaves them out. Brought back, they return without their former history.",
  Rétablir: "Bring back",
  "Désactivé : plus de synchronisation avec Airzone Cloud.":
    "Off: no more sync with Airzone Cloud.",
  "Désactivé : les couleurs Tempo viennent du relais public.":
    "Off: the Tempo colours come from the public relay.",
  "Désactivé : plus de relevés Enedis ; ceux déjà lus restent.":
    "Off: no more Enedis readings; those already read stay.",
  "Désactivé : le module Netatmo s'arrête, les appareils locaux continuent.":
    "Off: the Netatmo module stops, the local devices go on.",
  "Prévisions et vigilances de chaque installation, par Open-Meteo (données Météo-France) et MeteoAlarm. Sans compte : seules les coordonnées de la ville sont envoyées.":
    "Forecasts and warnings of each installation, from Open-Meteo (Météo-France data) and MeteoAlarm. No account: only the city's coordinates are sent.",
  "Désactivé : plus de météo ni de température extérieure ; les automatismes qui en dépendent attendent.":
    "Off: no more weather nor outdoor temperature; the automations that depend on them wait.",
  Actif: "On",
  "Activer {name}": "Turn on {name}",
  "Un compte ou un service relie Breezone à internet, toujours en plus de ce qu'il lit en local : rien n'en dépend pour piloter la maison. Chacun se désactive sans être oublié ; les identifiants restent chiffrés sur ce serveur.":
    "An account or a service links Breezone to the internet, always in addition to what it reads locally: nothing depends on it to drive the home. Each can be turned off without being forgotten; credentials stay encrypted on this server.",
  "Rechercher un compte ou un service": "Search an account or a service",
  "Aucun compte ni service ne correspond à « {query} ».":
    "No account or service matches “{query}”.",
  "Vos caméras et sonnettes EZVIZ : leur dernier événement et son image, et les coups de sonnette pour les automatismes. Le même compte que l'application EZVIZ, sans clé développeur.":
    "Your EZVIZ cameras and doorbells: their last event and its picture, and the rings for the automations. The same account as the EZVIZ app, no developer key.",
  "Conseil : créez un second compte EZVIZ et partagez-lui vos appareils depuis l'application ; Breezone n'a pas le mot de passe de votre compte principal.":
    "Tip: create a second EZVIZ account and share your devices with it from the app; Breezone does not get the password of your main account.",
  "Si le compte a la double authentification, une première connexion fait envoyer un code par EZVIZ : saisissez-le dans « Code reçu », puis connectez à nouveau.":
    "If the account has two-step verification, a first connection has EZVIZ send a code: type it in “Code received”, then connect again.",
  "Si EZVIZ chiffre les images, donnez le code de vérification des caméras (6 lettres, sur leur étiquette).":
    "If EZVIZ encrypts the pictures, give the verification code of the cameras (6 letters, on their label).",
  "Identifiant (e-mail ou téléphone)": "User name (e-mail or phone)",
  "Code reçu": "Code received",
  "Code de vérification des caméras": "Verification code of the cameras",
  "Désactivé : le module EZVIZ s'arrête, plus d'images ni de coups de sonnette.":
    "Off: the EZVIZ module stops, no more pictures nor rings.",
  "{email} : {n} appareil(s)": "{email}: {n} device(s)",
  Caméras: "Cameras",
  "Fichiers audio seulement : MP3, M4A, AAC, FLAC, WAV ou OGG":
    "Audio files only: MP3, M4A, AAC, FLAC, WAV or OGG",
  "Ajouter des fichiers": "Add files",
  "Sans titre": "Untitled",
  "Donnez d'abord une enceinte à la platine (bouton ENCEINTES).":
    "First give the deck a speaker (SPEAKERS button).",
  "Envoi de « {name} »…": "Sending « {name} »…",
  "Déposez pour jouer sur la platine {deck}": "Drop to play on deck {deck}",
  "{n} titre": "{n} track",
  "{n} titres": "{n} tracks",
  "{n} vidéo": "{n} video",
  "{n} vidéos": "{n} videos",
  Vidéo: "Video",
  "Afficher la vidéo": "Show the video",
  "Masquer la vidéo": "Hide the video",
  "Une vidéo se joue sur l'enceinte du navigateur : son son passe dans la table, son image s'affiche derrière l'histogramme. Une enceinte Sonos ne la joue pas.":
    "A video plays on the browser speaker: its sound goes through the table, its picture shows behind the spectrum. A Sonos speaker does not play it.",
  Libre: "Free",
  "Aucune enceinte.": "No speaker.",
  "Éteindre « {name} »": "Switch off « {name} »",
  "Allumer « {name} »": "Switch on « {name} »",
  "Glisser vers le haut ou le bas pour régler l'intensité":
    "Drag up or down to set the brightness",
  Crossfader: "Crossfader",
  "Pas de position sur ce que joue la platine":
    "No position in what the deck plays",
  "Rien en lecture": "Nothing playing",
  "Aucune enceinte": "No speaker",
  Précédent: "Previous",
  Pause: "Pause",
  Lecture: "Play",
  Suivant: "Next",
  Graves: "Bass",
  Aigus: "Treble",
  Loudness: "Loudness",
  "Ton fixe": "Keep pitch",
  "Aller à": "Go to",
  Table: "Table",
  "Couper tout": "Stop all",
  "Volume de la platine A": "Volume of deck A",
  Général: "Main",
  Fondu: "Fade",
  "Volume de la platine B": "Volume of deck B",
  "← Fondu vers A": "← Fade to A",
  "Fondu vers B →": "Fade to B →",
  "charger sur la platine A ou B": "load on deck A or B",
  "charger sur la platine {deck}": "load on deck {deck}",
  Favoris: "Favourites",
  "Lecture impossible : « {title} »": "Cannot play « {title} »",
  "Chercher un favori…": "Search a favourite…",
  "Donnez d'abord une enceinte à une platine (bouton ENCEINTES) : ses favoris s'affichent ici.":
    "First give a deck a speaker (SPEAKERS button): its favourites show here.",
  Albums: "Albums",
  "Rien ne correspond.": "Nothing matches.",
  "Ni dossier ni fichier audio ici.": "No folder nor audio file here.",
  "Dossier trop grand : seules les 2 000 premières entrées sont affichées.":
    "Folder too large: only its first 2,000 entries are shown.",
  "Chercher dans ce dossier…": "Search this folder…",
  "Donnez d'abord une enceinte à une platine (bouton ENCEINTES) pour y jouer les albums.":
    "First give a deck a speaker (SPEAKERS button) to play the albums on it.",
  "Pour jouer les fichiers et les albums, les enceintes doivent joindre Breezone sur le réseau local.":
    "To play the files and the albums, the speakers must reach Breezone on the local network.",
  "Indiquer son adresse dans Réglages › Serveurs":
    "Give its address in Settings › Servers",
  "Un administrateur doit indiquer son adresse dans Réglages › Serveurs.":
    "An administrator must give its address in Settings › Servers.",
  "Adresse sur le réseau local": "Address on the local network",
  "Trouvée par Breezone. Les enceintes y prennent les fichiers et les albums qu'elles jouent.":
    "Found by Breezone. The speakers take the files and albums they play there.",
  "Les enceintes y prennent les fichiers et les albums qu'elles jouent. Dans un conteneur, Breezone ne peut pas la trouver seul : l'adresse du serveur et le port publié.":
    "The speakers take the files and albums they play there. Inside a container, Breezone cannot find it itself: the address of the server and the published port.",
  "Les enceintes y prennent les fichiers et les albums qu'elles jouent. Vide : trouvée par Breezone.":
    "The speakers take the files and albums they play there. Empty: found by Breezone.",
  "Plein écran": "Full screen",
  "Quitter le plein écran": "Leave full screen",
  Son: "Sound",
  Musique: "Music",
  Playlist: "Playlist",
  "Replier la playlist": "Fold the playlist",
  "Aucun favori.": "No favourite.",
  "Ou sans adresse": "Or without an address",
  "Aucun matériel nécessaire : la table joue sur cet appareil (le navigateur) ou sur les enceintes des autres modules (Sonos…)":
    "No hardware needed: the table plays on this device (the browser) or on the speakers of the other modules (Sonos…)",
  "toutes les 3 s": "every 3 s",
  "ce que joue chaque platine (par la première de ses enceintes), ses enceintes, le crossfader et le volume général":
    "what each deck plays (through the first of its speakers), its speakers, the crossfader and the main volume",
  "lecture, volume et favori de chaque platine, regroupement de ses enceintes, crossfader avec ou sans fondu, noms et couleurs des pads":
    "play, volume and favourite of each deck, grouping of its speakers, crossfader with or without a fade, names and colours of the pads",
  "Ajoutez la table : la page « Ambiance » apparaît dans le menu, même sans enceinte. Chaque platine y reçoit ses enceintes, ou joue sur cet appareil. Les pads sont des boutons que les automatisations écoutent.":
    "Add the table: the « Ambience » page shows in the menu, even without a speaker. Each deck gets its speakers there, or plays on this device. The pads are buttons the automations listen to.",
  "Pad {n}": "Pad {n}",
  "Cette partie de la page demande une version plus récente de Breezone.":
    "This part of the page needs a newer version of Breezone.",
  "Cette page n'existe plus : son module a été retiré ou désactivé.":
    "This page no longer exists: its module was removed or switched off.",
  Enceintes: "Speakers",
  "en lecture": "playing",
  "en pause": "paused",
  télévision: "TV",
  "API locale des enceintes (port 1400), par l'une d'elles : sans compte Sonos":
    "Local API of the speakers (port 1400), through one of them: no Sonos account",
  "lecture en cours (titre, artiste, radio, télévision), volume, son coupé, favoris et groupes de chaque enceinte":
    "what plays (title, artist, radio, TV), volume, mute, favourites and groups of each speaker",
  "lecture et pause, morceau suivant ou précédent, volume, son coupé, favori à jouer, regroupement des enceintes":
    "play and pause, next or previous track, volume, mute, a favourite to play, grouping of the speakers",
  "Une seule source pour tout le réseau Sonos : les enceintes arrière, le caisson et la seconde enceinte d'une paire stéréo font partie de leur enceinte principale. Les favoris se gèrent dans l'application Sonos.":
    "One source for the whole Sonos household: the surrounds, the sub and the second speaker of a stereo pair belong to their main speaker. Favourites are managed in the Sonos app.",
  "en ligne": "online",
  "hors ligne": "offline",
  "Cloud d'EZVIZ, par le compte lié (Réglages › Comptes et services), comme l'application EZVIZ":
    "EZVIZ's cloud, through the linked account (Settings › Accounts and services), as the EZVIZ app does",
  "toutes les 8 s (pour les coups de sonnette)": "every 8 s (for the rings)",
  "caméras et sonnettes : en ligne, dernier événement (mouvement, personne, appel) et son image":
    "cameras and doorbells: online, last event (motion, person, call) and its picture",
  "rien pour l'instant": "nothing for now",
  "Un coup de sonnette est un appui de bouton : il peut déclencher un automatisme. Les images chiffrées par EZVIZ se lisent avec le code de vérification des caméras (sur leur étiquette), donné dans le compte.":
    "A ring is a button press: it can start an automation. The pictures EZVIZ encrypts are read with the verification code of the cameras (on their label), given in the account.",
  "L'image n'a pas pu être lue.": "The picture could not be read.",
  "Pas encore d'image aujourd'hui.": "No picture yet today.",
  "Dernière image de « {name} »": "Last picture of “{name}”",
  Mouvement: "Motion",
  "En ligne": "Online",
  "{event}, {when}": "{event}, {when}",
  "Aucun événement aujourd'hui": "No event today",
  "Dernier coup de sonnette {when}": "Last ring {when}",
  "Pas de coup de sonnette depuis le démarrage du serveur":
    "No ring since the server started",
  "Bouton {n} appuyé": "Button {n} pressed",
  "Aucun automatisme sur ce bouton": "No automation on this button",
  "Bouton {n}": "Button {n}",
  "Aucun automatisme": "No automation",
  "Dernières 24 h": "Last 24 h",
  "La courbe vient avec l'historique.": "The curve comes with the history.",
  "Courbe des dernières 24 h": "Curve of the last 24 h",
  "Sans courbe : ses commandes": "No curve: its controls",
  "Dans Netatmo : {name}": "In Netatmo: {name}",
  "Prix et couleur Tempo (petit)": "Price and Tempo colour (small)",
  "Lumière indisponible": "Light unavailable",
  "{n} lumière(s)": "{n} light(s)",
  "Lumière ou pièce, intensité et couleurs":
    "Light or room, brightness and colours",
  "Lumière ou pièce": "Light or room",
  Montrer: "Show",
  "Pièce · {name}": "Room · {name}",
  "Ventilation · {measure}": "Ventilation · {measure}",
  "Graphique des pièces ventilées": "Chart of the ventilated rooms",
  "Pièces ventilées · {measure}": "Ventilated rooms · {measure}",
  inchangé: "unchanged",
  "Réglages enregistrés": "Settings saved",
  "Les mots de passe et clés restent chiffrés sur le serveur : laissés vides, ils ne changent pas.":
    "Passwords and keys stay encrypted on the server: left blank, they do not change.",
  "API native d'ESPHome (port 6053), chiffrée avec la clé de l'appareil : une connexion gardée ouverte, l'appareil envoie chaque changement":
    "ESPHome native API (port 6053), encrypted with the device's key: a connection kept open, the device sends every change",
  "en direct": "live",
  "interrupteurs, lumières, volets, puissances, et température, humidité, pression, CO₂ et luminosité":
    "switches, lights, shutters, power, and temperature, humidity, pressure, CO₂ and illuminance",
  "marche et arrêt, intensité, température de blanc et couleur des lumières, position et arrêt des volets":
    "on and off, brightness, white temperature and colour of the lights, position and stop of the shutters",
  "La clé est celle de la section « api: encryption: key » de la configuration ESPHome de l'appareil. Un appareil sans chiffrement s'ajoute sans clé.":
    "The key is the one in the “api: encryption: key” section of the device's ESPHome configuration. A device without encryption is added without a key.",
  "API HTTP locale de Tasmota : aucun compte nécessaire":
    "Tasmota's local HTTP API: no account needed",
  "état des relais et des lumières, puissance, tension, intensité et énergie, capteurs de température, humidité, pression, CO₂ et luminosité":
    "state of the relays and lights, power, voltage, current and energy, temperature, humidity, pressure, CO₂ and illuminance sensors",
  "marche et arrêt des relais, intensité, température de blanc et couleur des lumières":
    "on and off of the relays, brightness, white temperature and colour of the lights",
  "Protocole local des prises et ampoules TP-Link (Kasa, Tapo) : le compte TP-Link sert seulement à ouvrir la session locale, rien ne passe par le cloud":
    "Local protocol of TP-Link plugs and bulbs (Kasa, Tapo): the TP-Link account only opens the local session, nothing goes through the cloud",
  "état des prises et des multiprises voie par voie, intensité et couleur des ampoules, puissance et énergie du jour":
    "state of the plugs and of each outlet of the power strips, brightness and colour of the bulbs, power and today's energy",
  "Les Tapo et les Kasa récentes demandent l'adresse e-mail et le mot de passe du compte TP-Link (celui de l'application) : ils restent chiffrés sur le serveur.":
    "Tapo and recent Kasa devices ask for the e-mail address and password of the TP-Link account (the app's): they stay encrypted on the server.",
  "API locale de la caméra ou du NVR Reolink, avec son identifiant : aucun compte Reolink nécessaire":
    "Local API of the Reolink camera or NVR, with its login: no Reolink account needed",
  "chaque caméra : mouvement et ce qui l'a causé (personne, véhicule, animal), coups de sonnette, image":
    "each camera: motion and what caused it (person, vehicle, animal), doorbell rings, picture",
  "Un coup de sonnette Reolink est un appui de bouton : il peut déclencher un automatisme.":
    "A Reolink doorbell ring is a button press: it can trigger an automation.",
  "toutes les 30 min": "every 30 min",
  "puissance prévue maintenant, production prévue aujourd'hui, restant à produire et demain":
    "power expected now, production expected today, still to come and tomorrow",
  "Breezone cherche sur le réseau les produits qu'il sait piloter : WebServers Airzone, Shelly, bornes V2C Trydan, clés Wi-Fi Hoymiles, micro-onduleurs Deye, prises et compteurs Anker SOLIX, ponts Philips Hue, passerelles Delta Dore Tydom, VMC Renson Healthbox, accessoires HomeKit (Legrand, VELUX…), modules ESPHome et Tasmota, prises Kasa, caméras Reolink et téléviseurs LG, Samsung et Android TV. Serveurs Matter, Zigbee2MQTT et brokers MQTT compris. Les prises et ampoules Tapo s'ajoutent par leur adresse.":
    "Breezone looks on the network for the products it can drive: Airzone WebServers, Shelly, V2C Trydan chargers, Hoymiles Wi-Fi sticks, Deye micro-inverters, Anker SOLIX plugs and meters, Philips Hue bridges, Delta Dore Tydom gateways, Renson Healthbox ventilation, HomeKit accessories (Legrand, VELUX…), ESPHome and Tasmota modules, Kasa plugs, Reolink cameras and LG, Samsung and Android TV TVs. Matter and Zigbee2MQTT servers and MQTT brokers included. Tapo plugs and bulbs are added by their address.",
  Capteurs: "Sensors",
  "Personne détectée": "Person detected",
  "Véhicule détecté": "Vehicle detected",
  "Animal détecté": "Animal detected",
  "Mouvement détecté": "Motion detected",
  "Coup de sonnette": "Doorbell ring",
  "Aucune présence": "No presence",
  "Aucun mouvement": "No motion",
  "Fuite d'eau": "Water leak",
  Fumée: "Smoke",
  "Pas de fumée": "No smoke",
  Vibration: "Vibration",
  "Aucune vibration": "No vibration",
  Sec: "Dry",
  "batterie {n} %": "battery {n} %",
  "{value} prévus aujourd'hui": "{value} expected today",
  "{value} restants": "{value} to come",
  "{value} demain": "{value} tomorrow",
  Licences: "Licenses",
  "La production solaire prévue selon la météo : maintenant, aujourd'hui, ce qui reste à produire et demain. Sans compte : seules la position de la ville et la description des panneaux sont envoyées.":
    "The solar production expected from the weather: now, today, what is still to come and tomorrow. No account: only the position of the city and the description of the panels are sent.",
  "Donnez la puissance crête des panneaux (en kWc, sur la facture de l'installateur), leur inclinaison et leur orientation.":
    "Give the peak power of the panels (in kWp, on the installer's invoice), their tilt and their orientation.",
  "La prévision est faite pour la ville de l'installation. Une clé d'API Forecast.Solar, facultative, donne des prévisions plus fines.":
    "The forecast is made for the city of the installation. A Forecast.Solar API key, optional, gives finer forecasts.",
  "Puissance crête (kWc)": "Peak power (kWp)",
  "Inclinaison (°, 0 = à plat)": "Tilt (°, 0 = flat)",
  "Orientation (°, 0 = sud, -90 = est, 90 = ouest)":
    "Orientation (°, 0 = south, -90 = east, 90 = west)",
  "Clé d'API (facultative)": "API key (optional)",
  "Clé d'API": "API key",
  "Désactivé : plus de prévision de production ; les automatismes qui en dépendent attendent.":
    "Off: no production forecast; the automations that depend on it wait.",
  "{kwp} kWc · inclinaison {dec}° · orientation {az}°":
    "{kwp} kWp · tilt {dec}° · orientation {az}°",
  "Service en ligne Forecast.Solar, réglé dans Réglages › Comptes et services : la prévision de production selon la météo":
    "Forecast.Solar online service, set in Settings › Accounts and services: the production forecast from the weather",
  "Ses panneaux (puissance, inclinaison, orientation) se règlent dans Comptes et services ; la prévision est faite pour la ville de l'installation.":
    "Its panels (power, tilt, orientation) are set in Accounts and services; the forecast is made for the city of the installation.",
  "Compte ou service": "Account or service",
  "À 20 h, si la production prévue demain dépasse 10 kWh, prévenir pour y décaler lessives et recharges.":
    "At 8 pm, if tomorrow's expected production is above 10 kWh, notify to move laundry and charging to it.",
  "aujourd'hui": "today",
  "Beaucoup de soleil prévu demain : c'est le jour pour les lessives et la recharge.":
    "Plenty of sun expected tomorrow: the day for laundry and charging.",
  "Belle journée solaire demain : prévenir": "Sunny day tomorrow: notify",
  demain: "tomorrow",
  "Prévision solaire": "Solar forecast",
  Prévue: "Expected",
  "Production, prévision et consommation toutes les 15 minutes":
    "Production, forecast and consumption every 15 minutes",
  "Réglez Forecast.Solar dans Réglages › Comptes et services pour voir la production attendue.":
    "Set up Forecast.Solar in Settings › Accounts and services to see the expected production.",
  "Reste à produire": "Still to produce",
  "Selon la météo, l'orientation et la puissance des panneaux":
    "From the weather, the orientation and the power of the panels",
  "Soleil demain": "Sun tomorrow",
  "sur {kwh} prévus": "of {kwh} expected",
  "Reprendre les pièces de son application": "Take the rooms of its app",
  "demande une autre version de l'interface des modules":
    "needs another version of the module interface",
  "demande Breezone {version}": "needs Breezone {version}",
  "demande {name} (version plus récente)": "needs {name} (a newer version)",
  "demande le compte {name}": "needs the {name} account",
  "{name} {version} installé": "{name} {version} installed",
  "Bibliothèque de modules": "Library of modules",
  "Les modules publiés par Breezone, signés comme ses mises à jour. Seuls ceux qui fonctionnent avec ce serveur s'installent ; ils ne se chargent que lorsqu'un appareil ou un compte s'en sert.":
    "The modules published by Breezone, signed like its updates. Only those that work with this server can be installed; they load only when a device or an account uses them.",
  "Aucun module publié pour l'instant.": "No module published yet.",
  "version {version}": "version {version}",
  "Installé ({version})": "Installed ({version})",
  "Mettre à jour ({version})": "Update ({version})",
  Installer: "Install",
  Incompatible: "Incompatible",
  "Modules installés": "Installed modules",
  "Ceux qui viennent de la bibliothèque, de Breezone ou d'un fichier. Ceux qui font partie de Breezone n'y figurent pas.":
    "Those from the library, from Breezone or from a file. Those that are part of Breezone are not listed.",
  "Aucun pour l'instant.": "None yet.",
  "Ne fonctionne pas avec cette version de Breezone":
    "Does not work with this version of Breezone",
  "En service": "In use",
  "Chargé seulement quand il sert": "Loaded only when used",
  "Version précédente": "Previous version",
  "Le module est supprimé de ce serveur. Retirez d'abord ses appareils et son compte.":
    "The module is deleted from this server. Remove its devices and its account first.",
  "Installer depuis un fichier": "Install from a file",
  "Le paquet (.bzm) et sa signature (.bzm.sig) : un module que Breezone n'a pas signé est refusé.":
    "The package (.bzm) and its signature (.bzm.sig): a module Breezone did not sign is refused.",
  Paquet: "Package",
  Signature: "Signature",
  Radio: "Radio",
  Autre: "Other",
  "Glisser sur une platine": "Drag onto a deck",
  Bibliothèque: "Library",
  "Des modules installés sont concernés": "Some installed modules are affected",
  "{id} {version} sera remplacé par la version {replacement}, compatible.":
    "{id} {version} will be replaced by version {replacement}, which works with it.",
  "{id} {version} ne fonctionnera plus : il sera désactivé, sans être supprimé.":
    "{id} {version} will no longer work: it will be switched off, not deleted.",
  "non officiel · {name}": "unofficial · {name}",
  "Source « {name} » illisible : {error}":
    "Source « {name} » unreadable: {error}",
  "en développement, non signé": "in development, not signed",
  "Sources de modules": "Sources of modules",
  "La bibliothèque de Breezone, et celles que vous ajoutez : chacune signe ses modules avec sa propre clé. Un module venu d'une autre source ne remplace jamais un module de Breezone.":
    "Breezone's library, and those you add: each signs its modules with its own key. A module from another source never replaces a module of Breezone.",
  officielle: "official",
  Activée: "On",
  "Retirer la source « {name} » ?": "Remove the source « {name} »?",
  "Ses modules ne sont plus proposés. Une source dont des modules sont installés ne se retire pas.":
    "Its modules are no longer offered. A source with installed modules cannot be removed.",
  "Ajouter une source": "Add a source",
  "L'adresse du dossier de son index.json (HTTPS, ou HTTP sur le réseau local) et sa clé publique Ed25519, en base64.":
    "The address of the folder of its index.json (HTTPS, or HTTP on the local network) and its Ed25519 public key, in base64.",
  "Clé publique": "Public key",
  "Module {name} installé": "Module {name} installed",
  "Installer le module": "Install the module",
  "Installer (non officiel · {name})": "Install (unofficial · {name})",
  "demain {time}": "tomorrow {time}",
  "surplus solaire": "solar surplus",
  "pas de charge": "no charging",
  "jusqu'à {kw} kW": "up to {kw} kW",
  "≈ {kwh} possibles": "≈ {kwh} possible",
  "Prochaine charge : {start} → {end}": "Next charge: {start} → {end}",
  "Charger maintenant": "Charge now",
  "{kw} kW (maximum)": "{kw} kW (maximum)",
  Maximum: "Maximum",
  Débranchement: "Unplugged",
  kWh: "kWh",
  "La borne garde son délestage : elle baisse seule si la maison consomme trop.":
    "The charger keeps its load shedding: it lowers by itself if the home uses too much.",
  "Lancer à {kw} kW": "Start at {kw} kW",
  "jusqu'à {time}": "until {time}",
  "encore {kwh}": "{kwh} to go",
  "jusqu'au débranchement": "until unplugged",
  "Charge immédiate à {kw} kW, {end}": "Charging now at {kw} kW, {end}",
  "Arrêter la charge immédiate": "Stop the charge now",
  "La borne règle seule son courant": "The charger sets its own current",
  "Délestage selon sa pince de mesure (mode dynamique)":
    "Load shedding by its current clamp (dynamic mode)",
  "Breezone peut couper ce délestage":
    "Breezone may switch this load shedding off",
  "Pour régler lui-même le courant (charge solaire, profils de puissance). Éteint : la borne garde son délestage, Breezone ne fait que démarrer et arrêter la charge.":
    "To set the current itself (solar charging, power profiles). Off: the charger keeps its load shedding, Breezone only starts and stops the charge.",
  Suspendre: "Pause",
  "Branchez d'abord la voiture": "Plug the car in first",
  "Ne pas charger": "Do not charge",
  "au maximum": "at the maximum",
  "Nuit bleue (Tempo)": "Blue night (Tempo)",
  "Nuit bleue": "Blue night",
  "« {name} » : une puissance de 0 à 50 kW.":
    "“{name}”: a power from 0 to 50 kW.",
  Profils: "Profiles",
  "Profils de recharge": "Charging profiles",
  actif: "in use",
  "charge maintenant jusqu'à": "charges now up to",
  "son maximum": "its maximum",
  "jusqu'à une heure": "until a time",
  "jusqu'à une énergie": "until some energy",
  "Profils de puissance de la borne": "Power profiles of the charger",
  "Les profils de charge de l'appli de la borne baissent sa puissance selon l'heure, jusqu'à ne plus charger. Breezone les coupe dès qu'il pilote la borne ; les allumer ici laisse la borne à son appli.":
    "The charging profiles of the charger's app lower its power by the hour, down to no charge. Breezone switches them off as soon as it drives the charger; switching them on here leaves the charger to its app.",
  "Les profils de puissance de son appli sont actifs":
    "The power profiles of its app are on",
  "Ils baissent sa puissance selon l'heure, jusqu'à ne plus charger : Breezone les coupe le temps de cette charge, puis les rallume.":
    "They lower its power by the hour, down to no charge: Breezone switches them off for this charge, then on again.",
  "La minuterie de la borne est active": "The charger timer is on",
  "Elle empêche la borne de charger en dehors de ses créneaux : Breezone la coupe le temps de cette charge, puis la rallume.":
    "It keeps the charger from charging outside its hours: Breezone switches it off for this charge, then on again.",
  "Minuterie de la borne": "Charger timer",
  "Une plage du tarif d'électricité": "A stretch of the electricity tariff",
  "Le tarif est en": "The tariff is in",
  "Le tarif de demain est en": "Tomorrow's tariff is in",
  "suit le surplus solaire": "follows the solar surplus",
  "tout jour": "any day",
  "Type de jour": "Kind of day",
  "toute la journée": "all day",
  "Le tarif change de plage": "The tariff changes stretch",
  "passe en": "comes into",
  "Une condition d'un module": "A condition of a module",
  "Condition indisponible": "Condition unavailable",
  "Un module change d'état": "A module changes state",
  "Scannez ce QR code avec l'appareil photo du téléphone pour ouvrir Breezone sur le serveur {server} avec l'identifiant {name}.":
    "Scan this QR code with the phone's camera to open Breezone on the server {server} with the username {name}.",
  "Partage impossible": "Sharing failed",
  "Connecter un téléphone pour {name}": "Connect a phone for {name}",
  "Scannez ce QR code avec l'appareil photo du téléphone : l'application Breezone s'ouvre avec le serveur et l'identifiant remplis. Il ne reste qu'à saisir le mot de passe, qui n'est pas dans le QR code.":
    "Scan this QR code with the phone's camera: the Breezone app opens with the server and the username filled in. Only the password is left to type; it is not in the QR code.",
  "Adresse du serveur": "Server address",
  "L'adresse que le téléphone joint : celle du réseau local à la maison, ou l'adresse publique pour l'utiliser de partout.":
    "The address the phone reaches: the one on the home network, or the public address to use it from anywhere.",
  "Cette adresse ne marche que sur cet ordinateur : mettez celle que le téléphone joint (par exemple http://192.168.1.20:8427).":
    "This address only works on this computer: put the one the phone reaches (for example http://192.168.1.20:8427).",
  "QR code de connexion": "Sign-in QR code",
  "Adresse attendue : http://… ou https://…":
    "Expected address: http://… or https://…",
  "Lien copié": "Link copied",
  "Copier le lien": "Copy the link",
  "Télécharger l'image": "Download the image",
  Partager: "Share",
  "Connecter un téléphone": "Connect a phone",
  Copié: "Copied",
  "Jeton révoqué": "Token revoked",
  "Jetons d'accès (MCP)": "Access tokens (MCP)",
  "Un assistant (Claude, ChatGPT…) ou un script se connecte avec un jeton au lieu de votre mot de passe, avec vos droits : il lit l'état de la maison, pilote les appareils, écrit des routines, des automatismes et des programmations, et installe des modules si vous êtes administrateur. Révoquez un jeton pour le couper aussitôt.":
    "An assistant (Claude, ChatGPT…) or a script signs in with a token instead of your password, with your rights: it reads the state of the home, drives the devices, writes routines, automations and schedules, and installs modules if you are an administrator. Revoke a token to cut it off at once.",
  "Aucun jeton pour l'instant.": "No token yet.",
  "utilisé {when}": "used {when}",
  "jamais utilisé": "never used",
  "L'outil qui s'en sert est coupé aussitôt et ne pourra plus se connecter avec.":
    "The tool using it is cut off at once and can no longer sign in with it.",
  "Créer un jeton": "Create a token",
  "Jeton créé": "Token created",
  "Nouveau jeton d'accès": "New access token",
  "Copiez-le maintenant : il ne sera plus affiché. Il donne vos droits à qui le possède.":
    "Copy it now: it will not be shown again. Whoever holds it gets your rights.",
  "Donnez-lui le nom de l'outil qui s'en servira, pour le reconnaître et le révoquer plus tard.":
    "Name it after the tool that will use it, to recognise it and revoke it later.",
  Jeton: "Token",
  "Adresse du serveur MCP": "MCP server address",
  "Claude Code": "Claude Code",
  "Autres clients MCP (configuration JSON)":
    "Other MCP clients (JSON configuration)",
  "L'assistant doit joindre cette adresse : depuis l'extérieur de la maison, mettez l'adresse publique du serveur (Réglages › Serveurs).":
    "The assistant must reach this address: from outside the home, set the public address of the server (Settings › Servers).",
  "Claude sur mon ordinateur": "Claude on my computer",
  "Recharge : charger en heures creuses": "Charging: charge in off-peak hours",
  "Recharge : nuit bleue (Tempo)": "Charging: blue night (Tempo)",
  "Au lever du soleil, la borne charge sur le surplus (son intensité suit le soleil) ; au coucher, elle ne charge plus.":
    "At sunrise, the charger charges on the surplus (its current follows the sun); at sunset, it stops charging.",
  "Solaire en journée": "Solar by day",
  "ne charge pas": "does not charge",
  "charge sur le surplus solaire": "charges on the solar surplus",
  "laisse la borne faire": "leaves it to the charger",
  "en suivant le surplus, au plus": "following the surplus, at most",
  "à puissance fixe": "at a fixed power",
  "dès un surplus de": "from a surplus of",
  "son minimum (6 A)": "its minimum (6 A)",
  "Recharge de la borne": "Charging of the charger",
  "la borne décide": "the charger decides",
  "En charge selon les automatismes jusqu'à {end}":
    "Charging by the automations until {end}",
  "Ce que prévoient les automatismes": "What the automations plan",
  "Profils ›": "Profiles ›",
  "Maintenant : « {what} », choisi par {rule}":
    "Now: “{what}”, chosen by {rule}",
  "Maintenant : « {what} »": "Now: “{what}”",
  "Aucun automatisme n'a encore dit quoi faire à la borne.":
    "No automation has told the charger what to do yet.",
  "Aucun automatisme ne pilote la borne : elle charge quand la voiture est branchée.":
    "No automation drives the charger: it charges when the car is plugged in.",
  "L'appli de la borne décide des heures de charge":
    "The app of the charger decides when it charges",
  "{rules} la couperont dès qu'ils piloteront la borne : Breezone décidera alors.":
    "{rules} will switch it off as soon as they drive the charger: Breezone then decides.",
  "Un automatisme ou une charge immédiate la coupe : Breezone décide alors.":
    "An automation or a charge now switches it off: Breezone then decides.",
  "Sans interruption : passe avant les automatismes et le surplus solaire.":
    "Without a break: comes before the automations and the solar surplus.",
  "Revenir aux automatismes": "Back to the automations",
  "profil supprimé": "deleted profile",
  "La borne décide": "The charger decides",
  "Ouvrir l'automatisme": "Open the automation",
  "Quand {when}, si {conditions} : {then}":
    "When {when}, if {conditions}: {then}",
  "Quand {when} : {then}": "When {when}: {then}",
  "sinon {else}": "else {else}",
  "ensuite {over}": "then {over}",
  "Autres jours": "Other days",
  "Rappel : ils se règlent dans Automatismes. Touchez une plage pour ouvrir le sien.":
    "A reminder: they are set in Automations. Tap a stretch to open its own.",
  "Aucun automatisme ne pilote encore la borne : partez d'une recette ci-dessus.":
    "No automation drives the charger yet: start from a recipe above.",
  "en pause : l'appli de la borne décide":
    "paused: the app of the charger decides",
  désactivé: "off",
  "Certaines conditions ne se savent qu'au moment venu (présence, mesure, appareil) : la frise les suppose vraies.":
    "Some conditions are only known when the time comes (presence, a measure, a device): the frieze takes them as true.",
  "Sans heure fixe": "Without a set time",
  "Sur la même heure, le dernier automatisme déclenché l'emporte. Si la programmation de l'appli d'une borne est allumée, ses automatismes sont en pause.":
    "At the same time, the last automation started wins. When the schedule of the app of a charger is on, its automations are paused.",
  "Profils enregistrés": "Profiles saved",
  "Profil {n}": "Profile {n}",
  "Aucun profil pour l'instant : ajoutez-en un, par exemple « Nuit 7 kW ».":
    "No profile yet: add one, for instance “Night 7 kW”.",
  "Puissance de {name}": "Power of {name}",
  "de la borne": "of the charger",
  "Supprimer {name}": "Delete {name}",
  "La couleur sert aux frises. Une borne qui ne peut pas tant tire son maximum ; une borne en mode dynamique garde son délestage.":
    "The colour is for the friezes. A charger that cannot give that much draws its maximum; a charger in dynamic mode keeps its load shedding.",
  "Ce que la borne peut tirer au plus. Quand elle charge, ce sont les automatismes qui le disent.":
    "What the charger may draw at most. When it charges is up to the automations.",
  "Nouvel automatisme :": "New automation:",
  "Les charges programmées dans l'appli de la borne. Breezone la coupe dès qu'il pilote la borne ; l'allumer ici laisse la borne à son appli. Un mode éco de son appli peut aussi retenir la charge : il ne se coupe que dans l'appli.":
    "The charges scheduled in the app of the charger. Breezone switches it off as soon as it drives the charger; switching it on here leaves the charger to its app. An eco mode of its app may hold the charge back too: it is switched off in the app only.",
  "Automatisme supprimé": "Automation deleted",
  "Pendant les heures creuses du tarif, la borne charge (jusqu'à la puissance d'un profil, ou à son maximum) ; en heures pleines, elle ne charge pas.":
    "During the off-peak hours of the tariff, the charger charges (up to the power of a profile, or at its maximum); during the peak hours, it does not.",
  "Les jours bleus, la borne charge pendant les heures creuses (jusqu'à la puissance d'un profil, ou à son maximum). Les jours blancs et rouges, et en heures pleines, elle ne charge pas.":
    "On blue days, the charger charges during the off-peak hours (up to the power of a profile, or at its maximum). On white and red days, and during the peak hours, it does not.",
  "charge, jusqu'à": "charges, up to",
  "Maximum de la borne": "Charger's maximum",
  "Modbus TCP en local (port 502), à activer dans l'application Anker : appareil › réglages › « Three-Party Control Settings »":
    "Local Modbus TCP (port 502), to turn on in the Anker app: device › settings › “Three-Party Control Settings”",
  "prise : état, puissance, tension, intensité et énergie ; compteur : puissance (par phase en triphasé), énergie soutirée et injectée, second jeu de pinces s'il est utilisé":
    "plug: state, power, voltage, current and energy; meter: power (per phase in three phase), energy drawn and returned, second set of clamps if used",
  "marche et arrêt de la prise": "on and off of the plug",
  "Smart Plug Gen 2 et Smart Meter Gen 2 seulement. La SolarBank n'a pas d'accès local : elle passe par le cloud d'Anker.":
    "Smart Plug Gen 2 and Smart Meter Gen 2 only. The SolarBank has no local access: it goes through Anker's cloud.",
  "Protocole local du boîtier Wi-Fi intégré (Solarman, port 8899) : aucun compte Solarman ou Deye Cloud nécessaire":
    "Local protocol of the built-in Wi-Fi logger (Solarman, port 8899): no Solarman or Deye Cloud account needed",
  "puissance, tension, intensité, fréquence, température et production du micro-onduleur ; puissance et production de chaque entrée":
    "power, voltage, current, frequency, temperature and production of the micro-inverter; power and production of each input",
  "Le numéro de série du boîtier Wi-Fi est lu sur sa page web (identifiant admin). Si le boîtier ferme le port 8899, Breezone lit sa page web : puissance et production seulement, sans les panneaux. Le boîtier s'éteint la nuit avec les panneaux.":
    "The serial number of the Wi-Fi logger is read from its web page (user admin). If the logger closes port 8899, Breezone reads its web page: power and production only, without the panels. The logger turns off at night with the panels.",
  "Votre SolarBank : sa charge, ce qu'elle charge ou restitue, ce que donnent ses panneaux et ce qu'elle envoie à la maison, toutes les minutes. Anker ne lui donne pas d'accès local : elle passe par le cloud d'Anker, avec le compte de l'application. Les prises et le compteur Anker se lisent en local (module Anker SOLIX Modbus TCP).":
    "Your SolarBank: its charge, what it charges or gives back, what its panels give and what it sends to the home, every minute. Anker gives it no local access: it goes through Anker's cloud, with the account of the app. The Anker plugs and meter are read locally (Anker SOLIX Modbus TCP module).",
  "Conseil : créez un second compte Anker et partagez-lui le système depuis l'application (Membres) ; une connexion à votre compte principal pourrait déconnecter l'application.":
    "Tip: create a second Anker account and share the system with it from the app (Members); a login to your main account could log the app out.",
  "Si Anker demande un code de vérification, connectez-vous une fois à ce compte dans l'application Anker, puis réessayez ici.":
    "If Anker asks for a verification code, log in to this account once in the Anker app, then try again here.",
  "E-mail du compte Anker": "E-mail of the Anker account",
  "Pays du compte (FR par défaut)": "Country of the account (FR by default)",
  "Désactivé : le module Anker SOLIX (cloud) s'arrête, la SolarBank n'est plus lue.":
    "Off: the Anker SOLIX (cloud) module stops, the SolarBank is no longer read.",
  "{email} : {n} SolarBank": "{email}: {n} SolarBank",
  "Cloud d'Anker, par le compte lié (Réglages › Comptes et services) : la SolarBank n'a pas d'accès local":
    "Anker's cloud, through the linked account (Settings › Accounts and services): the SolarBank has no local access",
  "toutes les minutes": "every minute",
  "Service MyHoben, par l'identifiant du poêle (menu Wi-Fi) : le poêle n'a pas d'accès local":
    "MyHoben service, with the stove's identifier (Wi-Fi menu): the stove has no local access",
  "température de la pièce, consigne, état, puissance, température des fumées, défaut, mode et ventilation":
    "room temperature, setpoint, state, power, flue gas temperature, fault, mode and fan",
  "consigne, pour la durée réglée (comme la dérogation de l'application)":
    "setpoint, for the duration set (as the app's override)",
  "Poêles Hoben et Fondis Modbox Granulés. La marche et l'arrêt restent dans l'application MyHoben pour l'instant. Si MyHoben demande un code d'autorisation, saisissez-le dans les réglages du poêle.":
    "Hoben and Fondis Modbox Granulés stoves. Switching on and off stays in the MyHoben app for now. If MyHoben asks for an authorisation code, enter it in the stove's settings.",
  "charge de la batterie, puissance de charge ou de décharge, puissance des panneaux reliés et puissance envoyée à la maison":
    "battery charge, charging or discharging power, power of the panels connected and power sent to the home",
  "L'API est celle de l'application Anker, sans documentation d'Anker : elle peut changer sans prévenir. Le cloud met à jour une SolarBank 2 toutes les quelques minutes.":
    "The API is the one of the Anker app, not documented by Anker: it may change without notice. The cloud updates a SolarBank 2 every few minutes.",
  "toutes les 30 s, et dès que la passerelle signale un changement":
    "every 30 s, and as soon as the gateway tells of a change",
  "position des volets et stores, état et intensité des lumières":
    "position of the shutters and blinds, state and brightness of the lights",
  "ouverture, fermeture et arrêt des volets, marche, arrêt et intensité des lumières":
    "opening, closing and stopping of the shutters, on, off and brightness of the lights",
  "WebSocket local de la passerelle Tydom (adresse MAC et mot de passe de la passerelle) : le cloud Delta Dore ne sert qu'à donner ce mot de passe, s'il n'est pas saisi":
    "Local WebSocket of the Tydom gateway (MAC address and password of the gateway): the Delta Dore cloud only gives that password, when it is not typed",
  "Le mot de passe est celui de la passerelle, pas celui du compte Delta Dore. Il n'est souvent sur aucune étiquette : laissez-le vide et connectez le compte Delta Dore (Réglages › Comptes et services), qui le donne. Les autres appareils (alarme, chauffage, capteurs…) apparaissent dans le diagnostic du module, pour être pris en charge ensuite.":
    "The password is the gateway's, not the Delta Dore account's. It is often on no label: leave it empty and connect the Delta Dore account (Settings › Accounts and services), which gives it. The other devices (alarm, heating, sensors…) show in the diagnostic of the module, to be supported next.",
  "Le compte de l'application Tydom, seulement pour le mot de passe de vos passerelles Tydom : Delta Dore le garde, il n'est sur aucune étiquette. Breezone le reçoit une fois, le garde chiffré, puis pilote les passerelles en local, sans le cloud.":
    "The account of the Tydom app, only for the password of your Tydom gateways: Delta Dore keeps it, it is on no label. Breezone gets it once, keeps it encrypted, then drives the gateways locally, without the cloud.",
  "Connectez ici le compte de l'application Tydom (e-mail et mot de passe).":
    "Connect here the account of the Tydom app (e-mail and password).",
  "Ajoutez ensuite la passerelle dans Modules (Delta Dore Tydom) avec son adresse IP et son adresse MAC, en laissant son mot de passe vide.":
    "Then add the gateway in Modules (Delta Dore Tydom) with its IP address and its MAC address, leaving its password empty.",
  "Une passerelle ajoutée au compte plus tard : utilisez « Tester » pour que Breezone apprenne son mot de passe.":
    "A gateway added to the account later: use « Test » so that Breezone learns its password.",
  "E-mail du compte Delta Dore": "E-mail of the Delta Dore account",
  "Désactivé : les passerelles déjà ajoutées gardent leur connexion locale tant que Breezone tourne ; au prochain démarrage, celles sans mot de passe saisi ne se connectent plus.":
    "Switched off: the gateways already added keep their local connection while Breezone runs; at the next start, those without a typed password no longer connect.",
  "{email} : {n} passerelle(s)": "{email}: {n} gateway(s)",
  "{email} : ajoutez la passerelle dans Modules par son adresse, mot de passe vide":
    "{email}: add the gateway in Modules by its address, password empty",
  Priorités: "Priorities",
  "Par ordre de priorité : le surplus solaire va d'abord au premier ; deux automatismes qui pilotent le même appareil en même temps, le plus haut l'emporte.":
    "In order of priority: the solar surplus goes to the first one first; when two automations drive the same device at the same time, the higher one wins.",
  Priorité: "Priority",
  "Peut piloter les mêmes appareils que {names} au même moment ({what}) : celui de plus haute priorité l'emporte.":
    "May drive the same devices as {names} at the same time ({what}): the one of higher priority wins.",
  "Laissé à un automatisme de plus haute priorité tant qu'il le tient sur le surplus solaire : {names}.":
    "Left to an automation of higher priority while it keeps it on the solar surplus: {names}.",
  "Déplacer « {name} »": "Move “{name}”",
  "Faites glisser pour ranger. Le surplus solaire va d'abord au premier ; quand deux automatismes pilotent le même appareil en même temps, le plus haut l'emporte.":
    "Drag to sort. The solar surplus goes to the first one first; when two automations drive the same device at the same time, the higher one wins.",
  "Tant qu'il fait moins de 15 °C dehors, la pièce chauffe à 21 °C quand le surplus suffit (si sa climatisation est en mode chaud), puis revient comme avant.":
    "While it is below 15 °C outside, the room heats to 21 °C when the surplus is enough (if its air conditioning is in heating), then goes back as it was.",
  "Tant qu'il fait plus de 25 °C dehors, la pièce se rafraîchit à 25 °C quand le surplus suffit (si sa climatisation est en mode froid), puis revient comme avant.":
    "While it is above 25 °C outside, the room cools to 25 °C when the surplus is enough (if its air conditioning is in cooling), then goes back as it was.",
  "Surplus solaire : chauffe-eau": "Solar surplus: water heater",
  "Tant qu'il fait jour, le chauffe-eau (ou une autre prise pilotée) se met en marche quand le surplus suffit à sa puissance, au moins 30 min ; la nuit, il est remis comme avant.":
    "While it is daytime, the water heater (or another relay) switches on when the surplus covers its power, for 30 min at least; at night, it is put back as it was.",
  "Chauffe-eau sur le surplus": "Water heater on the surplus",
  "ne suit plus le surplus (remis comme avant)":
    "no longer follows the surplus (put back as it was)",
  chauffer: "heat",
  rafraîchir: "cool",
  "Puissance estimée": "Estimated power",
  "En marche au moins": "On for at least",
  "Tolérance réseau": "Grid tolerance",
  "Suivre le surplus solaire": "Follow the solar surplus",
  "Puissance estimée d'une pièce": "Estimated power of a room",
  "Chaque pièce démarre quand le surplus suffit depuis 1 min et s'arrête quand il manque depuis 3 min, dans l'ordre des priorités des automatismes. Le mode de la climatisation (chaud ou froid) reste celui que vous avez choisi : une pièce ne chauffe que si son système est en mode chaud. Ensuite, elle revient comme avant, sauf si quelqu'un l'a changée entre-temps.":
    "Each room starts once the surplus has been enough for 1 min and stops once it has been short for 3 min, in the order of the priorities of the automations. The mode of the air conditioning (heating or cooling) stays the one you chose: a room heats only if its system heats. Then it goes back as it was, unless someone changed it in the meantime.",
  "Tant qu'il fait jour (ou nuit)": "While it is daytime (or night)",
  "Du lever au coucher du soleil": "From sunrise to sunset",
  "Du coucher au lever du soleil": "From sunset to sunrise",
  "jusqu'à {kw}": "up to {kw}",
  "dès {kw} de surplus": "from {kw} of surplus",
  "chauffe à {sp} °C": "heats to {sp} °C",
  "rafraîchit à {sp} °C": "cools to {sp} °C",
  "Sur le surplus solaire": "On the solar surplus",
  "Par ordre de priorité : le surplus va d'abord au premier.":
    "In order of priority: the surplus goes to the first one first.",
  "Chaque ligne ouvre son automatisme ; l'ordre se change avec « Priorités » dans Automatismes.":
    "Each line opens its automation; the order is changed with “Priorities” in Automations.",
  "Lumières d'une pièce": "Lights of a room",
  "Bouches de ventilation": "Ventilation valves",
  "Chiffres du solaire": "Solar figures",
  "Zones de climatisation": "Air conditioning zones",
  "Groupe de zones": "Group of zones",
  "Aucune scène sur plusieurs pièces.": "No scene over several rooms.",
  "WebServer Airzone (facultatif)": "Airzone WebServer (optional)",
  "Pas de climatisation Airzone": "No Airzone climate",
  "Airzone est une intégration parmi d'autres : connectez votre compte Airzone, ou recherchez son WebServer sur votre réseau, pour l'ajouter à votre maison.":
    "Airzone is one integration among others: connect your Airzone account, or look for its WebServer on your network, to add it to your home.",
  "Un administrateur doit d'abord ajouter le WebServer Airzone.":
    "An administrator must first add the Airzone WebServer.",
  "Le WebServer est retiré de cette maison : ses zones et leur historique sont supprimés. La maison, ses pièces et ses appareils restent. Le WebServer n'est pas modifié.":
    "The WebServer is removed from this home: its zones and their history are deleted. The home, its rooms and its devices stay. The WebServer is not changed.",
  "Réglages de « {name} »": "Settings of “{name}”",
  "sans WebServer Airzone": "without an Airzone WebServer",
  "API locale de la box (port 8443) : jeton créé dans l'application Energeasy Connect, ou une seule fois depuis le compte Somfy pour une TaHoma ; ensuite sans cloud":
    "Local API of the box (port 8443): token made in the Energeasy Connect app, or once from the Somfy account for a TaHoma; then no cloud",
  "toutes les 3 s, par les changements que la box signale":
    "every 3 s, through the changes the box reports",
  "position des volets, stores bannes, portails et portes de garage, marche et arrêt des lumières (et leur intensité) et des prises, appareils injoignables":
    "position of shutters, awnings, gates and garage doors, on and off of lights (and their brightness) and plugs, unreachable devices",
  "position et arrêt des volets, stores bannes, portails et portes de garage, marche, arrêt et intensité des lumières, marche et arrêt des prises":
    "position and stop of shutters, awnings, gates and garage doors, on, off and brightness of lights, on and off of plugs",
  "TaHoma, TaHoma Switch, Connexoon : activez le mode développeur de la box sur somfy.com, puis donnez l'e-mail et le mot de passe du compte Somfy ; Breezone crée le jeton local une fois. Energeasy Connect : le jeton se crée dans l'application, Réglages › Ma maison › Maintenance › la box › API locale (box V2, V3 et Rail DIN ; la première box n'en a pas). Les appareils RTS, qui ne disent pas leur position, et les scénarios restent dans l'application.":
    "TaHoma, TaHoma Switch, Connexoon: turn on the box's developer mode at somfy.com, then give the e-mail and password of the Somfy account; Breezone makes the local token once. Energeasy Connect: the token is made in the app, Settings › My home › Maintenance › the box › Local API (V2, V3 and DIN rail boxes; the first box has none). RTS devices, which do not tell their position, and scenarios stay in the app.",
  "partage des lumières, volets, énergie…":
    "sharing of lights, shutters, energy…",
  "Un autre serveur Breezone affichera les parties choisies, comme si elles étaient chez lui, et pourra les piloter si vous le permettez. Ce que ce serveur reçoit d'autres serveurs n'est pas partagé.":
    "Another Breezone server will show the chosen parts as if they were its own, and may drive them if you allow it. What this server receives from other servers is not shared.",
  "Parties partagées": "Shared parts",
  "Les autres serveurs Breezone qui voient une partie de celui-ci. Révoquer un partage coupe l'accès immédiatement.":
    "The other Breezone servers that see part of this one. Revoking a share cuts access immediately.",
  "Choisir ce qui s'affiche ici ({n}/{total} parties)":
    "Choose what shows here ({n}/{total} parts)",
  "Serveur « {name} »": "Server “{name}”",
  "Prises et autres appareils": "Plugs and other devices",
  "Linky et électricité": "Linky and electricity",
  "Relevés Linky": "Linky readings",
  "Prix de l'électricité des maisons partagées":
    "Price of the electricity of the homes shared",
  "Relevés et prix, sans appareil": "Readings and prices, no device",
  "Rien à partager sur ce serveur pour l'instant.":
    "Nothing to share on this server yet.",
  "Toutes les pièces": "All rooms",
  "Seulement certaines": "Only some",
  "Les parties choisies, limitées à ces pièces. Une pièce ajoutée plus tard n'est pas partagée tant que vous ne l'ajoutez pas ici.":
    "The chosen parts, limited to these rooms. A room added later is not shared until you add it here.",
  "Une partie partagée suit ce serveur : un appareil ajouté ici apparaît aussi là-bas.":
    "A shared part follows this server: a device added here also shows there.",
  "{parts} en pilotage": "{parts} with control",
  "{parts} en lecture seule": "{parts} read-only",
  rien: "nothing",
  "Affichage mis à jour": "Display updated",
  "Ce qui s'affiche ici · {name}": "What shows here · {name}",
  "Les parties que « {name} » partage avec ce serveur. Elles apparaissent dans le menu, les routines, les automatismes et l'application, comme celles de ce serveur.":
    "The parts “{name}” shares with this server. They show in the menu, the routines, the automations and the app, like this server's own.",
  "Parties reçues": "Parts received",
  "lecture seule": "read-only",
  "Pièces reçues": "Rooms received",
  "{node} · {room} (nouvelle)": "{node} · {room} (new)",
  "Ne pas afficher": "Do not show",
  "Ce que « {name} » ne partage pas n'apparaît pas ici ; ce serveur ne le partage pas non plus à d'autres.":
    "What “{name}” does not share does not show here; this server does not share it with others either.",
  PADS: "PADS",
  "Régler les pads": "Set the pads",
  Régler: "Set",
  "clic droit ou appui long pour le régler":
    "right-click or long press to set it",
  "Pad {n} de la platine {letter} : {routine}":
    "Pad {n} of deck {letter}: {routine}",
  "Un pad est un bouton : ce qu'il fait se règle ici, ou dans une automatisation qui l'écoute.":
    "A pad is a button: what it does is set here, or in an automation that listens to it.",
  "Couleur de la platine": "Colour of the deck",
  Aucune: "None",
  "+ Nouvelle routine": "+ New routine",
  "Aussi déclenché par ce pad :": "Also started by this pad:",
  "Autre chose : une automatisation « quand ce pad est appuyé »":
    "Something else: an automation “when this pad is pressed”",
  "Vider le pad": "Empty the pad",
  "Vider la playlist de la platine {letter} ?":
    "Empty the playlist of deck {letter}?",
  "Tous ses titres sont retirés, celui qui joue aussi. Les fichiers restent dans la bibliothèque.":
    "All its titles are removed, the one playing too. The files stay in the library.",
  "Vider la playlist": "Empty the playlist",
  "Glissez des titres de la bibliothèque ici, ou déposez des fichiers audio ou vidéo sur la platine.":
    "Drag titles of the library here, or drop audio or video files on the deck.",
  "Retirer de la playlist": "Remove from the playlist",
  "Retirer « {title} » de la playlist": "Remove “{title}” from the playlist",
  "Ajouter à la playlist de {letter}": "Add to the playlist of {letter}",
  "Plus de choix": "More choices",
  "Jouer maintenant sur {letter}": "Play now on {letter}",
  "Jouer après le titre en cours sur {letter}":
    "Play after the current title on {letter}",
  "Tout ajouter": "Add all",
  Synchro: "Sync",
  "Synchro des lumières": "Lights in sync",
  "Un clic la donne à cette platine": "A click gives it to this deck",
  "Aucune lumière.": "No light.",
  "Lumières de « {title} »": "Lights of “{title}”",
  "Lumières de ce titre": "Lights of this track",
  Fixe: "Fixed",
  Respiration: "Breathing",
  Nuances: "Shades",
  "Au rythme": "With the music",
  Lent: "Slow",
  Moyen: "Medium",
  Rapide: "Fast",
  Vitesse: "Speed",
  "Au rythme : seulement la musique que Breezone sert (albums, fichiers déposés) ; une radio ou un favori respire.":
    "With the music: only the music Breezone serves (albums, dropped files); a radio or a favourite breathes.",
  "suite après {time}": "next after {time}",
  "suite à la fin du titre": "next at the end of the track",
  "suite à la main": "next by hand",
  Scénarios: "Scenarios",
  "Scénario · étape {n}/{total}": "Scenario · step {n}/{total}",
  "suite dans {time}": "next in {time}",
  "Étape précédente": "Previous step",
  "Étape suivante": "Next step",
  "Recommencer le scénario": "Start the scenario over",
  "Reprendre le scénario": "Resume the scenario",
  "Mettre le scénario en pause": "Pause the scenario",
  "Garder « {name} » sur ce pad": "Keep “{name}” on this pad",
  "Retirer « {name} » de ce pad": "Take “{name}” off this pad",
  Garder: "Keep",
  "Retirer de ce pad": "Take off this pad",
  "Volume des platines pendant l'étape (%)":
    "Volume of the decks during the step (%)",
  Inchangé: "Unchanged",
  Volume: "Volume",
  "Arrêter le scénario": "Stop the scenario",
  "Lancer « {name} »": "Run “{name}”",
  "Modifier « {name} »": "Edit “{name}”",
  "Enchaînez musiques, platines et lumières, et lancez le tout d'un geste ou d'un pad.":
    "Chain music, decks and lights, and start it all in one gesture or from a pad.",
  "Nouveau scénario": "New scenario",
  "Scénario enregistré": "Scenario saved",
  "Modifier le scénario": "Edit the scenario",
  "Chaque étape dit où et quoi jouer, avec quelles lumières, le fondu depuis l'étape d'avant et quand passer à la suite. Breezone le joue tout seul, page fermée.":
    "Each step tells where and what to play, with which lights, the fade from the step before and when to move on. Breezone plays it by itself, page closed.",
  "Soirée basque": "Basque evening",
  "Un autre scénario porte déjà ce nom.":
    "Another scenario already has this name.",
  "Rien à jouer": "Nothing to play",
  "Retirer l'étape": "Remove the step",
  "Ajouter une étape": "Add a step",
  "Les pads et automatisations qui le lancent ne feront plus rien.":
    "The pads and automations that run it will do nothing any more.",
  Platine: "Deck",
  "Platine A": "Deck A",
  "Platine B": "Deck B",
  "A + B · même musique": "A + B · same music",
  Favori: "Favourite",
  "Choisir un favori": "Choose a favourite",
  "Lumières de la platine": "Lights of the deck",
  "Fondu au départ": "Fade at the start",
  "Fondu depuis l'étape d'avant": "Fade from the step before",
  "Par défaut": "Default",
  "Les deux platines à plein volume": "Both decks at full volume",
  "Tout le son sur la platine de l'étape": "All the sound on the step's deck",
  Puis: "Then",
  "Passer à la suite": "Move on",
  "À la fin du titre": "At the end of the track",
  "Après une durée": "After a time",
  "À la main": "By hand",
  Minutes: "Minutes",
  Secondes: "Seconds",
  "Retirer « {title} »": "Remove “{title}”",
  "Tout l'album": "The whole album",
  "{n} étape": "{n} step",
  "{n} étapes": "{n} steps",
  "Quand on l'appuie : lancer une routine ou un scénario":
    "When pressed: run a routine or a scenario",
  "Chercher un scénario…": "Search a scenario…",
  Décalage: "Offset",
  "Décalage : si les lumières arrivent avant le son, poussez vers la droite.":
    "Offset: if the lights come before the sound, push to the right.",
  "Relier le pont pour le temps réel ›": "Link the bridge for real time ›",
  "Temps réel sur « {name} »": "Real time on « {name} »",
  "TEMPS RÉEL": "REAL TIME",
  "{n} lampe · temps réel": "{n} lamp · real time",
  "{n} lampes · temps réel": "{n} lamps · real time",
  "Zones de divertissement du pont (créées dans l'app Hue) :":
    "Entertainment areas of the bridge (made in the Hue app):",
  "Le temps réel (effet « Au rythme » de la page Ambiance) passe par le flux de divertissement : 25 changements par seconde. Il demande une clé que le pont ne donne qu'avec un appui sur son bouton.":
    "Real time (the « With the music » effect of the Ambience page) goes through the entertainment stream: 25 changes a second. It needs a key the bridge gives only when its button is pressed.",
  RELIÉ: "LINKED",
  "pas relié": "not linked",
  "PLATINE B": "DECK B",
  "PLATINE A": "DECK A",
  libre: "free",
  "Pendant le flux, les lampes d'une zone ne répondent plus aux autres ordres : elles reprennent quand la platine s'arrête.":
    "While streaming, the lamps of an area take no other command: they come back when the deck stops.",
  "Relier pour le temps réel": "Link for real time",
  "Le bouton du pont n'a pas été pressé à temps.":
    "The button of the bridge was not pressed in time.",
  "Pont relié pour le temps réel": "Bridge linked for real time",
  "Relier le pont pour le temps réel": "Link the bridge for real time",
  "Appuyez sur le gros bouton rond du pont Hue. Breezone attend {n} secondes.":
    "Press the big round button of the Hue bridge. Breezone waits {n} seconds.",
  "suite à {time} du titre": "next at {time} of the track",
  "Mêlée avec": "Mixed with",
  "Départ à": "Starts at",
  "Départ dans le titre (s)": "Start in the track (s)",
  "Vitesse du titre (%)": "Speed of the track (%)",
  "À un point du titre": "At a point of the track",
  "Point du titre (s)": "Point of the track (s)",
  déclenché: "triggered",
  "Rien de prévu.": "Nothing planned.",
  Semaine: "Week",
  "Ce qui est prévu et ce qui s'est déclenché, par type d'appareil":
    "What is planned and what was triggered, by device type",
  "à une heure ou au soleil": "at a time or with the sun",
  "prévu (soleil sur une façade)": "planned (sun on a façade)",
  "déclenché (événement)": "triggered (event)",
  minuterie: "timer",
  "programmation Airzone": "Airzone schedule",
  "Climatisation seulement. Enregistrées dans votre compte Airzone et exécutées par Airzone, même quand Breezone est arrêté : elles ne peuvent donc pas lancer une scène (créez un automatisme, ou « À heure fixe » sur la carte de la scène). Synchronisées toutes les heures · dernière {when}.":
    "Climate only. Saved in your Airzone account and run by Airzone, even when Breezone is stopped: so they cannot start a scene (create an automation, or use “At a set time” on the scene's card). Synced every hour · last {when}.",
  "Climatisation seulement. Enregistrées dans votre compte Airzone et exécutées par Airzone, même quand Breezone est arrêté : elles ne peuvent donc pas lancer une scène (créez un automatisme, ou « À heure fixe » sur la carte de la scène). Synchronisées toutes les heures.":
    "Climate only. Saved in your Airzone account and run by Airzone, even when Breezone is stopped: so they cannot start a scene (create an automation, or use “At a set time” on the scene's card). Synced every hour.",
  "Quand quelque chose se produit, Breezone agit tout seul : heure, soleil, surplus solaire, température… Une action peut lancer une scène.":
    "When something happens, Breezone acts on its own: time, sun, solar surplus, temperature… An action can start a scene.",
  "{days} au lever du soleil": "{days} at sunrise",
  "{days} au coucher du soleil": "{days} at sunset",
  "Lancer « {name} » plus tard": "Start “{name}” later",
  "Une seule fois. La scène est lue au moment où elle part : si vous la modifiez d'ici là, c'est la nouvelle version qui s'exécute.":
    "Once. The scene is read when it starts: if you change it in the meantime, the new version runs.",
  "ou à": "or at",
  "Automatisme « {name} » créé": "Automation “{name}” created",
  "Lancer à heure fixe": "Start at a set time",
  "« {name} » partira tout seul, chaque semaine.":
    "“{name}” will start on its own, every week.",
  "Heure fixe": "Set time",
  "Breezone crée un automatisme « {name} », rangé dans Programmations. Vous pourrez y ajouter une condition (ex. seulement s'il fait jour).":
    "Breezone creates an automation “{name}”, kept in Schedules. You can add a condition to it (e.g. only in daylight).",
  "Une scène ou une action, une seule fois, plus tard : sur n'importe quel appareil, pas seulement la climatisation.":
    "A scene or an action, once, later: on any device, not only the climate.",
  Programmées: "Planned",
  "Lancer plus tard": "Start later",
  "Ce qui se déclenche tout seul : à une heure, au soleil ou quand quelque chose se produit (automatismes de Breezone, pour tous les appareils et les scènes), et le planning de la climatisation enregistré chez Airzone.":
    "What runs on its own: at a time, with the sun or when something happens (Breezone's automations, for every device and the scenes), and the climate schedule saved at Airzone.",
  "Une scène regroupe plusieurs actions. Lancez-la tout de suite, plus tard une seule fois (minuterie) ou à heure fixe (programmation).":
    "A scene groups several actions. Start it now, later just once (timer) or at a set time (schedule).",
  Poêles: "Stoves",
  Allumé: "On",
  Éteint: "Off",
  "La marche et l'arrêt se font dans l'application du fabricant.":
    "Switching it on and off is done in the maker's app.",
  "Chauffages d'un module": "Heaters of a module",
  Module: "Module",
  "{n} ans": "{n} years",
  "{n} mois": "{n} months",
  "{n} Mo": "{n} MB",
  "{period} (par défaut)": "{period} (default)",
  "Durée de conservation enregistrée": "Retention saved",
  "Combien de temps Breezone garde le détail des relevés et le journal. Au-delà, les courbes restent disponibles en moyennes par heure, puis par jour sans limite.":
    "How long Breezone keeps the detailed readings and the log. Beyond that, curves stay available as hourly averages, then daily ones with no limit.",
  "Détail des relevés": "Detailed readings",
  "Un point toutes les quelques minutes par appareil et par zone. Moyennes par heure gardées {period}.":
    "A point every few minutes per device and zone. Hourly averages kept {period}.",
  "Journal d'activité": "Activity log",
  "Base de données : {size}": "Database: {size}",
  " · dont {free} libérés, réutilisés par les prochains relevés":
    " · of which {free} freed, reused by the next readings",
  "Raccourcir l'historique ?": "Shorten the history?",
  "Ce qui est plus ancien sera supprimé dans l'heure. Les moyennes par jour sont gardées.":
    "Anything older will be deleted within the hour. Daily averages are kept.",
  vert: "green",
  cyan: "cyan",
  bleu: "blue",
  violet: "purple",
  rose: "pink",
  "{n} ms": "{n} ms",
  "{n} s": "{n} s",
  "{n} h": "{n} h",
  "blanc {k} K": "white {k} K",
  "puis s'éteindre": "then off",
  "puis comme avant": "then as before",
  "Autre couleur": "Other colour",
  inchangée: "unchanged",
  Durée: "Length",
  "Un moment": "A moment",
  "Autre…": "Other…",
  "Durée en secondes": "Length in seconds",
  s: "s",
  "Cette lumière met environ {d} à réagir : elle ne sait pas faire plus court. Les lumières Hue, elles, descendent à 50 ms.":
    "This light takes about {d} to react: it cannot do shorter. Hue lights go down to 50 ms.",
  "Revenir comme avant": "Back as before",
  "Ce certificat est valide : il n'y a rien à autoriser.":
    "This certificate is valid: there is nothing to allow.",
  "Certificat autorisé : ces commandes passent par un relais (sh et curl, sur macOS ou Linux) qui n'accepte que lui. S'il est renouvelé avec une autre clé, autorisez-le de nouveau.":
    "Certificate allowed: these commands go through a relay (sh and curl, on macOS or Linux) that accepts only this one. If it is renewed with another key, allow it again.",
  "Autorisez ce certificat seulement si vous savez pourquoi il n'est pas valide. Pour en être sûr, comparez l'empreinte avec celle affichée par votre navigateur sur cette adresse. L'assistant n'acceptera que sa clé ; rien d'autre ne change sur votre ordinateur.":
    "Allow this certificate only if you know why it is not valid. To be sure, compare the fingerprint with the one your browser shows at this address. The assistant will accept only its key; nothing else changes on your computer.",
  "Certificat refusé ? L'autoriser quand même":
    "Certificate refused? Allow it anyway",
  "« {name} » a changé de certificat": "“{name}” changed its certificate",
  "Le certificat de « {name} » n'est pas valide":
    "The certificate of “{name}” is not valid",
  "« {name} » ne répond pas": "“{name}” does not answer",
  "« {name} » a révoqué son partage": "“{name}” revoked its share",
  "Le partage de « {name} » a expiré": "The share of “{name}” expired",
  "Ses appareils ne sont plus mis à jour (dernière réponse {when}).":
    "Its devices are no longer updated (last answer {when}).",
  Examiner: "Review",
  "Prévenez un administrateur de ce serveur.":
    "Tell an administrator of this server.",
  "Réglages › Serveurs": "Settings › Servers",
  "Valable jusqu'au": "Valid until",
  "Ses appareils ne sont plus mis à jour. Ce serveur refuse de lui parler tant que vous n'avez pas examiné son certificat.":
    "Its devices are no longer updated. This server refuses to talk to it until you have reviewed its certificate.",
  "Le certificat de « {name} » n'est pas signé par une autorité reconnue : ce serveur n'accepte donc que celui que vous avez approuvé. Un renouvellement par une autorité (Let's Encrypt…) est accepté tout seul.":
    "The certificate of “{name}” is not signed by a recognised authority: this server only accepts the one you approved. A renewal by an authority (Let's Encrypt…) is accepted on its own.",
  "Accepté jusqu'ici": "Accepted so far",
  "aucun (vérification HTTPS habituelle)": "none (usual HTTPS checks)",
  "Présenté maintenant": "Presented now",
  "Si vous venez de régénérer le certificat de « {name} » (mise à jour du NAS, nouvelle installation), faites confiance au nouveau. Sinon, ne le faites pas : quelqu'un pourrait se faire passer pour « {name} ». Comparez l'empreinte avec celle que votre navigateur affiche sur l'adresse de « {name} ».":
    "If you have just regenerated the certificate of “{name}” (NAS update, new installation), trust the new one. Otherwise, do not: someone could pretend to be “{name}”. Compare the fingerprint with the one your browser shows on the address of “{name}”.",
  "Plus tard": "Later",
  "Faire confiance au nouveau": "Trust the new one",
  "Puissance moyenne de chaque ligne chaque semaine":
    "Mean power of each line every week",
  "Puissance moyenne de chaque ligne chaque jour":
    "Mean power of each line every day",
  "Puissance moyenne de chaque ligne toutes les 2 heures":
    "Mean power of each line every 2 hours",
  "Puissance de chaque ligne toutes les 15 minutes":
    "Power of each line every 15 minutes",
  "Semaine du {day}": "Week of {day}",
  "Consommation par ligne": "Consumption by line",
  "Ce jour a été relevé par Linky : il n'a que le total de la maison.":
    "This day was read by Linky: it only has the total of the home.",
  "Pas de mesure de consommation : donnez le rôle « Consommation » à une prise ou une pince qui mesure.":
    "No consumption measure: give the “Consumption” role to a plug or a clamp that measures.",
  Actuel: "Original",
  Classique: "Classic",
  Aurore: "Aurora",
  Graphite: "Graphite",
  "Le thème d'origine : Geist, accent cyan.":
    "The original theme: Geist, cyan accent.",
  "Bleu nuit et accent turquoise, titres très gras.":
    "Night blue and a teal accent, very bold headings.",
  "Le thème d'origine retouché : clair plus net, cyan plus lisible.":
    "The original theme refined: a crisper light mode, a more readable cyan.",
  "Chaleureux : sable, brun et terracotta.":
    "Warm: sand, brown and terracotta.",
  "Sobre : gris neutres et un seul accent bleu.":
    "Plain: neutral greys and a single blue accent.",
  Thème: "Theme",
  "Celui de l'interface web, gardé dans votre profil. L'application mobile a son propre réglage, sur le téléphone.":
    "The one of the web interface, kept in your profile. The mobile app has its own setting, on the phone.",
  Sombre: "Dark",
  Clair: "Light",
  "Le mode reste propre à ce navigateur.":
    "The mode stays specific to this browser.",
  "Quoi de neuf": "What's new",
  "Ajouter un premier appareil": "Add a first device",
  "Breezone cherche ce qui est branché sur votre réseau":
    "Breezone looks for what is plugged into your network",
  "Ranger les appareils par pièce": "Put the devices in rooms",
  "Chaque appareil dans sa pièce, pour les retrouver d'un coup d'œil":
    "Each device in its room, to find them at a glance",
  Ranger: "Arrange",
  "Créer une routine": "Create a routine",
  "Par exemple « Je pars » : tout éteindre et baisser le chauffage":
    "For example “I'm leaving”: switch everything off and lower the heating",
  "Créer une automatisation": "Create an automation",
  "Par exemple : allumer l'entrée au coucher du soleil":
    "For example: switch the hall on at sunset",
  "Installer l'appli sur votre téléphone": "Install the app on your phone",
  "Scannez le code pour vous connecter sans rien taper":
    "Scan the code to sign in without typing anything",
  "Afficher le code": "Show the code",
  "Inviter quelqu'un de la maison": "Invite someone of the home",
  "Chacun son compte et ses droits": "Each their own account and rights",
  Inviter: "Invite",
  "Premiers pas": "First steps",
  Masquer: "Hide",
  "{done} sur {total} · encore {n} étape": "{done} of {total} · {n} step left",
  "{done} sur {total} · encore {n} étapes":
    "{done} of {total} · {n} steps left",
  Voir: "See",
  "Breezone {version}": "Breezone {version}",
  "Les nouveautés depuis la version {version}.":
    "What is new since version {version}.",
  "Voici ce qui change avec cette version.":
    "Here is what changes with this version.",
  "Toutes les notes de version": "All the release notes",
  "C'est noté": "Got it",
  "Et {n} autre nouveauté": "And {n} more",
  "Et {n} autres nouveautés": "And {n} more",
  "Votre compte": "Your account",
  "Vos appareils": "Your devices",
  "Vos pièces": "Your rooms",
  "Votre téléphone": "Your phone",
  "C'est prêt": "All set",
  "Recherche sur votre réseau…": "Searching your network…",
  "Chercher à nouveau": "Search again",
  Ajouté: "Added",
  "Rien trouvé pour l'instant : vos appareils sont peut-être sur un autre réseau, ou demandent un compte.":
    "Nothing found yet: your devices may be on another network, or need an account.",
  "Mon appareil n'est pas dans la liste : parcourir les modules":
    "My device is not in the list: browse the modules",
  "L'appli Breezone pilote la maison depuis votre téléphone, chez vous ou à distance. Scannez le code avec l'appareil photo du téléphone : elle s'ouvre sur ce serveur, votre identifiant déjà rempli.":
    "The Breezone app drives the home from your phone, at home or away. Scan the code with the phone's camera: it opens on this server, your username already filled in.",
  "Trouvons vos appareils": "Let's find your devices",
  "Breezone a cherché sur votre réseau local. Ajoutez ce que vous voulez piloter, le reste pourra venir plus tard.":
    "Breezone searched your local network. Add what you want to drive; the rest can come later.",
  "Rangez-les par pièce": "Put them in rooms",
  "Créez vos pièces et mettez-y vos appareils : la maison se range d'elle-même.":
    "Create your rooms and put your devices in them: the home arranges itself.",
  "Breezone dans votre poche": "Breezone in your pocket",
  "Installez l'appli et connectez-la à ce serveur en un geste.":
    "Install the app and connect it to this server in one go.",
  "C'est prêt !": "All set!",
  "Votre maison vous attend. Les étapes qui restent sont rappelées dans « Premiers pas », en haut de la Vue d'ensemble.":
    "Your home is waiting. The steps left are listed in “First steps”, at the top of the Overview.",
  "Étape {n} sur {total}": "Step {n} of {total}",
  "Ajoutez ensuite une routine ou une automatisation : Breezone s'occupe du reste.":
    "Then add a routine or an automation: Breezone takes care of the rest.",
  "Terminer plus tard": "Finish later",
  "Découvrir ma maison": "Discover my home",
  Continuer: "Continue",
  "Recherche terminée · {n} trouvé": "Search done · {n} found",
  "Recherche terminée · {n} trouvés": "Search done · {n} found",
  "Broker MQTT de Breezone": "Breezone's MQTT broker",
  "Donnez à vos appareils cette adresse, cet utilisateur et ce mot de passe :":
    "Give your devices this address, user and password:",
  "Le broker ne tourne pas : le port est peut-être déjà pris.":
    "The broker isn't running: the port may already be taken.",
  "Arrêter le broker": "Stop the broker",
  "Pas de broker MQTT chez vous ? Breezone peut en faire tourner un, protégé par un mot de passe.":
    "No MQTT broker at home? Breezone can run one, protected by a password.",
  "Activer le broker de Breezone": "Turn on Breezone's broker",
  "Broker MQTT du réseau local, ou celui de Breezone : les appareils s'annoncent eux-mêmes (découverte MQTT standard)":
    "MQTT broker of the local network, or Breezone's own: the devices announce themselves (standard MQTT discovery)",
  "prises, lumières, volets, thermostats, ventilateurs, serrures, capteurs et télécommandes annoncés sur le broker":
    "plugs, lights, shutters, thermostats, fans, locks, sensors and remotes announced on the broker",
  "marche et arrêt, intensité et couleur, position des volets, consigne et mode, vitesse des ventilateurs, verrouillage":
    "on and off, brightness and colour, shutter position, setpoint and mode, fan speed, locking",
  "Les appareils Zigbee2MQTT, ESPHome, Tasmota et Shelly sont laissés à leur propre module, sauf si la case du module MQTT est cochée.":
    "Zigbee2MQTT, ESPHome, Tasmota and Shelly devices are left to their own module, unless the MQTT module's box is ticked.",
  "Cloud de Tuya pour la liste et les clés (projet gratuit de platform.tuya.com lié au compte Smart Life ou Tuya), puis le réseau local pour chaque appareil qui s'y annonce":
    "Tuya's cloud for the list and the keys (a free project of platform.tuya.com linked to the Smart Life or Tuya account), then the local network for each device that announces itself there",
  "en direct sur le réseau local, toutes les minutes par le cloud":
    "live on the local network, every minute through the cloud",
  "Service en ligne Electricity Maps, avec votre clé d'API personnelle (gratuite)":
    "Electricity Maps online service, with your personal API key (free)",
  "toutes les 15 min": "every 15 min",
  "intensité carbone de l'électricité du réseau, part bas carbone et part renouvelable":
    "carbon intensity of the grid's electricity, low-carbon share and renewable share",
  "Sur electricitymaps.com, créez un compte gratuit et copiez votre clé d'API. Laissez la zone vide pour celle de la maison, ou donnez-la (FR, BE, DE…). Les mesures servent dans les automatismes : lancer un appareil quand le réseau est peu carboné.":
    "On electricitymaps.com, create a free account and copy your API key. Leave the zone empty for the home's, or give it (FR, BE, DE…). The measures serve in the automations: start an appliance when the grid is low-carbon.",
  "Interface locale de la FRITZ!Box, avec un utilisateur de la box qui a le droit Smart Home":
    "Local interface of the FRITZ!Box, with a user of the box that has the Smart Home right",
  "prises FRITZ!DECT avec leur puissance et leur consommation, têtes thermostatiques, volets, ampoules, contacts de porte et de fenêtre, température et humidité":
    "FRITZ!DECT plugs with their power and consumption, radiator thermostats, blinds, bulbs, door and window contacts, temperature and humidity",
  "marche et arrêt des prises, consigne et arrêt des thermostats, position des volets, ampoules (intensité, blanc, couleur)":
    "on and off of the plugs, setpoint and off of the thermostats, position of the blinds, bulbs (brightness, white, colour)",
  "Dans la FRITZ!Box (Système › Utilisateurs FRITZ!Box), donnez à un utilisateur le droit « Smart Home » et utilisez son nom et son mot de passe. Les groupes et les modèles de la box ne sont pas repris : chaque appareil apparaît seul.":
    "In the FRITZ!Box (System › FRITZ!Box Users), give a user the « Smart Home » right and use its name and password. The groups and templates of the box are not taken: each device shows on its own.",
  "Serveur NUT du réseau local (un NAS, un Raspberry Pi), sans compte ; un utilisateur du serveur pour les commandes":
    "NUT server of the local network (a NAS, a Raspberry Pi), no account; a user of the server for the commands",
  "charge de la batterie, autonomie, charge de sortie, puissance fournie, coupure de courant (sur batterie) et batterie à remplacer":
    "battery charge, runtime, output load, power supplied, power cut (on battery) and battery to replace",
  "couper le bip, tester la batterie, prises pilotables de l'onduleur (avec un utilisateur)":
    "mute the beeper, test the battery, switchable outlets of the UPS (with a user)",
  "Activez le serveur réseau NUT de l'appareil où l'onduleur est branché et autorisez l'adresse de Breezone. La lecture ne demande pas d'utilisateur ; pour les commandes, donnez un utilisateur qui a le droit instcmds. La coupure de courant sert dans les automatismes : prévenir, éteindre des appareils.":
    "Switch on the network NUT server of the device the UPS is plugged into and allow Breezone's address. Reading needs no user; for the commands, give a user with the instcmds right. The power cut serves in the automations: warn, switch devices off.",
  "Lien « Companion » de l'Apple TV (celui de la télécommande de l'iPhone), sur le réseau local : appairée avec le code à 4 chiffres qu'elle affiche, sans compte Apple":
    "The Apple TV's « Companion » link (the one of the iPhone's remote), on the local network: paired with the 4-digit code it shows, no Apple account",
  "allumée ou en veille, volume (téléviseur ou ampli en HDMI-CEC), applications installées":
    "awake or asleep, volume (TV or receiver over HDMI-CEC), installed apps",
  "allumage et mise en veille, volume, application à ouvrir, touches de la télécommande":
    "wake and sleep, volume, app to open, keys of the remote",
  "Lancez la recherche réseau : l'Apple TV affiche un code à saisir. Si elle n'est pas proposée, autorisez l'accès à tout le monde sur le réseau (Réglages › AirPlay et HomeKit). Ce qui est en cours de lecture n'est pas encore lu.":
    "Run the network search: the Apple TV shows a code to type. If it is not offered, allow access to everyone on the network (Settings › AirPlay and HomeKit). What is playing is not read yet.",
  "Votre compte eWeLink pour la liste et les clés (application gratuite de dev.ewelink.cc), puis le réseau local pour chaque appareil qui s'y annonce":
    "Your eWeLink account for the list and the keys (a free application of dev.ewelink.cc), then the local network for each device that announces itself there",
  "relais, prises et interrupteurs (chaque voie) avec leur puissance, variateur D1, capteur d'ouverture DW2, température et humidité des TH":
    "relays, plugs and switches (each channel) with their power, D1 dimmer, DW2 door sensor, temperature and humidity of the TH",
  "marche et arrêt de chaque voie, intensité du variateur":
    "on and off of each channel, brightness of the dimmer",
  "Sur dev.ewelink.cc : connectez-vous avec votre compte eWeLink, créez une application (gratuite) et notez son App ID et son App Secret. Breezone se connecte avec l'e-mail et le mot de passe du compte pour connaître les appareils et leurs clés, puis pilote directement ceux qu'il entend sur le réseau local : le conteneur doit être sur le réseau de l'hôte.":
    "On dev.ewelink.cc: log in with your eWeLink account, create an application (free) and note its App ID and App Secret. Breezone logs in with the account's e-mail address and password to know the devices and their keys, then drives directly those it hears on the local network: the container must be on the host's network.",
  "prises et multiprises avec leur puissance, lumières, volets, thermostats, climatiseurs, ventilateurs et capteurs":
    "plugs and power strips with their power, lights, shutters, thermostats, air conditioners, fans and sensors",
  "marche et arrêt, intensité, blanc et couleur, position et arrêt des volets, consigne et mode, vitesse des ventilateurs":
    "on and off, brightness, white and colour, shutter position and stop, setpoint and mode, fan speed",
  "Sur platform.tuya.com : créez un projet cloud (Smart Home, même centre de données que votre compte), notez l'Access ID et l'Access Secret, puis liez le compte de l'application (Devices › Link App Account) et copiez son UID. Les codes qu'un appareil envoie sans correspondance dans Breezone apparaissent dans le diagnostic du module.":
    "On platform.tuya.com: create a cloud project (Smart Home, same data center as your account), note the Access ID and Access Secret, then link the app account (Devices › Link App Account) and copy its UID. The codes a device sends that Breezone has no match for show in the module's diagnostic.",
  "Z-Wave (alpha)": "Z-Wave (alpha)",
  "Z-Wave est actif. Ajoutez vos appareils depuis la passerelle Z-Wave du module MQTT (onglet Réseau).":
    "Z-Wave is on. Add your devices from the Z-Wave gateway of the MQTT module (Network tab).",
  "Démarrage du contrôleur Z-Wave…": "Starting the Z-Wave controller…",
  "Breezone pilote une clé ou un contrôleur Z-Wave par son broker MQTT. Donnez son adresse sur le réseau (tcp://adresse:port) ou, pour une clé USB confiée au conteneur radio, son chemin (/dev/…).":
    "Breezone drives a Z-Wave stick or controller through its MQTT broker. Give its address on the network (tcp://address:port) or, for a USB stick given to the radio container, its path (/dev/…).",
  "Contrôleur Z-Wave": "Z-Wave controller",
  "Activer Z-Wave": "Turn Z-Wave on",
  "Ajouter un appareil Z-Wave": "Add a Z-Wave device",
  "En attente de l'appareil : appuyez sur son bouton d'inclusion (souvent trois appuis rapides, voir sa notice). Breezone écoute pendant une minute.":
    "Waiting for the device: press its inclusion button (often three quick presses, see its manual). Breezone listens for a minute.",
  "Pour un appareil sécurisé (S2), donnez son code PIN : les 5 chiffres soulignés sur son étiquette. Pour SmartStart, le texte de son QR code (90…) : il s'ajoutera seul une fois branché. Sinon, laissez vide.":
    "For a secure device (S2), give its PIN: the 5 underlined digits on its label. For SmartStart, the text of its QR code (90…): it will add itself once powered. Otherwise, leave empty.",
  "Cet appareil demande son code PIN (5 chiffres sur son étiquette) : réessayez avec.":
    "This device asks for its PIN (5 digits on its label): try again with it.",
  "L'appareil n'a pas été ajouté. Rapprochez-le du contrôleur et réessayez ; un appareil qui appartenait à un autre réseau doit d'abord en être retiré.":
    "The device was not added. Bring it closer to the controller and try again; a device that belonged to another network must first be removed from it.",
  "Retirer « {name} » de Z-Wave ?": "Remove “{name}” from Z-Wave?",
  "Breezone lance le retrait : appuyez sur le bouton d'inclusion de l'appareil dans la minute.":
    "Breezone starts the removal: press the device's inclusion button within a minute.",
  "L'appareil ne répond plus : le contrôleur l'oublie directement.":
    "The device no longer answers: the controller forgets it straight away.",
  "Retirer de Z-Wave": "Remove from Z-Wave",
  Téléviseurs: "TVs",
  Télécommande: "Remote",
  "en veille": "in standby",
  Vol: "Vol",
  Ch: "Ch",
  "API locale du téléviseur (port 3001) : ajouté en l'acceptant sur son écran, sans compte LG":
    "Local API of the TV (port 3001): added by accepting it on its screen, no LG account",
  "allumé ou en veille, volume, son coupé, entrée, application, chaîne, listes des entrées et des applications":
    "on or in standby, volume, mute, input, app, channel, lists of inputs and apps",
  "extinction, volume, son coupé, entrée, application à lancer, touches de la télécommande":
    "power off, volume, mute, input, app to launch, remote keys",
  "Le téléviseur éteint ne répond plus : il apparaît en veille, et Breezone le rallume par le réseau (Wake-on-LAN). Activez « LG Connect Apps » et « Allumer via le Wi-Fi » (ou « Mobile TV On ») dans les réglages réseau du téléviseur.":
    "A TV switched off no longer answers: it shows in standby, and Breezone turns it back on over the network (Wake-on-LAN). Turn on “LG Connect Apps” and “Turn on via Wi-Fi” (or “Mobile TV On”) in the TV's network settings.",
  "API locale du téléviseur (ports 8001, 8002 et 9197) : ajouté en l'autorisant sur son écran, sans compte Samsung":
    "Local API of the TV (ports 8001, 8002 and 9197): added by allowing it on its screen, no Samsung account",
  "allumé ou en veille, volume, son coupé, application en cours, liste des applications":
    "on or in standby, volume, mute, running app, list of apps",
  "extinction, volume, son coupé, entrée HDMI, application à lancer, touches de la télécommande":
    "power off, volume, mute, HDMI input, app to launch, remote keys",
  "Le téléviseur ne dit pas quelle entrée il affiche. Breezone le rallume par le réseau (Wake-on-LAN) : activez « Allumer avec le mobile » dans ses réglages réseau. Si la demande d'autorisation n'apparaît pas ou revient à chaque fois : Réglages › Général › Gestionnaire de périphériques externes › Gestionnaire de connexion des périphériques, « Notification d'accès » sur « Première fois seulement ».":
    "The TV does not say which input it shows. Breezone turns it back on over the network (Wake-on-LAN): turn on “Power On with Mobile” in its network settings. If the permission prompt does not show or comes back each time: Settings › General › External Device Manager › Device Connection Manager, “Access Notification” on “First Time Only”.",
  "Cliquez sur « Ajouter », puis acceptez Breezone sur l'écran du téléviseur avec sa télécommande, dans les 30 secondes.":
    "Click “Add”, then accept Breezone on the TV screen with its remote, within 30 seconds.",
  "API JSON locale du contrôleur WLED : sans compte ni mot de passe":
    "Local JSON API of the WLED controller: no account, no password",
  "marche et arrêt, intensité, couleur et blanc du ruban et de chaque segment, effet, palette et préréglage en cours":
    "on and off, brightness, color and white of the strip and of each segment, current effect, palette and preset",
  "marche et arrêt, intensité, couleur, blanc, effet, palette et préréglage":
    "on and off, brightness, color, white, effect, palette and preset",
  "Avec plusieurs segments, chacun devient une lumière. Les effets, palettes et préréglages se créent dans l'interface de WLED.":
    "With several segments, each becomes a light. Effects, palettes and presets are made in WLED's own interface.",
  "UDP local chiffré, sans compte Broadlink : trouvé par la recherche réseau":
    "Local encrypted UDP, no Broadlink account: found by the network search",
  "marche et arrêt des prises et multiprises, puissance (SP2, SP3S, SP4), température et humidité (A1, RM pro, RM4 avec son câble)":
    "on and off of plugs and power strips, power (SP2, SP3S, SP4), temperature and humidity (A1, RM pro, RM4 with its cable)",
  "marche et arrêt, codes infrarouges et radio des télécommandes RM":
    "on and off, infrared and radio codes of the RM remotes",
  "Les codes s'apprennent ici, rangés par appareil (téléviseur, ventilateur…) : infrarouge sur tous les RM, radio aussi sur les RM pro et RM4 pro. Ceux appris ailleurs s'importent (fichier JSON, codes en base64). Un appareil verrouillé dans l'application Broadlink refuse Breezone : désactivez « Verrouiller l'appareil ».":
    "Codes are learned here, sorted by device (TV, fan…): infrared on every RM, radio too on the RM pro and RM4 pro. Those learned elsewhere can be imported (JSON file, base64 codes). A device locked in the Broadlink app refuses Breezone: turn off “Lock device”.",
  "Prises : chiffres du jour": "Plugs: the day's figures",
  "Prises d'une pièce": "Plugs of a room",
  "Boutons sans fil": "Wireless buttons",
  "Télécommandes à codes": "Code remotes",
  "Ne mesure pas la consommation": "Does not measure its consumption",
  "Voir dans Énergie": "See in Energy",
  "{n} allumée sur {total} · {power}": "{n} on out of {total} · {power}",
  "{n} allumées sur {total} · {power}": "{n} on out of {total} · {power}",
  "{n} allumée sur {total}": "{n} on out of {total}",
  "{n} allumées sur {total}": "{n} on out of {total}",
  "Pas encore de mesure aujourd'hui": "No reading yet today",
  "Allumer {name}": "Switch on {name}",
  "Éteindre {name}": "Switch off {name}",
  "S'allume à {time}": "Switches on at {time}",
  "S'éteint à {time}": "Switches off at {time}",
  Minuterie: "Timer",
  "Allumer {time}": "On for {time}",
  "Éteindre dans…": "Switch off in…",
  "Réglages de la prise": "Plug settings",
  "Ce qui est branché et comment la prise se comporte":
    "What is plugged in and how the plug behaves",
  "Ce qui est branché": "What is plugged in",
  "L'icône suit ce choix. Une prise « Lampe » apparaît aussi dans Lumières.":
    "The icon follows this choice. A “Lamp” plug also shows in Lights.",
  "Nom de sa consommation dans « En ce moment » et « Où va l'énergie » ; vide : le nom de la prise":
    "Name of its consumption in “Right now” and “Where the energy goes”; empty: the plug's name",
  "Rangement sur cette page et dans la vue d'ensemble":
    "Where it sits on this page and in the overview",
  "Arrêt de sécurité": "Safety stop",
  "Éteinte après ce temps allumée sans interruption":
    "Switched off after being on this long without a break",
  Jamais: "Never",
  "Ne pas éteindre": "Keep on",
  "Ignorée par « Tout éteindre », les scènes et les automatismes ; l'éteindre à la main demande une confirmation":
    "Skipped by “Turn all off”, scenes and automations; switching it off by hand asks first",
  "Favori sur l'accueil": "Favourite on the home",
  "Un bouton marche / arrêt sur la vue d'ensemble et dans l'app":
    "An on / off switch on the overview and in the app",
  "Programmations et automatismes": "Schedules and automations",
  "Ceux qui touchent une prise se gèrent dans Programmations et Routines":
    "Those that touch a plug are managed in Schedules and Routines",
  Lampe: "Lamp",
  Ventilateur: "Fan",
  Électroménager: "Appliance",
  "Box, TV": "Router, TV",
  Pompe: "Pump",
  "Éteindre « {name} » ?": "Switch off “{name}”?",
  "Cette prise est réglée pour ne pas être éteinte (une box, un congélateur…).":
    "This plug is set to stay on (a router, a freezer…).",
  "Aussi dans Lumières": "Also in Lights",
  "Arrêt après {time}": "Off after {time}",
  "Aucune prise ne mesure sa consommation": "No plug measures its consumption",
  "Plus gros poste": "Biggest consumer",
  "Tout éteindre dans la pièce": "Turn all off in the room",
  "appui simple": "single press",
  Boutons: "Buttons",
  "Télécommandes et interrupteurs sans fil · un appui déclenche un automatisme":
    "Wireless remotes and switches · a press runs an automation",
  "Nouvel automatisme sur un bouton": "New automation on a button",
  "Pile {n} %": "Battery {n} %",
  "Dernier appui : {what} · {when}": "Last press: {what} · {when}",
  "Pas encore d'appui": "No press yet",
  "État inconnu": "State unknown",
  "Codes infrarouges et radio envoyés par Breezone · un appui envoie le code ; les codes se gèrent dans Réglages › Modules":
    "Infrared and radio codes sent by Breezone · a press sends the code; codes are managed in Settings › Modules",
  "Aucune prise ni télécommande": "No plug or remote",
  "Ajoutez vos prises, boutons et télécommandes dans Réglages › Modules : la recherche réseau trouve la plupart d'entre eux.":
    "Add your plugs, buttons and remotes in Settings › Modules: the network search finds most of them.",
  Prises: "Plugs",
  Type: "Type",
  "mesurés par {n} prise": "measured by {n} plug",
  "mesurés par {n} prises": "measured by {n} plugs",
  "{n} bouton": "{n} button",
  "{n} prise ou relais": "{n} plug or relay",
  "{n} prises et relais": "{n} plugs and relays",
  "{n} télécommande": "{n} remote",
  "{n} télécommandes": "{n} remotes",
  "Météo (Open-Meteo)": "Weather (Open-Meteo)",
  "Données météo : {source}": "Weather data: {source}",
  "Source principale": "Main source",
  "En relève (quand la principale ne répond pas)":
    "Backup (when the main one does not answer)",
  "Une seule source principale : en choisir une autre fait passer celle-ci en relève. Les sources en relève ne sont interrogées que si la principale ne répond pas.":
    "One main source: choosing another one makes this one a backup. The backups are only asked when the main one does not answer.",
  "Les prévisions d'OpenWeather pour le monde entier, comme source principale ou en relève. Seules les coordonnées de la ville sont envoyées.":
    "The forecast of OpenWeather, worldwide, as the main source or a backup. Only the coordinates of the city are sent.",
  "Créez un compte gratuit sur openweathermap.org.":
    "Create a free account on openweathermap.org.",
  "Dans « My API keys », copiez la clé ici. Une clé neuve peut mettre jusqu'à deux heures à s'activer.":
    "In “My API keys”, copy the key here. A new key may take up to two hours to work.",
  "Sans abonnement à One Call 3.0, Breezone lit les API gratuites (prévisions par tranches de 3 heures).":
    "Without a One Call 3.0 subscription, Breezone reads the free APIs (forecast in 3-hour steps).",
  "Désactivé : la météo vient des autres sources.":
    "Off: the weather comes from the other sources.",
  "Le compte de l'application Meross, seulement pour la clé de vos prises, lumières, volets et portes de garage Meross, et le nom que vous leur avez donné. Breezone ne garde pas le mot de passe, puis pilote les appareils en local, sans le cloud.":
    "The account of the Meross app, only for the key of your Meross plugs, lights, shutters and garage doors, and the names you gave them. Breezone does not keep the password, then drives the devices locally, without the cloud.",
  "Connectez ici le compte de l'application Meross (e-mail et mot de passe).":
    "Connect the account of the Meross app here (e-mail and password).",
  "Si Meross demande un code de validation en deux étapes, saisissez celui de votre application d'authentification puis connectez à nouveau.":
    "If Meross asks for a two-step verification code, enter the one from your authenticator app and connect again.",
  "Ajoutez ensuite les appareils dans Modules (Meross) : la recherche sur le réseau les trouve.":
    "Then add the devices in Modules (Meross): the network search finds them.",
  "E-mail du compte Meross": "E-mail of the Meross account",
  "Code de validation (s'il est demandé)": "Verification code (if asked)",
  "Désactivé : les appareils gardent la clé déjà apprise ; un appareil ajouté ensuite demande la sienne.":
    "Off: the devices keep the key already learnt; a device added later asks for its own.",
  "HTTP local des appareils Meross, avec la clé du compte Meross (Réglages › Comptes et services) ou saisie ici : le cloud ne sert qu'à donner cette clé":
    "Local HTTP of the Meross devices, with the key of the Meross account (Settings › Accounts and services) or entered here: the cloud only gives this key",
  "marche et arrêt de chaque prise, puissance, tension et intensité des prises qui les mesurent, état, intensité, blanc et couleur des lumières, position des volets, porte de garage ouverte ou fermée":
    "on and off of each outlet, power, voltage and current of the plugs that measure them, state, brightness, white and colour of the lights, position of the shutters, garage door open or closed",
  "marche et arrêt, intensité, blanc et couleur, position et arrêt des volets, ouverture et fermeture de la porte de garage":
    "on and off, brightness, white and colour, position and stop of the shutters, opening and closing of the garage door",
  "Prises, multiprises, interrupteurs, ampoules, volets roulants et portes de garage Meross en Wi-Fi. Les thermostats et les appareils reliés au hub Meross viendront ensuite.":
    "Meross Wi-Fi plugs, power strips, switches, bulbs, roller shutters and garage doors. Thermostats and the devices linked to the Meross hub will come later.",
  "API locale de l'adaptateur (Ethernet ou Wi-Fi), sans compte ; l'utilisateur et le mot de passe de son interface web s'il en demande":
    "Local API of the adapter (Ethernet or Wi-Fi), no account; the user and password of its web interface if it asks them",
  "température de chaque radio et du processeur, rôle de chaque radio (coordinateur Zigbee, routeur, Thread, Z-Wave), pile Zigbee ou Thread connectée, Ethernet ou Wi-Fi, micrologiciels":
    "temperature of each radio and of the processor, role of each radio (Zigbee coordinator, router, Thread, Z-Wave), Zigbee or Thread stack connected, Ethernet or Wi-Fi, firmware",
  "redémarrer l'adaptateur ou une radio, éteindre les voyants, mode nuit des voyants":
    "restart the adapter or a radio, turn the LEDs off, night mode of the LEDs",
  "Le module ne remplace pas Zigbee2MQTT ni le serveur Matter : il surveille l'adaptateur qu'ils utilisent. Un micrologiciel antérieur à 2.0 est à mettre à jour depuis l'interface web de l'adaptateur.":
    "The module does not replace Zigbee2MQTT or the Matter server: it watches the adapter they use. A firmware older than 2.0 has to be updated from the adapter's web interface.",
  "Protocole local HEOS (port 1255), sans compte : un seul appareil donne toutes les enceintes HEOS de la maison":
    "Local HEOS protocol (port 1255), no account: one device gives all the HEOS speakers of the home",
  "lecture ou pause, volume, son coupé, titre, artiste, album ou station, source, enceintes qui jouent ensemble, favoris HEOS":
    "playing or paused, volume, mute, title, artist, album or station, source, speakers playing together, HEOS favourites",
  "lecture et pause, volume, son coupé, morceau suivant et précédent, jouer un favori, jouer avec une autre enceinte ou seule":
    "play and pause, volume, mute, next and previous track, play a favourite, play with another speaker or alone",
  "Les favoris viennent du compte HEOS connecté dans l'application HEOS. Un ampli Denon ou Marantz avec HEOS apparaît aussi dans le module Denon · Marantz, pour sa marche, son entrée et sa télécommande.":
    "The favourites come from the HEOS account signed in in the HEOS app. A Denon or Marantz receiver with HEOS also appears in the Denon · Marantz module, for its power, input and remote.",
  "API locale de Govee (UDP), sans compte : la lumière répond sur le port 4002 du serveur":
    "Govee's local API (UDP), no account: the light answers on port 4002 of the server",
  "marche et arrêt, intensité, blanc ou couleur":
    "on and off, brightness, white or colour",
  "Activez « Contrôle LAN » dans les réglages de la lumière (application Govee Home) et donnez son adresse IP, affichée dans les infos de l'appareil. La recherche sur le réseau ne la trouve pas encore. Breezone doit pouvoir recevoir sur le port UDP 4002.":
    "Turn on « LAN Control » in the light's settings (Govee Home app) and give its IP address, shown in the device info. The network search does not find it yet. Breezone must be able to receive on UDP port 4002.",
  "API locale de la passerelle ou de la console (HTTP), sans compte":
    "Local API of the gateway or console (HTTP), no account",
  "température, humidité et pression extérieures et intérieures, point de rosée, ressenti, vent et rafales, direction du vent, pluie, rayonnement solaire, indice UV ; capteurs de pièce, humidité du sol, particules fines, CO₂, fuites et foudre reçus par la passerelle":
    "outdoor and indoor temperature, humidity and pressure, dew point, feels like, wind and gusts, wind direction, rain, solar radiation, UV index; room sensors, soil moisture, fine particles, CO₂, leaks and lightning received by the gateway",
  "Passerelles GW1100, GW1200, GW2000, GW3000 et consoles récentes. Les valeurs sont converties en °C, hPa, km/h et mm, quelles que soient les unités choisies sur la passerelle. L'ancienne GW1000 n'a pas cette API.":
    "GW1100, GW1200, GW2000, GW3000 gateways and recent consoles. Values are turned into °C, hPa, km/h and mm, whatever units the gateway uses. The old GW1000 has no such API.",
  "API d'intégration de la console UniFi sur le réseau local, avec une clé d'API ; événements reçus aussitôt":
    "Integration API of the UniFi console on the local network, with an API key; events received at once",
  "toutes les 10 s, et dès qu'un événement arrive":
    "every 10 s, and as soon as an event comes",
  "image de chaque caméra, en ligne ou non, mouvement et ce qui a été vu (personne, véhicule, animal, colis), coups de sonnette ; détecteur des projecteurs ; portes et fenêtres, mouvement, température, humidité, luminosité et fuites des capteurs":
    "picture of each camera, online or not, motion and what was seen (person, vehicle, animal, package), doorbell rings; floodlight detectors; doors and windows, motion, temperature, humidity, light and leaks of the sensors",
  "Créez la clé dans UniFi OS › Paramètres › Control Plane › Intégrations (Protect 5.3 ou plus). Le direct vidéo viendra plus tard ; un coup de sonnette sert dans les automatismes comme l'appui d'un bouton.":
    "Make the key in UniFi OS › Settings › Control Plane › Integrations (Protect 5.3 or later). Live video will come later; a doorbell ring works in automations like a button press.",
  "Le compte de l'application Mi Home (Xiaomi Home), seulement pour le jeton de vos prises, lumières, ventilateurs, purificateurs et rideaux Xiaomi en Wi-Fi, leur adresse et le nom que vous leur avez donné. Breezone ne garde pas le mot de passe, puis pilote les appareils en local, sans le cloud.":
    "The account of the Mi Home (Xiaomi Home) app, only for the token of your Xiaomi Wi-Fi plugs, lights, fans, purifiers and curtains, their address and the names you gave them. Breezone does not keep the password, then drives the devices locally, without the cloud.",
  "Connectez ici le compte de l'application Mi Home (e-mail, téléphone ou identifiant Xiaomi, et mot de passe).":
    "Connect the account of the Mi Home app here (e-mail, phone or Xiaomi ID, and password).",
  "Si Xiaomi envoie un code par e-mail, saisissez-le puis connectez à nouveau.":
    "If Xiaomi sends a code by e-mail, enter it and connect again.",
  "Ajoutez ensuite les appareils dans Modules (Xiaomi) : la recherche sur le réseau les trouve. Les capteurs Bluetooth et Zigbee, sans adresse sur le réseau, ne sont pas encore pris en charge.":
    "Then add the devices in Modules (Xiaomi): the network search finds them. Bluetooth and Zigbee sensors, which have no address on the network, are not supported yet.",
  "E-mail, téléphone ou identifiant Xiaomi": "E-mail, phone or Xiaomi ID",
  "Serveur de l'appli (de, i2, us, ru, sg, cn, tw, in) : vide pour tous les essayer":
    "Server of the app (de, i2, us, ru, sg, cn, tw, in): empty to try them all",
  "Code reçu par e-mail (s'il est demandé)":
    "Code received by e-mail (when asked)",
  "Désactivé : les appareils gardent le jeton déjà appris ; un appareil ajouté ensuite demande le sien.":
    "Off: the devices keep the token already learnt; a device added later asks for its own.",
  "Protocole local miIO (UDP 54321), chiffré avec le jeton du compte Xiaomi (Réglages › Comptes et services) ou saisi ici ; la description de chaque modèle vient de miot-spec.org, une fois":
    "Local miIO protocol (UDP 54321), encrypted with the token of the Xiaomi account (Settings › Accounts and services) or entered here; the description of each model comes from miot-spec.org, once",
  "marche et arrêt, puissance des prises qui la mesurent, intensité, blanc et couleur des lumières, vitesse, mode et oscillation des ventilateurs et purificateurs, position des rideaux, température, humidité, CO₂ et PM2,5":
    "on and off, power of the plugs that measure it, brightness, white and colour of the lights, speed, mode and oscillation of the fans and purifiers, position of the curtains, temperature, humidity, CO₂ and PM2.5",
  "marche et arrêt, intensité, blanc et couleur, vitesse, mode et oscillation, position et arrêt des rideaux":
    "on and off, brightness, white and colour, speed, mode and oscillation, position and stop of the curtains",
  "Appareils Xiaomi en Wi-Fi qui suivent la spécification MIoT (la plupart depuis 2019). Les capteurs Bluetooth et Zigbee passent par une passerelle et viendront ensuite ; les lumières Yeelight ont aussi leur propre module.":
    "Xiaomi Wi-Fi devices that follow the MIoT specification (most since 2019). Bluetooth and Zigbee sensors go through a gateway and will come later; Yeelight lights also have their own module.",
  "L'électroménager Bosch, Siemens, Neff, Gaggenau et Constructa relié à l'application Home Connect : état et temps restant, porte, programmes à lancer, et la fin d'un programme pour les automatismes.":
    "The Bosch, Siemens, Neff, Gaggenau and Constructa appliances linked to the Home Connect app: state and time left, door, programs to start, and the end of a program for automations.",
  "Sur developer.home-connect.com, créez un compte développeur avec l'e-mail du compte Home Connect, puis une application (« Register Application ») : type « Authorization Code Grant Flow », adresse de retour https://localhost/breezone.":
    "On developer.home-connect.com, create a developer account with the e-mail of the Home Connect account, then an application (« Register Application »): type « Authorization Code Grant Flow », redirect address https://localhost/breezone.",
  "Copiez ici son ID client et son secret, puis connectez : Breezone donne l'adresse d'autorisation à ouvrir.":
    "Copy its client id and secret here, then connect: Breezone gives the authorisation address to open.",
  "Après l'autorisation, le navigateur va sur une page qui ne s'affiche pas : copiez son adresse dans « Code » et connectez à nouveau. Breezone renouvelle ensuite l'accès lui-même.":
    "After the authorisation, the browser goes to a page that does not show: copy its address into « Code » and connect again. Breezone then renews the access itself.",
  "Code (l'adresse obtenue après l'autorisation)":
    "Code (the address reached after the authorisation)",
  "Désactivé : le module Home Connect s'arrête, les appareils gardent leur dernier état.":
    "Off: the Home Connect module stops, the devices keep their last state.",
  "{n} appareil(s)": "{n} device(s)",
  "API officielle de Home Connect, avec l'application du compte (Réglages › Comptes et services) ; les changements arrivent en direct par son flux d'événements":
    "Official API of Home Connect, with the application of the account (Settings › Accounts and services); changes come live through its stream of events",
  "état et temps restant du programme, porte, marche et arrêt, température du four, programme en cours, fin de programme":
    "state and time left of the program, door, on and off, oven temperature, running program, end of program",
  "marche et arrêt, programme à lancer, arrêt du programme":
    "on and off, program to start, stopping the program",
  "Lave-linge, sèche-linge, lave-vaisselle, fours, hottes, réfrigérateurs et machines à café Bosch, Siemens, Neff, Gaggenau et Constructa. Pour lancer un programme, activez le démarrage à distance sur l'appareil. Home Connect limite à 1000 appels par jour : Breezone suit les appareils par leurs événements.":
    "Bosch, Siemens, Neff, Gaggenau and Constructa washing machines, dryers, dishwashers, ovens, hoods, fridges and coffee machines. To start a program, turn on remote start on the appliance. Home Connect allows 1000 calls a day: Breezone follows the appliances through their events.",
  "Vos appareils SwitchBot par l'API officielle : prises, Bot, rideaux, thermomètres, détecteurs, lumières et serrures, reliés à un hub SwitchBot ou en Wi-Fi.":
    "Your SwitchBot devices through the official API: plugs, Bots, curtains, thermometers, sensors, lights and locks, behind a SwitchBot hub or on Wi-Fi.",
  "Dans l'appli SwitchBot : Profil › Préférences › À propos, touchez dix fois la version de l'appli pour afficher « Options pour les développeurs ».":
    "In the SwitchBot app: Profile › Preferences › About, tap the app version ten times to show « Developer options ».",
  "Copiez ici le jeton (token) et la clé secrète qu'elles donnent.":
    "Copy here the token and the secret key they give.",
  "Activez le « service cloud » de chaque appareil dans l'appli : sans lui, l'appareil ne répond pas à l'API.":
    "Turn on the « cloud service » of each device in the app: without it, the device does not answer the API.",
  "Jeton (token)": "Token",
  "Clé secrète": "Secret key",
  "Désactivé : le module SwitchBot s'arrête, les appareils gardent leur dernier état.":
    "Off: the SwitchBot module stops, the devices keep their last state.",
  "API officielle de SwitchBot, avec le jeton et la clé secrète du compte (Réglages › Comptes et services)":
    "Official SwitchBot API, with the token and secret key of the account (Settings › Accounts and services)",
  "toutes les minutes, moins souvent au-delà de 5 appareils":
    "every minute, less often beyond 5 devices",
  "marche et arrêt et puissance des prises, position des rideaux et stores, température, humidité et CO₂, ouverture, mouvement, fuite d'eau, lumières, serrures":
    "on and off and power of the plugs, position of the curtains and shades, temperature, humidity and CO₂, opening, motion, water leak, lights, locks",
  "marche et arrêt, position et arrêt des rideaux, intensité, blanc et couleur, verrouillage et déverrouillage":
    "on and off, position and stop of the curtains, brightness, white and colour, locking and unlocking",
  "SwitchBot limite à 10 000 appels par jour : chaque appareil est lu au rythme que cela permet. Les appareils doivent avoir leur service cloud activé dans l'appli ; la commande en Bluetooth direct viendra plus tard.":
    "SwitchBot allows 10,000 calls a day: each device is read as often as that allows. The devices need their cloud service turned on in the app; direct Bluetooth control will come later.",
  "Le compte de l'application Roborock, pour la clé locale de vos aspirateurs robots et le nom que vous leur avez donné. Breezone les pilote ensuite sur le réseau local, sans le cloud.":
    "The account of the Roborock app, for the local key of your robot vacuums and the name you gave them. Breezone then drives them on the local network, without the cloud.",
  "Saisissez l'e-mail du compte Roborock et connectez : Roborock envoie un code par e-mail.":
    "Enter the e-mail of the Roborock account and connect: Roborock sends a code by e-mail.",
  "Saisissez ce code dans « Code », puis connectez à nouveau.":
    "Enter this code in “Code”, then connect again.",
  "Les aspirateurs apparaissent dans Prises et télécommandes dès qu'ils s'annoncent sur le réseau local. Les laveurs de sols et les modèles Q7 et Q10 ne sont pas encore pris en charge.":
    "The vacuums show in Plugs and remotes as soon as they announce themselves on the local network. Floor washers and the Q7 and Q10 models are not handled yet.",
  "E-mail du compte Roborock": "Roborock account e-mail",
  "Code reçu par e-mail (laissez vide la première fois)":
    "Code received by e-mail (leave empty the first time)",
  "Désactivé : le module Roborock s'arrête, les aspirateurs gardent leur dernier état.":
    "Off: the Roborock module stops, the vacuums keep their last state.",
  "Réseau local (TCP 58867), avec la clé que le compte Roborock donne une fois (Réglages › Comptes et services) ; les robots s'annoncent sur le port UDP 58866":
    "Local network (TCP 58867), with the key the Roborock account gives once (Settings › Accounts and services); the robots announce themselves on UDP port 58866",
  "état, batterie, puissance d'aspiration, erreur, surface et durée du dernier nettoyage":
    "state, battery, suction power, error, area and time of the last cleaning",
  "lancer, mettre en pause, arrêter, renvoyer à la base, localiser, puissance d'aspiration":
    "start, pause, stop, send back to the dock, locate, suction power",
  "Aspirateurs de l'appli Roborock (S5 à S8, Q5 à Q8, Qrevo, Saros). Les laveurs de sols, les Q7 et Q10, les robots de l'appli Mi Home et le nettoyage pièce par pièce viendront plus tard.":
    "Vacuums of the Roborock app (S5 to S8, Q5 to Q8, Qrevo, Saros). Floor washers, the Q7 and Q10, the robots of the Mi Home app and room-by-room cleaning will come later.",
  "Aspirateurs robots": "Robot vacuums",
  "Dernier nettoyage : {what}": "Last cleaning: {what}",
  Aspirateurs: "Vacuums",
  "Aspirateurs robots · lancer, mettre en pause, renvoyer à la base":
    "Robot vacuums · start, pause, send back to the dock",
  "{n} aspirateur": "{n} vacuum",
  "{n} aspirateurs": "{n} vacuums",
  "Le compte de l'application Ecovacs Home, pour piloter vos aspirateurs robots Deebot. Ils ne répondent que par le cloud d'Ecovacs ; Breezone garde le jeton du compte, pas le mot de passe.":
    "The account of the Ecovacs Home app, to drive your Deebot robot vacuums. They only answer through the Ecovacs cloud; Breezone keeps the account's token, not the password.",
  "Saisissez l'e-mail et le mot de passe du compte Ecovacs Home, et le pays du compte s'il n'est pas en France.":
    "Enter the e-mail and password of the Ecovacs Home account, and the account's country if it is not France.",
  "Si Ecovacs demande de confirmer ce nouvel appareil, saisissez le code reçu par e-mail dans « Code », puis connectez à nouveau.":
    "If Ecovacs asks to confirm this new device, enter the code received by e-mail in “Code”, then connect again.",
  "Les aspirateurs apparaissent dans Prises et télécommandes. Les tondeuses et les plus anciens Deebot ne sont pas encore pris en charge.":
    "The vacuums appear in Plugs and remotes. Mowers and the oldest Deebot are not supported yet.",
  "E-mail du compte Ecovacs": "Ecovacs account e-mail",
  "Pays du compte (code à deux lettres, FR par défaut)":
    "Country of the account (two-letter code, FR by default)",
  "Désactivé : le module Ecovacs s'arrête, les aspirateurs gardent leur dernier état.":
    "Disabled: the Ecovacs module stops, the vacuums keep their last state.",
  "Cloud d'Ecovacs, avec le compte de l'appli Ecovacs Home (Réglages › Comptes et services)":
    "Ecovacs cloud, with the account of the Ecovacs Home app (Settings › Accounts and services)",
  "état, batterie, puissance d'aspiration, erreur, surface et durée du nettoyage":
    "state, battery, suction power, error, area and time of the cleaning",
  "Aspirateurs Deebot de l'appli Ecovacs Home (T8 à T30, X1 à X8, N8 à N30, OZMO, Ultra…). Les tondeuses GOAT, les plus anciens Deebot et le nettoyage pièce par pièce viendront plus tard.":
    "Deebot vacuums of the Ecovacs Home app (T8 to T30, X1 to X8, N8 to N30, OZMO, Ultra…). GOAT mowers, the oldest Deebot and room-by-room cleaning will come later.",
  Ouvertures: "Openings",
  "Ouvertures d'une pièce": "Openings of a room",
  Store: "Blind",
  Rideau: "Curtain",
  "Store banne": "Awning",
  Pergola: "Pergola",
  Portail: "Gate",
  "Porte de garage": "Garage door",
  "Ouvrir tous les stores": "Open all the blinds",
  "Fermer tous les stores": "Close all the blinds",
  "Ouvrir tous les rideaux": "Open all the curtains",
  "Fermer tous les rideaux": "Close all the curtains",
  "Ouvrir tous les stores bannes": "Open all the awnings",
  "Fermer tous les stores bannes": "Close all the awnings",
  "Ouvrir toutes les fenêtres": "Open all the windows",
  "Fermer toutes les fenêtres": "Close all the windows",
  "Ouvrir toutes les portes": "Open all the doors",
  "Fermer toutes les portes": "Close all the doors",
  "Ouvrir tous les portails": "Open all the gates",
  "Fermer tous les portails": "Close all the gates",
  "Ouvrir tous les volets": "Open all the shutters",
  "Fermer tous les volets": "Close all the shutters",
  "Ouvrir…": "Open…",
  "Fermer…": "Close…",
  "À part": "Apart",
  "Hors des boutons « Ouvrir tous les… » et des groupes des automatismes : piloté seul, ou quand un automatisme le nomme":
    "Left out of the “Open all the…” buttons and of the groups of the automations: driven alone, or when an automation names it",
  "Aucune ouverture": "No opening",
  "{open} ouverte(s) sur {total}": "{open} open of {total}",
  "{n} ouverture": "{n} opening",
  "{n} ouvertures": "{n} openings",
  "{n} ouverte": "{n} open",
  "{n} ouvertes": "{n} open",
  "Les thermostats et vannes, la station météo, le Home Coach, les caméras, la sonnette et les détecteurs de fumée et de CO Netatmo, les radiateurs à fil pilote Legrand, et ce que la passerelle Legrand ne donne qu'à son cloud : l'Ecometer, l'arrêt des volets en cours de route, les noms et les pièces. Les volets Legrand restent pilotés en local (HomeKit).":
    "Netatmo's thermostats and valves, weather station, Home Coach, cameras, doorbell and smoke and CO alarms, Legrand's pilot-wire radiators, and what the Legrand gateway only gives its cloud: the Ecometer, stopping the shutters midway, the names and the rooms. The Legrand shutters stay driven locally (HomeKit).",
  "Dans son « Token generator », cochez les droits de vos appareils, puis « Generate Token » : read_magellan et write_magellan (Legrand), read_thermostat et write_thermostat (thermostat, vannes), read_station et read_homecoach (station météo, Home Coach), read_camera, access_camera, read_presence, access_presence, read_doorbell et access_doorbell (caméras, sonnette), read_smokedetector et read_carbonmonoxidedetector (détecteurs de fumée et de CO).":
    "In its “Token generator”, tick the rights of your devices, then “Generate Token”: read_magellan and write_magellan (Legrand), read_thermostat and write_thermostat (thermostat, valves), read_station and read_homecoach (weather station, Home Coach), read_camera, access_camera, read_presence, access_presence, read_doorbell and access_doorbell (cameras, doorbell), read_smokedetector and read_carbonmonoxidedetector (smoke and CO alarms).",
  "Les clés au micrologiciel récent chiffrent leurs messages : Breezone lit la clé de chiffrement qu'elles donnent et déchiffre, sans réglage.":
    "DTUs on recent firmware encrypt their messages: Breezone reads the key the DTU gives and decrypts, with nothing to set.",
  "Passerelle IQ Gateway (Envoy) sur le réseau local ; à partir du micrologiciel 7, avec le jeton que le compte Enlighten donne une fois":
    "IQ Gateway (Envoy) on the local network; from firmware 7, with the token the Enlighten account gives once",
  "production, puissance de chaque micro-onduleur, puissance et énergie échangées avec le réseau, consommation, charge et puissance des batteries IQ":
    "production, power of each micro-inverter, power and energy exchanged with the grid, consumption, charge and power of the IQ Batteries",
  "réserve de secours des batteries": "backup reserve of the batteries",
  "Un compte avec double authentification ne peut pas donner de jeton à Breezone : collez un jeton obtenu sur entrez.enphaseenergy.com. Le réseau et la consommation demandent les pinces de mesure de la passerelle Metered.":
    "An account with two-factor authentication cannot give Breezone a token: paste a token obtained on entrez.enphaseenergy.com. The grid and the consumption need the measuring clamps of the Metered gateway.",
  "Modbus TCP sur le réseau local (port 502), registres SunSpec : aucun compte":
    "Modbus TCP on the local network (port 502), SunSpec registers: no account",
  "production et énergie de l'onduleur, chaque entrée de panneaux, puissance et énergies du compteur, charge et puissance de la batterie":
    "production and energy of the inverter, each panel input, power and energies of the meter, charge and power of the battery",
  "réserve de la batterie": "battery reserve",
  "Activez Modbus TCP (SunSpec) dans l'onduleur : Fronius › Communication › Modbus, SolarEdge par SetApp, SMA par son interface (numéro d'esclave 126). Le compteur Fronius répond sur le numéro 200.":
    "Turn on Modbus TCP (SunSpec) in the inverter: Fronius › Communication › Modbus, SolarEdge through SetApp, SMA through its interface (unit id 126). The Fronius meter answers on unit 200.",
  Ventilateurs: "Fans",
  "Ventilateurs et purificateurs · marche, vitesse, modes":
    "Fans and purifiers · on, speed, modes",
  "En marche": "On",
  Arrêté: "Off",
  "Vitesse de {name}": "Speed of {name}",
  Oscillation: "Oscillation",
  Sens: "Direction",
  "{n} ventilateur": "{n} fan",
  "{n} ventilateurs": "{n} fans",
  "marche et arrêt des relais ; mode des radiateurs à fil pilote":
    "on and off of the relays; mode of the pilot-wire heaters",
  "Des relais câblés sur le fil pilote de radiateurs avec des diodes deviennent des radiateurs (case « fil pilote » de la source) : les relais 1 et 2 pilotent un radiateur, le premier pour l'alternance négative (Hors-gel), le second pour la positive (Arrêt). Un relais seul donne Confort et Hors-gel.":
    "Relays wired to the pilot wire of heaters through diodes become heaters (« pilot wire » box of the source): relays 1 and 2 drive one heater, the first for the negative half-wave (Frost guard), the second for the positive one (Off). A lone relay gives Comfort and Frost guard.",
  "Cloud de Heatzy, avec le compte de l'appli Heatzy (Réglages › Comptes et services)":
    "Heatzy cloud, with the account of the Heatzy app (Settings › Accounts and services)",
  "mode de chaque radiateur, planning, température de la pièce":
    "mode of each heater, schedule, room temperature",
  "mode (Confort, Éco, Hors-gel, Arrêt…) et retour au planning":
    "mode (Comfort, Eco, Frost guard, Off…) and back to the schedule",
  "Boîtiers Heatzy Pilote et radiateurs Glow, Onyx, Shine, Bloom déjà installés avec l'appli Heatzy. Heatzy n'a pas d'interface locale : ses boîtiers passent par son cloud.":
    "Heatzy Pilote boxes and Glow, Onyx, Shine, Bloom heaters already set up with the Heatzy app. Heatzy has no local interface: its boxes go through its cloud.",
  Italie: "Italy",
  "Royaume-Uni": "United Kingdom",
  Allemagne: "Germany",
  "Pays-Bas": "Netherlands",
  Autriche: "Austria",
  Portugal: "Portugal",
  Facultatif: "Optional",
  "Le module de cette offre est arrêté : choisissez-en une autre.":
    "The module of this offer is stopped: choose another one.",
  "Complétez les réglages de l'offre.": "Complete the settings of the offer.",
  "Le prix de chaque jour, publié la veille par {supplier} et relu chaque heure. L'abonnement et le rachat du surplus restent les vôtres.":
    "The price of each day, published the day before by {supplier} and read again every hour. The subscription and the surplus buy-back stay yours.",
  "Les grilles publiées pour votre puissance, relues chaque semaine : une nouvelle grille s'ajoute à sa date.":
    "The price lists published for your power, read again every week: a new list is added at its date.",
  "Aucun module ne donne d'offre pour ce pays : réglez vos prix ci-dessous, ou ajoutez le module de votre fournisseur dans Réglages › Modules.":
    "No module gives an offer for this country: set your prices below, or add your supplier's module in Settings › Modules.",
  "Lecture des prix de l'offre…": "Reading the prices of the offer…",
  Programme: "Schedule",
  "Confort -1": "Comfort -1",
  "Confort -2": "Comfort -2",
  Éco: "Eco",
  "Hors-gel": "Frost guard",
  "Modes différents": "Different modes",
  "Mode de {name}": "Mode of {name}",
  Radiateurs: "Heaters",
  Tous: "All",
  "Mode de tous les radiateurs": "Mode of every heater",
  "Le mode s'applique à tous les radiateurs de la pièce.":
    "The mode applies to every heater of the room.",
  "Confort -1 et -2 : un et deux degrés sous Confort.":
    "Comfort -1 and -2: one and two degrees below Comfort.",
  "Chacun peut garder son propre mode jusqu'au prochain changement de la pièce.":
    "Each one can keep its own mode until the room changes next.",
  Ambiante: "Room",
  "Pièce introuvable.": "Room not found.",
  "{n} radiateur": "{n} heater",
  "{n} radiateurs": "{n} heaters",
}

export default en
