CREATE TABLE cached_lyrics (
    server_id TEXT NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    track_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT,
    album TEXT,
    album_id TEXT,
    cover_art TEXT,
    duration_ms INTEGER,
    PRIMARY KEY (server_id, track_id)
);

CREATE VIRTUAL TABLE cached_lyric_lines USING fts5 (
    text,
    server_id UNINDEXED,
    track_id UNINDEXED,
    line UNINDEXED,
    start_ms UNINDEXED
);

CREATE TRIGGER cached_lyrics_removed AFTER DELETE ON cached_lyrics
BEGIN
    DELETE FROM cached_lyric_lines
    WHERE server_id = old.server_id AND track_id = old.track_id;
END;
