CREATE TABLE pending_scrobbles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    server_id TEXT NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    track_id TEXT NOT NULL,
    started_at_ms INTEGER NOT NULL
);
