//! Sonos speakers, through their local UPnP API (SOAP on port 1400, no account): the speakers of a
//! household (`media.player@1`), what they play, their volume, the favourites of the Sonos app and
//! the groups they play in.
//!
//! One source is the whole household, reached through any of its speakers: the topology
//! (`ZoneGroupTopology`) lists the others. A speaker is a zone of the Sonos app; the surrounds and
//! the sub of a home cinema, and the second speaker of a stereo pair, are invisible members of it
//! and are not devices. What plays (play, pause, next, a favourite) is asked of the coordinator of
//! the speaker's group; the volume of each speaker of its own.
//!
//! The speakers would tell their changes by UPnP events (GENA), but those are sent to an HTTP
//! server of the listener, which a module does not have: Breezone reads them every few seconds.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, HardwareRoom, Map, Result, State, Value};
use std::cell::RefCell;

// ---------------------------------------------------------------------------------------
// XML, just what the answers of a speaker need
// ---------------------------------------------------------------------------------------

/// The text of XML with its entities replaced.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let c = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity.strip_prefix("#x").and_then(|h| u32::from_str_radix(h, 16).ok()).or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok())).and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text made safe for XML.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// An element: its attributes as written, and what is between its tags (empty when it closes itself).
#[derive(Debug, Clone, Copy)]
pub struct Element<'a> {
    attrs: &'a str,
    pub inner: &'a str,
}

impl Element<'_> {
    /// The value of an attribute, unescaped.
    pub fn attr(&self, name: &str) -> Option<String> {
        let mut rest = self.attrs;
        while let Some(i) = rest.find(name) {
            let before = rest[..i].chars().last();
            let after = &rest[i + name.len()..];
            if before.is_some_and(char::is_whitespace) {
                if let Some(v) = after.strip_prefix("=\"") {
                    return v.find('"').map(|e| unescape(&v[..e]));
                }
            }
            rest = after;
        }
        None
    }
}

/// The elements `name` of a piece of XML, in order (they do not nest in one another).
pub fn elements<'a>(xml: &'a str, name: &str) -> Vec<Element<'a>> {
    let mut out = vec![];
    let open = format!("<{name}");
    let close = format!("</{name}>");
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        if !after.starts_with([' ', '>', '/', '\t', '\r', '\n']) {
            rest = after;
            continue;
        }
        let Some(end) = after.find('>') else { break };
        let head = &after[..end];
        if let Some(attrs) = head.strip_suffix('/') {
            out.push(Element { attrs, inner: "" });
            rest = &after[end + 1..];
            continue;
        }
        let body = &after[end + 1..];
        let Some(stop) = body.find(&close) else { break };
        out.push(Element { attrs: head, inner: &body[..stop] });
        rest = &body[stop + close.len()..];
    }
    out
}

/// The text of the first element `name`, unescaped; `None` when missing or empty.
pub fn text(xml: &str, name: &str) -> Option<String> {
    elements(xml, name).first().map(|e| unescape(e.inner.trim())).filter(|s| !s.is_empty())
}

// ---------------------------------------------------------------------------------------
// The household: its speakers and their groups
// ---------------------------------------------------------------------------------------

/// A speaker of the household (a zone of the Sonos app).
#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    /// "RINCON_347E5C976B3C01400": the reference of its device.
    pub uid: String,
    pub name: String,
    /// "http://192.168.1.27:1400".
    pub base: String,
    /// The uid of the coordinator of its group (itself when it plays alone or leads).
    pub coordinator: String,
    pub firmware: Option<String>,
}

/// "http://192.168.1.27:1400/xml/device_description.xml" → "http://192.168.1.27:1400".
fn base_of(location: &str) -> Option<String> {
    let rest = location.strip_prefix("http://")?;
    let host_ = rest.split('/').next().filter(|h| !h.is_empty())?;
    Some(format!("http://{host_}"))
}

/// The speakers of `GetZoneGroupState` (its `ZoneGroupState`, unescaped once): the visible
/// members of each group, without the surrounds, the subs, the second speaker of a stereo pair
/// (invisible) or a bridge.
pub fn zones_of(state: &str) -> Vec<Zone> {
    let mut out = vec![];
    for group in elements(state, "ZoneGroup") {
        let Some(coordinator) = group.attr("Coordinator") else { continue };
        for m in elements(group.inner, "ZoneGroupMember") {
            if m.attr("Invisible").as_deref() == Some("1") || m.attr("IsZoneBridge").as_deref() == Some("1") {
                continue;
            }
            let (Some(uid), Some(base)) = (m.attr("UUID"), m.attr("Location").as_deref().and_then(base_of)) else { continue };
            out.push(Zone { name: m.attr("ZoneName").unwrap_or_else(|| uid.clone()), uid, base, coordinator: coordinator.clone(), firmware: m.attr("SoftwareVersion") });
        }
    }
    out.sort_by(|a, b| (&a.name, &a.uid).cmp(&(&b.name, &b.uid)));
    out
}

// ---------------------------------------------------------------------------------------
// What plays
// ---------------------------------------------------------------------------------------

/// The kind of what a URI plays, as `media.player@1` names it.
pub fn source_of(uri: &str) -> Option<&'static str> {
    let scheme = uri.split(':').next().unwrap_or_default();
    match scheme {
        "" => None,
        "x-sonos-htastream" => Some("tv"),
        "x-rincon-stream" => Some("line_in"),
        "x-sonosapi-stream" | "x-sonosapi-radio" | "x-rincon-mp3radio" | "aac" | "x-sonosapi-hls" => Some("radio"),
        _ => Some("music"),
    }
}

/// What a group plays: from `GetTransportInfo`, `GetPositionInfo` and `GetMediaInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Playback {
    pub playing: bool,
    /// The URI of what was chosen (a radio, the queue, the TV).
    pub uri: String,
    pub source: Option<&'static str>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub station: Option<String>,
    /// Where it is in the track, and how long the track is (seconds): music only.
    pub position: Option<i64>,
    pub duration: Option<i64>,
    /// The titles of the queue, while the group plays it, and the number of the track playing (from 1).
    pub queue: Option<Vec<String>>,
    pub track: Option<i64>,
    /// The address of the track playing, when it is a file served over HTTP (a song Breezone serves).
    pub track_url: Option<String>,
}

/// The titles of the queue (`Browse Q:0`, its `Result` unescaped once).
pub fn queue_of(result: &str) -> Vec<String> {
    elements(result, "item").into_iter().map(|i| text(i.inner, "dc:title").unwrap_or_default()).collect()
}

/// The metadata Sonos keeps with a file it is given by its address.
pub fn file_meta(url: &str, title: &str) -> String {
    let ext = url.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    let mime = match ext.as_str() {
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        _ => "audio/mpeg",
    };
    format!(
        r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/" xmlns:r="urn:schemas-rinconnetworks-com:metadata-1-0/" xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/"><item id="-1" parentID="-1" restricted="true"><dc:title>{}</dc:title><upnp:class>object.item.audioItem.musicTrack</upnp:class><res protocolInfo="http-get:*:{mime}:*">{}</res></item></DIDL-Lite>"#,
        escape(title),
        escape(url)
    )
}

/// "0:01:42" → 102 seconds.
pub fn seconds(hms: &str) -> Option<i64> {
    let mut total = 0i64;
    let mut parts = 0;
    for p in hms.trim().split(':') {
        total = total * 60 + p.parse::<i64>().ok()?;
        parts += 1;
    }
    (parts >= 2).then_some(total)
}

/// The address and the title of a file to play (`play_url`, `queue_url`). The speakers fetch it
/// themselves, over HTTP on the local network: a song Breezone serves comes as its path on the
/// server (`/media/…`), made the address Breezone answers at on the local network; an address
/// `http://…` is taken as it is.
fn file_of(params: &State) -> Result<(String, String)> {
    let given = params
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| (u.starts_with("http://") || u.starts_with("/media/")) && !u.contains(char::is_whitespace))
        .ok_or_else(|| Error::Invalid("`url`: /media/… or http://…".into()))?;
    let url = if given.starts_with('/') {
        host::lan_url(given).map_err(|e| Error::Invalid(format!("the speakers fetch the files from Breezone on the local network: {e}")))?
    } else {
        given.to_string()
    };
    let title = params
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| given.rsplit('/').next().unwrap_or(given).to_string());
    Ok((url, title))
}

/// 102 seconds → "0:01:42", as `Seek` takes it.
pub fn hms(seconds: i64) -> String {
    let s = seconds.max(0);
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The DIDL-Lite of a metadata field (escaped in the answer), or nothing.
fn didl(answer: &str, field: &str) -> Option<String> {
    text(answer, field).filter(|m| m != "NOT_IMPLEMENTED")
}

/// What a radio says it plays, unless it is one of Sonos's own words ("ZPSTR_CONNECTING").
fn on_air(meta: &str) -> Option<String> {
    text(meta, "r:streamContent").filter(|s| !s.starts_with("ZPSTR_"))
}

pub fn playback_of(transport: &str, position: &str, media: &str) -> Playback {
    let state = text(transport, "CurrentTransportState").unwrap_or_default();
    let track = didl(position, "TrackMetaData").unwrap_or_default();
    let chosen = didl(media, "CurrentURIMetaData").unwrap_or_default();
    let uri = text(media, "CurrentURI").or_else(|| text(position, "TrackURI")).unwrap_or_default();
    let source = source_of(&uri);
    let mut p = Playback { playing: matches!(state.as_str(), "PLAYING" | "TRANSITIONING"), uri, source, ..Playback::default() };
    p.track_url = text(position, "TrackURI").filter(|u| u.starts_with("http://") || u.starts_with("https://"));
    match source {
        Some("radio") => {
            p.station = text(&chosen, "dc:title").or_else(|| text(&track, "dc:title"));
            if let Some(now) = on_air(&track) {
                // "Artist - Title", as most radios say it.
                match now.split_once(" - ") {
                    Some((artist, title)) if !artist.trim().is_empty() && !title.trim().is_empty() => {
                        p.artist = Some(artist.trim().to_string());
                        p.title = Some(title.trim().to_string());
                    }
                    _ => p.title = Some(now),
                }
            }
        }
        Some("music") => {
            p.title = text(&track, "dc:title");
            p.artist = text(&track, "dc:creator");
            p.album = text(&track, "upnp:album");
            p.duration = text(position, "TrackDuration").and_then(|d| seconds(&d)).filter(|d| *d > 0);
            p.position = p.duration.and(text(position, "RelTime").and_then(|t| seconds(&t)));
        }
        _ => {}
    }
    p
}

// ---------------------------------------------------------------------------------------
// Favourites of the Sonos app
// ---------------------------------------------------------------------------------------

/// A favourite that can be played (its URI and the metadata the app keeps with it).
#[derive(Debug, Clone, PartialEq)]
pub struct Favorite {
    pub title: String,
    pub uri: String,
    pub meta: String,
    /// An album or a playlist: it goes through the queue.
    pub container: bool,
    /// Its cover as the app keeps it: an address, or a path of the speaker (`/getaa?…`).
    pub art: Option<String>,
    /// Where it comes from: `spotify`, `deezer`, `tunein`, `library`, `radio`… (`None`: unknown).
    pub service: Option<&'static str>,
}

/// The music services of Sonos by their number (`sid=` of a URI; `SA_RINCON<sid × 256 + 7>_` in
/// the metadata of a favourite).
const SERVICES: [(u32, &str); 8] =
    [(2, "deezer"), (9, "spotify"), (160, "soundcloud"), (201, "amazon_music"), (204, "apple_music"), (254, "tunein"), (284, "youtube_music"), (303, "sonos_radio")];

/// Where a favourite comes from, by the service named in its URI or its metadata, else by the kind
/// of its URI (the library of the household, a radio).
pub fn service_of(uri: &str, meta: &str) -> Option<&'static str> {
    let number = |after: &str, from: &str| -> Option<u32> {
        let i = from.find(after)? + after.len();
        from[i..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
    };
    let sid = number("sid=", uri).or_else(|| number("SA_RINCON", meta).map(|t| t / 256));
    if let Some(name) = sid.and_then(|sid| SERVICES.iter().find(|(n, _)| *n == sid)).map(|(_, name)| *name) {
        return Some(name);
    }
    let scheme = uri.split(':').next().unwrap_or_default();
    match scheme {
        "x-rincon-playlist" | "x-file-cifs" | "x-rincon-cpcontainer" if sid.is_none() => Some("library"),
        "x-rincon-mp3radio" | "x-sonosapi-stream" | "x-sonosapi-radio" | "aac" | "hls-radio" => Some("radio"),
        _ => None,
    }
}

/// The favourites of `Browse FV:2` (its `Result`, unescaped once), without the shortcuts of the
/// app that have nothing to play.
pub fn favorites_of(result: &str) -> Vec<Favorite> {
    elements(result, "item")
        .into_iter()
        .filter_map(|item| {
            let title = text(item.inner, "dc:title")?;
            let uri = text(item.inner, "res")?;
            let meta = text(item.inner, "r:resMD").unwrap_or_default();
            let container = text(&meta, "upnp:class").is_some_and(|c| c.starts_with("object.container"));
            let art = text(item.inner, "upnp:albumArtURI").or_else(|| text(&meta, "upnp:albumArtURI"));
            let service = service_of(&uri, &meta);
            Some(Favorite { title, uri, meta, container, art, service })
        })
        .collect()
}

// ---------------------------------------------------------------------------------------
// SOAP
// ---------------------------------------------------------------------------------------

const AV_TRANSPORT: (&str, &str) = ("/MediaRenderer/AVTransport/Control", "AVTransport");
const RENDERING: (&str, &str) = ("/MediaRenderer/RenderingControl/Control", "RenderingControl");
const TOPOLOGY: (&str, &str) = ("/ZoneGroupTopology/Control", "ZoneGroupTopology");
const CONTENT: (&str, &str) = ("/MediaServer/ContentDirectory/Control", "ContentDirectory");
const PROPERTIES: (&str, &str) = ("/DeviceProperties/Control", "DeviceProperties");

const INSTANCE: &str = "<InstanceID>0</InstanceID>";
const MASTER: &str = "<InstanceID>0</InstanceID><Channel>Master</Channel>";

/// What a UPnP error code of a speaker means.
fn upnp_error(code: &str) -> Error {
    match code {
        // Transition not available, no content, illegal seek…: not with what it plays now.
        "701" | "711" | "712" | "714" | "718" => Error::Unsupported("not possible with what the speaker plays now".into()),
        "402" => Error::Invalid("the speaker refused the parameters".into()),
        c => Error::Invalid(format!("UPnP error {c}")),
    }
}

/// Calls an action of a service of the speaker at `base`: the body of its answer.
pub fn soap(base: &str, service: (&str, &str), action: &str, args: &str) -> Result<String> {
    let (path, name) = service;
    let body = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:{action} xmlns:u="urn:schemas-upnp-org:service:{name}:1">{args}</u:{action}></s:Body></s:Envelope>"#
    );
    let soap_action = format!("\"urn:schemas-upnp-org:service:{name}:1#{action}\"");
    let a = host::request("POST", &format!("{base}{path}"), &[("Content-Type", "text/xml; charset=\"utf-8\""), ("SOAPACTION", &soap_action)], Some(body.as_bytes()), 5000)?;
    let text_ = String::from_utf8_lossy(&a.body).into_owned();
    match a.status {
        200..=299 => Ok(text_),
        _ => match text(&text_, "errorCode") {
            Some(code) => Err(upnp_error(&code)),
            None => Err(Error::Invalid(format!("{name}.{action}: HTTP {}", a.status))),
        },
    }
}

/// The address of a speaker as typed, without a port (always 1400).
fn host_of(typed: &str) -> Option<String> {
    let t = typed.trim().trim_start_matches("http://").trim_end_matches('/');
    let h = match t.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !h.contains(':') => h,
        _ => t,
    };
    let valid = !h.is_empty() && h.len() <= 253 && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'));
    valid.then(|| h.to_string())
}

/// How long the favourites are kept before they are read again.
const FAVORITES_FOR_S: i64 = 300;

pub struct Sonos {
    /// The speaker of the configuration, then those the topology gave: tried in turn.
    bases: RefCell<Vec<String>>,
    household: Option<String>,
    favorites: RefCell<Option<(i64, Vec<Favorite>)>>,
    /// The model of each speaker ("Sonos Beam"), read once.
    models: RefCell<std::collections::HashMap<String, String>>,
}

impl Sonos {
    /// The speakers of the household, asked of the first that answers.
    fn zones(&self) -> Result<Vec<Zone>> {
        let bases = self.bases.borrow().clone();
        let mut last = Error::Unreachable("no speaker answers".into());
        for base in &bases {
            match soap(base, TOPOLOGY, "GetZoneGroupState", "") {
                Ok(answer) => {
                    let state = text(&answer, "ZoneGroupState").unwrap_or_default();
                    let zones = zones_of(&state);
                    if zones.is_empty() {
                        return Err(Error::Invalid("the speaker gives no speaker of its household".into()));
                    }
                    let mut known = vec![base.clone()];
                    known.extend(zones.iter().map(|z| z.base.clone()).filter(|b| b != base));
                    // The configured speaker stays first: it is the one the user chose.
                    if let Some(first) = bases.first().filter(|f| *f != base) {
                        known.retain(|b| b != first);
                        known.insert(0, first.clone());
                    }
                    *self.bases.borrow_mut() = known;
                    return Ok(zones);
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn household_at(base: &str) -> Result<String> {
        text(&soap(base, PROPERTIES, "GetHouseholdID", "")?, "CurrentHouseholdID").ok_or_else(|| Error::Invalid("no household".into()))
    }

    fn favorites(&self, base: &str, fresh: bool) -> Result<Vec<Favorite>> {
        let now = host::now();
        if !fresh {
            if let Some((at, list)) = self.favorites.borrow().as_ref() {
                if now - at < FAVORITES_FOR_S {
                    return Ok(list.clone());
                }
            }
        }
        let args = "<ObjectID>FV:2</ObjectID><BrowseFlag>BrowseDirectChildren</BrowseFlag><Filter>dc:title,res,r:resMD,upnp:albumArtURI</Filter><StartingIndex>0</StartingIndex><RequestedCount>100</RequestedCount><SortCriteria></SortCriteria>";
        let answer = soap(base, CONTENT, "Browse", args)?;
        let list = favorites_of(&text(&answer, "Result").unwrap_or_default());
        *self.favorites.borrow_mut() = Some((now, list.clone()));
        Ok(list)
    }

    fn playback(base: &str) -> Result<Playback> {
        let transport = soap(base, AV_TRANSPORT, "GetTransportInfo", INSTANCE)?;
        let position = soap(base, AV_TRANSPORT, "GetPositionInfo", INSTANCE)?;
        let media = soap(base, AV_TRANSPORT, "GetMediaInfo", INSTANCE)?;
        let mut p = playback_of(&transport, &position, &media);
        if p.uri.starts_with("x-rincon-queue:") {
            let args = "<ObjectID>Q:0</ObjectID><BrowseFlag>BrowseDirectChildren</BrowseFlag><Filter>dc:title</Filter><StartingIndex>0</StartingIndex><RequestedCount>200</RequestedCount><SortCriteria></SortCriteria>";
            p.queue = soap(base, CONTENT, "Browse", args).ok().map(|a| queue_of(&text(&a, "Result").unwrap_or_default()));
            p.track = text(&position, "Track").and_then(|t| t.parse().ok()).filter(|t| *t >= 1);
        }
        Ok(p)
    }

    /// Plays the queue of a group from a track.
    fn play_queue(coordinator: &Zone, track: i64) -> Result<()> {
        let base = &coordinator.base;
        let queue = format!("x-rincon-queue:{}#0", coordinator.uid);
        soap(base, AV_TRANSPORT, "SetAVTransportURI", &format!("{INSTANCE}<CurrentURI>{}</CurrentURI><CurrentURIMetaData></CurrentURIMetaData>", escape(&queue)))?;
        soap(base, AV_TRANSPORT, "Seek", &format!("{INSTANCE}<Unit>TRACK_NR</Unit><Target>{track}</Target>"))?;
        soap(base, AV_TRANSPORT, "Play", &format!("{INSTANCE}<Speed>1</Speed>")).map(|_| ())
    }

    /// Adds a file to the queue of a group: the number of its track.
    fn enqueue(coordinator: &Zone, url: &str, title: &str) -> Result<i64> {
        Self::enqueue_at(coordinator, url, title, 0)
    }

    /// Adds a file to the queue of a group at a place (1, 2…; 0: at the end): the number of its track.
    fn enqueue_at(coordinator: &Zone, url: &str, title: &str, at: i64) -> Result<i64> {
        let add = format!(
            "{INSTANCE}<EnqueuedURI>{}</EnqueuedURI><EnqueuedURIMetaData>{}</EnqueuedURIMetaData><DesiredFirstTrackNumberEnqueued>{at}</DesiredFirstTrackNumberEnqueued><EnqueueAsNext>0</EnqueueAsNext>",
            escape(url),
            escape(&file_meta(url, title))
        );
        let answer = soap(&coordinator.base, AV_TRANSPORT, "AddURIToQueue", &add)?;
        Ok(text(&answer, "FirstTrackNumberEnqueued").and_then(|n| n.parse().ok()).unwrap_or(1))
    }

    /// The zone of a reference, its coordinator, and all the zones.
    fn locate(&self, reference: &str) -> Result<(Zone, Zone, Vec<Zone>)> {
        let zones = self.zones()?;
        let zone = zones.iter().find(|z| z.uid == reference).cloned().ok_or_else(|| Error::Invalid(format!("{reference}: no such speaker in the household")))?;
        let coordinator = zones.iter().find(|z| z.uid == zone.coordinator).cloned().unwrap_or_else(|| zone.clone());
        Ok((zone, coordinator, zones))
    }

    /// The model of a speaker ("Sonos Beam"), from its description, read once.
    fn model(&self, z: &Zone) -> Option<String> {
        if let Some(m) = self.models.borrow().get(&z.uid) {
            return Some(m.clone());
        }
        let a = host::request("GET", &format!("{}/xml/device_description.xml", z.base), &[], None, 3000).ok().filter(|a| a.status == 200)?;
        let m = text(&String::from_utf8_lossy(&a.body), "modelName")?;
        self.models.borrow_mut().insert(z.uid.clone(), m.clone());
        Some(m)
    }

    fn play_favorite(&self, coordinator: &Zone, title: &str) -> Result<()> {
        let find = |list: Vec<Favorite>| list.into_iter().find(|f| f.title == title);
        let favorite = match find(self.favorites(&coordinator.base, false)?) {
            Some(f) => f,
            None => find(self.favorites(&coordinator.base, true)?).ok_or_else(|| Error::Invalid(format!("no favourite « {title} »")))?,
        };
        let base = &coordinator.base;
        if favorite.container {
            soap(base, AV_TRANSPORT, "RemoveAllTracksFromQueue", INSTANCE)?;
            let add = format!(
                "{INSTANCE}<EnqueuedURI>{}</EnqueuedURI><EnqueuedURIMetaData>{}</EnqueuedURIMetaData><DesiredFirstTrackNumberEnqueued>0</DesiredFirstTrackNumberEnqueued><EnqueueAsNext>0</EnqueueAsNext>",
                escape(&favorite.uri),
                escape(&favorite.meta)
            );
            soap(base, AV_TRANSPORT, "AddURIToQueue", &add)?;
            let queue = format!("x-rincon-queue:{}#0", coordinator.uid);
            soap(base, AV_TRANSPORT, "SetAVTransportURI", &format!("{INSTANCE}<CurrentURI>{}</CurrentURI><CurrentURIMetaData></CurrentURIMetaData>", escape(&queue)))?;
        } else {
            let set = format!("{INSTANCE}<CurrentURI>{}</CurrentURI><CurrentURIMetaData>{}</CurrentURIMetaData>", escape(&favorite.uri), escape(&favorite.meta));
            soap(base, AV_TRANSPORT, "SetAVTransportURI", &set)?;
        }
        soap(base, AV_TRANSPORT, "Play", &format!("{INSTANCE}<Speed>1</Speed>")).map(|_| ())
    }
}

/// The state of a speaker as `media.player@1` describes it.
pub fn state_of(zone: &Zone, zones: &[Zone], playback: &Playback, volume: Option<i64>, muted: Option<bool>, favorites: &[Favorite]) -> State {
    let mut s = Map::new();
    s.insert("playing".into(), json!(playback.playing));
    s.insert("volume".into(), json!(volume.unwrap_or(0).clamp(0, 100)));
    if let Some(m) = muted {
        s.insert("muted".into(), json!(m));
    }
    for (k, v) in [("title", &playback.title), ("artist", &playback.artist), ("album", &playback.album), ("station", &playback.station)] {
        if let Some(v) = v {
            s.insert(k.into(), json!(v));
        }
    }
    if let Some(source) = playback.source {
        s.insert("source".into(), json!(source));
    }
    if let Some(q) = &playback.queue {
        s.insert("queue".into(), json!(q));
    }
    if let Some(t) = playback.track {
        s.insert("track".into(), json!(t));
    }
    if let Some(u) = &playback.track_url {
        s.insert("track_url".into(), json!(u));
    }
    if let (Some(at), Some(of)) = (playback.position, playback.duration) {
        s.insert("track_position".into(), json!(at.clamp(0, of)));
        s.insert("track_duration".into(), json!(of));
    }
    if !favorites.is_empty() {
        s.insert("favorites".into(), json!(favorites.iter().map(|f| f.title.clone()).collect::<Vec<_>>()));
        // Beside each favourite: its cover (an address, those of the speaker made whole; "" without
        // one) and where it comes from ("" unknown).
        let art = |f: &Favorite| match f.art.as_deref() {
            Some(a) if a.starts_with('/') => format!("{}{a}", zone.base),
            Some(a) if a.starts_with("http://") || a.starts_with("https://") => a.to_string(),
            _ => String::new(),
        };
        s.insert("favorite_arts".into(), json!(favorites.iter().map(art).collect::<Vec<_>>()));
        s.insert("favorite_services".into(), json!(favorites.iter().map(|f| f.service.unwrap_or_default()).collect::<Vec<_>>()));
    }
    if let Some(f) = favorites.iter().find(|f| !playback.uri.is_empty() && f.uri == playback.uri) {
        s.insert("favorite".into(), json!(f.title));
    }
    let with: Vec<&str> = zones.iter().filter(|z| z.coordinator == zone.coordinator && z.uid != zone.uid).map(|z| z.name.as_str()).collect();
    s.insert("grouped".into(), json!(!with.is_empty()));
    if !with.is_empty() {
        s.insert("group".into(), json!(with.join(" + ")));
    }
    let others: Vec<&str> = zones.iter().filter(|z| z.coordinator != zone.coordinator).map(|z| z.name.as_str()).collect();
    s.insert("speakers".into(), json!(others));
    s
}

impl Driver for Sonos {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().and_then(host_of).ok_or_else(|| Error::Invalid("invalid speaker address".into()))?;
        let household = config["device_id"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string);
        Ok(Self { bases: RefCell::new(vec![format!("http://{host_}:1400")]), household, favorites: RefCell::new(None), models: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let zones = self.zones()?;
        let first = self.bases.borrow()[0].clone();
        let household = Self::household_at(&first).ok();
        if let (Some(expected), Some(found)) = (&self.household, &household) {
            if expected != found {
                return Err(Error::Invalid(format!("a speaker of another Sonos household answers at this address ({found}): scan the network again")));
            }
        }
        let n = zones.len();
        Ok(Described {
            model: format!("Sonos ({n} enceinte{})", if n > 1 { "s" } else { "" }),
            firmware: zones.iter().find_map(|z| z.firmware.clone()),
            devices: zones.iter().map(|z| device(z.uid.clone(), "media.player", &["media.player@1"], z.name.clone())).collect(),
            identity: household,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let zones = self.zones()?;
        let favorites = zones.first().and_then(|z| self.favorites(&z.base, false).ok()).unwrap_or_default();
        let mut playbacks: Vec<(String, Playback)> = vec![];
        for c in zones.iter().filter(|z| z.coordinator == z.uid) {
            match Self::playback(&c.base) {
                Ok(p) => playbacks.push((c.uid.clone(), p)),
                Err(e) => host::log("warn", &format!("{}: {e:?}", c.name)),
            }
        }
        let mut out = vec![];
        let mut last = None;
        for z in &zones {
            let Some((_, playback)) = playbacks.iter().find(|(uid, _)| *uid == z.coordinator) else { continue };
            let volume = match soap(&z.base, RENDERING, "GetVolume", MASTER) {
                Ok(a) => text(&a, "CurrentVolume").and_then(|v| v.parse().ok()),
                Err(e) => {
                    last = Some(e);
                    continue;
                }
            };
            let muted = soap(&z.base, RENDERING, "GetMute", MASTER).ok().and_then(|a| text(&a, "CurrentMute")).map(|m| m == "1");
            let mut state = state_of(z, &zones, playback, volume, muted, &favorites);
            for (field, action, answer) in [("bass", "GetBass", "CurrentBass"), ("treble", "GetTreble", "CurrentTreble")] {
                if let Some(v) = soap(&z.base, RENDERING, action, INSTANCE).ok().and_then(|a| text(&a, answer)).and_then(|v| v.parse::<i64>().ok()) {
                    state.insert(field.into(), json!(v.clamp(-10, 10)));
                }
            }
            if let Some(l) = soap(&z.base, RENDERING, "GetLoudness", MASTER).ok().and_then(|a| text(&a, "CurrentLoudness")) {
                state.insert("loudness".into(), json!(l == "1"));
            }
            if let Some(m) = self.model(z) {
                state.insert("model".into(), json!(m));
            }
            out.push((z.uid.clone(), state));
        }
        match (out.is_empty(), last) {
            (true, Some(e)) => Err(e),
            _ => Ok(out),
        }
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != "media.player" {
            return Err(Error::Unsupported(format!("{trait_name}.{action}")));
        }
        let (zone, coordinator, zones) = self.locate(reference)?;
        let transport = |action: &str, args: &str| soap(&coordinator.base, AV_TRANSPORT, action, args).map(|_| ());
        match action {
            "set" => {
                let mut done = false;
                if let Some(v) = params.get("volume").and_then(Value::as_i64) {
                    soap(&zone.base, RENDERING, "SetVolume", &format!("{MASTER}<DesiredVolume>{}</DesiredVolume>", v.clamp(0, 100)))?;
                    done = true;
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    soap(&zone.base, RENDERING, "SetMute", &format!("{MASTER}<DesiredMute>{}</DesiredMute>", u8::from(m)))?;
                    done = true;
                }
                match params.get("playing").and_then(Value::as_bool) {
                    Some(true) => transport("Play", &format!("{INSTANCE}<Speed>1</Speed>"))?,
                    // The TV and the line-in cannot be paused: they are stopped.
                    Some(false) => transport("Pause", INSTANCE).or_else(|e| match e {
                        Error::Unsupported(_) => transport("Stop", INSTANCE),
                        e => Err(e),
                    })?,
                    None if !done => return Err(Error::Invalid("nothing to set".into())),
                    None => {}
                }
                Ok(())
            }
            "next" => transport("Next", INSTANCE),
            "previous" => transport("Previous", INSTANCE),
            "play_favorite" => {
                let title = params.get("favorite").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`favorite` is required".into()))?;
                self.play_favorite(&coordinator, title)
            }
            "join" => {
                let name = params.get("speaker").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`speaker` is required".into()))?;
                let target = zones.iter().find(|z| z.name == name && z.uid != zone.uid).ok_or_else(|| Error::Invalid(format!("no other speaker « {name} »")))?;
                let uri = format!("x-rincon:{}", target.coordinator);
                soap(&zone.base, AV_TRANSPORT, "SetAVTransportURI", &format!("{INSTANCE}<CurrentURI>{uri}</CurrentURI><CurrentURIMetaData></CurrentURIMetaData>")).map(|_| ())
            }
            "leave" => soap(&zone.base, AV_TRANSPORT, "BecomeCoordinatorOfStandaloneGroup", INSTANCE).map(|_| ()),
            // Asked of the group: only a track of the queue has a position (not a radio, not the TV).
            "seek" => {
                let at = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("`position` is required".into()))?;
                transport("Seek", &format!("{INSTANCE}<Unit>REL_TIME</Unit><Target>{}</Target>", hms(at)))
            }
            // A file Breezone serves (dropped on a deck): the queue is it alone, and plays.
            "play_url" => {
                let (url, title) = file_of(params)?;
                transport("RemoveAllTracksFromQueue", INSTANCE)?;
                let n = Self::enqueue(&coordinator, &url, &title)?;
                Self::play_queue(&coordinator, n)
            }
            // At the end of the queue; played at once when nothing played.
            "queue_url" => {
                let (url, title) = file_of(params)?;
                let n = Self::enqueue(&coordinator, &url, &title)?;
                let playing = Self::playback(&coordinator.base).map(|p| p.playing && p.uri.starts_with("x-rincon-queue:")).unwrap_or(false);
                if playing {
                    Ok(())
                } else {
                    Self::play_queue(&coordinator, n)
                }
            }
            "play_track" => {
                let n = params.get("track").and_then(Value::as_i64).filter(|n| *n >= 1).ok_or_else(|| Error::Invalid("`track`: 1, 2…".into()))?;
                Self::play_queue(&coordinator, n)
            }
            // At a place of the queue; played at once when nothing played, like `queue_url`.
            "insert_url" => {
                let (url, title) = file_of(params)?;
                let at = params.get("position").and_then(Value::as_i64).filter(|n| *n >= 1).ok_or_else(|| Error::Invalid("`position`: 1, 2…".into()))?;
                let n = Self::enqueue_at(&coordinator, &url, &title, at)?;
                let playing = Self::playback(&coordinator.base).map(|p| p.playing && p.uri.starts_with("x-rincon-queue:")).unwrap_or(false);
                if playing {
                    Ok(())
                } else {
                    Self::play_queue(&coordinator, n)
                }
            }
            "remove_track" => {
                let n = params.get("track").and_then(Value::as_i64).filter(|n| *n >= 1).ok_or_else(|| Error::Invalid("`track`: 1, 2…".into()))?;
                transport("RemoveTrackFromQueue", &format!("{INSTANCE}<ObjectID>Q:0/{n}</ObjectID><UpdateID>0</UpdateID>"))
            }
            // `to` is the place the track takes; Sonos wants the track it goes before, counted
            // before the move.
            "move_track" => {
                let n = params.get("track").and_then(Value::as_i64).filter(|n| *n >= 1).ok_or_else(|| Error::Invalid("`track`: 1, 2…".into()))?;
                let to = params.get("to").and_then(Value::as_i64).filter(|n| *n >= 1).ok_or_else(|| Error::Invalid("`to`: 1, 2…".into()))?;
                if to == n {
                    return Ok(());
                }
                let before = if to > n { to + 1 } else { to };
                transport(
                    "ReorderTracksInQueue",
                    &format!("{INSTANCE}<StartingIndex>{n}</StartingIndex><NumberOfTracks>1</NumberOfTracks><InsertBefore>{before}</InsertBefore><UpdateID>0</UpdateID>"),
                )
            }
            "clear_queue" => transport("RemoveAllTracksFromQueue", INSTANCE),
            "tone" => {
                let mut done = false;
                for (param, action, arg) in [("bass", "SetBass", "DesiredBass"), ("treble", "SetTreble", "DesiredTreble")] {
                    if let Some(v) = params.get(param).and_then(Value::as_i64) {
                        soap(&zone.base, RENDERING, action, &format!("{INSTANCE}<{arg}>{}</{arg}>", v.clamp(-10, 10)))?;
                        done = true;
                    }
                }
                if let Some(on) = params.get("loudness").and_then(Value::as_bool) {
                    soap(&zone.base, RENDERING, "SetLoudness", &format!("{MASTER}<DesiredLoudness>{}</DesiredLoudness>", u8::from(on)))?;
                    done = true;
                }
                if !done {
                    return Err(Error::Invalid("nothing to set".into()));
                }
                Ok(())
            }
            other => Err(Error::Unsupported(format!("media.player.{other}"))),
        }
    }

    fn rooms(&self) -> Result<Vec<HardwareRoom>> {
        let mut rooms: Vec<HardwareRoom> = vec![];
        for z in self.zones()? {
            match rooms.iter_mut().find(|r| r.name == z.name) {
                Some(r) => r.references.push(z.uid),
                None => rooms.push(HardwareRoom { name: z.name, references: vec![z.uid] }),
            }
        }
        Ok(rooms)
    }

    fn diagnostic(&self) -> Result<Value> {
        let zones = self.zones()?;
        Ok(json!({
            "speakers": zones.iter().map(|z| json!({"uid": z.uid, "name": z.name, "address": z.base, "coordinator": z.coordinator, "firmware": z.firmware})).collect::<Vec<_>>(),
            "favorites": self.favorites.borrow().as_ref().map(|(_, l)| l.len()),
        }))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let h = host_of(host_)?;
        let txt = announced.map(|a| &a["txt"]);
        let said = |k: &str| txt.and_then(|t| t[k].as_str()).map(str::to_string).filter(|s| !s.is_empty());
        let description = host::request("GET", &format!("http://{h}:1400/xml/device_description.xml"), &[], None, 2000).ok().filter(|a| a.status == 200);
        let description = description.map(|a| String::from_utf8_lossy(&a.body).into_owned());
        let udn = description.as_deref().and_then(|d| text(d, "UDN"));
        if announced.is_none() && !udn.as_deref().is_some_and(|u| u.starts_with("uuid:RINCON_")) {
            return None;
        }
        let model = description.as_deref().and_then(|d| text(d, "modelName")).unwrap_or_else(|| "Sonos".into());
        // "RINCON_542A1BC96BE201400@Salon": the room after the @.
        let room = description
            .as_deref()
            .and_then(|d| text(d, "roomName"))
            .or_else(|| announced.and_then(|a| a["name"].as_str()).and_then(|n| n.split_once('@')).map(|(_, r)| r.to_string()));
        let household = said("hhid").or_else(|| Sonos::household_at(&format!("http://{h}:1400")).ok());
        Some(Found {
            model,
            note: Some(match &room {
                Some(r) => format!("« {r} » · toutes les enceintes de son réseau Sonos"),
                None => "toutes les enceintes de son réseau Sonos".into(),
            }),
            device_id: household,
            firmware: description.as_deref().and_then(|d| text(d, "softwareVersion")),
            mac: description.as_deref().and_then(|d| text(d, "MACAddress")),
            port: Some(1400),
            ..Found::default()
        })
    }

    fn probe(host_: &str) -> Option<String> {
        let h = host_of(host_)?;
        let a = host::request("GET", &format!("http://{h}:1400/xml/device_description.xml"), &[], None, 2000).ok()?;
        let d = String::from_utf8_lossy(&a.body).into_owned();
        text(&d, "UDN").filter(|u| u.starts_with("uuid:RINCON_"))?;
        text(&d, "roomName").or_else(|| text(&d, "modelName"))
    }
}

module!(Sonos);

#[cfg(test)]
mod tests;
