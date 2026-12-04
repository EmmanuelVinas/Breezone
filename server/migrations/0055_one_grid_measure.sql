-- One measure stands for the whole home at the grid (« Réseau (général) »); a second one fills the
-- days the first has nothing (« Réseau, en relève »). Where several were grid, the first stays.
UPDATE devices SET role = 'grid_backup'
WHERE role = 'grid' AND id <> (SELECT MIN(id) FROM devices WHERE role = 'grid');
