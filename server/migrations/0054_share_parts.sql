-- A share gives whole parts of the home (climate, lights, shutters…), each read-only or with
-- control, optionally limited to some rooms.
--   shares.parts: JSON [{"part": "lights", "permission": "control"}]; NULL: a share made before,
--                 which gives its installations (climate) with its permission.
--   shares.rooms: JSON [room ids]; NULL: every room.
ALTER TABLE shares ADD COLUMN parts TEXT;
ALTER TABLE shares ADD COLUMN rooms TEXT;

-- What the consuming node shows of what a node shares: the parts it hides and where each room
-- it receives goes (JSON, see `federation::Received`), and the source holding its devices.
ALTER TABLE nodes ADD COLUMN received TEXT;
ALTER TABLE nodes ADD COLUMN source_id INTEGER REFERENCES sources(id) ON DELETE SET NULL;
