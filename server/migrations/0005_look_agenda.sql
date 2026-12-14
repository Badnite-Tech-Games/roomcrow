-- Images uploaded for door screens: backgrounds and meeting logos.
CREATE TABLE assets (
    id         INTEGER PRIMARY KEY,
    mime       TEXT NOT NULL,
    data       BLOB NOT NULL,
    created_at INTEGER NOT NULL
);

-- Room appearance as JSON; NULL follows the general appearance in settings.
ALTER TABLE rooms ADD COLUMN look TEXT;

-- Optional meeting logo (asset id) and speaker schedule (JSON list).
ALTER TABLE events ADD COLUMN logo INTEGER;
ALTER TABLE events ADD COLUMN agenda TEXT;
