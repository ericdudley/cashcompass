(() => {
  let activeForm;
  let controller;
  const initTransactionForm = () => {
    const form = document.getElementById('transaction-form');
    if (form === activeForm) return;
    controller?.abort();
    activeForm = form;
    if (!form) return;
    controller = new AbortController();
    const listen = (target, type, callback) => target?.addEventListener(type, callback, { signal: controller.signal });

    const dateInput = form.querySelector('input[name="date"]');
    const labelInput = form.querySelector('input[name="label"]');
    const amountInput = form.querySelector('input[name="amount"]');
    const amountMode = form.querySelector('select[name="amount_mode"]');
    const accountSelect = form.querySelector('select[name="account_id"]');
    const categorySelect = form.querySelector('select[name="category_id"]');
    const status = document.getElementById('transaction-form-status');
    const dateHint = document.getElementById('transaction-date-hint');
    const prevButton = document.getElementById('transaction-date-prev');
    const nextButton = document.getElementById('transaction-date-next');
    const todayButton = document.getElementById('transaction-date-today');
    const notice = document.getElementById('transaction-date-notice');
    const noticeText = document.getElementById('transaction-date-notice-text');
    const useTodayButton = document.getElementById('transaction-date-use-today');
    const keepDateButton = document.getElementById('transaction-date-keep');

    if (!dateInput) return;

    let dateDirty = false;
    let dismissedNoticeKey = '';
    const recommendationPanel = () => document.getElementById('transaction-category-recommendation');

    const localToday = () => {
      const now = new Date();
      const month = String(now.getMonth() + 1).padStart(2, '0');
      const day = String(now.getDate()).padStart(2, '0');
      return `${now.getFullYear()}-${month}-${day}`;
    };

    const parseIsoDate = (isoDate) => {
      if (!/^\d{4}-\d{2}-\d{2}$/.test(isoDate || '')) return null;
      const [year, month, day] = isoDate.split('-').map(Number);
      return new Date(year, month - 1, day, 12, 0, 0);
    };

    const toIsoDate = (date) => {
      const month = String(date.getMonth() + 1).padStart(2, '0');
      const day = String(date.getDate()).padStart(2, '0');
      return `${date.getFullYear()}-${month}-${day}`;
    };

    const shiftDate = (isoDate, deltaDays) => {
      const parsed = parseIsoDate(isoDate) || parseIsoDate(localToday());
      if (!parsed) return localToday();
      parsed.setDate(parsed.getDate() + deltaDays);
      return toIsoDate(parsed);
    };

    const dateContextLabel = (isoDate, today = localToday()) => {
      const target = parseIsoDate(isoDate);
      const ref = parseIsoDate(today);
      if (!target || !ref) return '';
      const diffDays = Math.round((target - ref) / 86400000);
      if (diffDays === 0) return 'Today';
      if (diffDays === -1) return 'Yesterday';
      if (diffDays === 1) return 'Tomorrow';
      return target.toLocaleDateString('en-US', { weekday: 'short' });
    };

    const updateDateHint = () => {
      if (!dateHint) return;
      dateHint.textContent = dateContextLabel(dateInput.value, localToday());
    };

    const formatDate = (isoDate) => {
      if (!isoDate) return '';
      return new Date(`${isoDate}T12:00:00`).toLocaleDateString(undefined, {
        month: 'short',
        day: 'numeric',
      });
    };

    const setStatus = (message) => {
      if (!status) return;
      status.textContent = message || '';
      status.classList.toggle('hidden', !message);
    };

    const hideNotice = () => {
      if (!notice) return;
      notice.classList.add('hidden');
      notice.classList.remove('flex');
    };

    const showNotice = (selectedDate, today) => {
      if (!notice || !noticeText) return;
      noticeText.textContent = `This form is dated ${formatDate(selectedDate)}. Today is ${formatDate(today)}.`;
      notice.classList.remove('hidden');
      notice.classList.add('flex');
    };

    const setDateFromUser = (value) => {
      dateInput.value = value;
      dateInput.dispatchEvent(new Event('change', { bubbles: true }));
    };

    const setDateFromSystem = (value) => {
      dateInput.dataset.systemDateChange = 'true';
      dateInput.value = value;
      dateInput.dispatchEvent(new Event('change', { bubbles: true }));
      delete dateInput.dataset.systemDateChange;
    };

    const hasDraft = () => {
      if (dateDirty) return true;
      if ((labelInput?.value || '').trim()) return true;
      if ((amountInput?.value || '').trim()) return true;
      return !!categorySelect && categorySelect.value !== '0';
    };

    const checkStaleDate = () => {
      const today = localToday();
      const selectedDate = dateInput.value;
      updateDateHint();
      if (!selectedDate || selectedDate === today) {
        hideNotice();
        return;
      }

      const noticeKey = `${selectedDate}|${today}`;
      if (!hasDraft()) {
        setDateFromSystem(today);
        hideNotice();
        return;
      }

      if (dismissedNoticeKey !== noticeKey) {
        showNotice(selectedDate, today);
      }
    };

    listen(dateInput, 'change', () => {
      if (dateInput.dataset.systemDateChange !== 'true') {
        dateDirty = true;
        dismissedNoticeKey = '';
      }
      updateDateHint();
      if (dateInput.value === localToday()) {
        hideNotice();
      }
    });

    listen(prevButton, 'click', () => {
      setDateFromUser(shiftDate(dateInput.value, -1));
      setStatus('');
    });

    listen(nextButton, 'click', () => {
      setDateFromUser(shiftDate(dateInput.value, 1));
      setStatus('');
    });

    listen(todayButton, 'click', () => {
      setDateFromSystem(localToday());
      dateDirty = false;
      dismissedNoticeKey = '';
      hideNotice();
      setStatus('');
    });

    listen(useTodayButton, 'click', () => {
      setDateFromSystem(localToday());
      dateDirty = false;
      dismissedNoticeKey = '';
      hideNotice();
    });

    listen(keepDateButton, 'click', () => {
      dismissedNoticeKey = `${dateInput.value}|${localToday()}`;
      hideNotice();
    });

    listen(document.body, 'htmx:beforeSwap', (event) => {
      const target = event.detail?.target;
      if (target?.id !== 'transaction-category-recommendation') return;
      if ((labelInput?.value || '').trim() && (amountInput?.value || '').trim()) return;

      event.detail.shouldSwap = false;
      target.innerHTML = '';
    });

    listen(form, 'htmx:afterRequest', (event) => {
      const source = event.detail?.elt || event.target;
      if (source !== form || !event.detail?.successful) return;

      const preservedDate = dateInput.value;
      const preservedAccount = accountSelect?.value || '';
      const preservedMode = amountMode?.value || 'debit';

      form.reset();
      dateInput.value = preservedDate;
      if (accountSelect) accountSelect.value = preservedAccount;
      if (amountMode) amountMode.value = preservedMode;
      if (categorySelect) categorySelect.value = '0';
      const recommendation = recommendationPanel();
      if (recommendation) recommendation.innerHTML = '';

      dateDirty = preservedDate !== localToday();
      dismissedNoticeKey = '';
      hideNotice();
      updateDateHint();
      setStatus(`Added. Ready for another transaction on ${formatDate(preservedDate)}.`);
      labelInput?.focus();
    });

    listen(document, 'visibilitychange', () => {
      if (!document.hidden) checkStaleDate();
    });
    listen(window, 'focus', checkStaleDate);
    checkStaleDate();
  };

  document.addEventListener('htmx:historyRestore', initTransactionForm);
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initTransactionForm);
  } else {
    initTransactionForm();
  }
})();
