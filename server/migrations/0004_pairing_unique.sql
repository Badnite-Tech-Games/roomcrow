-- Two screens must never show the same pairing code. Expired codes are rotated before reuse.
CREATE UNIQUE INDEX IF NOT EXISTS devices_pairing_code ON devices(pairing_code) WHERE pairing_code IS NOT NULL;
