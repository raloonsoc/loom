ALTER TABLE settings ADD COLUMN album_sort TEXT NOT NULL DEFAULT 'title';
ALTER TABLE settings ADD COLUMN album_layout TEXT NOT NULL DEFAULT 'grid';
