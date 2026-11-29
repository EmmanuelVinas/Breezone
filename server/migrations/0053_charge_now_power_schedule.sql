-- A charge asked now switched the power profiles of the charger's app off (they lower its
-- contracted power by the hour, down to no charge): they are switched on again when it is over.
ALTER TABLE charger_plans ADD COLUMN now_power_schedule INTEGER NOT NULL DEFAULT 0;
