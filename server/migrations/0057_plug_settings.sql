-- What a plug feeds and how it behaves: what is plugged in (« light » also shows it with the lights),
-- left alone by « all off », scenes and automations, switched off after so many minutes on, and
-- a switch on the home.
ALTER TABLE devices ADD COLUMN usage TEXT;
ALTER TABLE devices ADD COLUMN keep_on INTEGER NOT NULL DEFAULT 0;
ALTER TABLE devices ADD COLUMN auto_off INTEGER;
ALTER TABLE devices ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0;
