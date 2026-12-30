export function detectModKey() {
  if (typeof navigator === 'undefined') return 'Ctrl';
  const ua = navigator.userAgent || '';
  const platform = navigator.userAgentData?.platform || '';
  return /Mac|iPhone|iPad/.test(platform + ua) ? '⌘' : 'Ctrl';
}

export function isTypingContext() {
  const el = document.activeElement;
  if (!el) return false;
  const tag = el.tagName;
  return tag === 'INPUT' || tag === 'TEXTAREA' || el.isContentEditable;
}

export function focusSearchInput() {
  requestAnimationFrame(() => {
    const textarea = document.querySelector('.search-bar textarea');
    if (textarea instanceof HTMLTextAreaElement) {
      textarea.focus();
      textarea.select();
    }
  });
}

export function scrollFocusedResultIntoView() {
  requestAnimationFrame(() => {
    const card = document.querySelector('.result-card.focused');
    card?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  });
}

export function createKeydownHandler(ctx) {
  return function handleKeydown(e) {
    const mod = e.ctrlKey || e.metaKey;

    if (mod && e.key === '/') {
      e.preventDefault();
      ctx.toggleShortcuts();
      ctx.pingActivity();
      return;
    }

    if (ctx.isShortcutsOpen()) {
      if (e.key === 'Escape') {
        e.preventDefault();
        ctx.closeShortcuts();
      }
      return;
    }

    if (ctx.isOnboardingOpen()) return;

    if (mod && e.key === 'k') {
      e.preventDefault();
      ctx.focusSearch();
      ctx.pingActivity();
      return;
    }

    if (mod && e.key === 'l') {
      e.preventDefault();
      ctx.lock();
      return;
    }

    if (mod && e.key === 'j') {
      e.preventDefault();
      ctx.toggleChat();
      return;
    }

    if (mod && e.key === 'e') {
      e.preventDefault();
      const exportBtn = document.querySelector('.export-btn');
      if (exportBtn instanceof HTMLButtonElement && !exportBtn.disabled) exportBtn.click();
      ctx.pingActivity();
      return;
    }

    if (e.key === 'F9') {
      e.preventDefault();
      ctx.navigate('cases');
      ctx.pingActivity();
      return;
    }

    if (mod && !e.shiftKey && !e.altKey) {
      const viewKeys = { '1': 'search', '2': 'upload', '3': 'archive', '4': 'settings', '5': 'convert' };
      if (viewKeys[e.key]) {
        e.preventDefault();
        ctx.navigate(viewKeys[e.key]);
        if (viewKeys[e.key] === 'search') ctx.focusSearch();
        ctx.pingActivity();
        return;
      }
    }

    if (e.key === 'Escape') {
      if (ctx.hasSelectedResult()) {
        ctx.back();
        return;
      }
      if (ctx.isFiltersOpen()) {
        ctx.closeFilters();
        return;
      }
      if (ctx.getFocusedIndex() >= 0) {
        ctx.setFocusedIndex(-1);
        return;
      }
    }

    const results = ctx.getResults();
    if (ctx.getActiveView() === 'search' && !ctx.hasSelectedResult() && results.length > 0 && !isTypingContext()) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        const cur = ctx.getFocusedIndex();
        ctx.setFocusedIndex(cur < 0 ? 0 : Math.min(cur + 1, results.length - 1));
        scrollFocusedResultIntoView();
        ctx.pingActivity();
        return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        ctx.setFocusedIndex(Math.max(ctx.getFocusedIndex() - 1, 0));
        scrollFocusedResultIntoView();
        ctx.pingActivity();
        return;
      }
      if (e.key === 'Enter' && ctx.getFocusedIndex() >= 0) {
        e.preventDefault();
        ctx.selectResult(results[ctx.getFocusedIndex()]);
        return;
      }
    }

    ctx.pingActivity();
  };
}
