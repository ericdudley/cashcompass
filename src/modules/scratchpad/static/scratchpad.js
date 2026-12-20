(() => {
  const DEBOUNCE_MS = 750;

  const initScratchpad = () => {
    const form = document.getElementById('scratchpad-form');
    const editor = document.getElementById('scratchpad-editor');
    const status = document.getElementById('scratchpad-status');
    const saveButton = document.getElementById('scratchpad-save');
    if (!form || !editor || !status) return;
    if (form.dataset.scratchpadInit === 'true') return;
    form.dataset.scratchpadInit = 'true';

    let lastSavedValue = editor.value;
    let debounceTimer = null;
    let isSaving = false;
    let needsResave = false;

    const STATUS_CLASSES = {
      saved: 'text-xs cc-muted',
      dirty: 'text-xs text-warning',
      saving: 'text-xs text-primary',
      error: 'text-xs text-error',
    };

    const setStatus = (label, state) => {
      status.textContent = label;
      status.dataset.saveState = state;
      status.className = STATUS_CLASSES[state] || STATUS_CLASSES.saved;
    };

    const saveNow = async ({ force = false } = {}) => {
      if (debounceTimer) {
        clearTimeout(debounceTimer);
        debounceTimer = null;
      }

      if (!force && editor.value === lastSavedValue) {
        setStatus('Saved', 'saved');
        return;
      }

      if (isSaving) {
        needsResave = true;
        return;
      }

      isSaving = true;
      const valueToSave = editor.value;
      setStatus('Saving…', 'saving');
      if (saveButton) saveButton.disabled = true;

      try {
        const body = new URLSearchParams();
        body.set('content', valueToSave);
        const response = await fetch('/scratchpad', {
          method: 'PUT',
          headers: { 'Content-Type': 'application/x-www-form-urlencoded;charset=UTF-8' },
          body: body.toString(),
        });
        if (!response.ok) {
          throw new Error(`HTTP ${response.status}`);
        }
        lastSavedValue = valueToSave;
        if (editor.value === lastSavedValue) {
          setStatus('Saved', 'saved');
        } else {
          setStatus('Unsaved changes', 'dirty');
          needsResave = true;
        }
      } catch (_err) {
        setStatus('Save failed — retry', 'error');
      } finally {
        isSaving = false;
        if (saveButton) saveButton.disabled = false;
        if (needsResave) {
          needsResave = false;
          if (editor.value !== lastSavedValue) {
            saveNow();
          }
        }
      }
    };

    editor.addEventListener('input', () => {
      if (editor.value === lastSavedValue) {
        if (debounceTimer) {
          clearTimeout(debounceTimer);
          debounceTimer = null;
        }
        if (!isSaving) setStatus('Saved', 'saved');
        return;
      }
      setStatus('Unsaved changes', 'dirty');
      if (debounceTimer) clearTimeout(debounceTimer);
      debounceTimer = setTimeout(() => {
        debounceTimer = null;
        saveNow();
      }, DEBOUNCE_MS);
    });

    editor.addEventListener('blur', () => {
      if (editor.value !== lastSavedValue) {
        saveNow();
      }
    });

    form.addEventListener('submit', (event) => {
      event.preventDefault();
      saveNow({ force: true });
    });

    document.addEventListener('keydown', (event) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
        event.preventDefault();
        saveNow({ force: true });
      }
    });
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initScratchpad);
  } else {
    initScratchpad();
  }
})();
