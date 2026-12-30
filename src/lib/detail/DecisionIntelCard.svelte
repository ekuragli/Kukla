<script>
  import { invoke } from '@tauri-apps/api/core';

  let { result, fullText = '' } = $props();

  let intel = $state(null);
  let lastAnalyzedKey = $state('');

  $effect(() => {
    const text = (fullText || '').trim();
    const id = result?.decision?.id || 0;
    const key = `${id}:${text.length}`;
    if (text.length < 40 || key === lastAnalyzedKey) {
      if (text.length < 40) intel = null;
      return;
    }
    lastAnalyzedKey = key;
    let cancelled = false;
    invoke('analyze_decision_intel_cmd', {
      docKey: result.online_source === 'bedesten' && id > 0 ? `bedesten:${id}` : id > 0 ? `local:${id}` : null,
      source: result.decision?.source || null,
      daire: result.decision?.daire || null,
      esasNo: result.decision?.esas_no || null,
      kararTarihi: result.decision?.karar_tarihi || null,
      fullText: text,
    })
      .then((res) => { if (!cancelled) intel = res; })
      .catch(() => { if (!cancelled) intel = null; });
    return () => { cancelled = true; };
  });

  async function openAymUrl(url, title) {
    if (!url) return;
    try {
      await invoke('open_decision_in_browser', {
        title: title || 'AYM Karar Arama',
        body: '',
        sourceType: 'aym',
        externalUrl: url,
      });
    } catch (_) {}
  }

  function healthClass(status) {
    if (status === 'guclu') return 'strong';
    if (status === 'supheli') return 'danger';
    if (status === 'dikkat') return 'warn';
    return 'neutral';
  }
</script>

{#if intel}
  <div class="intel-card">
    <div class="intel-row">
      <span class="intel-title">Atıf Denetçisi</span>
      <span class="health-pill {healthClass(intel.citation_health.status)}">
        {intel.citation_health.status_label}
      </span>
      <span class="finality-pill">{intel.jurisdiction.finality_label}</span>
    </div>

    {#if intel.citation_health.warnings?.length}
      <ul class="warn-list">
        {#each intel.citation_health.warnings as w}
          <li>{w}</li>
        {/each}
      </ul>
    {/if}

    {#if intel.jurisdiction.notes?.length}
      <ul class="note-list">
        {#each intel.jurisdiction.notes as n}
          <li>{n}</li>
        {/each}
      </ul>
    {/if}

    {#if intel.reversal_reasons?.length}
      <div class="sub-block">
        <span class="sub-label">Bozma / Hata Sebepleri:</span>
        <div class="pill-wrap">
          {#each intel.reversal_reasons as r}
            <span class="reason-pill" title={r.quote}>{r.label}</span>
          {/each}
        </div>
      </div>
    {/if}

    {#if intel.citation_health.incoming?.length || intel.citation_health.outgoing?.length}
      <div class="sub-block">
        {#if intel.citation_health.incoming?.length}
          <span class="sub-label">Gelen Atıf: {intel.citation_health.incoming.length}</span>
        {/if}
        {#if intel.citation_health.outgoing?.length}
          <span class="sub-label">Giden Atıf: {intel.citation_health.outgoing.length}</span>
          <div class="pill-wrap">
            {#each intel.citation_health.outgoing.slice(0, 6) as edge}
              <span class="cite-pill {edge.relation}" title={edge.quote}>{edge.target_label}</span>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    {#if intel.aym_refs?.length}
      <div class="sub-block">
        <span class="sub-label">AYM Atıfları:</span>
        <div class="pill-wrap">
          {#each intel.aym_refs as aym}
            <button
              type="button"
              class="aym-btn"
              onclick={() => openAymUrl(aym.search_url, aym.citation)}
            >{aym.citation}</button>
          {/each}
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .intel-card {
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 12px 14px;
    margin-bottom: 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 12px;
  }
  .intel-row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .intel-title { font-weight: 700; font-size: 11px; text-transform: uppercase; color: var(--text-muted); letter-spacing: 0.4px; }
  .health-pill { font-size: 11px; font-weight: 600; padding: 2px 8px; border-radius: 4px; }
  .health-pill.strong { background: rgba(34, 197, 94, 0.15); color: #4ade80; }
  .health-pill.warn { background: rgba(234, 179, 8, 0.15); color: #facc15; }
  .health-pill.danger { background: rgba(239, 68, 68, 0.15); color: #f87171; }
  .health-pill.neutral { background: rgba(148, 163, 184, 0.15); color: #94a3b8; }
  .finality-pill { font-size: 11px; padding: 2px 8px; border-radius: 4px; background: var(--bg-tertiary); color: var(--text-secondary); border: 1px solid var(--border); }
  .warn-list, .note-list { margin: 0; padding-left: 18px; font-size: 11px; color: #facc15; }
  .note-list { color: var(--text-secondary); }
  .sub-block { display: flex; flex-direction: column; gap: 4px; }
  .sub-label { font-size: 11px; color: var(--text-muted); font-weight: 600; }
  .pill-wrap { display: flex; gap: 6px; flex-wrap: wrap; }
  .reason-pill { font-size: 11px; padding: 2px 7px; border-radius: 4px; background: rgba(99, 102, 241, 0.15); color: #818cf8; }
  .cite-pill { font-size: 11px; padding: 2px 7px; border-radius: 4px; background: var(--bg-tertiary); color: var(--text-secondary); border: 1px solid var(--border); }
  .cite-pill.degisiklik_uyari { border-color: #f87171; color: #f87171; }
  .cite-pill.ayrisan { border-color: #facc15; color: #facc15; }
  .aym-btn { font-size: 11px; padding: 2px 8px; border-radius: 4px; background: rgba(56, 189, 248, 0.15); color: #38bdf8; }
  .aym-btn:hover { background: rgba(56, 189, 248, 0.25); }
</style>
