CREATE TABLE admin (
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    password_hash TEXT NOT NULL
);

CREATE TABLE sessions (
    token_hash TEXT PRIMARY KEY,
    expires_at INTEGER NOT NULL
);

CREATE TABLE rooms (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    capacity   INTEGER,
    created_at INTEGER NOT NULL
);

-- A device gets its token at registration; it is useless until an admin pairs it with the code.
CREATE TABLE devices (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    platform        TEXT NOT NULL,
    token_hash      TEXT NOT NULL UNIQUE,
    paired          INTEGER NOT NULL DEFAULT 0,
    pairing_code    TEXT,
    pairing_expires INTEGER,
    room_id         INTEGER REFERENCES rooms(id) ON DELETE SET NULL,
    override_msg    TEXT,
    last_seen       INTEGER,
    created_at      INTEGER NOT NULL
);

CREATE TABLE events (
    id        INTEGER PRIMARY KEY,
    room_id   INTEGER NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    title     TEXT NOT NULL,
    organizer TEXT,
    starts_at INTEGER NOT NULL,
    ends_at   INTEGER NOT NULL,
    CHECK (ends_at > starts_at)
);

CREATE INDEX events_room_time ON events(room_id, starts_at);
