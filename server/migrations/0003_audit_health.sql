CREATE TABLE audit (
    id     INTEGER PRIMARY KEY,
    ts     INTEGER NOT NULL,
    actor  TEXT NOT NULL,
    ip     TEXT,
    action TEXT NOT NULL,
    target TEXT,
    detail TEXT
);
CREATE INDEX audit_ts ON audit(ts);
CREATE INDEX audit_target ON audit(target, action, ts);

-- Last health report from the screen (JSON, validated server-side) and current session start.
ALTER TABLE devices ADD COLUMN health TEXT;
ALTER TABLE devices ADD COLUMN connected_at INTEGER;
