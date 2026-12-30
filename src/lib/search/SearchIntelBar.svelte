<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { results = [], searchQuery = '', onapplyquery = null } = $props();

  let activeTab = $state('');
  let incidentDate = $state('');
  let timeTravel = $state(null);
  let alerts = $state([]);
  let alertMsg = $state('');
  let busy = $state(false);

  const facets = $derived.by(() => {
    const rows = results || [];
    return {
      total: rows.length,
      high: rows.filter((r) => r.authority_tier === 'ibk' || r.authority_tier === 'genel_kurul').length,
      bozma: rows.filter((r) => r.outcome_tag === 'bozma').length,
      onama: rows.filter((r) => r.outcome_tag === 'onama' || r.outcome_tag === 'bam_esastan_ret').length,
      bam: rows.filter((r) => r.decision?.source === 'Bam').length,
      dissent: rows.filter((r) => r.has_dissent).length,
    };
  });

  function toggleTab(tab) {
    activeTab = activeTab === tab ? '' : tab;
    if (activeTab === 'alerts') loadAlerts();
  }

  async function runTimeTravel() {
    if (!incidentDate || !searchQuery?.trim()) return;
    busy = true;
    try {
      timeTravel = await invoke('time_travel_advice_cmd', { query: searchQuery, incidentDate });
    } catch (e) {
      alertMsg = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }

  async function loadAlerts() {
    try { alerts = await invoke('list_precedent_alerts_cmd'); } catch (_) {}
  }

  async function createAlert() {
    if (!searchQuery?.trim()) return;
    busy = true;
    alertMsg = '';
    try {
      await invoke('create_precedent_alert_cmd', {
        input: { case_folder_id: null, title: searchQuery.slice(0, 60), query_text: searchQuery, daire: null },
      });
      alertMsg = 'İçtihat alarmı kaydedildi.';
      await loadAlerts();
    } catch (e) {
      alertMsg = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }

  async function checkAlert(id) {
    busy = true;
    alertMsg = '';
    try {
      const res = await invoke('check_precedent_alert_cmd', { id });
      alertMsg = res.new_count > 0 ? `${res.new_count} yeni karar bulundu!` : `Yeni karar yok (toplam ${res.total_online}).`;
      await loadAlerts();
    } catch (e) {
      alertMsg = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }

  async function deleteAlert(id) {
    try {
      await invoke('delete_precedent_alert_cmd', { id });
      await loadAlerts();
    } catch (_) {}
  }

  async function openAymSearch() {
    if (!searchQuery?.trim()) return;
    try {
      const url = await invoke('get_aym_search_link_cmd', { query: searchQuery });
      await invoke('open_decision_in_browser', { title: 'AYM Bilgi Bankası', body: '', sourceType: 'aym', externalUrl: url });
    } catch (e) {
      alertMsg = formatInvokeError(e);
    }
  }
</script>

<div class="intel-bar">
  <div class="bar-row">
    <div class="facet-strip">
      {#if facets.high > 0}<span class="f-pill high">İBK/Kurul: {facets.high}</span>{/if}
      {#if facets.bozma > 0}<span class="f-pill bozma">Bozma: {facets.bozma}</span>{/if}
      {#if facets.onama > 0}<span class="f-pill onama">Onama/Esastan Ret: {facets.onama}</span>{/if}
      {#if facets.bam > 0}<span class="f-pill">BAM: {facets.bam}</span>{/if}
      {#if facets.dissent > 0}<span class="f-pill">Karşı Oy: {facets.dissent}</span>{/if}
    </div>
    <div class="tool-btns">
      <button type="button" class="t-btn" class:active={activeTab === 'time'} onclick={() => toggleTab('time')}>
        Olay Tarihi
      </button>
      <button type="button" class="t-btn" class:active={activeTab === 'alerts'} onclick={() => toggleTab('alerts')}>
        Alarm ({alerts.length})
      </button>
      <button type="button" class="t-btn aym" onclick={openAymSearch}>AYM'de Ara</button>
    </div>
  </div>

  {#if activeTab === 'time'}
    <div class="panel">
      <div class="inline-row">
        <label for="incident-date">Olay / Sözleşme Tarihi:</label>
        <input id="incident-date" type="date" bind:value={incidentDate} />
        <button type="button" class="t-btn active" onclick={runTimeTravel} disabled={busy || !incidentDate}>
          Yürürlük Kontrolü
        </button>
      </div>
      {#if timeTravel}
        {#each timeTravel.mappings as m}
          <div class="map-item">
            <strong>{m.modern_code} → {m.applicable_code}</strong>: {m.note}
          </div>
        {/each}
        {#each timeTravel.warnings as w}
          <div class="warn-item">{w}</div>
        {/each}
        {#if timeTravel.extra_query_terms?.length && onapplyquery}
          <button type="button" class="t-btn active" onclick={() => onapplyquery(timeTravel.augmented_query)}>
            Tarihli Sorguyu Uygula ({timeTravel.extra_query_terms.join(', ')})
          </button>
        {:else if !timeTravel.mappings?.length && !timeTravel.warnings?.length}
          <span class="muted">Seçilen tarihte özel bir eski/yeni kanun geçişi tespit edilmedi.</span>
        {/if}
      {/if}
    </div>
  {/if}

  {#if activeTab === 'alerts'}
    <div class="panel">
      <div class="inline-row">
        <button type="button" class="t-btn active" onclick={createAlert} disabled={busy || !searchQuery?.trim()}>
          Bu Sorgu İçin Alarm Kur
        </button>
        {#if alertMsg}<span class="muted">{alertMsg}</span>{/if}
      </div>
      {#each alerts as a}
        <div class="alert-row">
          <span class="alert-title">{a.title}</span>
          {#if a.unread_count > 0}<span class="f-pill high">+{a.unread_count} yeni</span>{/if}
          <button type="button" class="t-btn" onclick={() => checkAlert(a.id)} disabled={busy}>Kontrol Et</button>
          <button type="button" class="t-btn del" onclick={() => deleteAlert(a.id)}>Sil</button>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .intel-bar { padding: 6px 24px; border-bottom: 1px solid var(--border); background: var(--bg-primary); font-size: 11px; display: flex; flex-direction: column; gap: 6px; }
  .bar-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
  .facet-strip, .tool-btns, .inline-row { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .f-pill { padding: 1px 7px; border-radius: 4px; background: var(--bg-tertiary); color: var(--text-secondary); font-weight: 600; }
  .f-pill.high { background: rgba(245, 158, 11, 0.2); color: #fbbf24; }
  .f-pill.bozma { background: rgba(239, 68, 68, 0.15); color: #f87171; }
  .f-pill.onama { background: rgba(34, 197, 94, 0.15); color: #4ade80; }
  .t-btn { padding: 3px 9px; border-radius: 4px; background: var(--bg-secondary); border: 1px solid var(--border); color: var(--text-secondary); font-size: 11px; }
  .t-btn.active { border-color: var(--accent); color: var(--accent); }
  .t-btn.aym { border-color: rgba(56, 189, 248, 0.4); color: #38bdf8; }
  .t-btn.del:hover { color: var(--danger); }
  .panel { padding: 8px 10px; border-radius: var(--radius); background: var(--bg-secondary); border: 1px solid var(--border); display: flex; flex-direction: column; gap: 6px; }
  .map-item { color: var(--text-primary); }
  .warn-item { color: #facc15; }
  .muted { color: var(--text-muted); }
  .alert-row { display: flex; align-items: center; gap: 8px; }
  .alert-title { flex: 1; color: var(--text-primary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  input[type='date'] { font-size: 11px; padding: 2px 6px; background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: 4px; }
</style>
