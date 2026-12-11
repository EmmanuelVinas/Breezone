# Breezone

**Les appareils les plus courants de la maison dans une seule application simple : climatisation,
lumières, volets, énergie, panneaux solaires, recharge de voiture et ventilation. En local d'abord,
pour une maison ou plusieurs, sur le web et sur le téléphone.**

🌐 [breezone.cloud](https://breezone.cloud) · 🇬🇧 [Read in English](README.md)

## Pourquoi Breezone

Breezone, c'est la domotique pour ceux qui ne veulent pas *faire* de domotique. On ajoute un appareil,
ses pages sont prêtes : pas de YAML, pas de modèles, pas de tableau de bord à construire, pas de broker
à installer.

- **Simple.** Breezone trouve vos appareils sur le réseau ; on en ajoute un avec un bouton, un code ou
  une adresse. Chaque type d'appareil a sa page (climatisation, lumières, volets, énergie…), la même
  sur le web et sur le téléphone.
- **Les appareils courants, pas tous les appareils.** Breezone prend en charge les intégrations
  qu'on trouve dans la plupart des maisons (France et Europe d'abord), et dit non à celles qui sont
  rares ou compliquées à configurer. Il n'aura jamais autant d'intégrations que Home Assistant : ce
  n'est pas le but.
- **En local d'abord.** Les appareils sont pilotés sur le réseau de la maison, par leur API locale. Un
  compte dans le cloud ne sert que s'il reste simple et ponctuel (l'import du compte Airzone, par
  exemple), jamais pour piloter ce qui peut l'être en local.
- **Plusieurs sites.** Votre maison, celle de vos parents, une maison de vacances : chaque site a son
  petit serveur Breezone, et ils se relient **sans VPN** (invitation à usage unique, requêtes signées,
  lecture ou pilotage, révocable). L'interface web et l'application les montrent tous.
- **Léger.** Un serveur de moins de 60 Mo, quelques Mo de RAM : il tourne sur un NAS ou un Raspberry Pi.

Breezone est né en 2025, quand des fonctions de l'application Airzone jusque-là gratuites sont
passées sous abonnement payant
([Next.ink](https://next.ink/265416/airzone-withings-quand-des-fonctions-connectees-gratuites-deviennent-payantes/)),
alors que le WebServer Airzone dispose d'une API locale documentée. Il couvre aujourd'hui bien plus
que la climatisation.

## Appareils pris en charge

| Type | Marques et modèles | Comment |
| --- | --- | --- |
| Climatisation et chauffage | **Airzone** (WebServer) | API locale du WebServer ; compte Airzone facultatif (import, programmations) |
| Lumières | **Philips Hue** (pont) : lumières, pièces et scènes de l'application Hue ; rubans LED **WLED** : couleur, blanc, segments, effets, palettes, préréglages | API locale du pont, ajouté avec son bouton ; API JSON locale de WLED |
| Volets, stores, fenêtres de toit | **Legrand** Home + Control (avec Netatmo), **VELUX** App Control (KIG 300), et les autres accessoires **HomeKit** | HomeKit, en local, appairé avec le code de l'accessoire ; appuis des télécommandes affichés |
| Volets, stores bannes, portails, portes de garage, lumières, prises | **Somfy** TaHoma, TaHoma Switch et Connexoon (appareils io), **Rexel** Energeasy Connect | API locale de la box (mode développeur) ; le jeton local créé une fois depuis le compte Somfy, ou saisi pour Energeasy Connect |
| Prises, relais, compteurs d'énergie | **Shelly** toutes générations : Plus, Pro, Gen3, Gen4 (Pro 3EM, Pro EM, relais, prises…) et première génération (1, 1PM, 2.5 en relais ou volet, Plug S, EM, 3EM, Dimmer, RGBW2, Duo, Bulb) | API locale (RPC, ou HTTP pour la première génération), sans Shelly Cloud ; pas encore les modèles sur pile de la première génération |
| Panneaux solaires | Micro-onduleurs **Hoymiles** (DTU Wi-Fi) | API locale du DTU : production par onduleur et par panneau |
| Recharge de voiture | **V2C Trydan** | API locale de la borne : marche, arrêt, courant, mode dynamique, verrou |
| Prises, télécommandes IR et RF | **Broadlink** : prises SP (avec leur puissance quand elles la mesurent), multiprises MP1, télécommandes RM mini 3, RM pro et RM4 (codes IR appris dans Breezone, RF aussi sur les modèles pro, ou importés ; température et humidité), capteurs A1 | UDP local chiffré, sans compte Broadlink |
| Enceintes | **Sonos** (S1 et S2) : lecture, volume, favoris et groupes de tout le réseau Sonos | API locale des enceintes, sans compte Sonos |
| Téléviseurs | **LG webOS** (2014 et après) et **Samsung** Tizen (2016 et après) : allumage (Wake-on-LAN) et extinction, volume, entrées, applications et télécommande | API locale du téléviseur, accepté une fois sur son écran ; sans compte LG ni Samsung |
| Téléviseurs et boîtiers **Android TV / Google TV** (TCL, Sony, Philips, Hisense, Xiaomi, Chromecast avec Google TV, Nvidia Shield…) | Marche, volume, son coupé, applications courantes et télécommande | Service de télécommande du téléviseur (comme l'application Google TV), appairé une fois avec le code qu'il affiche ; sans compte Google |
| Électroménager | **LG ThinQ** : climatiseurs, purificateurs, ventilateurs et déshumidificateurs pilotés ; programme et temps restant des lave-linge, sèche-linge, lave-vaisselle, fours et robots ; températures et portes des réfrigérateurs | API cloud ThinQ Connect de LG, avec un jeton d'accès personnel du compte ThinQ |
| Électroménager | **Home Connect** (Bosch, Siemens, Neff, Gaggenau, Constructa) : état et temps restant, porte, marche et arrêt, température du four, programmes lancés et arrêtés, fin de programme pour les automatismes | API officielle de Home Connect, avec votre propre application, suivie en direct par son flux d'événements |
| Lumières, prises, ventilateurs de plafond | **WiZ** (et Philips Smart Wi-Fi) : ampoules blanches et couleur avec leurs scènes, prises avec leur puissance, ventilateurs de plafond | API UDP locale de l'appareil, sans compte WiZ |
| Compteurs d'énergie | **HomeWizard** : compteur P1 (puissance par phase, import et export, gaz et eau du compteur communicant), compteurs kWh, Energy Socket, compteur d'eau | API locale du compteur, activée dans l'application HomeWizard Energy |
| Amplis-tuners | **Denon** et **Marantz** (zone principale) : marche, volume, son coupé et entrée | API locale de l'ampli, sans compte |
| Téléviseurs et lecteurs | Lecteurs **Roku** et **Roku TV** (TCL, Hisense, Sharp…) : marche (téléviseurs), chaînes, entrées et télécommande | Protocole de contrôle local de Roku (ECP), sans compte |
| Lumières | Ampoules, rubans et plafonniers **Yeelight** (avec leur lumière d'ambiance) : blanc et couleur | API locale de la lumière (« Contrôle LAN »), sans compte |
| Panneaux solaires | Onduleurs **Fronius** (Datamanager, GEN24, Tauro) : production par onduleur, réseau et batterie | Solar API locale de l'onduleur |
| Lumières, interrupteurs | Ampoules, rubans et interrupteurs **LIFX** : marche, intensité, blanc, couleur, relais | Protocole local, sans compte LIFX |
| Lumières | Guirlandes, rideaux et panneaux **Twinkly** : marche, intensité, couleur, effets enregistrés | API locale des lumières, sans compte |
| Lumières | Panneaux **Nanoleaf** (Shapes, Canvas, Elements, Lines, Light Panels) : marche, intensité, blanc, couleur, effets enregistrés | API locale du contrôleur, appairé par son bouton marche |
| Recharge de voiture | **Tesla Wall Connector** gen 3 : puissance par phase, énergie, état de la charge, session (lecture seule) | API locale du Wall Connector |
| Amplis-tuners | Amplis, barres de son et enceintes **Yamaha MusicCast** : marche, volume, entrée, lecture en cours, zone par zone | API locale Yamaha Extended Control |
| Climatisation et chauffage | **Daikin** avec adaptateur Wi-Fi BRP069 : marche, mode, consigne, ventilation | API locale de l'adaptateur, sans compte |
| Lumières, prises | **Magic Home** (LEDENET, Zengge…) : contrôleurs de rubans LED, ampoules blanches et couleur avec leurs effets, prises | API TCP locale de l'appareil, sans compte |
| Prises et interrupteurs | **Belkin WeMo** : prises, interrupteurs et variateurs, prise Insight avec sa puissance et son énergie | API UPnP locale de l'appareil, sans compte |
| Ventilateurs de plafond, stores, cheminées | **Bond Bridge** : les ventilateurs de plafond (vitesse, sens, lumière), stores et cheminées qu'il pilote par radio ou infrarouge | API locale du Bridge, appairé après l'avoir rebranché |
| Climatisation et chauffage | **Gree** et les marques à son module Wi-Fi (Cooper & Hunter, Sinclair, Tosot…) : marche, mode, consigne, ventilation, température de la pièce | API UDP chiffrée locale de l'unité, sans compte |
| Prises, lumières, volets, portes de garage | **Meross** en Wi-Fi : prises (avec leur puissance), multiprises, interrupteurs, ampoules, volets roulants et ouvre-portes de garage | API HTTP locale de l'appareil, avec la clé que le compte Meross donne une fois |
| Adaptateurs Zigbee, Thread et Z-Wave | **SMLIGHT SLZB** (06, 07, MR, Ultima) : température de chaque radio, son rôle, pile Zigbee ou Thread connectée, Ethernet ou Wi-Fi, micrologiciel ; redémarrage, voyants | API locale de l'adaptateur, sans compte |
| Enceintes | **Denon HEOS** : enceintes, amplificateurs et barres de son, amplis Denon et Marantz avec HEOS : lecture et pause, volume, ce qui joue, favoris HEOS, jouer ensemble | Protocole HEOS sur le réseau local, sans compte |
| Lumières | **Govee** en Wi-Fi (rubans, ampoules, lampes) avec le « Contrôle LAN » : marche, intensité, blanc, couleur | API locale de Govee (UDP), sans compte |
| Stations météo | **Ecowitt** : passerelles et consoles (GW1100, GW2000, GW3000…) : température, humidité, pression, vent, pluie, soleil, UV, et leurs capteurs de pièce, de sol, de qualité de l'air, de fuite et de foudre | API locale de la passerelle, sans compte |
| Prises, lumières, ventilateurs, purificateurs, rideaux | **Xiaomi** (Mi Home) en Wi-Fi, de la génération MIoT : prises avec leur puissance, lumières en blanc et en couleur, ventilateurs et purificateurs d'air avec leur vitesse et leurs modes, rideaux, et leur température, humidité, CO₂ et PM2,5 | Protocole local miIO, avec le jeton que le compte Xiaomi donne une fois |
| Prises, rideaux, capteurs, lumières, serrures | **SwitchBot** : prises avec leur puissance, Bot, rideaux et stores, Meter (température, humidité, CO₂), détecteurs d'ouverture, de mouvement et de fuite, ampoules et rubans, serrures | API cloud officielle de SwitchBot, avec le jeton et la clé secrète de l'appli |
| Aspirateurs robots | **Roborock** (appli Roborock : S5 à S8, Q5 à Q8, Qrevo, Saros) : état, batterie, puissance d'aspiration, lancer, pause, retour à la base, localiser | Protocole local du robot, avec la clé que le compte Roborock donne une fois |
| Aspirateurs robots | **Ecovacs** (appli Ecovacs Home : Deebot T, X, N, OZMO…) : état, batterie, puissance d'aspiration, lancer, pause, retour à la base, localiser | Cloud, avec le compte de l'appli Ecovacs Home |
| Caméras, sonnettes, capteurs | **UniFi Protect** : image, mouvement et ce qui a été vu, coups de sonnette, détecteurs des projecteurs, capteurs UP Sense (portes, mouvement, température, fuites) | API d'intégration de la console sur le réseau local, avec une clé d'API |
| Lumières | **Elgato** Key Light, Ring Light et Light Strip : marche, intensité, blanc, couleur | API locale de la lumière, sans compte |
| Ventilation | **Renson Healthbox 3.0** | API locale : débit par pièce, boost, profils ; humidité, CO₂ et COV par pièce avec la clé API Renson |

**D'autres arrivent**, choisis pour leur popularité, leur accès local et leur simplicité d'ajout :
Matter, IKEA DIRIGERA, TP-Link Tapo / Kasa, Tuya (en local), Somfy TaHoma, Enphase, Linky, bornes
OCPP, onduleurs Modbus SunSpec, caméras EZVIZ, arrosage du jardin… Il manque un appareil courant ?
Ouvrez une issue.

> Breezone est un projet indépendant, **sans lien avec aucun des fabricants ci-dessus**, ni approuvé
> ni soutenu par eux. Leurs noms et marques (Airzone, Philips Hue, Legrand, Netatmo, VELUX, Shelly,
> Hoymiles, V2C, Renson, Sonos, HomeKit…) appartiennent à leurs propriétaires et ne sont cités que pour
> indiquer la compatibilité.

## Fonctions

- **Une page par type d'appareil** : climatisation (zones, consigne, mode, ventilation, veille,
  groupes), lumières (intensité, blanc, couleurs, scènes Hue), volets (ouvrir, fermer, position),
  prises et télécommandes (ce qui est branché, minuterie, arrêt de sécurité, prises jamais éteintes par
  les scènes, favoris), énergie (la maison en ce moment, la journée, usage par usage), solaire (chaque panneau), recharge,
  ventilation.
- **Pièces** : les mêmes pièces pour tous les modules ; celles des applications Hue et Renson peuvent
  être reprises telles quelles.
- **Programmations** : celles de l'application Airzone, créées et modifiées depuis Breezone,
  exécutées par Airzone.
- **Routines** : scènes lancées à la demande et exécutées par votre serveur (chaque étape peut
  attendre : « éteindre le salon maintenant, les chambres dans 2 h »), et minuteries (« dans 2 h, tout
  éteindre »).
- **Historique** de chaque appareil et **journal d'activité** en temps réel, avec les erreurs du
  serveur expliquées.
- **Plusieurs sites sans VPN** : voir [Relier deux sites](docs/federation.md).
- **Utilisateurs et appareils** : administrateurs et utilisateurs ; chaque utilisateur ne voit que les
  installations qu'on lui donne, en lecture seule ou avec le pilotage ; sessions révocables par
  appareil.
- **Sauvegarde et déménagement** : export et import de la configuration (sans les secrets ni
  l'historique).

## Aperçu

### Interface web

<picture>

  <source media="(prefers-color-scheme: light)" srcset="docs/images/web/overview-light.webp">

  <img alt="Vue d'ensemble de Breezone : chaque pièce avec sa climatisation, ses lumières, ses volets, ses mesures et ses capteurs" src="docs/images/web/overview.webp">

</picture>


| | |
| --- | --- |
| ![Climatisation : les zones Airzone](docs/images/web/climate.webp) | ![Énergie : production, consommation et réseau](docs/images/web/energy.webp) |
| **Climatisation** : chaque zone, sa consigne et sa courbe | **Énergie** : production solaire, consommation, réseau, par jour ou par an |
| ![Lumières : intensité, blanc et couleurs](docs/images/web/lights.webp) | ![Volets](docs/images/web/shutters.webp) |
| **Lumières** (Hue, Tasmota, ESPHome…) : intensité, blanc, couleurs et scènes | **Volets** : position, ouverture et fermeture par pièce |
| ![Ventilation : débit et humidité de chaque pièce](docs/images/web/ventilation.webp) | ![Recharge du véhicule](docs/images/web/charging.webp) |
| **Ventilation** : débit, humidité et CO₂ de chaque pièce, boosts | **Recharge** : la borne, sa session et le surplus solaire |
| ![Zone : consigne, mode et historique](docs/images/web/zone.webp) | ![Routines : minuteries et scènes](docs/images/web/routines.webp) |
| **Zone** : consigne, mode, ventilation, veille et historique | **Routines** : minuteries et scènes |
| ![Modules : un module ESPHome](docs/images/web/modules.webp) | ![Installations : compte Airzone et accès](docs/images/web/settings-installations.webp) |
| **Modules** : Shelly, Hue, ESPHome, Tasmota, TP-Link, Reolink… trouvés sur le réseau | **Installations** : sur ce réseau ou via un autre site |


### Application mobile


| Maison | Énergie | Une zone | Lumières |
| :---: | :---: | :---: | :---: |
| <img src="docs/images/mobile/fr/1-home.jpg" width="200" alt="La maison d'un coup d'œil"> | <img src="docs/images/mobile/fr/2-energy.jpg" width="200" alt="L'énergie en direct : solaire, maison, réseau"> | <img src="docs/images/mobile/fr/3-zone.jpg" width="200" alt="Une zone : consigne, marche/arrêt, mode"> | <img src="docs/images/mobile/fr/4-lights.jpg" width="200" alt="Les lumières, pièce par pièce"> |


## Installation (Docker)

```bash
docker run -d --name breezone --restart unless-stopped --network host \
  -v breezone_data:/data -e TZ=Europe/Paris ghcr.io/emmanuelvinas/breezone:latest
```

Ouvrez ensuite `http://<votre-serveur>:8427` : la première page crée le compte administrateur.

**Guide complet : [docs/installation](docs/installation/README.fr.md)** : Docker Compose, réseau,
accès à distance sans VPN, mises à jour, sauvegarde, tous les réglages, modules. NAS Synology, pas
à pas : [docs/installation/synology.md](docs/installation/synology.md).

### Zigbee (alpha)

Depuis un clone de la branche `alpha-gde`, avec un coordinateur réseau (un SMLIGHT SLZB, par
exemple) :

1. Lancez `docker compose -f docker-compose.yml -f docker-compose.build.yml up -d --build`.
2. Dans Breezone, Modules › Ajouter un module, choisissez Zigbee2MQTT : « Activer le Zigbee »
   propose les coordinateurs annoncés sur le réseau, ou demande leur adresse. Le module est ajouté
   dès que le Zigbee a démarré.

Les coordinateurs ne sont trouvés seuls que si Breezone est sur le réseau de la machine
(`network_mode: host`, avec alors `BREEZONE_ZIGBEE_HOST=127.0.0.1:8088` dans `.env`). Si le
coordinateur change d'adresse, donnez la nouvelle dans la fiche du module (carte « Coordinateur
Zigbee ») : le réseau et ses appareils sont gardés. Vous pouvez aussi mettre
`ZIGBEE_COORDINATOR=<adresse>` dans `.env` ; le jeton est alors donné par
`docker logs breezone-zigbee`.

Le Zigbee fait tourner [Zigbee2MQTT](https://www.zigbee2mqtt.io) dans le service `zigbee`, de l'image
radio qui porte aussi le Z-Wave et le serveur Matter. Détails (en anglais) dans [radio/README.md](radio/README.md).

### Z-Wave (alpha)

Le Z-Wave tourne dans le conteneur radio, avec [zwave-bridge](https://github.com/pulzar-net/zwave-bridge) (Rust), et passe par le broker MQTT de Breezone.

1. Pour une clé USB, confiez-la au service `radio` (`devices` dans `docker-compose.yml`). Un contrôleur sur le réseau (ser2net) n'a besoin de rien.
2. Dans Breezone, Modules › Ajouter un module, choisissez MQTT : « Z-Wave (alpha) » demande le contrôleur (`/dev/…` ou `tcp://adresse:port`), allume le broker et ajoute le module MQTT.
3. Ajoutez les appareils depuis le contrôleur Z-Wave, dans l'onglet Réseau du module (inclusion simple, PIN S2 ou SmartStart).

Essayé pour l'instant avec le simulateur de zwave-bridge seulement.

### Matter (alpha)

Breezone pilote les appareils Matter par un [serveur Matter](https://github.com/matter-js/matterjs-server) à part, qui tient le réseau Matter et tourne dans la même image que le Zigbee et le Z-Wave (`breezone-radio`) ; le module Matter s'y connecte. Il faut un hôte Linux avec IPv6 sur le réseau local, et environ 300 Mo de mémoire. Aucune certification ni compte tiers n'est nécessaire.

1. Mettre `COMPOSE_PROFILES=matter` dans `.env`.
2. Lancer `docker compose up -d`.
3. Dans Breezone, Modules › Ajouter un module, choisir Matter avec l'adresse `host.docker.internal` (proposée d'office).
4. Dans l'onglet du module, « Ajouter un appareil » avec son code Matter.

Le serveur Matter n'a **pas de mot de passe** : il n'écoute donc que sur le réseau interne de Docker (`172.17.0.1`). Si ce réseau a une autre adresse chez vous, ou pour ouvrir la page du serveur depuis votre navigateur, mettez `MATTER_LISTEN=<adresse>` dans `.env` ; `0.0.0.0` l'ouvre à tout votre réseau, jamais à Internet. Pour l'instant il n'ajoute que des appareils déjà sur le réseau, par exemple partagés depuis une autre application (pas d'appairage Bluetooth), et les appareils Thread demandent un routeur de bordure Thread.

**Les appareils Thread** passent par le routeur de bordure déjà présent dans la maison (une enceinte, un boîtier TV, un coordinateur en mode routeur de bordure) : ajoutez-les à son application, puis partagez-les avec Breezone grâce au code qu'elle donne. Certains noyaux de NAS ignorent la route vers le réseau Thread que les routeurs de bordure annoncent, ce qui laisse ces appareils injoignables ; le service `thread`, lancé avec le même profil, pose lui-même ces routes (l'onglet Réseau du module Matter et `docker logs breezone-thread` les listent). Il tourne sur le réseau de l'hôte avec les droits `NET_ADMIN` et `NET_RAW` et prend quelques Mo. Pour n'écouter que certaines interfaces, mettez `THREAD_INTERFACES=eth0` dans `.env`.

## Application mobile

Une application Android et iOS (français, anglais, espagnol) pour piloter vos maisons depuis le
téléphone : les mêmes pages que sur le web (climatisation, lumières, volets, énergie, solaire,
recharge, ventilation), routines et programmations, temps réel, plusieurs serveurs.

**Android : [Breezone sur Google Play](https://play.google.com/store/apps/details?id=com.breezone.app). iOS :
[Breezone sur l'App Store](https://apps.apple.com/app/id6837482814).** Vous pouvez aussi la compiler depuis [`mobile/`](mobile).

Saisissez l'adresse de votre serveur (`http://192.168.1.10:8427` à la maison, ou l'adresse `https://`
de votre tunnel) puis vos identifiants ; ajoutez un serveur par site. La session de l'appareil est
conservée dans l'Android Keystore / le Keychain iOS : le mot de passe n'est redemandé que s'il change ou
si l'appareil est révoqué depuis le web. Pas encore de serveur ? « Essayer la démo », sur le premier
écran, ouvre une maison simulée.

## Contribuer

Signalements, idées et pull requests sont les bienvenus : voir [CONTRIBUTING.md](CONTRIBUTING.md).
Essai sans matériel : `./scripts/run-local.sh --demo` lance un faux WebServer et un faux compte.  
Failles de sécurité : voir [SECURITY.md](SECURITY.md).

## Licence

[PolyForm Noncommercial 1.0.0](LICENSE.md) : vous pouvez utiliser, étudier, modifier et partager Breezone
pour tout usage **non commercial** (personnel, domestique, associatif, enseignement…). Tout usage
commercial — le vendre, l'intégrer à un produit ou service payant — nécessite un accord avec l'auteur.
Licence « source-available », non reconnue comme licence open source par l'OSI.