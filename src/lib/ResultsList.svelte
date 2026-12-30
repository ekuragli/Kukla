<script>
  import ResultsFilters from './search/ResultsFilters.svelte';
  import ResultCard from './search/ResultCard.svelte';
  import ComparisonDrawer from './search/ComparisonDrawer.svelte';
  import QueryChipsBar from './search/QueryChipsBar.svelte';
  import SearchIntelBar from './search/SearchIntelBar.svelte';

  let {
    results,
    isLoading,
    hasMore = false,
    loadingMore = false,
    onloadmore,
    onselect,
    filters,
    onfilterchange,
    showFilters = $bindable(false),
    focusedIndex = $bindable(-1),
    searchMode = '',
    totalOnline = 0,
    searchQuery = '',
    queryPlan = null,
    onchipschange = null,
    pendingReorderCount = 0,
    onapplyreorder = null,
    onapplyquery = null,
  } = $props();

  let compareIds = $state([]);
  let showCompare = $state(false);

  function toggleCompare(result) {
    const id = result.decision.id;
    if (compareIds.includes(id)) {
      compareIds = compareIds.filter((x) => x !== id);
    } else if (compareIds.length < 5) {
      compareIds = [...compareIds, id];
    }
  }

  function filteredResults() {
    let rows = results || [];
    if (filters?.esas_no) {
      const q = filters.esas_no.trim().toLowerCase();
      rows = rows.filter((r) => (r.decision?.esas_no || '').toLowerCase().includes(q));
    }
    if (filters?.karar_no) {
      const q = filters.karar_no.trim().toLowerCase();
      rows = rows.filter((r) => (r.decision?.karar_no || '').toLowerCase().includes(q));
    }
    return rows;
  }

  function selectedForCompare() {
    return (results || []).filter((r) => compareIds.includes(r.decision.id));
  }

  function updateFilter(key, value) {
    onfilterchange?.({ ...filters, [key]: value });
  }

  function clearFilters() {
    onfilterchange?.({
      daire: null,
      year_start: null,
      year_end: null,
      court_type: null,
      source: null,
      score_min: null,
      score_max: null,
      esas_no: null,
      karar_no: null,
      sort_by: 'relevance',
    });
  }

  function hasActiveFilters() {
    return filters?.daire || filters?.year_start || filters?.year_end
      || filters?.court_type || filters?.source
      || filters?.score_min != null || filters?.score_max != null
      || filters?.esas_no || filters?.karar_no;
  }

  function searchModeLabel() {
    if (searchMode === 'hybrid_semantic') return 'Hibrit (semantic + keyword)';
    if (searchMode === 'online_keyword') return 'Çevrimiçi arama';
    return '';
  }
</script>

<div class="results-list">
  {#if isLoading}
    <div class="loading-state">
      <div class="spinner"></div>
      <p>Kararlar taranıyor...</p>
    </div>
  {:else if results.length > 0}
    <QueryChipsBar {queryPlan} {onchipschange} {isLoading} />
    <SearchIntelBar {results} {searchQuery} {onapplyquery} />
    {#if pendingReorderCount > 0 && onapplyreorder}
      <div class="reorder-banner">
        <span>{pendingReorderCount} kararın tam metni doğrulandı.</span>
        <button type="button" class="reorder-btn" onclick={onapplyreorder}>Yeniden Sırala</button>
      </div>
    {/if}
    <div class="results-header">
      <span class="count">
        {filteredResults().length} sonuç gösteriliyor{#if totalOnline > 0} · {totalOnline.toLocaleString('tr-TR')} çevrimiçi{/if}
        {#if searchModeLabel()}
          <span class="mode-badge">{searchModeLabel()}</span>
        {/if}
      </span>
      <div class="header-actions">
        {#if compareIds.length >= 2}
          <button type="button" class="compare-btn" onclick={() => { showCompare = true; }}>
            Karşılaştır ({compareIds.length})
          </button>
        {/if}
        {#if hasActiveFilters()}
          <span class="filter-active-badge">Filtre aktif</span>
        {/if}
        <button class="filter-toggle" onclick={() => showFilters = !showFilters}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <polygon points="22 3 2 3 10 12.46 10 19 14 21 14 12.46 22 3"/>
          </svg>
          Filtrele
        </button>
      </div>
    </div>

    {#if showFilters}
      <ResultsFilters
        {filters}
        hasActiveFilters={hasActiveFilters()}
        onupdate={updateFilter}
        onclear={clearFilters}
      />
    {/if}

    <div class="results-scroll">
      {#each filteredResults() as result, i}
        <div class="result-row">
          <input
            type="checkbox"
            class="cmp-check"
            checked={compareIds.includes(result.decision.id)}
            onchange={() => toggleCompare(result)}
            aria-label="Karşılaştırmaya ekle"
          />
          <div class="cmp-card">
            <ResultCard
              {result}
              focused={focusedIndex === i}
              onclick={() => { focusedIndex = i; onselect(result); }}
            />
          </div>
        </div>
      {/each}
    </div>
    {#if showCompare}
      <ComparisonDrawer
        selected={selectedForCompare()}
        query={searchQuery}
        onclose={() => { showCompare = false; }}
      />
    {/if}
    {#if hasMore}
      <div class="load-more-row">
        <button
          type="button"
          class="load-more-btn"
          onclick={() => onloadmore?.()}
          disabled={loadingMore}
        >
          {loadingMore ? 'Yükleniyor...' : 'Daha Fazla Sonuç Yükle'}
        </button>
      </div>
    {/if}
  {:else}
    <div class="empty-state">
      <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="var(--text-muted)" stroke-width="1.5">
        <circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>
      </svg>
      <p>Henüz arama yapılmadı. Sorgunuzu yazın veya PDF yükleyin</p>
      <p class="hint">Örn: "Kira bedelinin uyarlanması", "iş kazası tazminatı"</p>
    </div>
  {/if}
</div>

<style>
  .results-list { flex: 1; display: flex; flex-direction: column; overflow: hidden; }
  .results-header { padding: 12px 24px; border-bottom: 1px solid var(--border); font-size: 13px; color: var(--text-secondary); display: flex; justify-content: space-between; align-items: center; }
  .mode-badge { display: inline-block; margin-left: 8px; font-size: 11px; color: var(--accent); background: var(--accent-muted); padding: 2px 6px; border-radius: 4px; }
  .header-actions { display: flex; align-items: center; gap: 8px; }
  .filter-active-badge { font-size: 11px; font-weight: 600; color: var(--accent); background: var(--accent-muted); padding: 2px 8px; border-radius: 4px; }
  .filter-toggle { display: flex; align-items: center; gap: 4px; background: transparent; color: var(--text-muted); font-size: 12px; padding: 4px 8px; border-radius: var(--radius); }
  .filter-toggle:hover { background: var(--bg-tertiary); color: var(--text-primary); }
  .results-scroll { flex: 1; overflow-y: auto; padding: 12px 24px; display: flex; flex-direction: column; gap: 8px; }
  .loading-state { display: flex; flex-direction: column; align-items: center; justify-content: center; flex: 1; gap: 12px; color: var(--text-secondary); font-size: 14px; }
  .spinner { width: 28px; height: 28px; border: 3px solid var(--bg-tertiary); border-top-color: var(--accent); border-radius: 50%; animation: spin 0.8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .load-more-row { padding: 12px 24px 20px; border-top: 1px solid var(--border); display: flex; justify-content: center; }
  .load-more-btn { background: var(--bg-secondary); border: 1px solid var(--border); color: var(--text-primary); padding: 8px 16px; border-radius: var(--radius); font-size: 13px; font-weight: 600; transition: all 0.15s; }
  .load-more-btn:hover:not(:disabled) { border-color: var(--accent); color: var(--accent); }
  .load-more-btn:disabled { opacity: 0.6; cursor: not-allowed; }
  .empty-state { display: flex; flex-direction: column; align-items: center; justify-content: center; flex: 1; gap: 12px; color: var(--text-muted); font-size: 14px; }
  .hint { font-size: 12px; color: var(--text-muted); }
  .compare-btn { font-size: 12px; font-weight: 600; color: #fff; background: var(--accent); padding: 4px 10px; border-radius: var(--radius); }
  .result-row { display: flex; align-items: stretch; gap: 8px; }
  .cmp-check { width: 16px; margin-top: 16px; align-self: flex-start; accent-color: var(--accent); cursor: pointer; }
  .cmp-card { flex: 1; min-width: 0; }
  .reorder-banner { display: flex; align-items: center; justify-content: space-between; padding: 6px 24px; background: rgba(34, 197, 94, 0.1); border-bottom: 1px solid rgba(34, 197, 94, 0.25); font-size: 12px; color: #4ade80; }
  .reorder-btn { background: rgba(34, 197, 94, 0.2); color: #4ade80; font-size: 11px; font-weight: 600; padding: 3px 10px; border-radius: 4px; }
  .reorder-btn:hover { background: rgba(34, 197, 94, 0.3); }
</style>
