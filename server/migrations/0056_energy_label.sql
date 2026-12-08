-- The name of a consumption measure on the energy page (« Lave-linge » for a plug), when it is not
-- the name of the device or of what it measures. Empty: as before.
ALTER TABLE devices ADD COLUMN energy_label TEXT;
