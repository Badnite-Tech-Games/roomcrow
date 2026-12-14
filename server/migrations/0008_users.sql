-- Several people, each with a role. The first user is the former single administrator.
CREATE TABLE users (
    id            INTEGER PRIMARY KEY,
    username      TEXT NOT NULL UNIQUE COLLATE NOCASE,
    display_name  TEXT,
    email         TEXT,
    password_hash TEXT NOT NULL,
    role          TEXT NOT NULL CHECK (role IN ('owner', 'admin', 'operator', 'technician', 'viewer')),
    active        INTEGER NOT NULL DEFAULT 1,
    created_at    INTEGER NOT NULL,
    last_login    INTEGER
);
INSERT INTO users (id, username, display_name, password_hash, role, created_at)
    SELECT 1, 'admin', 'Admin', password_hash, 'owner', CAST(strftime('%s', 'now') AS INTEGER) FROM admin;
ALTER TABLE sessions ADD COLUMN user_id INTEGER;
UPDATE sessions SET user_id = 1;
