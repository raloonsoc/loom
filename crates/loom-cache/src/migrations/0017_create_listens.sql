CREATE TABLE listens (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    server_id TEXT NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    track_id TEXT NOT NULL,
    started_at_ms INTEGER NOT NULL,
    heard_ms INTEGER NOT NULL,
    length_ms INTEGER,
    ending TEXT NOT NULL
);

CREATE INDEX listens_by_server_and_start ON listens (server_id, started_at_ms);
