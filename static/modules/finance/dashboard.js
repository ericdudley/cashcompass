(() => {
  let floatingTooltip = null;
  let tooltipCache = new Map();

  const hideTooltip = () => {
    floatingTooltip?.remove();
    floatingTooltip = null;
  };

  const loadTooltipData = (root) => {
    tooltipCache = new Map();
    root.querySelectorAll('script[data-cc-chart-tooltips]').forEach((script) => {
      const key = script.getAttribute('data-cc-chart-tooltips');
      if (!key) return;
      try {
        tooltipCache.set(key, JSON.parse(script.textContent || '[]'));
      } catch {
        tooltipCache.set(key, []);
      }
    });
  };

  const buildTooltipEl = (item) => {
    const el = document.createElement('div');
    el.setAttribute('data-cc-floating-tooltip', 'true');
    el.className =
      'cc-stacked-bar-tooltip rounded-lg border border-base-300/80 bg-base-300 px-3 py-2 text-xs text-base-content shadow-xl';

    const title = document.createElement('div');
    title.className = 'mb-1 border-b border-base-content/15 pb-1 text-xs font-semibold text-base-content';
    title.textContent = item.month;
    el.appendChild(title);

    const totalRow = document.createElement('div');
    totalRow.setAttribute('data-stacked-bar-label', 'Total');
    totalRow.className = 'mb-1 grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-5';
    const totalLbl = document.createElement('span');
    totalLbl.className = 'cc-muted';
    totalLbl.textContent = 'Total';
    const totalVal = document.createElement('span');
    totalVal.className = 'whitespace-nowrap text-right font-semibold tabular-nums text-base-content';
    totalVal.textContent = item.total;
    totalRow.append(totalLbl, totalVal);
    el.appendChild(totalRow);

    for (const seg of item.segments || []) {
      const row = document.createElement('div');
      row.setAttribute('data-stacked-bar-label', seg.label);
      row.className = 'grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 py-0.5';

      const left = document.createElement('span');
      left.className = 'flex min-w-0 items-center gap-1.5';
      const swatch = document.createElement('span');
      swatch.className = 'inline-block h-2 w-2 shrink-0 rounded-xs';
      swatch.style.background = seg.color;
      const lbl = document.createElement('span');
      lbl.className = 'min-w-0 truncate cc-muted';
      lbl.title = seg.label;
      lbl.textContent = seg.label;
      left.append(swatch, lbl);

      const val = document.createElement('span');
      val.className = 'whitespace-nowrap text-right font-medium tabular-nums text-base-content';
      val.textContent = seg.value;

      row.append(left, val);
      el.appendChild(row);
    }

    return el;
  };

  const showTooltip = (bar) => {
    const chartKey = bar.getAttribute('data-cc-tooltip-chart');
    const idx = Number(bar.getAttribute('data-cc-tooltip-index'));
    if (!chartKey || Number.isNaN(idx)) return;
    const list = tooltipCache.get(chartKey);
    const item = list?.[idx];
    if (!item) return;

    hideTooltip();
    floatingTooltip = buildTooltipEl(item);
    document.body.appendChild(floatingTooltip);

    const gap = 8;
    const edge = 8;
    const barRect = bar.getBoundingClientRect();
    const tooltipRect = floatingTooltip.getBoundingClientRect();
    const maxLeft = Math.max(edge, window.innerWidth - tooltipRect.width - edge);
    const left = Math.min(
      Math.max(barRect.left + barRect.width / 2 - tooltipRect.width / 2, edge),
      maxLeft,
    );

    let top = barRect.top - tooltipRect.height - gap;
    if (top < edge) top = barRect.bottom + gap;
    top = Math.min(
      Math.max(top, edge),
      Math.max(edge, window.innerHeight - tooltipRect.height - edge),
    );

    floatingTooltip.style.left = `${left}px`;
    floatingTooltip.style.top = `${top}px`;
  };

  const initFilterOverlay = (root) => {
    const overlay = root.querySelector('#dashboard-filter-overlay');
    if (!overlay || overlay.dataset.ccBound === 'true') return;
    overlay.dataset.ccBound = 'true';

    const preset = overlay.querySelector('[data-dashboard-date-preset]');
    const dateFields = overlay.querySelector('[data-dashboard-date-fields]');
    const dates = overlay.querySelectorAll('[data-dashboard-custom-date]');

    const syncDates = () => {
      const isCustom = preset?.value === 'custom';
      dateFields?.classList.toggle('hidden', !isCustom);
      dates.forEach((input) => {
        input.disabled = !isCustom;
      });
    };

    overlay.addEventListener('click', (event) => {
      if (event.target === overlay || event.target.classList.contains('cc-dashboard-filter-backdrop')) {
        overlay.classList.remove('cc-open');
      }
    });
    preset?.addEventListener('change', syncDates);
    dates.forEach((input) => {
      input.addEventListener('input', () => {
        if (preset && preset.value !== 'custom') {
          preset.value = 'custom';
          syncDates();
        }
      });
    });
    syncDates();
  };

  const scrollChartsToLatest = (root) => {
    root.querySelectorAll('.cc-chart-scroll').forEach((el) => {
      if (el.scrollWidth > el.clientWidth) {
        el.scrollLeft = el.scrollWidth;
      }
    });
  };

  const bindStackedBars = (root) => {
    root.querySelectorAll('[data-cc-stacked-bar]').forEach((bar) => {
      if (bar.dataset.ccTooltipBound === 'true') return;
      bar.dataset.ccTooltipBound = 'true';
      bar.addEventListener('mouseenter', () => showTooltip(bar));
      bar.addEventListener('mouseleave', hideTooltip);
      bar.addEventListener('focusin', () => showTooltip(bar));
      bar.addEventListener('focusout', () => {
        requestAnimationFrame(() => {
          if (!bar.contains(document.activeElement)) hideTooltip();
        });
      });
    });
  };

  const initDashboard = (root = document) => {
    const container = root.id === 'dashboard-content' ? root : root.querySelector?.('#dashboard-content');
    if (!container) return;
    hideTooltip();
    loadTooltipData(container);
    initFilterOverlay(container);
    bindStackedBars(container);
    scrollChartsToLatest(container);
  };

  document.addEventListener('DOMContentLoaded', () => initDashboard(document));
  document.addEventListener('htmx:beforeSwap', hideTooltip);
  document.addEventListener('htmx:afterSwap', (event) => {
    const target = event.detail?.target;
    if (target) initDashboard(target);
  });
  document.addEventListener('htmx:historyRestore', () => initDashboard(document));
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
      document.getElementById('dashboard-filter-overlay')?.classList.remove('cc-open');
      hideTooltip();
    }
  });
  window.addEventListener('resize', hideTooltip);
  document.addEventListener('scroll', hideTooltip, true);
})();
