<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';
  import CaseLedgerSection from './CaseLedgerSection.svelte';
  import CaseDocumentsTab from './CaseDocumentsTab.svelte';
  import CaseLitigationTab from './CaseLitigationTab.svelte';
  import CaseFilingTab from './CaseFilingTab.svelte';
  import CasePortfolioTab from './CasePortfolioTab.svelte';

  let { folder, onback, onchanged } = $props();

  let tab = $state('decisions');
  let decisions = $state([]);
  let deadlines = $state([]);
  let selectedIds = $state([]);
  let error = $state('');
  let okMsg = $state('');
  let dlTitle = $state('');
  let dlDate = $state('');
  let dlKind = $state('kesin_sure');
  let dlNote = $state('');
  let caseFacts = $state('');
  let petitionType = $state('dava');
  let generating = $state(false);
  let draftResult = $state(null);

  async function loadDetails() {
    error = '';
    try {
      const [decRows, dlRows] = await Promise.all([
        invoke('list_case_decisions', { folderId: folder.id }),
        invoke('list_case_deadlines', { folderId: folder.id }),
      ]);
      decisions = decRows || [];
      deadlines = dlRows || [];
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  $effect(() => {
    const _id = folder.id;
    selectedIds = [];
    draftResult = null;
    okMsg = '';
    loadDetails();
  });

  function toggleDecision(id) {
    selectedIds = selectedIds.includes(id)
      ? selectedIds.filter((x) => x !== id)
      : selectedIds.length < 5 ? [...selectedIds, id] : selectedIds;
  }

  async function updateStance(dec, stance) {
    try {
      await invoke('update_case_decision_meta', { id: dec.id, stance, note: dec.note });
      await loadDetails();
    } catch (e) { error = formatInvokeError(e); }
  }

  async function removeDecision(id) {
    try {
      await invoke('delete_case_decision', { id });
      selectedIds = selectedIds.filter((x) => x !== id);
      await loadDetails();
      onchanged?.();
    } catch (e) { error = formatInvokeError(e); }
  }

  async function addDeadline() {
    if (!dlTitle.trim() || !dlDate) return;
    try {
      await invoke('add_case_deadline', {
        input: { folder_id: folder.id, title: dlTitle.trim(), due_date: dlDate, kind: dlKind, note: dlNote.trim() },
      });
      dlTitle = ''; dlDate = ''; dlNote = '';
      await loadDetails();
      onchanged?.();
    } catch (e) { error = formatInvokeError(e); }
  }

  async function toggleDone(dl) {
    try {
      await invoke('set_case_deadline_done', { id: dl.id, done: !dl.done });
      await loadDetails();
      onchanged?.();
    } catch (e) { error = formatInvokeError(e); }
  }

  async function exportFolderIcs() {
    error = ''; okMsg = '';
    try {
      const saved = await invoke('export_deadlines_ics_cmd', { folderId: folder.id, outputPath: null });
      okMsg = `Takvim dosyası kaydedildi: ${saved}`;
    } catch (e) { error = formatInvokeError(e); }
  }

  async function generateMultiPetition() {
    if (selectedIds.length === 0 || generating) return;
    generating = true; error = '';
    try {
      draftResult = await invoke('generate_case_petition_draft', {
        folderId: folder.id,
        decisionIds: selectedIds,
        caseFacts: caseFacts.trim() || folder.notes || folder.title,
        petitionType,
        requestId: null,
      });
    } catch (e) { error = formatInvokeError(e); }
    finally { generating = false; }
  }
</script>

<div class="case-detail">
  <div class="detail-top">
    <button type="button" class="back-btn" onclick={onback}>← Dosyalara Dön</button>
    <div>
      <h2>{folder.title}</h2>
      <p class="meta">
        {[folder.client_name, folder.court_info, folder.esas_no ? `E. ${folder.esas_no}` : ''].filter(Boolean).join(' · ') || 'Dosya özeti'}
      </p>
    </div>
  </div>

  <div class="sub-tabs">
    <button type="button" class="tab-btn" class:active={tab === 'decisions'} onclick={() => { tab = 'decisions'; }}>İçtihatlar & Dilekçe</button>
    <button type="button" class="tab-btn" class:active={tab === 'deadlines'} onclick={() => { tab = 'deadlines'; }}>Süreler ({deadlines.length})</button>
    <button type="button" class="tab-btn" class:active={tab === 'ledger'} onclick={() => { tab = 'ledger'; }}>Masraf & Rapor</button>
    <button type="button" class="tab-btn" class:active={tab === 'documents'} onclick={() => { tab = 'documents'; }}>Evrak Kasası</button>
    <button type="button" class="tab-btn" class:active={tab === 'litigation'} onclick={() => { tab = 'litigation'; }}>Duruşma & Çürütme</button>
    <button type="button" class="tab-btn" class:active={tab === 'filing'} onclick={() => { tab = 'filing'; }}>Denetim & UYAP</button>
    <button type="button" class="tab-btn" class:active={tab === 'portfolio'} onclick={() => { tab = 'portfolio'; }}>Sözleşme & İcra</button>
  </div>

  {#if error}<div class="err-box">{error}</div>{/if}
  {#if okMsg}<div class="ok-box">{okMsg}</div>{/if}

  {#if tab === 'decisions'}
    {#if folder.notes}
      <div class="notes-card"><strong>Dosya Notları:</strong><p>{folder.notes}</p></div>
    {/if}
    <section class="section">
      <h3>Bağlı İçtihatlar ({decisions.length}) — Dilekçe için 1–5 adet seçin</h3>
      {#if decisions.length === 0}
        <p class="empty">Henüz karar eklenmedi. Arama sonuçlarından "Dosyaya Kaydet" ile ekleyebilirsiniz.</p>
      {:else}
        <div class="list">
          {#each decisions as dec}
            <div class="item-card">
              <label class="dec-head">
                <input type="checkbox" checked={selectedIds.includes(dec.id)} onchange={() => toggleDecision(dec.id)} />
                <span>{dec.daire || dec.source} · E. {dec.esas_no || '-'} / K. {dec.karar_no || '-'}</span>
              </label>
              <p class="snippet">{dec.snippet}</p>
              <div class="dec-actions">
                <select value={dec.stance} onchange={(e) => updateStance(dec, e.currentTarget.value)} aria-label="Karar yönü">
                  <option value="lehe">Lehe</option>
                  <option value="aleyhe">Aleyhe</option>
                  <option value="notr">Nötr</option>
                </select>
                <button type="button" class="del-btn" onclick={() => removeDecision(dec.id)}>Kaldır</button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>

    <section class="section">
      <h3>Çoklu İçtihatlı Dilekçe Taslağı</h3>
      <div class="petition-row">
        <select bind:value={petitionType}>
          <option value="dava">Dava Dilekçesi</option>
          <option value="cevap">Cevap Dilekçesi</option>
          <option value="itiraz">İtiraz Dilekçesi</option>
          <option value="istinaf">İstinaf Dilekçesi</option>
          <option value="temyiz">Temyiz Dilekçesi</option>
          <option value="genel">Genel Dilekçe</option>
        </select>
        <button type="button" class="primary-btn" disabled={selectedIds.length === 0 || generating} onclick={generateMultiPetition}>
          {generating ? 'Hazırlanıyor...' : `Seçili (${selectedIds.length}) Kararla Taslak Üret`}
        </button>
      </div>
      <textarea rows="3" bind:value={caseFacts} placeholder="Ek olay özeti veya talepler..."></textarea>
      {#if draftResult}
        <div class="draft-box">
          {#if draftResult.hmk_checklist}
            <div class="hmk-bar">
              <strong>{draftResult.hmk_checklist.statute} Kontrolü:</strong>
              {#each draftResult.hmk_checklist.items as item}
                <span class="hmk-chip" class:ok={item.present} class:miss={!item.present} title={item.detail}>
                  {item.present ? '✓' : '○'} {item.label}
                </span>
              {/each}
            </div>
          {/if}
          <pre class="draft-text">{draftResult.draft}</pre>
        </div>
      {/if}
    </section>
  {:else if tab === 'deadlines'}
    <section class="section">
      <div class="sec-head">
        <h3>Duruşma & Süre Takibi ({deadlines.length})</h3>
        <button type="button" class="back-btn" onclick={exportFolderIcs}>Takvime Aktar (.ics)</button>
      </div>
      <div class="dl-form">
        <input type="text" bind:value={dlTitle} placeholder="Başlık (ör. Cevap süresi)" />
        <input type="date" bind:value={dlDate} />
        <select bind:value={dlKind}>
          <option value="durusma">Duruşma</option>
          <option value="kesin_sure">Kesin Süre</option>
          <option value="istinaf">İstinaf</option>
          <option value="temyiz">Temyiz</option>
          <option value="diger">Diğer</option>
        </select>
        <button type="button" class="primary-btn" onclick={addDeadline}>Ekle</button>
      </div>
      <div class="list">
        {#each deadlines as dl}
          <div class="dl-item" class:done={dl.done}>
            <label><input type="checkbox" checked={dl.done} onchange={() => toggleDone(dl)} /> <span><strong>{dl.due_date}</strong> · {dl.title}</span></label>
          </div>
        {/each}
      </div>
    </section>
  {:else if tab === 'documents'}
    <CaseDocumentsTab {folder} onchanged={() => { loadDetails(); onchanged?.(); }} />
  {:else if tab === 'litigation'}
    <CaseLitigationTab {folder} onchanged={() => { loadDetails(); onchanged?.(); }} />
  {:else if tab === 'filing'}
    <CaseFilingTab {folder} />
  {:else if tab === 'portfolio'}
    <CasePortfolioTab {folder} />
  {:else}
    <CaseLedgerSection folderId={folder.id} />
  {/if}
</div>

<style>
  .case-detail { display: flex; flex-direction: column; gap: 14px; }
  .detail-top, .sec-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .detail-top { justify-content: flex-start; }
  .back-btn { background: var(--bg-tertiary); color: var(--text-secondary); padding: 6px 12px; border-radius: var(--radius); font-size: 12.5px; }
  .sub-tabs { display: flex; gap: 6px; border-bottom: 1px solid var(--border); padding-bottom: 8px; }
  .tab-btn { background: var(--bg-secondary); color: var(--text-secondary); border: 1px solid var(--border); padding: 6px 12px; border-radius: var(--radius); font-size: 12.5px; font-weight: 600; }
  .tab-btn.active { background: var(--accent-muted); border-color: var(--accent); color: var(--accent); }
  h2 { font-size: 18px; margin: 0; }
  h3 { font-size: 13px; text-transform: uppercase; color: var(--text-secondary); margin: 0 0 8px; }
  .meta { font-size: 12px; color: var(--text-muted); margin: 2px 0 0; }
  .err-box { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 10px; border-radius: var(--radius); font-size: 13px; }
  .ok-box { background: rgba(34, 197, 94, 0.12); color: #4ade80; padding: 10px; border-radius: var(--radius); font-size: 12px; }
  .notes-card, .section { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px; }
  .notes-card p { margin: 4px 0 0; color: var(--text-secondary); font-size: 13px; white-space: pre-wrap; }
  .empty { font-size: 13px; color: var(--text-muted); margin: 0; }
  .list { display: flex; flex-direction: column; gap: 8px; }
  .item-card { background: var(--bg-primary); border: 1px solid var(--border); border-radius: var(--radius); padding: 10px; }
  .dec-head { display: flex; align-items: center; gap: 8px; font-weight: 600; font-size: 13px; }
  .snippet { font-size: 12px; color: var(--text-secondary); margin: 6px 0; }
  .dec-actions { display: flex; justify-content: space-between; align-items: center; }
  .del-btn { background: transparent; color: var(--danger); font-size: 12px; }
  .petition-row, .dl-form { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 10px; }
  input, select, textarea { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 7px 10px; font-size: 13px; }
  textarea { width: 100%; resize: vertical; }
  .primary-btn { background: var(--accent); color: #fff; padding: 7px 14px; border-radius: var(--radius); font-size: 13px; font-weight: 600; }
  .primary-btn:disabled { opacity: 0.5; }
  .draft-box { margin-top: 10px; display: flex; flex-direction: column; gap: 8px; }
  .hmk-bar { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; font-size: 11px; }
  .hmk-chip { padding: 2px 7px; border-radius: 4px; }
  .hmk-chip.ok { background: rgba(34, 197, 94, 0.14); color: #4ade80; }
  .hmk-chip.miss { background: rgba(234, 179, 8, 0.14); color: #facc15; }
  .draft-text { white-space: pre-wrap; font-family: inherit; font-size: 13px; background: var(--bg-primary); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px; margin: 0; }
  .dl-item { padding: 6px 8px; border-radius: var(--radius); background: var(--bg-primary); font-size: 13px; }
  .dl-item.done { opacity: 0.55; text-decoration: line-through; }
</style>
