//! What a user may see, drive and change.
//!
//! Administrators of the server see, drive and change everything. A user (role "user") is given
//! rights home by home: this server, and each other Breezone server it receives (a node). In a
//! home, a grant gives everything, a part of the menu (the parts of the shares between servers:
//! climate, lights, shutters…) or a room, "read" or "control" — the most a grant gives wins —
//! and a grant on one device decides for it ("none" hides it from its part or its room). The
//! zones of Airzone are devices of the part "climate" like the others.
//!
//! An Airzone installation is seen by who sees one of its zones (or the whole climate of its home).
//! Driving the climate of the home (or every zone of an installation) also gives its Airzone
//! schedules and the names and groups of its zones; "admin" on the home or on its climate also its
//! settings. Creating and changing routines and automations is a right of the home, with the
//! devices driven there. Configuring the devices (names, rooms, roles) stays with the
//! administrators.

use crate::auth::AuthUser;
use crate::db::{self, Db, DeviceGrant, UserRights};
use crate::error::{ApiError, ApiResult};
use crate::hub::{InstallationUserRights, InstallationView};
use crate::node_devices::part_of;
use crate::routines::{Action, Scope};
use crate::timers::Target;
use std::collections::HashMap;

const READ: u8 = 1;
const CONTROL: u8 = 2;
const ADMIN: u8 = 3;

/// This server, as a home.
pub const LOCAL_HOME: i64 = 0;

#[derive(Debug, Clone, Default)]
pub struct Access {
    admin: bool,
    grants: Vec<DeviceGrant>,
    /// Homes where routines and automations may be changed.
    routines: Vec<i64>,
    /// Home of each device (absent: this server).
    homes: HashMap<i64, i64>,
    /// Home of each installation.
    installations: HashMap<i64, i64>,
    /// The zones as devices, by (installation, system, zone).
    zones: HashMap<(i64, i64, i64), ModuleDevice>,
}

/// A device (a zone too), as an access to it is judged: its room and its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleDevice {
    /// 0 for a group of devices (of a type, in a room), judged in this server's home.
    pub id: i64,
    pub room_id: Option<i64>,
    /// See `devices::type_of`.
    pub kind: &'static str,
}

/// An installation given to a user, as the clients up to 0.17 read it in `/api/me`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct InstallationEntry {
    pub installation_id: i64,
    /// "read" | "control" | "admin"
    pub permission: &'static str,
    pub rights: UserRights,
}

impl Access {
    pub async fn of(db: &Db, user: &AuthUser) -> sqlx::Result<Access> {
        Self::for_role(db, user.id, &user.role).await
    }

    pub async fn for_role(db: &Db, user_id: i64, role: &str) -> sqlx::Result<Access> {
        if role == "admin" {
            return Ok(Access { admin: true, ..Default::default() });
        }
        let grants = db::user_grants(db, user_id).await?;
        let routines = db::user_routine_homes(db, user_id).await?;
        let installations = db::installation_homes(db).await?.into_iter().collect();
        let (mut homes, mut zones) = (HashMap::new(), HashMap::new());
        for (id, source_ref, installation_id, room_id, home) in db::device_homes(db).await? {
            if home != LOCAL_HOME {
                homes.insert(id, home);
            }
            let parts: Vec<&str> = source_ref.split('/').collect();
            if let (Some(i), [_, system, zone]) = (installation_id, parts.as_slice()) {
                if let (Ok(system), Ok(zone)) = (system.parse(), zone.parse()) {
                    zones.insert((i, system, zone), ModuleDevice { id, room_id, kind: "climate" });
                }
            }
        }
        Ok(Self::new(grants, routines, homes, installations, zones))
    }

    /// For a user given these (the tests build it so).
    pub fn new(grants: Vec<DeviceGrant>, routines: Vec<i64>, homes: HashMap<i64, i64>, installations: HashMap<i64, i64>, zones: HashMap<(i64, i64, i64), ModuleDevice>) -> Access {
        Access { admin: false, grants, routines, homes, installations, zones }
    }

    fn grant_level(g: &DeviceGrant) -> u8 {
        match g.permission.as_str() {
            "admin" => ADMIN,
            "control" => CONTROL,
            "none" => 0,
            _ => READ,
        }
    }

    /// The home a device belongs to.
    pub fn device_home(&self, id: i64) -> i64 {
        self.homes.get(&id).copied().unwrap_or(LOCAL_HOME)
    }

    /// The home an installation belongs to.
    pub fn installation_home(&self, installation_id: i64) -> i64 {
        self.installations.get(&installation_id).copied().unwrap_or(LOCAL_HOME)
    }

    /// 0: nothing, 1: read, 2: control, 3: admin. A grant on the device itself decides (it may
    /// hide it from its part or its room); else the most a grant of its home gives.
    fn level(&self, d: &ModuleDevice) -> u8 {
        if self.admin {
            return ADMIN;
        }
        let home = self.device_home(d.id);
        if d.id != 0 {
            let id = d.id.to_string();
            if let Some(g) = self.grants.iter().find(|g| g.home == home && g.scope == "device" && g.reference == id) {
                return Self::grant_level(g);
            }
        }
        let part = part_of(d.kind);
        self.grants
            .iter()
            .filter(|g| g.home == home)
            .filter(|g| match g.scope.as_str() {
                "all" => true,
                "part" => g.reference == part,
                "room" => d.room_id.is_some_and(|r| r.to_string() == g.reference),
                _ => false,
            })
            .map(Self::grant_level)
            .max()
            .unwrap_or(0)
    }

    /// What the whole climate of the installation's home gives.
    fn climate_level(&self, installation_id: i64) -> u8 {
        if self.admin {
            return ADMIN;
        }
        let home = self.installation_home(installation_id);
        self.grants.iter().filter(|g| g.home == home && (g.scope == "all" || (g.scope == "part" && g.reference == "climate"))).map(Self::grant_level).max().unwrap_or(0)
    }

    fn zone_level(&self, installation_id: i64, system_id: i64, zone_id: i64) -> u8 {
        match self.zones.get(&(installation_id, system_id, zone_id)) {
            Some(d) => self.level(d),
            // Not recorded yet: what the climate of its home gives.
            None => self.climate_level(installation_id),
        }
    }

    fn zones_of(&self, installation_id: i64) -> impl Iterator<Item = &ModuleDevice> {
        self.zones.iter().filter(move |((i, _, _), _)| *i == installation_id).map(|(_, d)| d)
    }

    /// The most the user has on the installation: its climate or one of its zones.
    fn installation_level(&self, installation_id: i64) -> u8 {
        self.zones_of(installation_id).map(|d| self.level(d)).chain([self.climate_level(installation_id)]).max().unwrap_or(0)
    }

    /// Drives every zone of the installation (its climate, or each zone given; none hidden).
    fn controls_all_zones(&self, installation_id: i64) -> bool {
        if self.admin {
            return true;
        }
        let mut zones = self.zones_of(installation_id).peekable();
        let some = self.climate_level(installation_id) >= CONTROL || zones.peek().is_some();
        some && zones.all(|d| self.level(d) >= CONTROL)
    }

    fn changes_routines(&self, home: i64) -> bool {
        self.admin || self.routines.contains(&home)
    }

    pub fn can_view_module(&self, d: &ModuleDevice) -> bool {
        self.level(d) >= READ
    }

    pub fn can_control_module(&self, d: &ModuleDevice) -> bool {
        self.level(d) >= CONTROL
    }

    /// 404 for a device the user cannot see, 403 for one they only see.
    pub fn control_module(&self, d: &ModuleDevice) -> ApiResult<()> {
        match self.level(d) {
            0 => Err(ApiError::not_found("device not found")),
            READ => Err(ApiError::forbidden("vous avez accès à cet appareil en lecture seule")),
            _ => Ok(()),
        }
    }

    /// Sees the devices of a type wherever they are (the energy page: "energy" or "solar").
    pub fn sees_type(&self, kind: &str) -> bool {
        let part = part_of(kind);
        self.admin || self.grants.iter().any(|g| g.scope == "all" || (g.scope == "part" && g.reference == part))
    }

    pub fn is_admin(&self) -> bool {
        self.admin
    }

    pub fn can_view(&self, installation_id: i64) -> bool {
        self.admin || self.installation_level(installation_id) >= READ
    }

    /// Drives at least one zone of the installation.
    pub fn can_control(&self, installation_id: i64) -> bool {
        self.admin || self.installation_level(installation_id) >= CONTROL
    }

    /// Administrator of the server, or of the climate of the installation's home.
    pub fn manages(&self, installation_id: i64) -> bool {
        self.climate_level(installation_id) >= ADMIN
    }

    /// Administrator of the server or of at least one home's climate.
    pub fn manages_any(&self) -> bool {
        self.admin || self.grants.iter().any(|g| g.permission == "admin")
    }

    /// What the user may change on this installation, besides driving it.
    pub fn rights(&self, installation_id: i64) -> InstallationUserRights {
        if self.manages(installation_id) {
            return InstallationUserRights { zones: true, routines: true, schedules: true, admin: true };
        }
        let all = self.controls_all_zones(installation_id);
        let routines = self.can_control(installation_id) && self.changes_routines(self.installation_home(installation_id));
        InstallationUserRights { zones: all, routines, schedules: all, admin: false }
    }

    /// What the user may change somewhere (for the clients up to 0.7.0, which read it from
    /// `/api/me`).
    pub fn any_rights(&self) -> UserRights {
        if self.admin {
            return UserRights::default();
        }
        let all: Vec<InstallationUserRights> = self.installations.keys().filter(|i| self.can_view(**i)).map(|i| self.rights(*i)).collect();
        UserRights { zones: all.iter().any(|r| r.zones), routines: all.iter().any(|r| r.routines), schedules: all.iter().any(|r| r.schedules) }
    }

    /// The installations the user sees, as the clients up to 0.17 read them (`None`: all,
    /// administrator).
    pub fn entries(&self) -> Option<Vec<InstallationEntry>> {
        let ids = self.visible()?;
        Some(
            ids.into_iter()
                .map(|id| {
                    let permission = match (self.manages(id), self.can_control(id)) {
                        (true, _) => "admin",
                        (false, true) => "control",
                        (false, false) => "read",
                    };
                    let r = self.rights(id);
                    InstallationEntry { installation_id: id, permission, rights: UserRights { zones: r.zones, routines: r.routines, schedules: r.schedules } }
                })
                .collect(),
        )
    }

    /// Visible installations (`None` = all).
    pub fn visible(&self) -> Option<Vec<i64>> {
        (!self.admin).then(|| {
            let mut ids: Vec<i64> = self.installations.keys().copied().filter(|i| self.can_view(*i)).collect();
            ids.sort_unstable();
            ids
        })
    }

    /// 404 for an installation the user cannot see (its existence is not revealed).
    pub fn view(&self, installation_id: i64) -> ApiResult<()> {
        if self.can_view(installation_id) {
            Ok(())
        } else {
            Err(ApiError::not_found("installation not found"))
        }
    }

    /// Driving the whole installation (all its zones, its Airzone schedules).
    pub fn control(&self, installation_id: i64) -> ApiResult<()> {
        self.view(installation_id)?;
        if self.admin || self.controls_all_zones(installation_id) {
            Ok(())
        } else {
            Err(ApiError::forbidden("vous avez accès à cette installation en lecture seule"))
        }
    }

    /// Driving one zone: 404 for a zone the user cannot see, 403 for one they only see.
    pub fn control_zone(&self, installation_id: i64, system_id: i64, zone_id: i64) -> ApiResult<()> {
        self.view(installation_id)?;
        match self.zone_level(installation_id, system_id, zone_id) {
            0 => Err(ApiError::not_found("zone not found")),
            READ => Err(ApiError::forbidden("vous avez accès à cette zone en lecture seule")),
            _ => Ok(()),
        }
    }

    pub fn can_view_zone(&self, installation_id: i64, system_id: i64, zone_id: i64) -> bool {
        self.zone_level(installation_id, system_id, zone_id) >= READ
    }

    /// 404 for a zone the user cannot see.
    pub fn view_zone(&self, installation_id: i64, system_id: i64, zone_id: i64) -> ApiResult<()> {
        if self.can_view_zone(installation_id, system_id, zone_id) {
            Ok(())
        } else {
            Err(ApiError::not_found("zone not found"))
        }
    }

    pub fn control_actions(&self, actions: &[Action]) -> ApiResult<()> {
        actions.iter().try_for_each(|a| self.control_zone(a.installation_id, a.system_id, a.zone_id))
    }

    /// Renaming or regrouping the zones of an installation.
    pub fn edit_zones(&self, installation_id: i64) -> ApiResult<()> {
        self.view(installation_id)?;
        Self::allowed(self.rights(installation_id).zones, "vous n'avez pas le droit de renommer ni de regrouper les zones")
    }

    /// Driving what a routine drives: each zone and device needs the right to drive it (a device no
    /// longer there: an administrator).
    pub fn control_scopes(&self, scopes: &[Scope]) -> ApiResult<()> {
        scopes.iter().try_for_each(|s| match s {
            Scope::Zone(i, system, zone) => self.control_zone(*i, *system, *zone),
            Scope::Module(d) => self.control_module(d),
            Scope::Gone if self.admin => Ok(()),
            Scope::Gone => Err(ApiError::forbidden("administrators only")),
        })
    }

    /// Creating, changing or deleting a routine or an automation that drives these: driving them,
    /// with the right to change the routines of their homes.
    pub fn edit_routine(&self, scopes: &[Scope]) -> ApiResult<()> {
        self.control_scopes(scopes)?;
        scopes.iter().try_for_each(|s| {
            let home = match s {
                Scope::Zone(i, _, _) => self.installation_home(*i),
                Scope::Module(d) => self.device_home(d.id),
                Scope::Gone => return Ok(()),
            };
            Self::allowed(self.changes_routines(home), "vous n'avez pas le droit de modifier les routines")
        })
    }

    /// Creating, changing or deleting an Airzone schedule of an installation (control is checked
    /// by the caller).
    pub fn edit_schedules(&self, installation_id: i64) -> ApiResult<()> {
        Self::allowed(self.rights(installation_id).schedules, "vous n'avez pas le droit de modifier les programmations")
    }

    /// Changing the settings of an installation (address, Airzone link, deletion).
    pub fn manage(&self, installation_id: i64) -> ApiResult<()> {
        self.view(installation_id)?;
        Self::allowed(self.manages(installation_id), "administrator role required")
    }

    fn allowed(right: bool, refusal: &str) -> ApiResult<()> {
        if right {
            Ok(())
        } else {
            Err(ApiError::forbidden(refusal))
        }
    }

    /// "All installations" is reserved to administrators (it would include the others').
    pub fn control_target(&self, target: &Target) -> ApiResult<()> {
        match target {
            Target::Zone { installation_id, system_id, zone_id } => self.control_zone(*installation_id, *system_id, *zone_id),
            _ => match target.installation_id() {
                Some(id) => self.control(id),
                None if self.admin => Ok(()),
                None => Err(ApiError::forbidden("choisissez une installation : « toutes » est réservé aux administrateurs")),
            },
        }
    }

    pub fn sees_target(&self, target: &Target) -> bool {
        match target {
            Target::Zone { installation_id, system_id, zone_id } => self.can_view_zone(*installation_id, *system_id, *zone_id),
            _ => target.installation_id().map_or(self.admin, |id| self.can_view(id)),
        }
    }

    /// The installation as this user sees it: only the zones they see, each controllable when
    /// they drive it, with what they may change.
    pub fn apply(&self, mut view: InstallationView) -> InstallationView {
        let id = view.id;
        if !self.admin {
            view.zones.retain(|z| self.can_view_zone(id, z.system_id, z.zone_id));
            for z in &mut view.zones {
                z.controllable = view.controllable && self.zone_level(id, z.system_id, z.zone_id) >= CONTROL;
            }
        }
        view.controllable = view.controllable && self.can_control(id);
        view.rights = self.rights(id);
        view
    }

    /// Installations this user can see, adapted to their permission.
    pub fn filter(&self, views: Vec<InstallationView>) -> Vec<InstallationView> {
        views.into_iter().filter(|i| self.can_view(i.id)).map(|i| self.apply(i)).collect()
    }

    /// Sees everything a routine drives.
    pub fn sees_scopes(&self, scopes: &[Scope]) -> bool {
        scopes.iter().all(|s| match s {
            Scope::Zone(i, system, zone) => self.can_view_zone(*i, *system, *zone),
            Scope::Module(d) => self.can_view_module(d),
            Scope::Gone => self.admin,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant(home: i64, scope: &str, reference: &str, permission: &str) -> DeviceGrant {
        DeviceGrant { home, scope: scope.into(), reference: reference.into(), permission: permission.into() }
    }

    /// This server (home 0): installation 1 with zones 11 (room 5) and 12; a lamp 20 in room 5.
    /// A node (home 7): installation 2 with zone 31; a lamp 40.
    fn access(grants: Vec<DeviceGrant>, routines: Vec<i64>) -> Access {
        let zones = HashMap::from([
            ((1, 1, 1), ModuleDevice { id: 11, room_id: Some(5), kind: "climate" }),
            ((1, 1, 2), ModuleDevice { id: 12, room_id: None, kind: "climate" }),
            ((2, 1, 1), ModuleDevice { id: 31, room_id: None, kind: "climate" }),
        ]);
        Access::new(grants, routines, HashMap::from([(31, 7), (40, 7)]), HashMap::from([(1, 0), (2, 7)]), zones)
    }

    const LAMP: ModuleDevice = ModuleDevice { id: 20, room_id: Some(5), kind: "light" };
    const NODE_LAMP: ModuleDevice = ModuleDevice { id: 40, room_id: Some(5), kind: "light" };

    #[test]
    fn a_part_gives_its_devices_of_this_home_only() {
        let a = access(vec![grant(0, "part", "lights", "control")], vec![]);
        assert!(a.can_control_module(&LAMP));
        assert!(!a.can_view_module(&NODE_LAMP), "nothing of another home");
        assert!(!a.can_view(1), "no zone given");
        assert!(!a.can_view(2));
    }

    #[test]
    fn zones_are_devices_of_the_climate() {
        let a = access(vec![grant(0, "device", "11", "control"), grant(0, "device", "12", "read")], vec![]);
        assert!(a.can_view(1) && a.can_control(1));
        assert!(a.control_zone(1, 1, 1).is_ok());
        assert_eq!(a.control_zone(1, 1, 2).unwrap_err().status, axum::http::StatusCode::FORBIDDEN);
        assert!(a.control(1).is_err(), "the whole installation needs every zone");
        assert!(!a.rights(1).schedules && !a.rights(1).zones);
        assert!(!a.can_view(2), "the node's installation stays hidden");

        let climate = access(vec![grant(0, "part", "climate", "control")], vec![]);
        assert!(climate.control(1).is_ok());
        assert!(climate.rights(1).schedules && climate.rights(1).zones, "driving the climate gives the schedules and the zones' names");
        assert!(!climate.rights(1).admin);
        assert!(!climate.can_view(2));
        assert!(!climate.can_view_module(&LAMP));
    }

    #[test]
    fn a_room_gives_its_zones_and_devices() {
        let a = access(vec![grant(0, "room", "5", "control")], vec![]);
        assert!(a.can_control_module(&LAMP));
        assert!(a.control_zone(1, 1, 1).is_ok());
        assert_eq!(a.control_zone(1, 1, 2).unwrap_err().status, axum::http::StatusCode::NOT_FOUND);
        assert!(!a.can_view_module(&NODE_LAMP), "a room of this home does not open the node's devices in it");
    }

    #[test]
    fn the_most_a_grant_gives_wins() {
        let a = access(vec![grant(0, "part", "climate", "read"), grant(0, "room", "5", "control")], vec![]);
        assert!(a.control_zone(1, 1, 1).is_ok());
        assert!(a.control_zone(1, 1, 2).is_err());
    }

    #[test]
    fn a_device_can_be_hidden_from_its_part() {
        let a = access(vec![grant(0, "part", "climate", "control"), grant(0, "device", "12", "none"), grant(0, "room", "5", "control")], vec![]);
        assert!(a.control_zone(1, 1, 1).is_ok());
        assert!(!a.can_view_zone(1, 1, 2), "hidden");
        assert!(a.control(1).is_err(), "the whole installation no longer");
        assert!(!a.rights(1).schedules);
        let read = access(vec![grant(0, "part", "lights", "control"), grant(0, "device", "20", "read")], vec![]);
        assert!(read.can_view_module(&LAMP) && !read.can_control_module(&LAMP), "the device's own grant decides");
    }

    #[test]
    fn administrators_of_the_climate_manage_its_installations() {
        let a = access(vec![grant(7, "part", "climate", "admin")], vec![]);
        assert!(a.manages(2) && !a.manages(1));
        assert!(a.manages_any());
        assert!(a.rights(2).admin);
    }

    #[test]
    fn routines_are_changed_per_home() {
        let lamp = [Scope::Module(LAMP)];
        let node_lamp = [Scope::Module(NODE_LAMP)];
        let a = access(vec![grant(0, "all", "", "control"), grant(7, "all", "", "control")], vec![0]);
        assert!(a.edit_routine(&lamp).is_ok());
        assert!(a.edit_routine(&[Scope::Zone(1, 1, 1)]).is_ok());
        assert!(a.edit_routine(&node_lamp).is_err(), "not on the node");
        assert!(a.control_scopes(&node_lamp).is_ok(), "running stays");
        assert!(a.rights(1).routines && !a.rights(2).routines);
    }

    #[test]
    fn the_installation_shows_only_the_zones_seen() {
        let a = access(vec![grant(0, "device", "11", "control")], vec![]);
        assert_eq!(a.visible(), Some(vec![1]));
        let entries = a.entries().unwrap();
        assert_eq!((entries[0].installation_id, entries[0].permission), (1, "control"));
    }
}
