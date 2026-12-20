CREATE TABLE IF NOT EXISTS scratchpad_notes (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    content TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT OR IGNORE INTO scratchpad_notes (id, content) VALUES (1, '');
