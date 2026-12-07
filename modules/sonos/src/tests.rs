use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::cell::RefCell;

const MANIFEST: &str = include_str!("../manifest.json");

/// A household: the Salon (a soundbar and its two surrounds, invisible), the Cuisine playing with
/// the Salon, and the Bureau alone.
fn topology() -> String {
    let groups = r#"<ZoneGroupState><ZoneGroups><ZoneGroup Coordinator="RINCON_AAA01400" ID="RINCON_AAA01400:12"><ZoneGroupMember UUID="RINCON_AAA01400" Location="http://192.168.1.27:1400/xml/device_description.xml" ZoneName="Salon" SoftwareVersion="98.0-82170" HTSatChanMapSet="RINCON_AAA01400:LF,RF;RINCON_SAT101400:LR;RINCON_SAT201400:RR"><Satellite UUID="RINCON_SAT101400" Location="http://192.168.1.163:1400/xml/device_description.xml" ZoneName="Salon" Invisible="1"/><Satellite UUID="RINCON_SAT201400" Location="http://192.168.1.164:1400/xml/device_description.xml" ZoneName="Salon" Invisible="1"/></ZoneGroupMember><ZoneGroupMember UUID="RINCON_CCC01400" Location="http://192.168.1.28:1400/xml/device_description.xml" ZoneName="Cuisine" SoftwareVersion="98.0-82170"/></ZoneGroup><ZoneGroup Coordinator="RINCON_BBB01400" ID="RINCON_BBB01400:3"><ZoneGroupMember UUID="RINCON_BBB01400" Location="http://192.168.1.29:1400/xml/device_description.xml" ZoneName="Bureau &amp; atelier" SoftwareVersion="98.0-82170"/></ZoneGroup><ZoneGroup Coordinator="RINCON_DDD01400" ID="RINCON_DDD01400:1"><ZoneGroupMember UUID="RINCON_DDD01400" Location="http://192.168.1.30:1400/xml/device_description.xml" ZoneName="BOOST" IsZoneBridge="1"/></ZoneGroup></ZoneGroups><VanishedDevices></VanishedDevices></ZoneGroupState>"#;
    envelope("GetZoneGroupState", "ZoneGroupTopology", &format!("<ZoneGroupState>{}</ZoneGroupState>", escape(groups)))
}

fn envelope(action: &str, service: &str, inner: &str) -> String {
    format!(
        r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><u:{action}Response xmlns:u="urn:schemas-upnp-org:service:{service}:1">{inner}</u:{action}Response></s:Body></s:Envelope>"#
    )
}

fn fault(code: u32) -> Answer {
    let body = format!(
        r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns="urn:schemas-upnp-org:control-1-0"><errorCode>{code}</errorCode></UPnPError></detail></s:Fault></s:Body></s:Envelope>"#
    );
    Answer { status: 500, headers: vec![], body: body.into_bytes() }
}

fn ok(body: String) -> Answer {
    Answer { status: 200, headers: vec![], body: body.into_bytes() }
}

const RADIO: &str = "x-sonosapi-stream:s1234?sid=254&flags=8224&sn=0";

fn favorites() -> String {
    let radio_md = r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" xmlns:r="urn:schemas-rinconnetworks-com:metadata-1-0/" xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/"><item id="F10092020s1234" parentID="x" restricted="true"><dc:title>Radio Jazz</dc:title><upnp:class>object.item.audioItem.audioBroadcast</upnp:class><desc id="cdudn" nameSpace="urn:schemas-rinconnetworks-com:metadata-1-0/">SA_RINCON65031_</desc></item></DIDL-Lite>"#;
    let album_md = r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" xmlns:r="urn:schemas-rinconnetworks-com:metadata-1-0/" xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/"><item id="A:ALBUM/Calme" parentID="A:ALBUM" restricted="true"><dc:title>Calme</dc:title><upnp:class>object.container.album.musicAlbum</upnp:class></item></DIDL-Lite>"#;
    let didl = format!(
        r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" xmlns:r="urn:schemas-rinconnetworks-com:metadata-1-0/" xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/"><item id="FV:2/1" parentID="FV:2" restricted="false"><dc:title>Radio Jazz</dc:title><upnp:class>object.itemobject.item.sonos-favorite</upnp:class><upnp:albumArtURI>/getaa?s=1&amp;u=jazz</upnp:albumArtURI><res protocolInfo="x-sonosapi-stream:*:*:*">{}</res><r:type>instantPlay</r:type><r:resMD>{}</r:resMD></item><item id="FV:2/2" parentID="FV:2" restricted="false"><dc:title>Découvrez Sonos Radio</dc:title><upnp:class>object.itemobject.item.sonos-favorite</upnp:class><r:type>shortcut</r:type></item><item id="FV:2/3" parentID="FV:2" restricted="false"><dc:title>Calme</dc:title><upnp:class>object.itemobject.item.sonos-favorite</upnp:class><res protocolInfo="x-rincon-playlist:*:*:*">x-rincon-playlist:RINCON_AAA01400#A:ALBUM/Calme</res><r:resMD>{}</r:resMD></item></DIDL-Lite>"#,
        escape(RADIO),
        escape(radio_md),
        escape(album_md)
    );
    envelope("Browse", "ContentDirectory", &format!("<Result>{}</Result><NumberReturned>3</NumberReturned><TotalMatches>3</TotalMatches>", escape(&didl)))
}

thread_local! {
    /// What the speakers were asked: (address, SOAP action, body).
    static ASKED: RefCell<Vec<(String, String, String)>> = const { RefCell::new(vec![]) };
}

fn asked() -> Vec<(String, String, String)> {
    ASKED.with(|a| a.borrow().clone())
}

fn did(ip: &str, action: &str) -> Option<String> {
    asked().into_iter().find(|(at, a, _)| at == ip && a == action).map(|(_, _, b)| b)
}

/// A speaker at `ip`, its answers by SOAP action.
fn speaker(ip: &'static str, answer: impl Fn(&str, &str) -> Answer + Clone + 'static) {
    for path in [
        "/MediaRenderer/AVTransport/Control",
        "/MediaRenderer/RenderingControl/Control",
        "/ZoneGroupTopology/Control",
        "/MediaServer/ContentDirectory/Control",
        "/DeviceProperties/Control",
    ] {
        let answer = answer.clone();
        testing::respond("POST", &format!("{ip}:1400{path}"), move |headers, body| {
            let action = headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("SOAPACTION"))
                .map(|(_, v)| v.trim_matches('"').rsplit('#').next().unwrap_or_default().to_string())
                .unwrap_or_default();
            let body = String::from_utf8_lossy(body).into_owned();
            ASKED.with(|a| a.borrow_mut().push((ip.to_string(), action.clone(), body.clone())));
            answer(&action, &body)
        });
    }
}

/// The household above: the Salon plays a radio (and the Cuisine with it), the Bureau a paused
/// album track.
fn household() {
    testing::reset();
    ASKED.with(|a| a.borrow_mut().clear());
    let common = |action: &str, body: &str| -> Option<Answer> {
        match action {
            "Browse" if body.contains("<ObjectID>Q:0</ObjectID>") => {
                let didl = r#"<DIDL-Lite><item id="Q:0/1"><dc:title>So What</dc:title></item><item id="Q:0/2"><dc:title>Blue in Green</dc:title></item><item id="Q:0/3"><dc:title>Flamenco Sketches</dc:title></item></DIDL-Lite>"#;
                Some(ok(envelope("Browse", "ContentDirectory", &format!("<Result>{}</Result><NumberReturned>3</NumberReturned>", escape(didl)))))
            }
            "AddURIToQueue" => Some(ok(envelope("AddURIToQueue", "AVTransport", "<FirstTrackNumberEnqueued>4</FirstTrackNumberEnqueued><NumTracksAdded>1</NumTracksAdded>"))),
            "GetZoneGroupState" => Some(ok(topology())),
            "GetHouseholdID" => Some(ok(envelope("GetHouseholdID", "DeviceProperties", "<CurrentHouseholdID>Sonos_TEST</CurrentHouseholdID>"))),
            "Browse" => Some(ok(favorites())),
            "GetMute" => Some(ok(envelope("GetMute", "RenderingControl", "<CurrentMute>0</CurrentMute>"))),
            "GetBass" => Some(ok(envelope("GetBass", "RenderingControl", "<CurrentBass>-2</CurrentBass>"))),
            "GetTreble" => Some(ok(envelope("GetTreble", "RenderingControl", "<CurrentTreble>3</CurrentTreble>"))),
            "GetLoudness" => Some(ok(envelope("GetLoudness", "RenderingControl", "<CurrentLoudness>1</CurrentLoudness>"))),
            _ => None,
        }
    };
    speaker("192.168.1.27", move |action, body| {
        common(action, body).unwrap_or_else(|| match action {
            "GetTransportInfo" => ok(envelope("GetTransportInfo", "AVTransport", "<CurrentTransportState>PLAYING</CurrentTransportState>")),
            "GetPositionInfo" => {
                let meta = r#"<DIDL-Lite><item id="-1" parentID="-1"><upnp:class>object.item</upnp:class><r:streamContent>Miles Davis - So What</r:streamContent><dc:title>x-sonosapi-stream:s1234</dc:title></item></DIDL-Lite>"#;
                ok(envelope("GetPositionInfo", "AVTransport", &format!("<Track>1</Track><TrackMetaData>{}</TrackMetaData><TrackURI>{}</TrackURI>", escape(meta), escape(RADIO))))
            }
            "GetMediaInfo" => {
                let meta = r#"<DIDL-Lite><item id="-1"><dc:title>Radio Jazz</dc:title><upnp:class>object.item.audioItem.audioBroadcast</upnp:class></item></DIDL-Lite>"#;
                ok(envelope("GetMediaInfo", "AVTransport", &format!("<CurrentURI>{}</CurrentURI><CurrentURIMetaData>{}</CurrentURIMetaData>", escape(RADIO), escape(meta))))
            }
            "GetVolume" => ok(envelope("GetVolume", "RenderingControl", "<CurrentVolume>46</CurrentVolume>")),
            // A radio has no next track.
            "Next" => fault(711),
            _ => ok(envelope(action, "AVTransport", "")),
        })
    });
    speaker("192.168.1.28", move |action, body| match action {
        "GetVolume" => ok(envelope("GetVolume", "RenderingControl", "<CurrentVolume>20</CurrentVolume>")),
        "GetMute" => ok(envelope("GetMute", "RenderingControl", "<CurrentMute>1</CurrentMute>")),
        _ => common(action, body).unwrap_or_else(|| ok(envelope(action, "AVTransport", ""))),
    });
    speaker("192.168.1.29", move |action, body| {
        common(action, body).unwrap_or_else(|| match action {
            "GetTransportInfo" => ok(envelope("GetTransportInfo", "AVTransport", "<CurrentTransportState>PAUSED_PLAYBACK</CurrentTransportState>")),
            "GetPositionInfo" => {
                let meta = r#"<DIDL-Lite><item id="-1"><dc:title>Blue in Green</dc:title><dc:creator>Miles Davis</dc:creator><upnp:album>Kind of Blue</upnp:album><upnp:class>object.item.audioItem.musicTrack</upnp:class></item></DIDL-Lite>"#;
                ok(envelope("GetPositionInfo", "AVTransport", &format!("<Track>2</Track><TrackMetaData>{}</TrackMetaData><TrackURI>x-sonos-spotify:track</TrackURI><TrackDuration>0:05:37</TrackDuration><RelTime>0:01:42</RelTime>", escape(meta))))
            }
            "GetMediaInfo" => ok(envelope("GetMediaInfo", "AVTransport", "<CurrentURI>x-rincon-queue:RINCON_BBB01400#0</CurrentURI><CurrentURIMetaData></CurrentURIMetaData>")),
            "GetVolume" => ok(envelope("GetVolume", "RenderingControl", "<CurrentVolume>12</CurrentVolume>")),
            // The TV cannot be paused (here the Bureau stands for it).
            "Pause" => fault(701),
            _ => ok(envelope(action, "AVTransport", "")),
        })
    });
}

fn p(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn xml_is_read_and_written_back() {
    assert_eq!(unescape("a &amp;lt; b &lt;c&gt; &quot;d&apos; &#233;&#xE9; & e"), "a &lt; b <c> \"d' éé & e");
    assert_eq!(escape("<a href=\"x\">&'"), "&lt;a href=&quot;x&quot;&gt;&amp;&apos;");
    let xml = r#"<r><ZoneGroups><ZoneGroup Coordinator="A" ID="1"><ZoneGroupMember UUID="A"/></ZoneGroup></ZoneGroups><x:t>un &amp; deux</x:t><x:tt>non</x:tt></r>"#;
    let groups = elements(xml, "ZoneGroup");
    assert_eq!(groups.len(), 1, "neither ZoneGroups nor ZoneGroupMember are a ZoneGroup");
    assert_eq!((groups[0].attr("Coordinator").as_deref(), groups[0].attr("ID").as_deref()), (Some("A"), Some("1")));
    assert_eq!(elements(groups[0].inner, "ZoneGroupMember")[0].attr("UUID").as_deref(), Some("A"));
    assert_eq!(text(xml, "x:t").as_deref(), Some("un & deux"));
    assert_eq!(text(xml, "x:missing"), None);
}

#[test]
fn the_household_has_its_visible_speakers_only() {
    let answer = topology();
    let zones = zones_of(&text(&answer, "ZoneGroupState").unwrap());
    let names: Vec<&str> = zones.iter().map(|z| z.name.as_str()).collect();
    assert_eq!(names, ["Bureau & atelier", "Cuisine", "Salon"], "no surrounds, no bridge");
    let cuisine = &zones[1];
    assert_eq!((cuisine.base.as_str(), cuisine.coordinator.as_str()), ("http://192.168.1.28:1400", "RINCON_AAA01400"));
}

#[test]
fn what_plays_is_told_by_its_source() {
    assert_eq!(source_of("x-sonos-htastream:RINCON_AAA01400:spdif"), Some("tv"));
    assert_eq!(source_of("x-rincon-stream:RINCON_AAA01400"), Some("line_in"));
    assert_eq!(source_of(RADIO), Some("radio"));
    assert_eq!(source_of("x-rincon-queue:RINCON_AAA01400#0"), Some("music"));
    assert_eq!(source_of(""), None);
    // The TV: nothing more than its source.
    let tv = playback_of(
        "<CurrentTransportState>PLAYING</CurrentTransportState>",
        "<TrackMetaData>NOT_IMPLEMENTED</TrackMetaData><TrackURI>x-sonos-htastream:RINCON_AAA01400:spdif</TrackURI>",
        "<CurrentURI>x-sonos-htastream:RINCON_AAA01400:spdif</CurrentURI>",
    );
    assert_eq!(tv, Playback { playing: true, uri: "x-sonos-htastream:RINCON_AAA01400:spdif".into(), source: Some("tv"), ..Playback::default() });
    // A radio still connecting says nothing of what it plays.
    let meta = escape("<DIDL-Lite><item><r:streamContent>ZPSTR_CONNECTING</r:streamContent></item></DIDL-Lite>");
    let radio = playback_of(
        "<CurrentTransportState>TRANSITIONING</CurrentTransportState>",
        &format!("<TrackMetaData>{meta}</TrackMetaData>"),
        &format!("<CurrentURI>{}</CurrentURI>", escape(RADIO)),
    );
    assert_eq!((radio.playing, radio.title, radio.source), (true, None, Some("radio")));
    // A song Breezone serves: its address, for the lights that follow it.
    let song = playback_of(
        "<CurrentTransportState>PLAYING</CurrentTransportState>",
        "<TrackURI>http://192.168.1.10:8427/media/abc/f00.mp3</TrackURI>",
        "<CurrentURI>x-rincon-queue:RINCON_AAA01400#0</CurrentURI>",
    );
    assert_eq!(song.track_url.as_deref(), Some("http://192.168.1.10:8427/media/abc/f00.mp3"));
    assert_eq!(tv.track_url, None);
}

#[test]
fn favourites_without_the_shortcuts() {
    let answer = favorites();
    let list = favorites_of(&text(&answer, "Result").unwrap());
    assert_eq!(list.iter().map(|f| (f.title.as_str(), f.container)).collect::<Vec<_>>(), [("Radio Jazz", false), ("Calme", true)]);
    assert_eq!(list[0].uri, RADIO, "the URI unescaped");
    assert!(list[0].meta.starts_with("<DIDL-Lite") && list[0].meta.contains("SA_RINCON65031_"));
    assert_eq!((list[0].art.as_deref(), list[0].service), (Some("/getaa?s=1&u=jazz"), Some("tunein")));
    assert_eq!((list[1].art.as_deref(), list[1].service), (None, Some("library")));
}

#[test]
fn where_a_favourite_comes_from() {
    let spotify = "x-rincon-cpcontainer:1006206cspotify%3aplaylist%3a37i9?sid=9&flags=8300&sn=3";
    assert_eq!(service_of(spotify, ""), Some("spotify"));
    assert_eq!(service_of("x-sonos-http:track%3a1.mp3?sid=2&flags=8224&sn=5", ""), Some("deezer"));
    // Only the metadata names it: SA_RINCON519_ is Deezer (2 × 256 + 7).
    assert_eq!(service_of("x-rincon-cpcontainer:10fe2064playlist", "<desc>SA_RINCON519_X</desc>"), Some("deezer"));
    assert_eq!(service_of("x-rincon-mp3radio://radio.example/live", ""), Some("radio"));
    assert_eq!(service_of("x-sonos-http:abc?sid=99999", ""), None);
}

#[test]
fn a_household_reads_and_checks() {
    household();
    let sonos: Sonos = testing::open(json!({"host": "192.168.1.28", "device_id": "Sonos_TEST"}), None);
    let d = sonos.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.devices.len()), ("Sonos (3 enceintes)", Some("Sonos_TEST"), 3));
    assert_eq!(d.devices.iter().map(|x| x.reference.as_str()).collect::<Vec<_>>(), ["RINCON_BBB01400", "RINCON_CCC01400", "RINCON_AAA01400"]);
    let state = testing::check(&sonos, MANIFEST);
    let salon = &state["RINCON_AAA01400"];
    assert_eq!(salon["playing"], true);
    assert_eq!((salon["title"].as_str(), salon["artist"].as_str(), salon["station"].as_str()), (Some("So What"), Some("Miles Davis"), Some("Radio Jazz")));
    assert_eq!((salon["source"].as_str(), salon["favorite"].as_str()), (Some("radio"), Some("Radio Jazz")));
    assert_eq!((salon["volume"].clone(), salon["muted"].clone(), salon["group"].clone(), salon["grouped"].clone()), (json!(46), json!(false), json!("Cuisine"), json!(true)));
    assert_eq!(salon["speakers"], json!(["Bureau & atelier"]), "the speakers it can join");
    assert_eq!(salon["favorites"], json!(["Radio Jazz", "Calme"]));
    // Beside each, its cover (on the speaker, made whole) and where it comes from.
    let art = salon["favorite_arts"][0].as_str().unwrap_or_default();
    assert!(art.starts_with("http://192.168.1.") && art.ends_with(":1400/getaa?s=1&u=jazz"), "{art}");
    assert_eq!(salon["favorite_arts"][1], "");
    assert_eq!(salon["favorite_services"], json!(["tunein", "library"]));
    // The Cuisine plays what its coordinator plays, at its own volume.
    let cuisine = &state["RINCON_CCC01400"];
    assert_eq!(
        (cuisine["title"].as_str(), cuisine["volume"].clone(), cuisine["muted"].clone(), cuisine["group"].as_str()),
        (Some("So What"), json!(20), json!(true), Some("Salon"))
    );
    let bureau = &state["RINCON_BBB01400"];
    assert_eq!(
        (bureau["playing"].clone(), bureau["title"].as_str(), bureau["album"].as_str(), bureau["source"].as_str()),
        (json!(false), Some("Blue in Green"), Some("Kind of Blue"), Some("music"))
    );
    assert_eq!((bureau["grouped"].clone(), bureau.get("group")), (json!(false), None));
    // The transport is asked of the coordinators only.
    assert!(did("192.168.1.28", "GetTransportInfo").is_none());
    // Their rooms, as the Sonos app names them.
    assert_eq!(sonos.rooms().unwrap().iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Bureau & atelier", "Cuisine", "Salon"]);
    // Another household at the address is told.
    let other: Sonos = testing::open(json!({"host": "192.168.1.28", "device_id": "Sonos_OTHER"}), None);
    assert!(other.describe().is_err());
}

#[test]
fn a_speaker_of_the_household_answers_for_the_others() {
    household();
    // The configured speaker is off: the others are tried, once the topology was read.
    let sonos: Sonos = testing::open(json!({"host": "192.168.1.28"}), None);
    sonos.describe().unwrap();
    sonos.bases.borrow_mut()[0] = "http://192.168.1.99:1400".into();
    assert_eq!(sonos.read().unwrap().len(), 3);
}

#[test]
fn commands_go_to_the_coordinator_the_volume_to_the_speaker() {
    household();
    let sonos: Sonos = testing::open(json!({"host": "192.168.1.27"}), None);
    // The Cuisine plays with the Salon: pausing it pauses the Salon's group.
    sonos.act("RINCON_CCC01400", "media.player", "set", &p(json!({"playing": false, "volume": 30, "muted": false}))).unwrap();
    assert!(did("192.168.1.27", "Pause").is_some());
    assert!(did("192.168.1.28", "SetVolume").unwrap().contains("<DesiredVolume>30</DesiredVolume>"));
    assert!(did("192.168.1.28", "SetMute").unwrap().contains("<DesiredMute>0</DesiredMute>"));
    // What cannot be paused is stopped.
    sonos.act("RINCON_BBB01400", "media.player", "set", &p(json!({"playing": false}))).unwrap();
    assert!(did("192.168.1.29", "Stop").is_some());
    // A radio has no next track: said so.
    assert!(matches!(sonos.act("RINCON_AAA01400", "media.player", "next", &Map::new()), Err(Error::Unsupported(_))));
    sonos.act("RINCON_BBB01400", "media.player", "previous", &Map::new()).unwrap();
    assert!(did("192.168.1.29", "Previous").is_some());
    assert!(sonos.act("RINCON_AAA01400", "media.player", "set", &Map::new()).is_err());
    assert!(sonos.act("RINCON_ZZZ01400", "media.player", "next", &Map::new()).is_err());
}

#[test]
fn a_favourite_plays_a_radio_or_fills_the_queue() {
    household();
    let sonos: Sonos = testing::open(json!({"host": "192.168.1.27"}), None);
    sonos.act("RINCON_BBB01400", "media.player", "play_favorite", &p(json!({"favorite": "Radio Jazz"}))).unwrap();
    let set = did("192.168.1.29", "SetAVTransportURI").unwrap();
    assert!(set.contains(&format!("<CurrentURI>{}</CurrentURI>", escape(RADIO))), "{set}");
    assert!(set.contains("&lt;DIDL-Lite") && set.contains("SA_RINCON65031_"), "its metadata, escaped: {set}");
    assert!(did("192.168.1.29", "Play").is_some());

    household();
    // An album, from the Cuisine: on the queue of its coordinator, the Salon.
    sonos.act("RINCON_CCC01400", "media.player", "play_favorite", &p(json!({"favorite": "Calme"}))).unwrap();
    let order: Vec<String> = asked().into_iter().filter(|(ip, a, _)| ip == "192.168.1.27" && !a.starts_with("Get") && a != "Browse").map(|(_, a, _)| a).collect();
    assert_eq!(order, ["RemoveAllTracksFromQueue", "AddURIToQueue", "SetAVTransportURI", "Play"]);
    assert!(did("192.168.1.27", "AddURIToQueue").unwrap().contains("<EnqueuedURI>x-rincon-playlist:RINCON_AAA01400#A:ALBUM/Calme</EnqueuedURI>"));
    assert!(did("192.168.1.27", "SetAVTransportURI").unwrap().contains("<CurrentURI>x-rincon-queue:RINCON_AAA01400#0</CurrentURI>"));
    assert!(sonos.act("RINCON_CCC01400", "media.player", "play_favorite", &p(json!({"favorite": "Inconnu"}))).is_err());
}

#[test]
fn speakers_join_and_leave_a_group() {
    household();
    let sonos: Sonos = testing::open(json!({"host": "192.168.1.27"}), None);
    // The Bureau joins the Cuisine: the group of the Salon, its coordinator.
    sonos.act("RINCON_BBB01400", "media.player", "join", &p(json!({"speaker": "Cuisine"}))).unwrap();
    assert!(did("192.168.1.29", "SetAVTransportURI").unwrap().contains("<CurrentURI>x-rincon:RINCON_AAA01400</CurrentURI>"));
    sonos.act("RINCON_CCC01400", "media.player", "leave", &Map::new()).unwrap();
    assert!(did("192.168.1.28", "BecomeCoordinatorOfStandaloneGroup").is_some());
    assert!(sonos.act("RINCON_BBB01400", "media.player", "join", &p(json!({"speaker": "Bureau & atelier"}))).is_err(), "not with itself");
}

#[test]
fn the_scan_finds_a_household_once() {
    household();
    let description = "<root><device><UDN>uuid:RINCON_AAA01400</UDN><modelName>Sonos Beam</modelName><roomName>Salon</roomName><softwareVersion>98.0-82170</softwareVersion><MACAddress>00:11:22:33:44:55</MACAddress></device></root>";
    testing::answer("GET", "192.168.1.27:1400/xml/device_description.xml", 200, description);
    testing::answer("GET", "192.168.1.50:1400/xml/device_description.xml", 200, "<root><UDN>uuid:other</UDN></root>");
    let announced = json!({"service": "_sonos._tcp", "name": "RINCON_AAA01400@Salon", "port": 1443, "txt": {"hhid": "Sonos_TEST", "uuid": "RINCON_AAA01400"}});
    let f = Sonos::identify("192.168.1.27", Some(&announced)).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref(), f.port, f.mac.as_deref()), ("Sonos Beam", Some("Sonos_TEST"), Some(1400), Some("00:11:22:33:44:55")));
    assert!(f.note.unwrap().contains("« Salon »"));
    // Without an announce, it asks the speaker its household.
    assert_eq!(Sonos::identify("192.168.1.27", None).unwrap().device_id.as_deref(), Some("Sonos_TEST"));
    assert!(Sonos::identify("192.168.1.50", None).is_none(), "not a Sonos");
    assert_eq!(Sonos::probe("192.168.1.27").as_deref(), Some("Salon"));
}

#[test]
fn addresses_as_typed() {
    assert_eq!(host_of("192.168.1.27").as_deref(), Some("192.168.1.27"));
    assert_eq!(host_of(" http://192.168.1.27:1400/ ").as_deref(), Some("192.168.1.27"));
    assert_eq!(host_of("sonos-salon.local").as_deref(), Some("sonos-salon.local"));
    assert_eq!(host_of("a b"), None);
    assert!(Sonos::open(json!({"host": ""}), None).is_err());
}

#[test]
fn a_track_has_its_position_and_the_speakers_their_sound() {
    assert_eq!((seconds("0:01:42"), seconds("1:00:00"), seconds("NOT_IMPLEMENTED"), seconds("42")), (Some(102), Some(3600), None, None));
    assert_eq!((hms(102), hms(3725), hms(-3)), ("0:01:42".to_string(), "1:02:05".to_string(), "0:00:00".to_string()));
    household();
    testing::answer("GET", "192.168.1.29:1400/xml/device_description.xml", 200, "<root><device><modelName>Sonos One</modelName></device></root>");
    let sonos: Sonos = testing::open(json!({"host": "192.168.1.27"}), None);
    let state = testing::check(&sonos, MANIFEST);
    let bureau = &state["RINCON_BBB01400"];
    assert_eq!((bureau["track_position"].clone(), bureau["track_duration"].clone()), (json!(102), json!(337)));
    assert_eq!((bureau["bass"].clone(), bureau["treble"].clone(), bureau["loudness"].clone()), (json!(-2), json!(3), json!(true)));
    assert_eq!(bureau["model"], "Sonos One");
    assert!(state["RINCON_AAA01400"].get("track_position").is_none(), "a radio has no position");
    // Its model is read once.
    let before = testing::requests().iter().filter(|r| r.contains("192.168.1.29:1400/xml")).count();
    sonos.read().unwrap();
    assert_eq!(testing::requests().iter().filter(|r| r.contains("192.168.1.29:1400/xml")).count(), before);
    // Going to a position asks the group; the sound, the speaker itself.
    sonos.act("RINCON_CCC01400", "media.player", "seek", &p(json!({"position": 75}))).unwrap();
    assert!(did("192.168.1.27", "Seek").unwrap().contains("<Unit>REL_TIME</Unit><Target>0:01:15</Target>"));
    sonos.act("RINCON_CCC01400", "media.player", "tone", &p(json!({"bass": 12, "treble": -1, "loudness": false}))).unwrap();
    assert!(did("192.168.1.28", "SetBass").unwrap().contains("<DesiredBass>10</DesiredBass>"));
    assert!(did("192.168.1.28", "SetTreble").unwrap().contains("<DesiredTreble>-1</DesiredTreble>"));
    assert!(did("192.168.1.28", "SetLoudness").unwrap().contains("<DesiredLoudness>0</DesiredLoudness>"));
    assert!(sonos.act("RINCON_CCC01400", "media.player", "tone", &Map::new()).is_err());
}

#[test]
fn files_go_through_the_queue() {
    household();
    let sonos: Sonos = testing::open(json!({"host": "192.168.1.27"}), None);
    // The Bureau plays its queue: its titles and its track.
    let state = testing::check(&sonos, MANIFEST);
    let bureau = &state["RINCON_BBB01400"];
    assert_eq!(bureau["queue"], json!(["So What", "Blue in Green", "Flamenco Sketches"]));
    assert_eq!(bureau["track"], json!(2));
    assert!(state["RINCON_AAA01400"].get("queue").is_none(), "a radio has no queue");
    // A file dropped: the queue is it alone, and it plays.
    let url = "http://192.168.1.10:8427/media/abc/f00.mp3";
    sonos.act("RINCON_CCC01400", "media.player", "play_url", &p(json!({"url": url, "title": "Minor Swing & co"}))).unwrap();
    let order: Vec<String> = asked().into_iter().filter(|(ip, a, _)| ip == "192.168.1.27" && !a.starts_with("Get") && a != "Browse").map(|(_, a, _)| a).collect();
    assert_eq!(order, ["RemoveAllTracksFromQueue", "AddURIToQueue", "SetAVTransportURI", "Seek", "Play"]);
    let add = did("192.168.1.27", "AddURIToQueue").unwrap();
    assert!(add.contains(&format!("<EnqueuedURI>{url}</EnqueuedURI>")), "{add}");
    assert!(add.contains("Minor Swing &amp;amp; co") && add.contains("audio/mpeg"), "its title, escaped twice: {add}");
    assert!(did("192.168.1.27", "Seek").unwrap().contains("<Unit>TRACK_NR</Unit><Target>4</Target>"));
    // Added to the queue of the Bureau, which is paused: it plays from the file added.
    household();
    sonos.act("RINCON_BBB01400", "media.player", "queue_url", &p(json!({"url": url}))).unwrap();
    assert!(did("192.168.1.29", "AddURIToQueue").unwrap().contains("<dc:title>f00.mp3</dc:title>".replace('<', "&lt;").replace('>', "&gt;").as_str()), "named after its file");
    assert!(did("192.168.1.29", "Seek").unwrap().contains("<Target>4</Target>"));
    household();
    sonos.act("RINCON_BBB01400", "media.player", "play_track", &p(json!({"track": 3}))).unwrap();
    assert!(did("192.168.1.29", "Seek").unwrap().contains("<Target>3</Target>"));
    for bad in [json!({"url": "file:///etc/passwd"}), json!({"url": "https://x/y.mp3"}), json!({"url": "/api/devices"}), json!({})] {
        assert!(sonos.act("RINCON_BBB01400", "media.player", "play_url", &p(bad.clone())).is_err(), "{bad}");
    }
}

#[test]
fn a_song_of_breezone_comes_as_its_path() {
    household();
    let sonos: Sonos = testing::open(json!({"host": "192.168.1.27"}), None);
    let path = "/media/folder/abc/ambiance/Jazz/01%20-%20So%20What.mp3";
    // While Breezone does not know its address on the local network, the speakers could not fetch it.
    let refused = sonos.act("RINCON_BBB01400", "media.player", "play_url", &p(json!({"url": path}))).unwrap_err();
    assert!(refused.to_string().contains("local network"), "{refused}");
    testing::set_lan_base("http://192.168.1.10:8427");
    sonos.act("RINCON_BBB01400", "media.player", "play_url", &p(json!({"url": path}))).unwrap();
    let add = did("192.168.1.29", "AddURIToQueue").unwrap();
    assert!(add.contains(&format!("<EnqueuedURI>http://192.168.1.10:8427{path}</EnqueuedURI>")), "{add}");
    assert!(add.contains("01%20-%20So%20What.mp3"), "named after its file: {add}");
}

#[test]
fn the_queue_is_edited_title_by_title() {
    household();
    let sonos: Sonos = testing::open(json!({"host": "192.168.1.27"}), None);
    let url = "http://192.168.1.10:8427/media/abc/f00.mp3";
    // Inserted second: the Bureau is paused, so it plays from there.
    sonos.act("RINCON_BBB01400", "media.player", "insert_url", &p(json!({"url": url, "position": 2}))).unwrap();
    assert!(did("192.168.1.29", "AddURIToQueue").unwrap().contains("<DesiredFirstTrackNumberEnqueued>2</DesiredFirstTrackNumberEnqueued>"));
    assert!(sonos.act("RINCON_BBB01400", "media.player", "insert_url", &p(json!({"url": url}))).is_err(), "a place is needed");
    household();
    sonos.act("RINCON_BBB01400", "media.player", "remove_track", &p(json!({"track": 3}))).unwrap();
    assert!(did("192.168.1.29", "RemoveTrackFromQueue").unwrap().contains("<ObjectID>Q:0/3</ObjectID>"));
    // Down: Sonos counts the place before the move; up: the place itself.
    household();
    sonos.act("RINCON_BBB01400", "media.player", "move_track", &p(json!({"track": 1, "to": 3}))).unwrap();
    let r = did("192.168.1.29", "ReorderTracksInQueue").unwrap();
    assert!(r.contains("<StartingIndex>1</StartingIndex>") && r.contains("<InsertBefore>4</InsertBefore>"), "{r}");
    household();
    sonos.act("RINCON_BBB01400", "media.player", "move_track", &p(json!({"track": 3, "to": 1}))).unwrap();
    assert!(did("192.168.1.29", "ReorderTracksInQueue").unwrap().contains("<InsertBefore>1</InsertBefore>"));
    household();
    sonos.act("RINCON_BBB01400", "media.player", "move_track", &p(json!({"track": 2, "to": 2}))).unwrap();
    assert!(did("192.168.1.29", "ReorderTracksInQueue").is_none(), "nothing to move");
    sonos.act("RINCON_BBB01400", "media.player", "clear_queue", &p(json!({}))).unwrap();
    assert!(did("192.168.1.29", "RemoveAllTracksFromQueue").is_some());
}
