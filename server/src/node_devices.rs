//! Whole parts of the home shared between nodes (lights, shutters, energy…), and the devices a
//! node receives from another.
//!
//! The exposing node gives *parts*, those of the menu, each read-only or with control, and may limit
//! them to some rooms ([`Scope`]). Its snapshot then carries the devices of these parts
//! ([`FedDevice`]) and their rooms.
//!
//! The consuming node keeps one source per node ([`NODE_DRIVER`]): its driver ([`NodeDriver`])
//! describes and reads the devices of the node's last snapshot, and sends their actions to the
//! node, which checks them against the share. They are then devices like the others: pages,
//! routines, automations, the app. Each room received goes to a room of this server
//! ([`Received`]): a new one named « Node · Room » by default, an existing one, or nowhere.

use crate::db::{self, Db};
use crate::devices::DeviceView;
use crate::drivers::{Described, DeviceInfo, Driver, DriverError, DriverFuture, State};
use crate::federation::{FedSnapshot, NodeClient, NodeError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use tokio::sync::RwLock;

/// The driver of the source holding the devices another node shares.
pub const NODE_DRIVER: &str = "breezone.node";

/// The parts a share can give, in the order of the menu.
pub const PARTS: &[&str] = &["climate", "energy", "solar", "lights", "shutters", "ventilation", "charging", "cameras", "other", ACCOUNTS];

/// The part that gives no device but what the accounts of the home read: the Linky readings and the
/// price of the electricity of the installations shared. Read only: they are set where they belong.
pub const ACCOUNTS: &str = "accounts";

/// The part a type of device (see [`crate::devices::type_of`]) belongs to.
pub fn part_of(device_type: &str) -> &'static str {
    match device_type {
        "climate" => "climate",
        "energy" | "battery" => "energy",
        "solar" => "solar",
        "light" => "lights",
        "shutter" | "window" | "door" => "shutters",
        "ventilation" | "room-air" => "ventilation",
        "charger" => "charging",
        "camera" => "cameras",
        _ => "other",
    }
}

/// A part given by a share, read-only ("read") or with control ("control").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharePart {
    pub part: String,
    pub permission: String,
}

/// What a share gives.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scope {
    pub parts: Vec<SharePart>,
    /// The rooms it is limited to; `None`: every room.
    pub rooms: Option<Vec<i64>>,
    /// A share made before the parts: its installations only, with its permission.
    pub legacy: bool,
}

impl Scope {
    pub fn of(share: &db::Share) -> Scope {
        match share.parts.as_deref() {
            None => Scope { parts: vec![SharePart { part: "climate".into(), permission: share.permission.clone() }], rooms: None, legacy: true },
            Some(json) => Scope { parts: serde_json::from_str(json).unwrap_or_default(), rooms: share.rooms.as_deref().and_then(|r| serde_json::from_str(r).ok()), legacy: false },
        }
    }

    pub fn permission(&self, part: &str) -> Option<&str> {
        self.parts.iter().find(|p| p.part == part).map(|p| p.permission.as_str())
    }

    pub fn in_rooms(&self, room: Option<i64>) -> bool {
        self.rooms.as_ref().is_none_or(|rooms| room.is_some_and(|r| rooms.contains(&r)))
    }
}

/// The parts asked for a share, checked: known parts and permissions, each once, in menu order.
pub fn checked_parts(parts: &[SharePart]) -> Result<Vec<SharePart>, String> {
    let mut out: Vec<SharePart> = vec![];
    for p in parts {
        if !PARTS.contains(&p.part.as_str()) {
            return Err(format!("unknown part: {}", p.part));
        }
        if !["read", "control"].contains(&p.permission.as_str()) {
            return Err(format!("permission of {}: read or control", p.part));
        }
        out.retain(|o| o.part != p.part);
        let permission = if p.part == ACCOUNTS { "read".to_string() } else { p.permission.clone() };
        out.push(SharePart { part: p.part.clone(), permission });
    }
    out.sort_by_key(|p| PARTS.iter().position(|x| *x == p.part));
    Ok(out)
}

/// A device of a module, as a node shares it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FedDevice {
    /// Its id on the exposing node.
    pub id: i64,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub traits: Vec<String>,
    /// Its room on the exposing node.
    #[serde(default)]
    pub room_id: Option<i64>,
    pub part: String,
    /// The share lets the other node drive it.
    #[serde(default)]
    pub control: bool,
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub state: Value,
}

/// A room of the exposing node, as its devices are shared.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FedRoom {
    pub id: i64,
    pub name: String,
}

/// The devices of the modules a share gives, among every device of this node. The devices this
/// node itself receives from others are not shared again (no loops).
pub fn shared_devices(scope: &Scope, devices: &[DeviceView]) -> Vec<FedDevice> {
    if scope.legacy {
        return vec![];
    }
    devices
        .iter()
        .filter(|d| d.installation_id.is_none() && d.source != NODE_DRIVER)
        .filter_map(|d| {
            let part = part_of(crate::devices::type_of(&d.kind, &d.traits));
            let permission = scope.permission(part)?;
            scope.in_rooms(d.room_id).then(|| FedDevice {
                id: d.id,
                name: d.name.clone(),
                kind: d.kind.clone(),
                traits: d.traits.clone(),
                room_id: d.room_id,
                part: part.to_string(),
                control: permission == "control",
                available: d.available,
                state: d.state.clone(),
            })
        })
        .collect()
}

/// The room of each Airzone zone here, by (installation, system, zone).
pub fn zone_rooms(devices: &[DeviceView]) -> HashMap<(i64, i64, i64), Option<i64>> {
    devices
        .iter()
        .filter_map(|d| {
            let inst = d.installation_id?;
            Some(((inst, d.reference["system_id"].as_i64()?, d.reference["zone_id"].as_i64()?), d.room_id))
        })
        .collect()
}

// ---------------------------------------------------------------------------------------
// Consuming node
// ---------------------------------------------------------------------------------------

/// Where a room received from a node goes on this server.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomChoice {
    /// A room of its own, named « Node · Room » (made when needed).
    #[default]
    New,
    /// Its devices are not shown.
    Hidden,
    /// An existing room of this server.
    Room(i64),
}

/// What this server shows of what a node shares (`nodes.received`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Received {
    /// Parts not shown here.
    #[serde(default)]
    pub hidden_parts: Vec<String>,
    /// Where each room of the node goes (its id there); a room not listed gets one of its own.
    #[serde(default)]
    pub rooms: BTreeMap<i64, RoomChoice>,
}

impl Received {
    pub fn of(json: Option<&str>) -> Received {
        json.and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default()
    }

    pub fn room(&self, remote: i64) -> RoomChoice {
        self.rooms.get(&remote).copied().unwrap_or_default()
    }

    pub fn shows(&self, d: &FedDevice) -> bool {
        !self.hidden_parts.contains(&d.part) && d.room_id.is_none_or(|r| self.room(r) != RoomChoice::Hidden)
    }
}

/// What a node shares with this one, as last read.
#[derive(Debug, Clone, Default)]
pub struct Inbound {
    pub name: String,
    pub client: Option<NodeClient>,
    pub parts: Vec<SharePart>,
    pub devices: Vec<FedDevice>,
    pub rooms: Vec<FedRoom>,
    pub online: bool,
    pub received: Received,
    pub source_id: Option<i64>,
    /// Grows at every change, for the source to be read again at once.
    pub version: u64,
}

impl Inbound {
    pub fn visible(&self) -> impl Iterator<Item = &FedDevice> {
        self.devices.iter().filter(|d| self.received.shows(d))
    }

    /// Whether the node shares what its accounts read and this server shows it.
    pub fn shows_accounts(&self) -> bool {
        self.parts.iter().any(|p| p.part == ACCOUNTS) && !self.received.hidden_parts.iter().any(|p| p == ACCOUNTS)
    }
}

/// The devices every node shares with this one: written by the hub as the nodes answer, read by
/// the sources of these nodes ([`NodeDriver`]).
#[derive(Debug, Default)]
pub struct NodeDevices {
    nodes: RwLock<HashMap<i64, Inbound>>,
}

impl NodeDevices {
    /// The nodes as stored (after a change of their list, address or choices).
    pub async fn set_nodes(&self, nodes: Vec<(db::Node, Option<NodeClient>)>) {
        let mut map = self.nodes.write().await;
        map.retain(|id, _| nodes.iter().any(|(n, _)| n.id == *id));
        for (n, client) in nodes {
            let received = Received::of(n.received.as_deref());
            let e = map.entry(n.id).or_default();
            if e.received != received || e.name != n.name {
                e.version += 1;
            }
            e.name = n.name;
            e.client = client;
            e.received = received;
            e.source_id = n.source_id;
        }
    }

    /// What the node answered.
    pub async fn answered(&self, node_id: i64, snap: &FedSnapshot) {
        let mut map = self.nodes.write().await;
        let Some(e) = map.get_mut(&node_id) else { return };
        if !e.online || e.devices != snap.devices || e.rooms != snap.rooms || e.parts != snap.parts {
            e.version += 1;
        }
        e.online = true;
        e.parts = snap.parts.clone();
        e.devices = snap.devices.clone();
        e.rooms = snap.rooms.clone();
    }

    pub async fn unreachable(&self, node_id: i64) {
        if let Some(e) = self.nodes.write().await.get_mut(&node_id).filter(|e| e.online) {
            e.online = false;
            e.version += 1;
        }
    }

    pub async fn set_source(&self, node_id: i64, source_id: i64) {
        if let Some(e) = self.nodes.write().await.get_mut(&node_id) {
            e.source_id = Some(source_id);
        }
    }

    pub async fn get(&self, node_id: i64) -> Option<Inbound> {
        self.nodes.read().await.get(&node_id).cloned()
    }

    /// The node of each source holding devices a node shares: source id → node id.
    pub async fn sources(&self) -> HashMap<i64, i64> {
        self.nodes.read().await.iter().filter_map(|(id, n)| Some((n.source_id?, *id))).collect()
    }

    pub async fn all(&self) -> Vec<(i64, Inbound)> {
        let mut out: Vec<(i64, Inbound)> = self.nodes.read().await.iter().map(|(id, n)| (*id, n.clone())).collect();
        out.sort_by_key(|(id, _)| *id);
        out
    }
}

/// The driver of a node's source: its devices are those of the node's last snapshot.
pub struct NodeDriver {
    pub node_id: i64,
    pub nodes: Arc<NodeDevices>,
}

impl NodeDriver {
    async fn node(&self) -> Result<Inbound, DriverError> {
        self.nodes.get(self.node_id).await.ok_or_else(|| DriverError::Unreachable("node removed".into()))
    }
}

impl Driver for NodeDriver {
    fn describe(&self) -> DriverFuture<'_, Described> {
        Box::pin(async move {
            let n = self.node().await?;
            Ok(Described {
                model: format!("Breezone · {}", n.name),
                firmware: None,
                identity: None,
                devices: n.visible().map(|d| DeviceInfo { reference: d.id.to_string(), kind: d.kind.clone(), traits: d.traits.clone(), name: d.name.clone() }).collect(),
            })
        })
    }

    fn read(&self) -> DriverFuture<'_, HashMap<String, State>> {
        Box::pin(async move {
            let n = self.node().await?;
            if !n.online {
                return Err(DriverError::Unreachable(format!("« {} » ne répond pas", n.name)));
            }
            Ok(n.visible().filter(|d| d.available).map(|d| (d.id.to_string(), d.state.as_object().cloned().unwrap_or_default())).collect())
        })
    }

    fn act<'a>(&'a self, reference: &'a str, trait_name: &'a str, action: &'a str, params: &'a State) -> DriverFuture<'a, ()> {
        Box::pin(async move {
            let n = self.node().await?;
            let d = n.visible().find(|d| d.id.to_string() == reference).ok_or_else(|| DriverError::Unreachable(format!("{reference}: no longer shared")))?;
            if !d.control {
                return Err(DriverError::Unsupported(format!("« {} » partage « {} » en lecture seule", n.name, d.name)));
            }
            let client = n.client.as_ref().ok_or_else(|| DriverError::Unreachable(format!("clé du nœud « {} » illisible : ajoutez-le de nouveau", n.name)))?;
            let input = json!({ "trait": trait_name, "action": action, "params": params });
            client.act(d.id, &input, "").await.map(|_| ()).map_err(|e| match e {
                NodeError::Rejected { status: 400, message } => DriverError::Invalid(message.current()),
                NodeError::Rejected { status: 403 | 404 | 422, message } => DriverError::Unsupported(message.current()),
                other => DriverError::Unreachable(other.text().current()),
            })
        })
    }

    /// The picture of a camera, asked of the node that shares it.
    fn picture<'a>(&'a self, reference: &'a str) -> DriverFuture<'a, (Vec<u8>, &'static str)> {
        Box::pin(async move {
            let n = self.node().await?;
            let d = n.visible().find(|d| d.id.to_string() == reference).ok_or_else(|| DriverError::Unreachable(format!("{reference}: no longer shared")))?;
            let client = n.client.as_ref().ok_or_else(|| DriverError::Unreachable(format!("clé du nœud « {} » illisible : ajoutez-le de nouveau", n.name)))?;
            let (bytes, kind) = client.picture(d.id).await.map_err(|e| match e {
                NodeError::Rejected { status: 404 | 409, message } => DriverError::Unsupported(message.current()),
                other => DriverError::Unreachable(other.text().current()),
            })?;
            let kind = match kind.split(';').next().unwrap_or_default().trim() {
                "image/png" => "image/png",
                "image/webp" => "image/webp",
                "image/gif" => "image/gif",
                _ => "image/jpeg",
            };
            Ok((bytes, kind))
        })
    }

    fn describe_each_read(&self) -> bool {
        true
    }
}

/// Puts the devices of a node's source in the rooms chosen for them, and drops those no longer
/// shown (hidden, or no longer shared). A device already in a room stays there (it may have been
/// moved by hand), unless `replace`: the choices of rooms just changed.
pub async fn settle(db: &Db, node: &Inbound, source_id: i64, replace: bool) -> sqlx::Result<()> {
    let rows: Vec<db::Device> = db::list_devices(db).await?.into_iter().filter(|d| d.source_id == Some(source_id)).collect();
    let visible: HashMap<String, &FedDevice> = node.visible().map(|d| (d.id.to_string(), d)).collect();
    let gone: Vec<String> = rows.iter().filter_map(|r| r.source_ref.split_once('/').map(|(_, x)| x.to_string())).filter(|x| !visible.contains_key(x)).collect();
    // Only what the node answered says what it no longer shares.
    if node.online && !gone.is_empty() {
        db::delete_source_devices(db, source_id, &gone).await?;
    }
    let mut rooms = db::list_rooms(db).await?;
    for row in rows {
        let Some(d) = row.source_ref.split_once('/').and_then(|(_, x)| visible.get(x)) else { continue };
        if row.room_id.is_some() && !replace {
            continue;
        }
        let target = match d.room_id {
            None => None,
            Some(remote) => match node.received.room(remote) {
                RoomChoice::Hidden => continue,
                RoomChoice::Room(id) if rooms.iter().any(|r| r.id == id) => Some(id),
                // Its own room (or the chosen one is gone).
                _ => {
                    let Some(remote_name) = node.rooms.iter().find(|r| r.id == remote).map(|r| r.name.clone()) else { continue };
                    let name = format!("{} · {}", node.name, remote_name);
                    match rooms.iter().find(|r| r.name == name) {
                        Some(r) => Some(r.id),
                        None => {
                            let position = rooms.iter().map(|r| r.position).max().unwrap_or(0) + 1;
                            let room = db::insert_room(db, &name, position).await?;
                            let id = room.id;
                            rooms.push(room);
                            Some(id)
                        }
                    }
                }
            },
        };
        if row.room_id != target {
            db::update_device(db, row.id, row.name.as_deref(), target, row.position).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: i64, part: &str, room: Option<i64>) -> FedDevice {
        FedDevice { id, name: format!("d{id}"), kind: "light".into(), traits: vec![], room_id: room, part: part.into(), control: true, available: true, state: Value::Null }
    }

    #[test]
    fn every_type_of_device_belongs_to_a_part() {
        for t in crate::devices::TYPES {
            assert!(PARTS.contains(&part_of(t)), "{t}");
        }
        assert_eq!(part_of("shutter"), "shutters");
        assert_eq!(part_of("switch"), "other");
    }

    #[test]
    fn the_parts_of_a_share_are_known_once_and_in_menu_order() {
        let p = |part: &str, permission: &str| SharePart { part: part.into(), permission: permission.into() };
        let parts = checked_parts(&[p("shutters", "read"), p("lights", "control"), p("shutters", "control")]).unwrap();
        assert_eq!(parts, vec![p("lights", "control"), p("shutters", "control")]);
        assert!(checked_parts(&[p("garden", "read")]).is_err());
        assert!(checked_parts(&[p("lights", "admin")]).is_err());
    }

    #[test]
    fn what_the_accounts_read_is_shared_read_only() {
        let p = |part: &str, permission: &str| SharePart { part: part.into(), permission: permission.into() };
        assert_eq!(checked_parts(&[p(ACCOUNTS, "control"), p("climate", "read")]).unwrap(), vec![p("climate", "read"), p(ACCOUNTS, "read")]);
    }

    #[test]
    fn a_share_made_before_the_parts_gives_its_installations_only() {
        let scope = Scope::of(&legacy_share());
        assert!(scope.legacy);
        assert_eq!(scope.permission("climate"), Some("control"));
        assert_eq!(scope.permission("lights"), None);
        assert!(shared_devices(&scope, &[]).is_empty());
    }

    fn legacy_share() -> db::Share {
        db::Share {
            id: 1,
            label: "x".into(),
            key_hash: String::new(),
            permission: "control".into(),
            expires_at: None,
            created_at: 0,
            created_by: None,
            remote_node_id: None,
            remote_name: None,
            last_seen: None,
            last_address: None,
            status: "active".into(),
            pairing_expires_at: None,
            remote_public_key: None,
            requested_at: None,
            reciprocal: false,
            remote_url: None,
            remote_shares_back: false,
            peer_caps: None,
            peer_caps_at: None,
            parts: None,
            rooms: None,
        }
    }

    #[test]
    fn a_share_limited_to_rooms_leaves_out_the_devices_of_no_room() {
        let scope = Scope { parts: vec![], rooms: Some(vec![2]), legacy: false };
        assert!(scope.in_rooms(Some(2)));
        assert!(!scope.in_rooms(Some(3)));
        assert!(!scope.in_rooms(None));
        assert!(Scope::default().in_rooms(None));
    }

    #[test]
    fn the_receiving_node_hides_parts_and_rooms() {
        let mut r = Received::default();
        assert!(r.shows(&device(1, "lights", Some(4))));
        r.hidden_parts.push("energy".into());
        r.rooms.insert(4, RoomChoice::Hidden);
        assert!(!r.shows(&device(1, "lights", Some(4))));
        assert!(!r.shows(&device(2, "energy", None)));
        assert!(r.shows(&device(3, "lights", None)));
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(Received::of(Some(&json)), r);
        assert_eq!(Received::of(Some("{\"rooms\":{\"5\":{\"room\":9}}}")).room(5), RoomChoice::Room(9));
    }
}
