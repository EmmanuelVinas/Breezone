-- The rights of a user (role "user"), by home: this server (0) or another Breezone server it
-- receives (`nodes.id`). Each grant gives everything of the home, a part of the menu (the same
-- parts as the shares between servers) or a room — the most they give wins — or decides for one
-- device ("none" hides it). The zones of Airzone are devices of the part "climate" like the others.
CREATE TABLE user_grants (
    user_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    home       INTEGER NOT NULL DEFAULT 0,
    -- "all" | "part" | "room" | "device"
    scope      TEXT    NOT NULL,
    -- The part ("climate", "lights"…), the room id or the device id; empty for "all".
    ref        TEXT    NOT NULL DEFAULT '',
    -- "read" | "control" | "admin" ("admin": with "all" or the part "climate" only) | "none" (a device)
    permission TEXT    NOT NULL,
    PRIMARY KEY (user_id, home, scope, ref)
);

-- What a user may do in a home besides driving: create and change routines and automations
-- (with the devices they drive there).
CREATE TABLE user_homes (
    user_id  INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    home     INTEGER NOT NULL,
    routines INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, home)
);

-- An installation given to a user becomes the same right on its zones: the part "climate" when
-- every Airzone installation of the home is given with the same right, else zone by zone.
WITH g AS (
    SELECT ui.user_id AS u, COALESCE(i.node_id, 0) AS h, ui.permission AS p, i.id AS inst
    FROM user_installations ui JOIN installations i ON i.id = ui.installation_id
), n AS (
    SELECT COALESCE(node_id, 0) AS h, COUNT(*) AS c FROM installations GROUP BY 1
)
INSERT INTO user_grants (user_id, home, scope, ref, permission)
SELECT g.u, g.h, 'part', 'climate', MIN(g.p)
FROM g JOIN n ON n.h = g.h
GROUP BY g.u, g.h
HAVING COUNT(*) = MAX(n.c) AND COUNT(DISTINCT g.p) = 1;

WITH g AS (
    SELECT ui.user_id AS u, COALESCE(i.node_id, 0) AS h, ui.permission AS p, i.id AS inst
    FROM user_installations ui JOIN installations i ON i.id = ui.installation_id
)
INSERT OR IGNORE INTO user_grants (user_id, home, scope, ref, permission)
SELECT g.u, g.h, 'device', CAST(d.id AS TEXT), CASE g.p WHEN 'admin' THEN 'control' ELSE g.p END
FROM g JOIN devices d ON d.installation_id = g.inst
WHERE NOT EXISTS (SELECT 1 FROM user_grants x WHERE x.user_id = g.u AND x.home = g.h AND x.scope = 'part' AND x.ref = 'climate');

-- Renaming the zones and the Airzone schedules now come with driving the climate; the right to
-- change the routines stays, for the home.
INSERT INTO user_homes (user_id, home, routines)
SELECT ui.user_id, COALESCE(i.node_id, 0), MAX(ui.edit_routines OR ui.permission = 'admin')
FROM user_installations ui JOIN installations i ON i.id = ui.installation_id
WHERE ui.permission != 'read'
GROUP BY 1, 2;

-- The devices of the modules given before: for this server and the servers it receives, as
-- before. "All the devices of the modules" did not open the zones: every part but the climate.
WITH homes AS (SELECT 0 AS h UNION SELECT id FROM nodes),
parts AS (SELECT 'energy' AS p UNION SELECT 'solar' UNION SELECT 'lights' UNION SELECT 'shutters' UNION SELECT 'ventilation'
          UNION SELECT 'charging' UNION SELECT 'cameras' UNION SELECT 'other')
INSERT INTO user_grants (user_id, home, scope, ref, permission)
SELECT a.user_id, homes.h, 'part', parts.p, a.permission
FROM user_device_access a CROSS JOIN homes CROSS JOIN parts
WHERE a.scope = 'all'
ON CONFLICT (user_id, home, scope, ref) DO UPDATE SET permission = CASE WHEN user_grants.permission IN ('admin', 'control') THEN user_grants.permission ELSE excluded.permission END;

WITH homes AS (SELECT 0 AS h UNION SELECT id FROM nodes)
INSERT INTO user_grants (user_id, home, scope, ref, permission)
SELECT a.user_id, homes.h,
       CASE a.scope WHEN 'type' THEN 'part' ELSE 'room' END,
       CASE a.scope WHEN 'room' THEN a.ref ELSE
           CASE a.ref
               WHEN 'climate' THEN 'climate'
               WHEN 'energy' THEN 'energy'
               WHEN 'battery' THEN 'energy'
               WHEN 'solar' THEN 'solar'
               WHEN 'light' THEN 'lights'
               WHEN 'shutter' THEN 'shutters'
               WHEN 'window' THEN 'shutters'
               WHEN 'door' THEN 'shutters'
               WHEN 'ventilation' THEN 'ventilation'
               WHEN 'room-air' THEN 'ventilation'
               WHEN 'charger' THEN 'charging'
               WHEN 'camera' THEN 'cameras'
               ELSE 'other'
           END
       END,
       a.permission
FROM user_device_access a CROSS JOIN homes
WHERE a.scope IN ('type', 'room')
ON CONFLICT (user_id, home, scope, ref) DO UPDATE SET permission = CASE WHEN user_grants.permission IN ('admin', 'control') THEN user_grants.permission ELSE excluded.permission END;

INSERT INTO user_grants (user_id, home, scope, ref, permission)
SELECT a.user_id,
       COALESCE((SELECT json_extract(s.config, '$.node') FROM devices d JOIN sources s ON s.id = d.source_id
                 WHERE d.id = CAST(a.ref AS INTEGER) AND s.driver = 'breezone.node'), 0),
       'device', a.ref, a.permission
FROM user_device_access a
WHERE a.scope = 'device'
ON CONFLICT (user_id, home, scope, ref) DO UPDATE SET permission = CASE WHEN user_grants.permission IN ('admin', 'control') THEN user_grants.permission ELSE excluded.permission END;

-- Driving devices of the modules let a user write routines with them: kept.
INSERT INTO user_homes (user_id, home, routines)
SELECT DISTINCT a.user_id, homes.h, 1
FROM user_device_access a CROSS JOIN (SELECT 0 AS h UNION SELECT id FROM nodes) homes
WHERE a.permission = 'control'
ON CONFLICT (user_id, home) DO UPDATE SET routines = 1;

DROP TABLE user_device_access;
DROP TABLE user_installations;
