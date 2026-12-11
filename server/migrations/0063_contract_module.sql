-- The offer of a contract may be one of a module (a supplier's, read from it), with its settings
-- (a region, a markup…).
ALTER TABLE electricity_contracts ADD COLUMN module TEXT;
ALTER TABLE electricity_contracts ADD COLUMN params TEXT;
