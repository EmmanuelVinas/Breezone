-- The last name a source gave its device: still shown while the source does not answer (after a
-- restart, a node offline), rather than its reference. Empty: not read since.
ALTER TABLE devices ADD COLUMN source_name TEXT;
