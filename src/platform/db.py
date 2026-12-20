from __future__ import annotations

import sqlite3
from pathlib import Path
from typing import Optional


class Database:
    def __init__(self, path: str):
        self.path = path
        Path(path).parent.mkdir(parents=True, exist_ok=True)
        self.conn = sqlite3.connect(path, check_same_thread=False)
        self.conn.row_factory = sqlite3.Row
        self.conn.execute("PRAGMA foreign_keys = 1")
        self.conn.commit()

    def execute(self, sql: str, params=()):
        return self.conn.execute(sql, params)

    def commit(self):
        self.conn.commit()

    def run_migrations(self, migrations_path: str | Path, namespace: Optional[str] = None):
        self.conn.execute("""
            CREATE TABLE IF NOT EXISTS schema_migrations (
                version TEXT PRIMARY KEY,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            )
        """)
        self.conn.commit()

        mig_dir = Path(migrations_path)
        if not mig_dir.exists():
            return
        for mig_file in sorted(mig_dir.glob("*.sql")):
            version = f"{namespace}:{mig_file.stem}" if namespace else mig_file.stem
            exists = self.conn.execute(
                "SELECT COUNT(1) FROM schema_migrations WHERE version = ?", [version]
            ).fetchone()[0]
            if exists:
                continue
            sql = mig_file.read_text()
            self.conn.executescript(sql)
            self.conn.execute("INSERT INTO schema_migrations (version) VALUES (?)", [version])
            self.conn.commit()
