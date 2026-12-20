from __future__ import annotations

from fasthtml.common import *

from src.modules.scratchpad.models import ScratchpadNote


def scratchpad_status(label: str = "Saved", state: str = "saved"):
    cls_map = {
        "saved": "text-xs cc-muted",
        "dirty": "text-xs text-warning",
        "saving": "text-xs text-primary",
        "error": "text-xs text-error",
    }
    return Span(
        label,
        id="scratchpad-status",
        data_testid="scratchpad-status",
        data_save_state=state,
        role="status",
        aria_live="polite",
        cls=cls_map.get(state, "text-xs cc-muted"),
    )


def scratchpad_page(note: ScratchpadNote):
    return (
        Header(
            Div(
                Div(
                    H1("Scratchpad", cls="cc-page-title text-4xl font-semibold text-base-content"),
                    P(
                        "One persistent note for quick thoughts, drafts, and snippets.",
                        cls="text-sm cc-muted",
                    ),
                    cls="space-y-1",
                ),
                Div(
                    scratchpad_status("Saved", state="saved"),
                    Button(
                        "Save",
                        type="submit",
                        form="scratchpad-form",
                        id="scratchpad-save",
                        data_testid="scratchpad-save",
                        cls="btn btn-primary btn-sm",
                    ),
                    cls="flex items-center gap-3 self-start sm:self-end",
                ),
                cls="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between",
            ),
        ),
        Form(
            Div(
                Label("Scratchpad note", fr="scratchpad-editor", cls="sr-only"),
                Textarea(
                    note.content,
                    id="scratchpad-editor",
                    name="content",
                    data_testid="scratchpad-editor",
                    placeholder="Start writing…",
                    rows="18",
                    spellcheck="true",
                    cls="textarea textarea-ghost w-full min-h-[60vh] text-base leading-relaxed resize-y focus:outline-none focus:bg-transparent p-0",
                ),
                cls="cc-glass rounded-2xl p-5 sm:p-6",
            ),
            P(
                "Autosaves when you pause or leave the editor. Press ⌘S / Ctrl+S to save immediately.",
                cls="text-xs cc-subtle",
            ),
            id="scratchpad-form",
            data_testid="scratchpad-form",
            action="/scratchpad",
            method="post",
            cls="flex flex-col gap-3",
        ),
    )
