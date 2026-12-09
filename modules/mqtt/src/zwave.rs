//! zwave-bridge, the Z-Wave controller that speaks MQTT: its devices come through the discovery
//! like any other, and its network is shown and managed as a gateway (`network.mesh`) with its
//! requests (`zwave/bridge/request/<name>`).

use breezone_module_sdk::{json, serde_json, DeviceInfo, Error, Result, State, Value};
use std::collections::BTreeMap;

pub const BASE: &str = "zwave";
pub const REFERENCE: &str = "zwave";

/// The topics to follow: the bridge's own and each node's record (not its values).
pub fn topics() -> Vec<String> {
    vec![format!("{BASE}/bridge/#"), format!("{BASE}/nodes/+")]
}

#[derive(Default)]
pub struct Bridge {
    online: bool,
    info: Option<Value>,
    nodes: BTreeMap<u64, Value>,
    topology: Option<Value>,
    scanning: bool,
    scanned_at: Option<i64>,
    adding: Option<&'static str>,
    add_error: Option<String>,
}

fn plain(payload: &[u8]) -> String {
    String::from_utf8_lossy(payload).trim().to_string()
}

impl Bridge {
    /// There is a bridge on this broker.
    pub fn present(&self) -> bool {
        self.info.is_some()
    }

    /// Takes in a message of the bridge; `None` when it is not one, else whether something changed.
    pub fn take(&mut self, topic: &str, payload: &[u8], now: i64) -> Option<bool> {
        let rest = topic.strip_prefix(BASE)?.strip_prefix('/')?;
        let json = || serde_json::from_slice::<Value>(payload).ok();
        Some(match rest {
            "bridge/state" => {
                let online = plain(payload) == "online";
                std::mem::replace(&mut self.online, online) != online
            }
            "bridge/info" => {
                let info = json();
                let changed = info != self.info;
                self.info = info;
                changed
            }
            "bridge/event" => {
                let event = json().unwrap_or_default();
                match event["event"].as_str() {
                    // Breezone gives the PIN with the request: asked again, it was not given.
                    Some("validate_dsk") => {
                        self.adding = Some("failed");
                        self.add_error = Some("PIN".into());
                        true
                    }
                    Some("security_failed") => {
                        self.add_error = event["reason"].as_str().map(str::to_string);
                        true
                    }
                    Some("node_removed") => event["node"].as_u64().is_some_and(|n| self.nodes.remove(&n).is_some()),
                    _ => false,
                }
            }
            "bridge/response/include" | "bridge/response/provision" => {
                let answer = json().unwrap_or_default();
                if answer["ok"] == true {
                    self.adding = Some("no");
                    self.add_error = answer["security_error"].as_str().map(str::to_string);
                } else if self.add_error.as_deref() != Some("PIN") {
                    self.adding = Some("failed");
                    self.add_error = answer["error"].as_str().map(str::to_string);
                }
                true
            }
            "bridge/response/topology" => {
                let answer = json().unwrap_or_default();
                self.scanning = false;
                if answer["ok"] == true {
                    self.topology = Some(answer);
                    self.scanned_at = Some(now);
                }
                true
            }
            _ => {
                let id: u64 = rest.strip_prefix("nodes/")?.parse().ok()?;
                match json() {
                    Some(node) if node.is_object() => self.nodes.insert(id, node.clone()).as_ref() != Some(&node),
                    _ => self.nodes.remove(&id).is_some(),
                }
            }
        })
    }

    /// A device of a node the bridge no longer has (excluded): its announcements stay behind.
    pub fn gone(&self, reference: &str) -> bool {
        let Some(home) = self.home() else { return false };
        let Some(rest) = reference.strip_prefix(&format!("zwave_{home}_")) else { return false };
        let node = rest.split('/').next().and_then(|n| n.parse::<u64>().ok());
        !self.nodes.is_empty() && node.is_some_and(|n| !self.nodes.contains_key(&n))
    }

    fn home(&self) -> Option<String> {
        let home = self.info.as_ref()?["home_id"].as_str()?.to_ascii_lowercase();
        Some(home)
    }

    fn controller(&self) -> u64 {
        self.info.as_ref().and_then(|i| i["node_id"].as_u64()).unwrap_or(1)
    }

    pub fn info(&self) -> DeviceInfo {
        breezone_module_sdk::device(REFERENCE, "other", &["gateway@1", "network.mesh@1"], "Z-Wave")
    }

    /// Whether a node answers: not dead.
    fn alive(node: &Value) -> bool {
        node["status"].as_str() != Some("dead")
    }

    /// The mesh: the controller as the hub, each node with the reference of its devices, and its
    /// links from the last topology (else the neighbours the records hold).
    fn mesh(&self) -> (Vec<Value>, Vec<Value>) {
        let home = self.home().unwrap_or_default();
        let controller = self.controller();
        let mut nodes = vec![json!({"id": controller.to_string(), "ref": null, "role": "hub", "network": "zwave", "online": self.online})];
        let listening: BTreeMap<u64, bool> = self
            .topology
            .as_ref()
            .and_then(|t| t["nodes"].as_array())
            .map(|list| list.iter().filter_map(|n| Some((n["id"].as_u64()?, n["listening"].as_bool().unwrap_or(false)))).collect())
            .unwrap_or_default();
        for (id, node) in self.nodes.iter().filter(|(id, _)| **id != controller) {
            let listens = listening.get(id).copied().unwrap_or_else(|| node["protocol"]["listening"].as_bool().unwrap_or(false));
            nodes.push(json!({"id": id.to_string(), "ref": format!("zwave_{home}_{id}"), "role": if listens { "router" } else { "end" },
                "network": "zwave", "online": Self::alive(node)}));
        }
        let mut links = vec![];
        let mut seen = std::collections::BTreeSet::new();
        let mut link = |a: u64, b: u64, strength: Option<&str>| {
            let key = (a.min(b), a.max(b));
            if a != b && seen.insert(key) {
                let mut l = json!({"source": a.to_string(), "target": b.to_string()});
                if let Some(s) = strength {
                    l["strength"] = json!(s);
                }
                links.push(l);
            }
        };
        match self.topology.as_ref().and_then(|t| t["nodes"].as_array()) {
            Some(list) => {
                for n in list {
                    let Some(id) = n["id"].as_u64() else { continue };
                    // The route of its last frame first: the path it really takes.
                    let hops: Vec<u64> = n["route"].as_array().map(|r| r.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
                    let strength = n["rssi"].as_i64().map(|r| {
                        if r >= -70 {
                            "strong"
                        } else if r >= -85 {
                            "medium"
                        } else {
                            "weak"
                        }
                    });
                    let mut from = controller;
                    for hop in hops {
                        link(from, hop, None);
                        from = hop;
                    }
                    link(from, id, strength);
                }
                for n in list {
                    let Some(id) = n["id"].as_u64() else { continue };
                    for b in n["neighbors"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                        link(id, b, None);
                    }
                }
            }
            None => {
                for (id, node) in &self.nodes {
                    for b in node["neighbors"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                        link(b.min(*id), b.max(*id), None);
                    }
                }
            }
        }
        (nodes, links)
    }

    pub fn state(&self) -> State {
        let controller = self.controller();
        let devices: Vec<&Value> = self.nodes.iter().filter(|(id, _)| **id != controller).map(|(_, n)| n).collect();
        let (nodes, links) = self.mesh();
        let mut s = json!({"online": self.online, "devices": devices.len(), "unavailable": devices.iter().filter(|n| !Self::alive(n)).count(),
            "nodes": nodes, "links": links, "scanning": self.scanning, "adding": self.adding.unwrap_or("no")});
        if let Some(at) = self.scanned_at {
            s["scanned_at"] = json!(at);
        }
        if let Some(e) = &self.add_error {
            s["add_error"] = json!(e);
        }
        s.as_object().cloned().unwrap_or_default()
    }

    /// The request of an action of `network.mesh`: its topic and payload.
    pub fn request(&mut self, action: &str, params: &State) -> Result<(String, String)> {
        let text = |k: &str| params.get(k).and_then(Value::as_str).map(str::trim).unwrap_or_default().to_string();
        let topic = |name: &str| format!("{BASE}/bridge/request/{name}");
        let (name, payload) = match action {
            "scan" => {
                self.scanning = true;
                ("topology", json!({}))
            }
            "add" => {
                let (name, payload) =
                    add_request(&text("code")).ok_or_else(|| Error::Invalid("give the 5 digits of the PIN, the text of the SmartStart QR code (90…), or nothing".into()))?;
                self.adding = Some("running");
                self.add_error = None;
                (name, payload)
            }
            "remove" => {
                let node: u64 = text("node").rsplit('_').next().and_then(|n| n.parse().ok()).ok_or_else(|| Error::Invalid("unknown node".into()))?;
                let dead = self.nodes.get(&node).is_some_and(|n| !Self::alive(n));
                // A dead node cannot answer an exclusion: the controller forgets it. Else the
                // device's button is pressed while the bridge listens.
                if dead {
                    ("remove_failed", json!({"node": node}))
                } else {
                    ("exclude", json!({}))
                }
            }
            _ => return Err(Error::Unsupported(format!("network.mesh.{action}"))),
        };
        Ok((topic(name), payload.to_string()))
    }
}

/// What the code typed asks: nothing (press the button), a PIN (S2), a SmartStart QR code or DSK.
fn add_request(code: &str) -> Option<(&'static str, Value)> {
    let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.is_empty() {
        return Some(("include", json!({"strategy": "requested"})));
    }
    if digits.len() == 5 && digits.bytes().all(|b| b.is_ascii_digit()) {
        return Some(("include", json!({"strategy": "requested", "pin": digits})));
    }
    if digits.starts_with("90") && digits.len() >= 52 && digits.bytes().all(|b| b.is_ascii_digit()) {
        return Some(("provision", json!({"qr": digits})));
    }
    let groups: Vec<&str> = digits.split('-').collect();
    if groups.len() == 8 && groups.iter().all(|g| g.len() == 5 && g.bytes().all(|b| b.is_ascii_digit())) {
        return Some(("provision", json!({"dsk": digits})));
    }
    None
}

#[cfg(test)]
pub(crate) fn add_of(code: &str) -> Option<(&'static str, Value)> {
    add_request(code)
}
