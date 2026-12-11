-- An opening left out of the commands of them all (« open all », the groups of the automations and
-- of the timers): null follows its kind (a gate or a garage door is), 1 or 0 as set.
ALTER TABLE devices ADD COLUMN apart INTEGER;
