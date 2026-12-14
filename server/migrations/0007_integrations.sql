-- Integrations: calendar feeds, e-mail booking, webhooks, API keys.
-- source: NULL = made in Roomcrow, 'ics' = imported calendar (read-only), 'mail' = booked by invitation.
ALTER TABLE events ADD COLUMN source TEXT;
ALTER TABLE events ADD COLUMN uid TEXT;
ALTER TABLE events ADD COLUMN seq INTEGER;
-- Organizer's address (from an invitation), used for confirmations.
ALTER TABLE events ADD COLUMN email TEXT;
CREATE INDEX events_source_uid ON events(source, uid);
-- A room's own mailbox address, matched against invitation attendees.
ALTER TABLE rooms ADD COLUMN email TEXT;

CREATE TABLE ics_feeds (
    room_id    INTEGER PRIMARY KEY REFERENCES rooms(id) ON DELETE CASCADE,
    url        TEXT NOT NULL,
    last_sync  INTEGER,
    last_count INTEGER,
    last_error TEXT
);

-- JSON blobs for smtp / imap (passwords included; the data folder is owner-only).
CREATE TABLE int_config (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE webhooks (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    url        TEXT NOT NULL,
    kind       TEXT NOT NULL,
    secret     TEXT,
    events     TEXT NOT NULL,
    enabled    INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL
);

CREATE TABLE webhook_log (
    id       INTEGER PRIMARY KEY,
    ts       INTEGER NOT NULL,
    hook_id  INTEGER NOT NULL REFERENCES webhooks(id) ON DELETE CASCADE,
    event    TEXT NOT NULL,
    ok       INTEGER NOT NULL,
    status   INTEGER,
    attempts INTEGER NOT NULL,
    error    TEXT
);
CREATE INDEX webhook_log_ts ON webhook_log(id);

CREATE TABLE api_keys (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    key_hash   TEXT NOT NULL UNIQUE,
    prefix     TEXT NOT NULL,
    write      INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    last_used  INTEGER
);
