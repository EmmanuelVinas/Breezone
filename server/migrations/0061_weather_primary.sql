-- Several modules may give the forecast: the one that gave it so far stays the main one, the
-- others come in relief.
INSERT INTO settings (key, value) VALUES ('service_primary:weather.forecast@1', 'weather') ON CONFLICT (key) DO NOTHING;
