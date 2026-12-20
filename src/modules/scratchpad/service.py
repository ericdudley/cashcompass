from __future__ import annotations

from src.modules.scratchpad.models import ScratchpadNote
from src.modules.scratchpad.repository import ScratchpadRepository


class ScratchpadService:
    def __init__(self, repo: ScratchpadRepository):
        self.repo = repo

    def get(self) -> ScratchpadNote:
        return self.repo.get()

    def save(self, content: str) -> ScratchpadNote:
        if not isinstance(content, str):
            raise ValueError("content must be a string")
        return self.repo.save(content)
