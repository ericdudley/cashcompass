from __future__ import annotations

from src.modules.scratchpad.models import ScratchpadNote
from src.platform.db import Database


class ScratchpadRepository:
    def __init__(self, db: Database):
        self.db = db

    def get(self) -> ScratchpadNote:
        row = self.db.execute(
            "SELECT content, updated_at FROM scratchpad_notes WHERE id = 1"
        ).fetchone()
        if row is None:
            self.db.execute("INSERT OR IGNORE INTO scratchpad_notes (id, content) VALUES (1, '')")
            self.db.commit()
            row = self.db.execute(
                "SELECT content, updated_at FROM scratchpad_notes WHERE id = 1"
            ).fetchone()
        return ScratchpadNote(content=row["content"], updated_at=row["updated_at"])

    def save(self, content: str) -> ScratchpadNote:
        self.db.execute(
            """
            INSERT INTO scratchpad_notes (id, content, updated_at)
            VALUES (1, ?, datetime('now'))
            ON CONFLICT(id) DO UPDATE SET
                content = excluded.content,
                updated_at = datetime('now')
            """,
            [content],
        )
        self.db.commit()
        return self.get()

    def reset(self):
        self.db.execute(
            """
            INSERT INTO scratchpad_notes (id, content, updated_at)
            VALUES (1, '', datetime('now'))
            ON CONFLICT(id) DO UPDATE SET
                content = '',
                updated_at = datetime('now')
            """
        )
        self.db.commit()
