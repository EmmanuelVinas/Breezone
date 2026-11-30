//! 12-factor configuration: everything comes from environment variables.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    /// `BREEZONE_BASE_PATH`: the path the web UI is published under behind a reverse proxy that
    /// keeps it in the requests (`/breezone`), normalised without the trailing slash; empty at the
    /// root. A proxy that removes it needs nothing: the page finds its own base.
    pub base_path: String,
    pub poll_interval_secs: u64,
    /// How often the sources of devices (Shelly…) are read.
    pub device_read_ms: u64,
    /// Longest wait between two tries of the live link to a node that does not answer (5 min).
    pub node_retry_max_secs: u64,
    /// How long the live link asks a node to wait for a change before answering "nothing new".
    pub node_watch_secs: u64,
    pub history_interval_secs: i64,
    pub history_retention_days: i64,
    pub events_retention_days: i64,
    pub access_token_ttl_secs: i64,
    pub refresh_token_ttl_days: i64,
    pub timezone: chrono_tz::Tz,
    pub jwt_secret: Option<String>,
    pub admin_user: Option<String>,
    pub admin_password: Option<String>,
    /// Airzone Cloud base URL (used only for the optional import / synchronisation).
    pub airzone_cloud_url: String,
    /// Airzone Cloud control API (schedules). Default: prodctrl.airzonecloud.com for the real
    /// cloud, else the same address as `airzone_cloud_url` (fake cloud).
    pub airzone_cloud_ctrl_url: Option<String>,
    /// Subnet scanned to find WebServers (default: the server's /24).
    pub scan_subnet: Option<String>,
    /// Port of the Airzone local API.
    pub scan_port: u16,
    /// Optional bootstrap list: "Maison=192.168.1.25,Bureau=192.168.1.40:3000".
    pub airzone_hosts: Vec<BootstrapInstallation>,
    /// Updates can be installed from the web UI (`BREEZONE_SELF_UPDATE`, on by default). An
    /// installed update keeps running even when it is turned off.
    pub self_update: bool,
    /// The weather and the cities are looked up on the internet (Open-Meteo, MeteoAlarm):
    /// `BREEZONE_WEATHER`, on by default in a release build, off in a development build and the
    /// tests, so that working on the server sends nothing out.
    pub weather: bool,
    /// `BREEZONE_MATTER`: Breezone answers as a Matter bridge (ADR 0015), off unless asked.
    pub matter: bool,
    /// `BREEZONE_MATTER_PORT`: its UDP port (5540, the port of Matter).
    pub matter_port: u16,
    /// `BREEZONE_MATTER_INTERFACE`: the network interface Matter is announced on (`eth0`…), when the
    /// one found by itself is not the right one.
    pub matter_interface: Option<String>,
    /// Where the colours of the Tempo days are read (`BREEZONE_TEMPO_URL`): the public relay
    /// api-couleur-tempo.fr when the server may look things up on the internet (`weather`), else
    /// none.
    pub tempo_url: Option<String>,
    /// Where the regulated prices of EDF are read (`BREEZONE_CRE_URL`): the open data of the CRE
    /// when the server may look things up on the internet, else none.
    pub cre_url: Option<String>,
    /// The services of the linked accounts (`accounts`), only reached once an account is set:
    /// Where the library of modules is read, and the key that signs it: the official repository
    /// and the key of the releases, always (no variable changes them); the tests point elsewhere.
    pub modules_library: Option<(String, String)>,
    /// A folder of modules being developed (`BREEZONE_MODULES_DEV`): its packages are installed at
    /// start without a signature. Read by the development builds only, never by a release.
    pub modules_dev: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BootstrapInstallation {
    pub name: String,
    pub host: String,
    pub port: u16,
}

fn var(name: &str) -> Option<String> {
    // The project was called FreeZone before: its FREEZONE_* variables still work.
    let legacy = name.replacen("BREEZONE_", "FREEZONE_", 1);
    let value = std::env::var(name).or_else(|_| std::env::var(&legacy)).ok();
    value.filter(|v| !v.trim().is_empty())
}

/// The folder a module names in its manifest (`permissions.folder`), set for the server: read
/// when asked, as a module may be installed after the start.
pub fn module_folder(name: &str) -> Option<PathBuf> {
    var(name).map(|v| PathBuf::from(v.trim()))
}

/// A yes/no variable: `None` when not set.
fn flag(name: &str) -> Option<bool> {
    var(name).map(|v| !matches!(v.trim().to_lowercase().as_str(), "false" | "0" | "no" | "off"))
}

/// `breezone/`, `/breezone/` → `/breezone`; `/` → empty. Only the characters of a plain path are
/// kept: the value ends up in the page.
fn normalize_base_path(v: &str) -> String {
    v.split('/')
        .map(|s| s.chars().filter(|c| c.is_ascii_alphanumeric() || "-_.~".contains(*c)).collect::<String>())
        .filter(|s| !s.is_empty() && s != "." && s != "..")
        .map(|s| format!("/{s}"))
        .collect()
}

fn num<T: std::str::FromStr>(name: &str, default: T) -> T {
    var(name).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

impl Config {
    pub fn from_env() -> Self {
        let timezone = var("BREEZONE_TZ").or_else(|| var("TZ")).and_then(|tz| tz.parse().ok()).unwrap_or(chrono_tz::Europe::Paris);
        Self {
            bind: var("BREEZONE_BIND").unwrap_or_else(|| "0.0.0.0".into()),
            port: num("BREEZONE_PORT", 8427),
            data_dir: var("BREEZONE_DATA_DIR").map(PathBuf::from).unwrap_or_else(|| "data".into()),
            web_dir: var("BREEZONE_WEB_DIR").map(PathBuf::from).unwrap_or_else(|| "web".into()),
            base_path: var("BREEZONE_BASE_PATH").map(|v| normalize_base_path(&v)).unwrap_or_default(),
            poll_interval_secs: num("BREEZONE_POLL_INTERVAL_SECS", 15).max(2),
            device_read_ms: num("BREEZONE_DEVICE_READ_MS", 5000).max(500),
            node_retry_max_secs: 300,
            node_watch_secs: crate::federation::WATCH_SECS,
            history_interval_secs: num("BREEZONE_HISTORY_INTERVAL_SECS", 300).max(30),
            history_retention_days: num("BREEZONE_HISTORY_RETENTION_DAYS", 90),
            events_retention_days: num("BREEZONE_EVENTS_RETENTION_DAYS", 30),
            access_token_ttl_secs: num("BREEZONE_ACCESS_TOKEN_TTL_SECS", 900),
            refresh_token_ttl_days: num("BREEZONE_REFRESH_TOKEN_TTL_DAYS", 60),
            timezone,
            jwt_secret: var("BREEZONE_JWT_SECRET"),
            airzone_cloud_url: var("BREEZONE_AIRZONE_CLOUD_URL").unwrap_or_else(|| "https://m.airzonecloud.com".into()),
            airzone_cloud_ctrl_url: var("BREEZONE_AIRZONE_CLOUD_CTRL_URL"),
            scan_subnet: var("BREEZONE_SCAN_SUBNET"),
            scan_port: num("BREEZONE_SCAN_PORT", 3000),
            admin_user: var("BREEZONE_ADMIN_USER"),
            admin_password: var("BREEZONE_ADMIN_PASSWORD"),
            airzone_hosts: var("BREEZONE_AIRZONE_HOSTS").map(|v| parse_bootstrap(&v)).unwrap_or_default(),
            self_update: flag("BREEZONE_SELF_UPDATE").unwrap_or(true),
            weather: flag("BREEZONE_WEATHER").unwrap_or(!cfg!(debug_assertions)),
            matter: flag("BREEZONE_MATTER").unwrap_or(false),
            matter_port: num("BREEZONE_MATTER_PORT", 5540),
            matter_interface: var("BREEZONE_MATTER_INTERFACE"),
            cre_url: var("BREEZONE_CRE_URL")
                .or_else(|| flag("BREEZONE_WEATHER").unwrap_or(!cfg!(debug_assertions)).then(|| "https://www.cre.fr/fileadmin/Documents/Open_data/Marches_de_detail".into())),
            tempo_url: var("BREEZONE_TEMPO_URL").or_else(|| flag("BREEZONE_WEATHER").unwrap_or(!cfg!(debug_assertions)).then(|| "https://www.api-couleur-tempo.fr".into())),
            modules_library: None,
            modules_dev: if cfg!(debug_assertions) { var("BREEZONE_MODULES_DEV").map(PathBuf::from) } else { None },
        }
    }

    /// Defaults suited to tests (no env lookups).
    pub fn cloud_ctrl_url(&self) -> String {
        match &self.airzone_cloud_ctrl_url {
            Some(u) => u.clone(),
            None if self.airzone_cloud_url.contains("m.airzonecloud.com") => "https://prodctrl.airzonecloud.com".into(),
            None => self.airzone_cloud_url.clone(),
        }
    }

    pub fn for_tests(data_dir: PathBuf) -> Self {
        Self {
            bind: "127.0.0.1".into(),
            port: 0,
            data_dir,
            web_dir: "web".into(),
            base_path: String::new(),
            poll_interval_secs: 3600,
            device_read_ms: 5000,
            node_retry_max_secs: 1,
            node_watch_secs: 2,
            history_interval_secs: 300,
            history_retention_days: 90,
            events_retention_days: 30,
            access_token_ttl_secs: 900,
            refresh_token_ttl_days: 60,
            timezone: chrono_tz::Europe::Paris,
            jwt_secret: Some("test-secret-test-secret-test-secret".into()),
            airzone_cloud_url: "http://127.0.0.1:9".into(),
            airzone_cloud_ctrl_url: None,
            scan_subnet: Some("127.0.0.0/30".into()),
            scan_port: 3000,
            admin_user: None,
            admin_password: None,
            airzone_hosts: vec![],
            self_update: false,
            weather: false,
            matter: false,
            matter_port: 5540,
            matter_interface: None,
            tempo_url: None,
            cre_url: None,
            modules_library: None,
            modules_dev: None,
        }
    }
}

/// Parses "Name=host[:port],host2" into bootstrap installations.
pub fn parse_bootstrap(value: &str) -> Vec<BootstrapInstallation> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .enumerate()
        .map(|(i, item)| {
            let (name, addr) = match item.split_once('=') {
                Some((n, a)) => (n.trim().to_string(), a.trim()),
                None => (format!("Installation {}", i + 1), item),
            };
            let (host, port) = match addr.rsplit_once(':') {
                Some((h, p)) if p.parse::<u16>().is_ok() => (h.to_string(), p.parse().unwrap()),
                _ => (addr.to_string(), 3000),
            };
            BootstrapInstallation { name, host, port }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_the_base_path() {
        assert_eq!(normalize_base_path("breezone/"), "/breezone");
        assert_eq!(normalize_base_path("/breezone"), "/breezone");
        assert_eq!(normalize_base_path("/"), "");
        assert_eq!(normalize_base_path("/a//b/\"<x>"), "/a/b/x");
        assert_eq!(normalize_base_path("/../x"), "/x");
    }

    #[test]
    fn parses_bootstrap_hosts() {
        let v = parse_bootstrap("Maison=192.168.1.25, 192.168.1.40:3001");
        assert_eq!(
            v,
            vec![
                BootstrapInstallation { name: "Maison".into(), host: "192.168.1.25".into(), port: 3000 },
                BootstrapInstallation { name: "Installation 2".into(), host: "192.168.1.40".into(), port: 3001 },
            ]
        );
    }
}
