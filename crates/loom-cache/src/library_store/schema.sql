CREATE TABLE lists (
    id INTEGER PRIMARY KEY,
    server_id TEXT NOT NULL,
    music_folder TEXT NOT NULL,
    kind TEXT NOT NULL,
    subject TEXT NOT NULL,
    edition TEXT NOT NULL,
    fingerprint BLOB,
    UNIQUE (server_id, music_folder, kind, subject)
);

CREATE TABLE albums (
    list_id INTEGER NOT NULL REFERENCES lists (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    id TEXT NOT NULL,
    name TEXT NOT NULL,
    artist_display TEXT,
    artists TEXT,
    year INTEGER,
    genres TEXT,
    track_count INTEGER,
    duration_ms INTEGER,
    cover_art TEXT,
    rating INTEGER NOT NULL,
    favorite INTEGER NOT NULL,
    last_played TEXT,
    sort_name TEXT,
    disc_titles TEXT,
    release_types TEXT,
    release_year INTEGER,
    release_month INTEGER,
    release_day INTEGER,
    record_labels TEXT,
    moods TEXT,
    explicit_status TEXT NOT NULL,
    PRIMARY KEY (list_id, position)
) WITHOUT ROWID;

CREATE TABLE artists (
    list_id INTEGER NOT NULL REFERENCES lists (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    id TEXT NOT NULL,
    name TEXT NOT NULL,
    album_count INTEGER,
    cover_art TEXT,
    favorite INTEGER NOT NULL,
    PRIMARY KEY (list_id, position)
) WITHOUT ROWID;

CREATE TABLE playlists (
    list_id INTEGER NOT NULL REFERENCES lists (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    id TEXT NOT NULL,
    name TEXT NOT NULL,
    owner TEXT,
    comment TEXT,
    track_count INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    cover_art TEXT,
    public INTEGER NOT NULL,
    PRIMARY KEY (list_id, position)
) WITHOUT ROWID;

CREATE TABLE songs (
    key INTEGER PRIMARY KEY,
    server_id TEXT NOT NULL,
    id TEXT NOT NULL,
    title TEXT NOT NULL,
    album TEXT,
    album_id TEXT,
    artist_display TEXT,
    artists TEXT,
    album_artist_display TEXT,
    album_artists TEXT,
    contributors TEXT,
    track_number INTEGER,
    disc_number INTEGER,
    year INTEGER,
    genre TEXT,
    duration_ms INTEGER,
    cover_art TEXT,
    favorite INTEGER NOT NULL,
    rating INTEGER NOT NULL,
    track_gain REAL,
    album_gain REAL,
    track_peak REAL,
    album_peak REAL,
    suffix TEXT,
    bit_rate INTEGER,
    bit_depth INTEGER,
    sample_rate INTEGER,
    channels INTEGER,
    last_played TEXT,
    podcast INTEGER NOT NULL,
    UNIQUE (server_id, id)
);

CREATE TABLE entries (
    list_id INTEGER NOT NULL REFERENCES lists (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    song INTEGER NOT NULL REFERENCES songs (key),
    PRIMARY KEY (list_id, position)
) WITHOUT ROWID;

CREATE INDEX entries_by_song ON entries (song);

CREATE TABLE artist_info (
    list_id INTEGER PRIMARY KEY REFERENCES lists (id) ON DELETE CASCADE,
    biography TEXT,
    last_fm_url TEXT,
    music_brainz_id TEXT
);
