-- Last version of Breezone whose news (« Quoi de neuf ») the user has seen, and whether they hid
-- the « Premiers pas » card. The users already here last saw 0.17.0: they get the news of 0.17.1.
ALTER TABLE users ADD COLUMN news_seen TEXT;
ALTER TABLE users ADD COLUMN first_steps_hidden INTEGER NOT NULL DEFAULT 0;
UPDATE users SET news_seen = '0.17.0';
