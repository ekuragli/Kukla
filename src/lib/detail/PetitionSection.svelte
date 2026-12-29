<script>
  import { invoke } from '@tauri-apps/api/core';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import { formatInvokeError } from '../formatters.js';

  let {
    decisionId,
    decisionCitation,
    decisionContext,
    summary,
    ratioDecidendi,
    searchQuery = '',
    aiElapsed,
    aiRetryNote,
    aiPreview,
    loadingPetition = $bindable(false),
    onbeginai,
    onendai,
    oncancelai,
    isCancelled,
    getActiveRequestId,
  } = $props();

  const MIN_CASE_FACTS_CHARS = 30;

  let caseFacts = $state('');
  let petitionDraft = $state('');
  let citedDecisions = $state('');
  let petitionDisclaimer = $state('');
  let petitionHallucination = $state(1.0);
  let petitionError = $state('');
  let petitionExportFormat = $state('docx');
  let petitionExportMsg = $state('');
  let petitionExporting = $state(false);
  let petitionCopyMsg = $state('');
  let petitionTemplates = $state([]);
  let selectedPetitionType = $state('genel');
  let petitionTemplateLabel = $state('');
  let hmkChecklist = $state(null);

  $effect(() => {
    invoke('get_petition_templates')
      .then((templates) => { petitionTemplates = templates; })
      .catch(() => {
        petitionTemplates = [{
          id: 'genel',
          label: 'Genel Dilekçe',
          description: 'Esnek yapı; çoğu duruma uyarlanabilir genel taslak.',
        }];
      });
  });

  $effect(() => {
    const _id = decisionId;
    caseFacts = searchQuery || '';
    petitionDraft = '';
    citedDecisions = '';
    petitionDisclaimer = '';
    petitionHallucination = 1.0;
    petitionError = '';
    petitionExportMsg = '';
    petitionCopyMsg = '';
    petitionTemplateLabel = '';
    hmkChecklist = null;
  });

  function selectedTemplateDescription() {
    const match = petitionTemplates.find((t) => t.id === selectedPetitionType);
    return match?.description || '';
  }

  function canGeneratePetition() {
    return caseFacts.trim().length >= MIN_CASE_FACTS_CHARS;
  }

  function formatElapsed(seconds) {
    const m = Math.floor(seconds / 60);
    const s = seconds % 60;
    return `${m}:${String(s).padStart(2, '0')}`;
  }

  async function generatePetition() {
    if (!canGeneratePetition() || loadingPetition) return;
    loadingPetition = true;
    petitionError = '';
    petitionExportMsg = '';
    const requestId = onbeginai();
    try {
      const response = await invoke('generate_petition_draft', {
        decisionId,
        caseFacts: caseFacts.trim(),
        decisionContext,
        citation: decisionCitation,
        ratioDecidendi: ratioDecidendi || null,
        aiSummary: summary || null,
        petitionType: selectedPetitionType,
        requestId,
      });
      if (isCancelled() || requestId !== getActiveRequestId()) return;
      petitionDraft = response.draft;
      citedDecisions = response.cited_decisions;
      petitionDisclaimer = response.disclaimer;
      petitionHallucination = response.hallucination_score;
      petitionTemplateLabel = response.template_label || '';
      hmkChecklist = response.hmk_checklist || null;
    } catch (err) {
      if (isCancelled()) return;
      petitionError = formatInvokeError(err) || 'Dilekçe taslağı oluşturulamadı.';
    } finally {
      if (requestId === getActiveRequestId() || !getActiveRequestId()) onendai();
      loadingPetition = false;
    }
  }

  async function exportPetition() {
    if (!petitionDraft || petitionExporting) return;
    petitionExporting = true;
    petitionExportMsg = '';
    try {
      const path = await invoke('export_petition_draft', {
        draft: petitionDraft,
        citedDecisions: citedDecisions || null,
        disclaimer: petitionDisclaimer || null,
        citation: decisionCitation,
        format: petitionExportFormat,
        templateLabel: petitionTemplateLabel || null,
      });
      try {
        await revealItemInDir(path);
      } catch (_) {}
      petitionExportMsg = `Dilekçe kaydedildi: ${path}`;
    } catch (err) {
      petitionExportMsg = formatInvokeError(err) || 'Dışa aktarılamadı.';
    } finally {
      petitionExporting = false;
    }
  }

  async function copyPetition(withCitation = false) {
    const payload = withCitation
      ? `${petitionDraft}\n\n[${decisionCitation}]\n— Kukla Dilekçe Taslağı`
      : petitionDraft;
    try {
      await navigator.clipboard.writeText(payload);
      petitionCopyMsg = 'Kopyalandı!';
      setTimeout(() => { petitionCopyMsg = ''; }, 2000);
    } catch (_) {
      petitionCopyMsg = 'Kopyalanamadı';
      setTimeout(() => { petitionCopyMsg = ''; }, 2000);
    }
  }
</script>

<div class="detail-section petition-section">
  <h2>Dilekçe Taslağı</h2>
  <p class="petition-hint">
    Seçili içtihata dayalı dilekçe taslağı oluşturun. Metin YZ desteklidir; kullanmadan önce gözden geçirin.
  </p>

  <label class="petition-label" for="petition-type">Dilekçe Türü</label>
  <select id="petition-type" class="petition-type-select" bind:value={selectedPetitionType} disabled={loadingPetition}>
    {#each petitionTemplates as template}
      <option value={template.id}>{template.label}</option>
    {/each}
  </select>
  {#if selectedTemplateDescription()}
    <p class="petition-field-hint">{selectedTemplateDescription()}</p>
  {/if}

  <label class="petition-label" for="case-facts">Müvekkil / Dava Özeti</label>
  <textarea
    id="case-facts"
    class="case-facts-input"
    bind:value={caseFacts}
    rows="4"
    placeholder="Davanın olay örgüsünü, tarafları ve talebinizi kısaca yazın..."
    disabled={loadingPetition}
  ></textarea>

  {#if !petitionDraft && !loadingPetition && !petitionError}
    <button class="summarize-btn petition-btn" onclick={generatePetition} disabled={!canGeneratePetition()}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
        <polyline points="14 2 14 8 20 8"/>
        <line x1="16" y1="13" x2="8" y2="13"/>
        <line x1="16" y1="17" x2="8" y2="17"/>
      </svg>
      Dilekçe Taslağı Oluştur
    </button>
    {#if caseFacts.trim().length > 0 && caseFacts.trim().length < MIN_CASE_FACTS_CHARS}
      <p class="petition-field-hint">Dava özeti en az {MIN_CASE_FACTS_CHARS} karakter olmalıdır.</p>
    {/if}
  {/if}

  {#if loadingPetition}
    <div class="loading-summary">
      <div class="spinner"></div>
      <p>Dilekçe taslağı hazırlanıyor... {formatElapsed(aiElapsed)}</p>
      {#if aiRetryNote}
        <span class="ai-retry-note">{aiRetryNote}</span>
      {/if}
      {#if aiPreview}
        <div class="ai-preview">{aiPreview}</div>
      {/if}
      <button class="cancel-ai-btn" onclick={oncancelai}>İptal</button>
    </div>
  {/if}

  {#if petitionError}
    <div class="error-box">
      <span>{petitionError}</span>
      <button class="error-retry-btn" onclick={generatePetition} disabled={!canGeneratePetition()}>Tekrar Dene</button>
    </div>
  {/if}

  {#if petitionDraft}
    {#if petitionHallucination < 0.7}
      <div class="hallucination-warning">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/>
        </svg>
        <span>Düşük kaynak benzerliği (%{Math.round(petitionHallucination * 100)}). Taslağı içtihat metniyle karşılaştırarak doğrulayın.</span>
      </div>
    {:else}
      <div class="hallucination-ok">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polyline points="20 6 9 17 4 12"/>
        </svg>
        <span>Kaynak benzerliği: %{Math.round(petitionHallucination * 100)}</span>
      </div>
    {/if}

    <div class="section-header">
      <h2>{petitionTemplateLabel ? `${petitionTemplateLabel} — Taslak` : 'Taslak Metin'}</h2>
      <div class="copy-actions">
        <button class="copy-btn" onclick={() => copyPetition(false)}>{petitionCopyMsg || 'Kopyala'}</button>
        <button class="copy-btn" onclick={() => copyPetition(true)}>Kaynaklı Kopyala</button>
        <select class="export-format" bind:value={petitionExportFormat} disabled={petitionExporting} aria-label="Dilekçe dışa aktarma formatı">
          <option value="txt">TXT</option>
          <option value="docx">DOCX</option>
          <option value="pdf">PDF</option>
          <option value="udf">UDF (UYAP)</option>
        </select>
        <button type="button" class="export-btn" onclick={exportPetition} disabled={petitionExporting}>
          {petitionExporting ? 'Aktarılıyor...' : 'Dışa Aktar'}
        </button>
      </div>
    </div>
    <p class="summary-text">{petitionDraft}</p>

    {#if citedDecisions}
      <div class="detail-section nested-section">
        <h2>İçtihat Referansları</h2>
        <p class="citation-text">{citedDecisions}</p>
      </div>
    {/if}

    {#if petitionDisclaimer}
      <p class="petition-disclaimer">{petitionDisclaimer}</p>
    {/if}

    {#if hmkChecklist}
      <div class="hmk-checklist">
        <strong>{hmkChecklist.statute} Kontrolü:</strong>
        {#each hmkChecklist.items as item}
          <span class="hmk-chip" class:ok={item.present} class:miss={!item.present} title={item.detail}>
            {item.present ? '✓' : '○'} {item.label}
          </span>
        {/each}
        {#if hmkChecklist.placeholder_count > 0}
          <span class="hmk-chip miss">[DOLDURULACAK]: {hmkChecklist.placeholder_count}</span>
        {/if}
      </div>
    {/if}

    {#if petitionExportMsg}
      <div class="export-msg">{petitionExportMsg}</div>
    {/if}

    <button class="copy-btn regenerate-btn" onclick={generatePetition} disabled={loadingPetition || !canGeneratePetition()}>
      Yeniden Oluştur
    </button>
  {/if}
</div>

<style>
  .detail-section { margin-bottom: 24px; }
  .petition-section { border-top: 1px solid var(--border); padding-top: 24px; }
  h2 { font-size: 14px; font-weight: 600; color: var(--text-secondary); text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 12px; }
  .petition-hint { font-size: 13px; color: var(--text-secondary); margin-bottom: 12px; line-height: 1.5; }
  .petition-label { display: block; font-size: 11px; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 6px; margin-top: 12px; }
  .petition-label:first-of-type { margin-top: 0; }
  .petition-type-select { width: 100%; padding: 10px 12px; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-secondary); color: var(--text-primary); font-size: 14px; margin-bottom: 4px; }
  .petition-type-select:focus, .case-facts-input:focus { outline: none; border-color: var(--accent); }
  .case-facts-input { width: 100%; min-height: 96px; padding: 12px; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-secondary); color: var(--text-primary); font-size: 14px; line-height: 1.6; resize: vertical; margin-bottom: 12px; }
  .petition-btn { margin-bottom: 8px; }
  .petition-field-hint { font-size: 12px; color: var(--text-muted); margin-top: 4px; }
  .summarize-btn { display: inline-flex; align-items: center; gap: 6px; background: var(--accent); color: white; padding: 8px 16px; border-radius: var(--radius); font-weight: 600; transition: background 0.15s; }
  .summarize-btn:hover { background: var(--accent-hover); }
  .loading-summary { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 24px; color: var(--text-secondary); font-size: 13px; }
  .ai-preview { width: 100%; max-height: 160px; overflow: hidden; text-align: left; white-space: pre-wrap; word-break: break-word; background: var(--bg-tertiary); border: 1px solid var(--border); border-radius: var(--radius); padding: 10px 12px; font-size: 12px; line-height: 1.5; color: var(--text-secondary); opacity: 0.9; }
  .cancel-ai-btn { background: rgba(239, 68, 68, 0.12); color: var(--danger); border: 1px solid rgba(239, 68, 68, 0.35); padding: 4px 14px; border-radius: var(--radius); font-size: 12px; font-weight: 600; cursor: pointer; }
  .cancel-ai-btn:hover { background: rgba(239, 68, 68, 0.22); }
  .ai-retry-note { font-size: 12px; color: var(--warning, #d97706); text-align: center; max-width: 420px; }
  .spinner { width: 24px; height: 24px; border: 3px solid var(--bg-tertiary); border-top-color: var(--accent); border-radius: 50%; animation: spin 0.8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .error-box { background: rgba(239, 68, 68, 0.1); color: var(--danger); padding: 10px 14px; border-radius: var(--radius); font-size: 13px; margin-bottom: 24px; display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .error-retry-btn { background: rgba(239, 68, 68, 0.2); color: var(--danger); padding: 4px 12px; border-radius: var(--radius); font-size: 12px; font-weight: 600; white-space: nowrap; }
  .error-retry-btn:hover { background: rgba(239, 68, 68, 0.3); }
  .hallucination-warning { display: flex; align-items: flex-start; gap: 8px; background: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.3); color: var(--danger); padding: 10px 14px; border-radius: var(--radius); font-size: 13px; margin-bottom: 24px; }
  .hallucination-warning svg { flex-shrink: 0; margin-top: 1px; }
  .hallucination-ok { display: flex; align-items: center; gap: 6px; background: rgba(34, 197, 94, 0.1); color: #4ade80; padding: 8px 14px; border-radius: var(--radius); font-size: 12px; margin-bottom: 16px; }
  .section-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }
  .section-header h2 { margin-bottom: 0; }
  .copy-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .copy-btn { display: flex; align-items: center; gap: 4px; font-size: 11px; color: var(--text-muted); background: var(--bg-tertiary); padding: 4px 8px; border-radius: var(--radius); transition: all 0.15s; }
  .copy-btn:hover { background: var(--accent-muted); color: var(--accent); }
  .export-format { font-size: 12px; padding: 5px 8px; border-radius: var(--radius); background: var(--bg-tertiary); color: var(--text-secondary); border: 1px solid var(--border); }
  .export-btn { display: flex; align-items: center; gap: 4px; font-size: 12px; font-weight: 600; color: var(--text-secondary); background: var(--bg-tertiary); padding: 5px 10px; border-radius: var(--radius); transition: all 0.15s; }
  .export-btn:hover:not(:disabled) { background: var(--accent-muted); color: var(--accent); }
  .export-btn:disabled { opacity: 0.5; }
  .export-msg { background: rgba(34, 197, 94, 0.1); color: #4ade80; padding: 8px 14px; border-radius: var(--radius); font-size: 12px; margin-bottom: 16px; }
  .summary-text { font-size: 14px; line-height: 1.7; color: var(--text-primary); background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 16px; white-space: pre-wrap; }
  .citation-text { font-size: 13px; color: var(--accent); background: var(--accent-muted); border: 1px solid rgba(99, 102, 241, 0.2); border-radius: var(--radius); padding: 12px; font-style: italic; }
  .petition-disclaimer { font-size: 12px; color: var(--text-muted); font-style: italic; margin-top: 12px; padding: 10px 12px; background: var(--bg-tertiary); border-radius: var(--radius); }
  .nested-section { margin-top: 16px; margin-bottom: 0; }
  .regenerate-btn { margin-top: 12px; }
  .hmk-checklist { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; margin-top: 10px; font-size: 11px; }
  .hmk-chip { padding: 2px 7px; border-radius: 4px; }
  .hmk-chip.ok { background: rgba(34, 197, 94, 0.14); color: #4ade80; }
  .hmk-chip.miss { background: rgba(234, 179, 8, 0.14); color: #facc15; }
</style>
