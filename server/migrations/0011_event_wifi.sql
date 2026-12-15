-- Guest Wi-Fi chosen for a meeting: id of an extra network (settings wifi_extra); NULL = the default one.
ALTER TABLE events ADD COLUMN wifi TEXT;
