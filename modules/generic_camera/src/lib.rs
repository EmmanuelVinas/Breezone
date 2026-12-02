//! Any camera that gives a still image at a URL, or an RTSP stream, as the « generic camera » of
//! Home Assistant: Hikvision (`/ISAPI/Streaming/channels/101/picture`,
//! `rtsp://…:554/Streaming/Channels/101`), Dahua (`/cgi-bin/snapshot.cgi`), Reolink
//! (`/cgi-bin/api.cgi?cmd=Snap&channel=0&user=…&password=…`), Axis (`/axis-cgi/jpg/image.cgi`)…
//!
//! A source is one camera (`camera@1`), with at least one of the two URLs. Its picture is asked of
//! the camera each time Breezone wants it; the camera says which authentication it wants
//! (`WWW-Authenticate`: Basic or Digest) when it refuses the first request. Its own HTTPS
//! certificate is accepted (Breezone allows it on the local network only).
//!
//! The stream is not read here: the core reads it (`stream_url`, `username`, `password`) for the
//! live view, only while someone watches. The module tells it is there (`live`) and checks that
//! the camera answers RTSP (an `OPTIONS`, no video) when there is no still image to ask.

use base64::Engine;
use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Map, Picture, ReadUntil, Result, State, Value};
use md5::{Digest, Md5};
use std::cell::Cell;
use std::collections::HashMap;

const TIMEOUT_MS: u32 = 10_000;
/// The camera is checked this often while nobody looks at it.
const CHECK_EVERY: i64 = 60;
/// A new picture this often while it is shown.
const PICTURE_EVERY: i64 = 10;

fn md5_hex(s: &str) -> String {
    Md5::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// The fields of a `WWW-Authenticate: Digest …` challenge.
pub fn challenge(header: &str) -> HashMap<String, String> {
    let rest = header.trim().strip_prefix("Digest").unwrap_or(header).trim();
    let mut out = HashMap::new();
    let mut chars = rest.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| *c == ',' || c.is_whitespace()) {
            chars.next();
        }
        let key: String = chars.by_ref().take_while(|c| *c != '=').collect::<String>().trim().to_lowercase();
        if key.is_empty() {
            break;
        }
        let value: String = if chars.peek() == Some(&'"') {
            chars.next();
            chars.by_ref().take_while(|c| *c != '"').collect()
        } else {
            chars.by_ref().take_while(|c| *c != ',').collect::<String>().trim().to_string()
        };
        out.insert(key, value);
    }
    out
}

/// The `Authorization` of a Digest (MD5) for `GET uri`, with `qop=auth` when the camera offers it.
pub fn digest(user: &str, password: &str, uri: &str, chal: &HashMap<String, String>, cnonce: &str) -> String {
    let get = |k: &str| chal.get(k).map(String::as_str).unwrap_or_default();
    let (realm, nonce) = (get("realm"), get("nonce"));
    let ha1 = md5_hex(&format!("{user}:{realm}:{password}"));
    let ha2 = md5_hex(&format!("GET:{uri}"));
    let auth = get("qop").split(',').any(|q| q.trim() == "auth");
    let nc = "00000001";
    let response = if auth { md5_hex(&format!("{ha1}:{nonce}:{nc}:{cnonce}:auth:{ha2}")) } else { md5_hex(&format!("{ha1}:{nonce}:{ha2}")) };
    let mut out = format!(r#"Digest username="{user}", realm="{realm}", nonce="{nonce}", uri="{uri}", response="{response}", algorithm=MD5"#);
    if let Some(o) = chal.get("opaque") {
        out += &format!(r#", opaque="{o}""#);
    }
    if auth {
        out += &format!(r#", qop=auth, nc={nc}, cnonce="{cnonce}""#);
    }
    out
}

fn cnonce() -> String {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The path and query of a URL, as a Digest signs it ("/ISAPI/…?a=b").
fn uri_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.find('/').map_or("/", |i| &rest[i..])
}

/// What the bytes of a picture are, from their first ones.
fn media_type(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\xff\xd8") {
        Some("image/jpeg")
    } else if data.starts_with(b"\x89PNG") {
        Some("image/png")
    } else if data.starts_with(b"GIF8") {
        Some("image/gif")
    } else if data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// The address of an RTSP URL, for a TCP connection: `tcp://host:port` (554 by default).
fn rtsp_address(url: &str) -> Option<String> {
    let rest = url.strip_prefix("rtsp://")?;
    let authority = rest.split('/').next().unwrap_or_default();
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if host.is_empty() {
        return None;
    }
    let has_port = host.rsplit_once(':').is_some_and(|(_, p)| p.chars().all(|c| c.is_ascii_digit()) && !host.ends_with(']'));
    Some(if has_port { format!("tcp://{host}") } else { format!("tcp://{host}:554") })
}

/// The URL without the credentials typed in it, as an RTSP request names it.
fn without_credentials(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let (authority, path) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
            let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
            format!("{scheme}://{host}/{path}")
        }
        None => url.to_string(),
    }
}

pub struct Camera {
    /// The still image, if given.
    url: Option<String>,
    /// The RTSP stream, if given (read by the core).
    stream: Option<String>,
    name: String,
    user: String,
    password: String,
    /// Whether the camera gave its picture the last time it was asked, and when.
    online: Cell<Option<bool>>,
    checked_at: Cell<i64>,
}

impl Camera {
    fn get(&self, url: &str, authorization: Option<&str>) -> Result<host::Answer> {
        let headers: Vec<(&str, &str)> = authorization.map(|a| vec![("Authorization", a)]).unwrap_or_default();
        host::request_insecure("GET", url, &headers, None, TIMEOUT_MS)
    }

    /// Whether the camera answers RTSP on the address of its stream (an `OPTIONS`: no video).
    fn answers_rtsp(&self, stream: &str) -> Result<()> {
        let address = rtsp_address(stream).ok_or_else(|| Error::Invalid("l'URL du flux commence par rtsp://".into()))?;
        let ask = format!("OPTIONS {} RTSP/1.0\r\nCSeq: 1\r\nUser-Agent: Breezone\r\n\r\n", without_credentials(stream));
        let answer = host::exchange(&address, ask.as_bytes(), ReadUntil::Idle(300), TIMEOUT_MS)?;
        if answer.starts_with(b"RTSP/1.") {
            Ok(())
        } else {
            Err(Error::Unreachable("la caméra ne répond pas en RTSP à l'URL du flux".into()))
        }
    }

    /// Whether the camera answers: its picture when there is one, else its stream.
    fn check(&self) -> Result<()> {
        match (&self.url, &self.stream) {
            (Some(_), _) => self.fetch().map(|_| ()),
            (None, Some(stream)) => self.answers_rtsp(stream),
            (None, None) => Err(Error::Invalid("donnez l'URL du flux ou celle de l'image fixe".into())),
        }
    }

    /// The picture of now, with the authentication the camera asks for.
    fn fetch(&self) -> Result<Picture> {
        let Some(url) = self.url.as_deref() else {
            return Err(Error::Unsupported("pas d'URL d'image fixe : ouvrez le direct".into()));
        };
        let mut answer = self.get(url, None)?;
        if answer.status == 401 && !self.user.is_empty() {
            let asked = answer.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("www-authenticate")).map(|h| h.value.clone()).collect::<Vec<_>>();
            let authorization = match asked.iter().find(|v| v.trim_start().to_ascii_lowercase().starts_with("digest")) {
                Some(d) => digest(&self.user, &self.password, uri_of(url), &challenge(d), &cnonce()),
                None => format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", self.user, self.password))),
            };
            answer = self.get(url, Some(&authorization))?;
        }
        match answer.status {
            401 | 403 if self.user.is_empty() => return Err(Error::Invalid("la caméra demande un nom d'utilisateur et un mot de passe".into())),
            401 | 403 => return Err(Error::Invalid("la caméra refuse le nom d'utilisateur ou le mot de passe".into())),
            200..=299 => {}
            s => return Err(Error::Unreachable(format!("la caméra répond {s} à l'URL de l'image"))),
        }
        let told = answer
            .headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case("content-type"))
            .map(|h| h.value.split(';').next().unwrap_or_default().trim().to_ascii_lowercase())
            .filter(|t| t.starts_with("image/"));
        let media_type =
            media_type(&answer.body).map(str::to_string).or(told).ok_or_else(|| Error::Invalid("l'URL ne donne pas une image : vérifiez l'URL de l'image fixe".into()))?;
        Ok(Picture { data: answer.body, media_type })
    }

    fn checked<T>(&self, result: Result<T>) -> Result<T> {
        self.online.set(Some(result.is_ok()));
        self.checked_at.set(host::now());
        result
    }
}

impl Driver for Camera {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let field = |k: &str| config[k].as_str().map(str::trim).filter(|u| !u.is_empty()).map(str::to_string);
        let (url, stream) = (field("image_url"), field("stream_url"));
        if url.is_none() && stream.is_none() {
            return Err(Error::Invalid("donnez l'URL du flux ou celle de l'image fixe".into()));
        }
        if url.as_deref().is_some_and(|u| !u.starts_with("http://") && !u.starts_with("https://")) {
            return Err(Error::Invalid("l'URL de l'image commence par http:// ou https://".into()));
        }
        if stream.as_deref().is_some_and(|u| !u.starts_with("rtsp://")) {
            return Err(Error::Invalid("l'URL du flux commence par rtsp://".into()));
        }
        let name = config["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Caméra").to_string();
        let user = config["username"].as_str().map(str::trim).unwrap_or_default().to_string();
        let password = secret.and_then(|v| v["password"].as_str().map(str::to_string)).unwrap_or_default();
        Ok(Camera { url, stream, name, user, password, online: Cell::new(None), checked_at: Cell::new(0) })
    }

    /// The camera must give its picture (or answer RTSP): a wrong URL or password is told when it
    /// is added.
    fn describe(&self) -> Result<Described> {
        self.checked(self.check())?;
        Ok(Described { model: "Caméra générique".into(), firmware: None, identity: None, devices: vec![device("camera", "camera", &["camera@1"], self.name.clone())] })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let now = host::now();
        if self.online.get().is_none() || now - self.checked_at.get() >= CHECK_EVERY {
            let _ = self.checked(self.check());
        }
        let online = self.online.get().unwrap_or(false);
        let mut st = Map::new();
        st.insert("online".into(), json!(online));
        st.insert("motion".into(), json!(false));
        st.insert("live".into(), json!(self.stream.is_some()));
        if online && self.url.is_some() {
            // A new picture every few seconds while it is shown.
            st.insert("image_at".into(), json!(now - now % PICTURE_EVERY));
        }
        Ok(vec![("camera".into(), st)])
    }

    fn act(&self, _reference: &str, _trait_name: &str, _action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported("nothing to drive on a generic camera".into()))
    }

    fn picture(&self, _reference: &str) -> Result<Picture> {
        if self.url.is_none() {
            return self.fetch();
        }
        self.checked(self.fetch())
    }

    fn diagnostic(&self) -> Result<Value> {
        let p = self.fetch();
        Ok(json!({
            "path": self.url.as_deref().map(|u| uri_of(u).split('?').next().unwrap_or_default().to_string()),
            "stream": self.stream.as_deref().map(|s| self.answers_rtsp(s).map(|_| "answers").unwrap_or_else(|_| "no answer")),
            "authentication": !self.user.is_empty(),
            "picture": p.as_ref().map(|p| json!({"type": p.media_type, "bytes": p.data.len()})).unwrap_or_else(|e| json!({"error": format!("{e:?}")})),
        }))
    }
}

module!(Camera);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::{testing, Header};

    fn reply(status: u16, headers: &[(&str, &str)], body: &[u8]) -> host::Answer {
        host::Answer { status, headers: headers.iter().map(|(n, v)| Header { name: n.to_string(), value: v.to_string() }).collect(), body: body.to_vec() }
    }

    const MANIFEST: &str = include_str!("../manifest.json");
    const URL: &str = "http://192.168.1.64/ISAPI/Streaming/channels/101/picture?videoResolutionWidth=640";

    #[test]
    fn a_digest_as_rfc_2617_computes_it() {
        let chal = challenge(r#"Digest realm="testrealm@host.com", qop="auth,auth-int", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093", opaque="5ccc069c403ebaf9f0171e9517f40e41""#);
        let h = digest("Mufasa", "Circle Of Life", "/dir/index.html", &chal, "0a4f113b");
        assert!(h.contains(r#"response="6629fae49393a05397450978507c4ef1""#), "{h}");
        assert!(h.contains(r#"opaque="5ccc069c403ebaf9f0171e9517f40e41""#) && h.contains("qop=auth, nc=00000001"));
        let old = digest("u", "p", "/", &challenge(r#"Digest realm="r", nonce="n""#), "c");
        assert!(!old.contains("qop"), "no qop offered, none sent: {old}");
        assert_eq!(uri_of(URL), "/ISAPI/Streaming/channels/101/picture?videoResolutionWidth=640");
        assert_eq!(uri_of("http://cam"), "/");
    }

    #[test]
    fn a_camera_that_asks_a_digest() {
        testing::reset();
        testing::respond("GET", "/ISAPI/Streaming", |headers, _| {
            let auth = headers.iter().find(|(n, _)| *n == "Authorization").map(|(_, v)| v.to_string());
            match auth {
                Some(a) if a.starts_with("Digest username=\"viewer\"") && a.contains("uri=\"/ISAPI/Streaming/channels/101/picture?videoResolutionWidth=640\"") => {
                    reply(200, &[("Content-Type", "image/jpeg")], b"\xff\xd8\xff\xe0jpeg")
                }
                _ => reply(401, &[("WWW-Authenticate", r#"Digest qop="auth", realm="IP Camera", nonce="abc", stale="FALSE""#)], b""),
            }
        });
        let cam: Camera = testing::open(json!({"image_url": URL, "name": "Portail", "username": "viewer"}), Some(json!({"password": "pw"})));
        let d = cam.describe().unwrap();
        assert_eq!((d.devices[0].name.as_str(), d.devices[0].kind.as_str()), ("Portail", "camera"));
        let s = testing::check(&cam, MANIFEST);
        assert_eq!(s["camera"]["online"], json!(true));
        assert!(s["camera"]["image_at"].is_i64());
        let p = cam.picture("camera").unwrap();
        assert_eq!((p.media_type.as_str(), p.data.len()), ("image/jpeg", 8));
    }

    #[test]
    fn basic_wrong_password_and_not_an_image() {
        testing::reset();
        testing::respond("GET", "/snap", |headers, _| match headers.iter().find(|(n, _)| *n == "Authorization").map(|(_, v)| *v) {
            // base64("admin:secret")
            Some("Basic YWRtaW46c2VjcmV0") => reply(200, &[], b"\x89PNG\r\n"),
            _ => reply(401, &[("WWW-Authenticate", r#"Basic realm="cam""#)], b""),
        });
        let ok: Camera = testing::open(json!({"image_url": "http://192.168.1.65/snap", "username": "admin"}), Some(json!({"password": "secret"})));
        assert_eq!(ok.picture("camera").unwrap().media_type, "image/png");
        let wrong: Camera = testing::open(json!({"image_url": "http://192.168.1.65/snap", "username": "admin"}), Some(json!({"password": "nope"})));
        assert!(matches!(wrong.describe(), Err(Error::Invalid(m)) if m.contains("refuse")));
        let anonymous: Camera = testing::open(json!({"image_url": "http://192.168.1.65/snap"}), None);
        assert!(matches!(anonymous.picture("camera"), Err(Error::Invalid(m)) if m.contains("demande")));
        let s = anonymous.read().unwrap();
        assert_eq!(s[0].1["online"], json!(false));
        assert!(s[0].1.get("image_at").is_none(), "no picture to show");

        testing::answer("GET", "/page", 200, b"<html>login</html>".to_vec());
        let page: Camera = testing::open(json!({"image_url": "http://192.168.1.66/page"}), None);
        assert!(matches!(page.picture("camera"), Err(Error::Invalid(m)) if m.contains("pas une image")));
        assert!(matches!(Camera::open(json!({"image_url": "rtsp://cam/stream"}), None), Err(Error::Invalid(_))));
        assert!(matches!(Camera::open(json!({"name": "Rien"}), None), Err(Error::Invalid(m)) if m.contains("flux")));
    }

    #[test]
    fn a_stream_only_camera_answers_rtsp() {
        testing::reset();
        testing::answer_exchange("tcp://192.168.1.70:554", b"RTSP/1.0 401 Unauthorized\r\nCSeq: 1\r\n\r\n".to_vec());
        let cam: Camera = testing::open(json!({"stream_url": "rtsp://viewer:pw@192.168.1.70/Streaming/Channels/101", "name": "Allée"}), None);
        let s = testing::check(&cam, MANIFEST);
        assert_eq!((s["camera"]["online"].clone(), s["camera"]["live"].clone()), (json!(true), json!(true)));
        assert!(s["camera"].get("image_at").is_none(), "no still image to ask");
        assert!(matches!(cam.picture("camera"), Err(Error::Unsupported(_))));
        assert_eq!(rtsp_address("rtsp://u:p@cam.local:8554/a"), Some("tcp://cam.local:8554".into()));
        assert_eq!(without_credentials("rtsp://u:p@cam/a/b?c=1"), "rtsp://cam/a/b?c=1");
    }
}
