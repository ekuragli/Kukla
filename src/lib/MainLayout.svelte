<script>
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { formatInvokeError } from './formatters.js';
  import SearchBar from './SearchBar.svelte';
  import ResultsList from './ResultsList.svelte';
  import DetailPanel from './DetailPanel.svelte';
  import UploadPanel from './UploadPanel.svelte';
  import SettingsPanel from './SettingsPanel.svelte';
  import CasesPanel from './cases/CasesPanel.svelte';
  import MorningBriefingPanel from './practice/MorningBriefingPanel.svelte';
  import DeadlinesBanner from './cases/DeadlinesBanner.svelte';
  import PersonalArchive from './PersonalArchive.svelte';
  import ToolsHub from './tools/ToolsHub.svelte';
  import ChatDrawer from './ChatDrawer.svelte';
  import OnboardingOverlay from './OnboardingOverlay.svelte';
  import ShortcutsOverlay from './ShortcutsOverlay.svelte';
  import FaqOverlay from './FaqOverlay.svelte';
  import UpdateNotifier from './UpdateNotifier.svelte';
  import AppSidebar from './layout/AppSidebar.svelte';
  import { createKeydownHandler, detectModKey, focusSearchInput } from './layout/shortcuts.js';
  import {
    applyHydratedEvent,
    applyScoreFilter,
    dedupeSearchResults,
    fillSearchTextarea,
    mapSearchResults,
    reorderByVerifiedScore,
  } from './layout/searchHelpers.js';

  let { onlock } = $props();

  const modKey = detectModKey();

  let results = $state([]);
  let selectedResult = $state(null);
  let isLoading = $state(false);
  let error = $state('');
  let activeView = $state('search');
  let chatOpen = $state(false);
  let chatContext = $state(null);
  let filters = $state({
    daire: null,
    year_start: null,
    year_end: null,
    court_type: null,
    source: null,
    score_min: null,
    score_max: null,
    sort_by: 'relevance',
  });
  let totalOnline = $state(0);
  let queryPlan = $state(null);
  let activeSearchId = $state('');
  let pendingReorderCount = $state(0);
  let showOnboarding = $state(false);
  let showShortcuts = $state(false);
  let showFaq = $state(false);
  let showFilters = $state(false);
  let searchPrefill = $state('');
  let searchMode = $state('');
  let archiveEnabled = $state(false);
  let focusedResultIndex = $state(-1);
  let lastQuery = $state('');
  let prevFilterSnapshot = $state(null);
  let searchPage = $state(1);
  let hasMoreResults = $state(false);
  let loadingMore = $state(false);
  let activityTimer = null;

  function focusSearch() {
    activeView = 'search';
    focusSearchInput();
  }

  const handleKeydown = createKeydownHandler({
    toggleShortcuts: () => { showShortcuts = !showShortcuts; },
    isShortcutsOpen: () => showShortcuts,
    closeShortcuts: () => { showShortcuts = false; },
    isOnboardingOpen: () => showOnboarding,
    focusSearch,
    lock: handleLock,
    toggleChat,
    navigate: (view) => { activeView = view; },
    hasSelectedResult: () => Boolean(selectedResult),
    back: handleBack,
    isFiltersOpen: () => showFilters,
    closeFilters: () => { showFilters = false; },
    getFocusedIndex: () => focusedResultIndex,
    setFocusedIndex: (idx) => { focusedResultIndex = idx; },
    getResults: () => results,
    getActiveView: () => activeView,
    selectResult: handleSelectResult,
    pingActivity: scheduleActivityPing,
  });

  function showOnboardingIfFirstRun() {
    try {
      const seen = localStorage.getItem('kukla_onboarding_seen');
      if (!seen) {
        showOnboarding = true;
        localStorage.setItem('kukla_onboarding_seen', 'true');
      }
    } catch (_) {
      // localStorage unavailable
    }
  }

  $effect(() => {
    showOnboardingIfFirstRun();
    invoke('get_settings')
      .then((s) => { archiveEnabled = s.personal_archive_enabled; })
      .catch(() => {});
  });

  async function runSearch(query, { append = false, customChips = null } = {}) {
    if (append) { loadingMore = true; } else {
      isLoading = true; error = ''; selectedResult = null; focusedResultIndex = -1;
      searchPage = 1; hasMoreResults = false; pendingReorderCount = 0;
    }
    lastQuery = query;
    try {
      const courtTypes = filters.court_type
        ? [filters.court_type]
        : ['YARGITAYKARARI', 'DANISTAYKARAR', 'ISTINAFHUKUK', 'YERELHUKUK', 'KYB'];
      const response = await invoke('search_unified', {
        query, courtTypes,
        daire: filters.daire || null,
        yearStart: filters.year_start || null,
        yearEnd: filters.year_end || null,
        sourceFilter: filters.source || null,
        page: append ? searchPage + 1 : 1,
        sortBy: filters.sort_by || 'relevance',
        customChips,
      });
      searchMode = response.search_mode || '';
      totalOnline = response.total_online || 0;
      if (!append) { queryPlan = response.query_plan || null; activeSearchId = response.search_id || ''; }
      const mapped = applyScoreFilter(mapSearchResults(response.results), filters);
      results = append ? dedupeSearchResults([...results, ...mapped]) : mapped;
      searchPage = response.page;
      hasMoreResults = response.has_more;
    } catch (e) {
      const msg = formatInvokeError(e);
      if (msg.includes('Oturum kilitli') || msg.includes('zaman aşımı')) { onlock(); return; }
      if (!append) error = msg || 'Arama yapılamadı. İnternet bağlantınızı kontrol edin veya tekrar deneyin.';
    } finally {
      if (append) loadingMore = false; else isLoading = false;
    }
  }

  async function handleSearch(query) {
    await runSearch(query);
  }

  async function handleLoadMore() {
    if (!lastQuery.trim() || loadingMore || !hasMoreResults) return;
    await runSearch(lastQuery, { append: true });
  }

  function handleSearchFromPdf(text) {
    searchPrefill = text;
    activeView = 'search';
    handleSearch(text);
  }

  function handleSearchFromHistory(query) {
    fillSearchTextarea(query);
    handleSearch(query);
  }

  function handleSelectResult(result) {
    selectedResult = result;
  }

  function handleBack() {
    selectedResult = null;
  }

  function toggleChat() {
    chatOpen = !chatOpen;
    if (!chatOpen) chatContext = null;
    scheduleActivityPing();
  }

  function askChat(context) {
    chatContext = context;
    chatOpen = true;
  }

  function handleFilterChange(newFilters) {
    filters = newFilters;
  }

  $effect(() => {
    const snapshot = JSON.stringify({
      daire: filters.daire,
      year_start: filters.year_start,
      year_end: filters.year_end,
      court_type: filters.court_type,
      source: filters.source,
      sort_by: filters.sort_by,
    });
    if (prevFilterSnapshot === null) {
      prevFilterSnapshot = snapshot;
      return;
    }
    if (prevFilterSnapshot === snapshot) return;
    prevFilterSnapshot = snapshot;
    if (!lastQuery.trim() || activeView !== 'search' || selectedResult) return;
    handleSearch(lastQuery);
  });

  async function handleLock() {
    try {
      await invoke('auth_lock');
    } catch (_) {}
    onlock();
  }

  function scheduleActivityPing() {
    if (activityTimer) clearTimeout(activityTimer);
    activityTimer = setTimeout(async () => {
      try {
        await invoke('auth_ping_activity');
      } catch (_) {}
    }, 1000);
  }

  async function checkSession() {
    try {
      const active = await invoke('auth_check_session');
      if (!active) onlock();
    } catch (_) {
      onlock();
    }
  }

  $effect(() => {
    if (typeof window === 'undefined') return;

    const onActivity = () => scheduleActivityPing();
    const sessionInterval = setInterval(checkSession, 30_000);

    window.addEventListener('mousemove', onActivity);
    window.addEventListener('mousedown', onActivity);
    window.addEventListener('scroll', onActivity, true);
    let unlistenHydrated = null;
    listen('search://card-hydrated', (ev) => {
      if (!ev.payload || ev.payload.search_id !== activeSearchId) return;
      const { list, updated } = applyHydratedEvent(results, ev.payload);
      if (updated) { results = list; pendingReorderCount += 1; }
    }).then((fn) => { unlistenHydrated = fn; }).catch(() => {});

    return () => {
      clearInterval(sessionInterval);
      if (activityTimer) clearTimeout(activityTimer);
      if (unlistenHydrated) unlistenHydrated();
      window.removeEventListener('mousemove', onActivity);
      window.removeEventListener('mousedown', onActivity);
      window.removeEventListener('scroll', onActivity, true);
    };
  });
</script>

<svelte:window onkeydown={handleKeydown} />

{#if showOnboarding}
  <OnboardingOverlay onclose={() => showOnboarding = false} />
{/if}

{#if showShortcuts}
  <ShortcutsOverlay onclose={() => showShortcuts = false} {modKey} />
{/if}

{#if showFaq}
  <FaqOverlay onclose={() => showFaq = false} />
{/if}

<div class="layout">
  <AppSidebar
    {activeView}
    {archiveEnabled}
    {chatOpen}
    onnavigate={(view) => { activeView = view; }}
    onsearchhistory={handleSearchFromHistory}
    ontogglechat={toggleChat}
    onshowfaq={() => showFaq = true}
    onshowonboarding={() => showOnboarding = true}
    onlock={handleLock}
  />

  <main class="main-content">
    <UpdateNotifier />
    <DeadlinesBanner onopen={() => { activeView = 'cases'; }} />
    {#if activeView === 'briefing'}
      <MorningBriefingPanel onopencases={() => { activeView = 'cases'; }} />
    {:else if activeView === 'cases'}
      <CasesPanel />
    {:else if activeView === 'search'}
      {#if selectedResult}
        <DetailPanel
          result={selectedResult}
          onback={handleBack}
          searchQuery={lastQuery}
          onaskchat={askChat}
        />
      {:else}
        <div class="search-view">
          <SearchBar onsearch={handleSearch} isLoading={isLoading} initialQuery={searchPrefill} />
          {#if error}
            <div class="error-banner" role="alert" aria-live="polite">
              <span>{error}</span>
              <button class="retry-btn" onclick={() => handleSearch(lastQuery)}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                  <polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/>
                </svg>
                Tekrar Dene
              </button>
            </div>
          {/if}
          <ResultsList
            results={results}
            isLoading={isLoading}
            hasMore={hasMoreResults}
            loadingMore={loadingMore}
            onloadmore={handleLoadMore}
            onselect={handleSelectResult}
            bind:filters
            bind:showFilters
            bind:focusedIndex={focusedResultIndex}
            onfilterchange={handleFilterChange}
            {searchMode}
            {totalOnline}
            searchQuery={lastQuery}
            {queryPlan}
            onchipschange={(chips) => runSearch(lastQuery, { customChips: chips })}
            {pendingReorderCount}
            onapplyreorder={() => { results = reorderByVerifiedScore(results); pendingReorderCount = 0; }}
            onapplyquery={(q) => { fillSearchTextarea(q); handleSearch(q); }}
          />
        </div>
      {/if}
    {:else if activeView === 'upload'}
      <UploadPanel onsearchfrompdf={handleSearchFromPdf} />
    {:else if activeView === 'archive'}
      <PersonalArchive onsettingschange={(enabled) => archiveEnabled = enabled} />
    {:else if activeView === 'settings'}
      <SettingsPanel {onlock} />
    {:else if activeView === 'convert'}
      <ToolsHub />
    {/if}
    {#if chatOpen}
      <ChatDrawer
        onclose={() => { chatOpen = false; chatContext = null; }}
        context={chatContext}
      />
    {/if}
  </main>
</div>

<style>
  .layout {
    display: flex;
    height: 100vh;
  }

  .main-content {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    position: relative;
  }

  .search-view {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
  }

  .error-banner {
    background: rgba(239, 68, 68, 0.1);
    color: var(--danger);
    padding: 10px 20px;
    font-size: 13px;
    border-bottom: 1px solid rgba(239, 68, 68, 0.2);
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .error-banner span {
    flex: 1;
  }

  .retry-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    background: rgba(239, 68, 68, 0.2);
    color: var(--danger);
    padding: 5px 12px;
    border-radius: var(--radius);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    transition: all 0.15s;
  }

  .retry-btn:hover {
    background: rgba(239, 68, 68, 0.3);
  }
</style>
