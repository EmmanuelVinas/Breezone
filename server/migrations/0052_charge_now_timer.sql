-- A charge asked now switched the charger's own schedule off (it would not charge outside its
-- hours): it is switched on again when the charge now is over.
ALTER TABLE charger_plans ADD COLUMN now_timer INTEGER NOT NULL DEFAULT 0;
