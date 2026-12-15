-- Theme of the web UI chosen in the profile ('classic' | 'breezone' | 'aurora' | 'graphite');
-- NULL keeps the original theme. The phone app keeps its own choice on the phone.
ALTER TABLE users ADD COLUMN web_theme TEXT CHECK (web_theme IN ('classic', 'breezone', 'aurora', 'graphite'));
