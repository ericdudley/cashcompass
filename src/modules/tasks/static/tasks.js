(() => {
  const DEBOUNCE_MS = 750;
  const DRAWER_STORAGE_KEY = 'cashcompass-tasks-scratchpad-open';
  const CHANNEL_NAME = 'cashcompass-tasks-sync';
  const TAB_ID = `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;

  let channel = null;
  try {
    if (typeof BroadcastChannel !== 'undefined') {
      channel = new BroadcastChannel(CHANNEL_NAME);
    }
  } catch (_err) {
    channel = null;
  }

  const broadcast = (type, extra = {}) => {
    if (!channel) return;
    try {
      channel.postMessage({ type, tabId: TAB_ID, ...extra });
    } catch (_err) {
      // Ignore broadcast errors in restricted contexts.
    }
  };

  // Allow HTMX to swap 409 Conflict and 422 Validation responses seamlessly.
  document.addEventListener('htmx:beforeSwap', (evt) => {
    const status = evt.detail?.xhr?.status;
    if (status === 409 || status === 422) {
      evt.detail.shouldSwap = true;
      evt.detail.isError = false;
    }
  });

  // Notify sibling tabs when any task/list HTMX mutation succeeds.
  document.addEventListener('tasksMutated', () => {
    broadcast('tasks-updated');
  });

  // ---- Collapsible Scratchpad Drawer ----
  const initDrawer = () => {
    const shell = document.getElementById('tasks-shell');
    const drawer = document.getElementById('scratchpad-drawer');
    const toggleBtn = document.getElementById('scratchpad-toggle');
    const closeBtn = document.getElementById('scratchpad-close');
    if (!shell || !drawer || !toggleBtn) return;

    const applyOpen = (open, persist = true) => {
      drawer.classList.toggle('hidden', !open);
      shell.classList.toggle('tasks-shell-with-scratchpad', open);
      toggleBtn.setAttribute('aria-expanded', open ? 'true' : 'false');
      if (persist) {
        try {
          localStorage.setItem(DRAWER_STORAGE_KEY, open ? 'true' : 'false');
        } catch (_err) {
          // Ignore storage errors.
        }
      }
    };

    const openFromUrl = drawer.dataset.openInitially === 'true';
    if (openFromUrl) {
      applyOpen(true, true);
    } else {
      try {
        const stored = localStorage.getItem(DRAWER_STORAGE_KEY);
        if (stored === 'true') {
          applyOpen(true, false);
        }
      } catch (_err) {
        // Ignore storage errors.
      }
    }

    toggleBtn.addEventListener('click', () => {
      const isOpen = !drawer.classList.contains('hidden');
      applyOpen(!isOpen, true);
    });

    if (closeBtn) {
      closeBtn.addEventListener('click', () => applyOpen(false, true));
    }
  };

  // ---- Scratchpad Versioned Autosave & Conflict Resolution ----
  let checkScratchpadSync = async () => {};

  const initScratchpad = () => {
    const form = document.getElementById('scratchpad-form');
    const editor = document.getElementById('scratchpad-editor');
    const status = document.getElementById('scratchpad-status');
    const saveButton = document.getElementById('scratchpad-save');
    const conflictBox = document.getElementById('scratchpad-conflict');
    const serverPreview = document.getElementById('scratchpad-server-preview');
    const loadLatestBtn = document.getElementById('scratchpad-load-latest');
    const forceSaveBtn = document.getElementById('scratchpad-force-save');

    if (!form || !editor || !status) return;
    if (form.dataset.scratchpadInit === 'true') return;
    form.dataset.scratchpadInit = 'true';

    let lastSavedValue = editor.value;
    let localVersion = parseInt(editor.dataset.version || '1', 10) || 1;
    let debounceTimer = null;
    let isSaving = false;
    let needsResave = false;
    let hasConflict = false;
    let pendingServer = null;

    const STATUS_CLASSES = {
      saved: 'text-xs cc-muted',
      dirty: 'text-xs text-warning',
      saving: 'text-xs text-primary',
      error: 'text-xs text-error',
      conflict: 'text-xs text-warning font-semibold',
    };

    const setStatus = (label, state) => {
      status.textContent = label;
      status.dataset.saveState = state;
      status.className = STATUS_CLASSES[state] || STATUS_CLASSES.saved;
    };

    const showConflict = (serverNote) => {
      hasConflict = true;
      pendingServer = serverNote;
      if (debounceTimer) {
        clearTimeout(debounceTimer);
        debounceTimer = null;
      }
      if (serverPreview) {
        serverPreview.textContent = serverNote.content || '(empty)';
      }
      if (conflictBox) {
        conflictBox.classList.remove('hidden');
      }
      setStatus('Conflict — resolve', 'conflict');
    };

    const hideConflict = () => {
      hasConflict = false;
      pendingServer = null;
      if (conflictBox) {
        conflictBox.classList.add('hidden');
      }
    };

    const saveNow = async ({ force = false, allowUnchanged = false } = {}) => {
      if (debounceTimer) {
        clearTimeout(debounceTimer);
        debounceTimer = null;
      }

      if (hasConflict && !force) {
        return;
      }

      if (!force && !allowUnchanged && editor.value === lastSavedValue) {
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
        body.set('expected_version', String(localVersion));
        if (force) {
          body.set('force', 'true');
        }

        const response = await fetch('/tasks/scratchpad', {
          method: 'PUT',
          headers: { 'Content-Type': 'application/x-www-form-urlencoded;charset=UTF-8' },
          body: body.toString(),
        });

        if (response.status === 409) {
          const data = await response.json();
          if (data && data.current) {
            showConflict(data.current);
          } else {
            setStatus('Conflict — reload', 'conflict');
          }
          return;
        }

        if (!response.ok) {
          throw new Error(`HTTP ${response.status}`);
        }

        const data = await response.json();
        localVersion = data.version;
        editor.dataset.version = String(localVersion);
        lastSavedValue = valueToSave;
        hideConflict();
        broadcast('scratchpad-updated', { version: localVersion });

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
        if (needsResave && !hasConflict) {
          needsResave = false;
          if (editor.value !== lastSavedValue) {
            saveNow();
          }
        }
      }
    };

    checkScratchpadSync = async () => {
      if (isSaving) return;
      try {
        const response = await fetch('/tasks/scratchpad', {
          headers: { Accept: 'application/json' },
        });
        if (!response.ok) return;
        const latest = await response.json();
        if (latest.version <= localVersion) return;

        const isClean = editor.value === lastSavedValue && !hasConflict;
        if (isClean) {
          editor.value = latest.content;
          lastSavedValue = latest.content;
          localVersion = latest.version;
          editor.dataset.version = String(localVersion);
          setStatus('Synced', 'saved');
        } else {
          showConflict(latest);
        }
      } catch (_err) {
        // Ignore transient network errors on background focus check.
      }
    };

    if (loadLatestBtn) {
      loadLatestBtn.addEventListener('click', () => {
        if (!pendingServer) return;
        editor.value = pendingServer.content;
        lastSavedValue = pendingServer.content;
        localVersion = pendingServer.version;
        editor.dataset.version = String(localVersion);
        hideConflict();
        setStatus('Saved', 'saved');
      });
    }

    if (forceSaveBtn) {
      forceSaveBtn.addEventListener('click', () => {
        saveNow({ force: true });
      });
    }

    editor.addEventListener('input', () => {
      if (hasConflict) return;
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
      if (!hasConflict && editor.value !== lastSavedValue) {
        saveNow();
      }
    });

    form.addEventListener('submit', (event) => {
      event.preventDefault();
      saveNow({ force: false, allowUnchanged: true });
    });

    document.addEventListener('keydown', (event) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
        const drawer = document.getElementById('scratchpad-drawer');
        if (drawer && !drawer.classList.contains('hidden')) {
          event.preventDefault();
          saveNow({ force: false, allowUnchanged: true });
        }
      }
    });
  };

  // ---- Drag-and-Drop Reordering ----
  const bindDragAndDrop = () => {
    const listEl = document.getElementById('tasks-incomplete-list');
    if (!listEl || !listEl.dataset.reorderUrl) return;
    if (listEl.dataset.dndBound === 'true') return;
    listEl.dataset.dndBound = 'true';

    let draggedEl = null;

    const persistOrder = async () => {
      const ids = Array.from(listEl.querySelectorAll('[data-draggable-task="true"]'))
        .map((el) => el.dataset.taskId)
        .filter(Boolean);
      if (ids.length === 0) return;

      const expectedVersion = listEl.dataset.listVersion || '';
      try {
        const response = await fetch(listEl.dataset.reorderUrl, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            task_ids: ids,
            expected_version: expectedVersion ? parseInt(expectedVersion, 10) : null,
          }),
        });
        if (response.status === 409) {
          refreshWorkspaceWithNotice('List order changed in another tab. Reloaded latest.');
          return;
        }
        if (!response.ok) return;
        const data = await response.json();
        listEl.dataset.listVersion = String(data.list_version);
        const ws = document.getElementById('tasks-workspace');
        if (ws && data.tasks_fingerprint) {
          ws.dataset.syncFingerprint = data.tasks_fingerprint;
        }
        broadcast('tasks-updated');
      } catch (_err) {
        // Ignore transient reorder errors.
      }
    };

    listEl.addEventListener('dragstart', (evt) => {
      const row = evt.target.closest('[data-draggable-task="true"]');
      if (!row) return;
      draggedEl = row;
      row.classList.add('tasks-dragging');
      if (evt.dataTransfer) {
        evt.dataTransfer.effectAllowed = 'move';
        evt.dataTransfer.setData('text/plain', row.dataset.taskId || '');
      }
    });

    listEl.addEventListener('dragover', (evt) => {
      if (!draggedEl) return;
      const target = evt.target.closest('[data-draggable-task="true"]');
      if (!target || target === draggedEl) return;
      evt.preventDefault();
      listEl.querySelectorAll('.tasks-drag-over').forEach((el) => el.classList.remove('tasks-drag-over'));
      target.classList.add('tasks-drag-over');
    });

    listEl.addEventListener('dragleave', (evt) => {
      const target = evt.target.closest('[data-draggable-task="true"]');
      if (target) target.classList.remove('tasks-drag-over');
    });

    listEl.addEventListener('drop', (evt) => {
      if (!draggedEl) return;
      const target = evt.target.closest('[data-draggable-task="true"]');
      if (!target || target === draggedEl) return;
      evt.preventDefault();
      target.classList.remove('tasks-drag-over');

      const rect = target.getBoundingClientRect();
      const after = evt.clientY > rect.top + rect.height / 2;
      if (after) {
        target.after(draggedEl);
      } else {
        target.before(draggedEl);
      }
      persistOrder();
    });

    listEl.addEventListener('dragend', () => {
      if (draggedEl) {
        draggedEl.classList.remove('tasks-dragging');
        draggedEl = null;
      }
      listEl.querySelectorAll('.tasks-drag-over').forEach((el) => el.classList.remove('tasks-drag-over'));
    });
  };

  // ---- Tasks Multi-Tab Focus Sync ----
  const refreshWorkspace = () => {
    const ws = document.getElementById('tasks-workspace');
    if (!ws || !ws.dataset.workspaceUrl || typeof htmx === 'undefined') return;
    htmx.ajax('GET', ws.dataset.workspaceUrl, {
      target: '#tasks-workspace',
      swap: 'outerHTML',
    });
  };

  const refreshWorkspaceWithNotice = (message) => {
    const slot = document.getElementById('tasks-alert-slot');
    const ws = document.getElementById('tasks-workspace');
    if (!slot || !ws) {
      refreshWorkspace();
      return;
    }
    const url = ws.dataset.workspaceUrl || '/tasks/workspace';
    slot.innerHTML = `
      <div role="alert" data-testid="tasks-sync-banner" class="alert alert-warning alert-soft text-sm py-2.5 px-3.5 rounded-xl">
        <div class="flex flex-wrap items-center justify-between gap-2 w-full">
          <span class="text-sm font-medium">${message}</span>
          <button type="button" data-testid="tasks-sync-reload" class="btn btn-xs btn-warning">Reload latest</button>
        </div>
      </div>
    `;
    const btn = slot.querySelector('[data-testid="tasks-sync-reload"]');
    if (btn) {
      btn.addEventListener('click', () => {
        if (typeof htmx !== 'undefined') {
          htmx.ajax('GET', url, { target: '#tasks-workspace', swap: 'outerHTML' });
        }
      });
    }
  };

  const checkTasksSync = async () => {
    const ws = document.getElementById('tasks-workspace');
    if (!ws) return;
    try {
      const response = await fetch('/tasks/sync-state', {
        headers: { Accept: 'application/json' },
      });
      if (!response.ok) return;
      const state = await response.json();
      if (!state.tasks_fingerprint || state.tasks_fingerprint === ws.dataset.syncFingerprint) {
        return;
      }
      const hasOpenEditor = Boolean(ws.querySelector('[data-inline-task-editor="true"]'));
      if (hasOpenEditor) {
        refreshWorkspaceWithNotice('Tasks were updated in another tab.');
      } else {
        refreshWorkspace();
      }
    } catch (_err) {
      // Ignore transient network errors.
    }
  };

  const checkAllSync = () => {
    checkScratchpadSync();
    checkTasksSync();
  };

  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') {
      checkAllSync();
    }
  });

  window.addEventListener('focus', () => {
    checkAllSync();
  });

  if (channel) {
    channel.addEventListener('message', (evt) => {
      const msg = evt.data;
      if (!msg || msg.tabId === TAB_ID) return;
      if (msg.type === 'scratchpad-updated') {
        checkScratchpadSync();
      } else if (msg.type === 'tasks-updated') {
        checkTasksSync();
      }
    });
  }

  // Keyboard accessibility for task-body click
  document.addEventListener('keydown', (evt) => {
    if (evt.key !== 'Enter' && evt.key !== ' ') return;
    const body = evt.target.closest?.('[data-testid="task-body"]');
    if (!body) return;
    evt.preventDefault();
    body.click();
  });

  document.addEventListener('htmx:afterSettle', () => {
    bindDragAndDrop();
  });

  const init = () => {
    initDrawer();
    initScratchpad();
    bindDragAndDrop();
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
