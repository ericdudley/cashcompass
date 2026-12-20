from __future__ import annotations

from dataclasses import dataclass


@dataclass
class ScratchpadNote:
    content: str = ""
    updated_at: str = ""
