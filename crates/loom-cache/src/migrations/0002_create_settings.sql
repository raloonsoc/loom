CREATE TABLE settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    theme TEXT NOT NULL,
    volume INTEGER NOT NULL,
    mode_memory TEXT NOT NULL,
    shuffle TEXT NOT NULL,
    repeat TEXT NOT NULL,
    start_view TEXT NOT NULL
);
