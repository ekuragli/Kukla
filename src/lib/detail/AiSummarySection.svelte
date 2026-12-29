<script>
  let {
    summary,
    ratioDecidendi,
    sourceCitation,
    hallucinationScore,
    loadingSummary,
    summaryError,
    aiElapsed,
    aiRetryNote,
    aiPreview,
    copyMsg,
    sectionFormats,
    sectionMsgs,
    sectionBusy,
    onloadsummary,
    oncancelai,
    oncopy,
    onexportsection,
  } = $props();

  function formatElapsed(seconds) {
    const m = Math.floor(seconds / 60);
    const s = seconds % 60;
    return `${m}:${String(s).padStart(2, '0')}`;
  }
</script>

{#if !summary && !loadingSummary && !summaryError}
  <div class="summary-prompt">
    <p>Bu kararın YZ özetini ve <em>ratio decidendi</em> analizini görmek ister misiniz?</p>
    <button class="summarize-btn" onclick={onloadsummary}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M12 20h9"/><path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/>
      </svg>
      Özet Oluştur
    </button>
  </div>
{/if}

{#if loadingSummary}
  <div class="loading-summary">
    <div class="spinner"></div>
    <p>Özet hazırlanıyor... {formatElapsed(aiElapsed)}</p>
    {#if aiRetryNote}
      <span class="ai-retry-note">{aiRetryNote}</span>
    {/if}
    {#if aiPreview}
      <div class="ai-preview">{aiPreview}</div>
    {/if}
    <button class="cancel-ai-btn" onclick={oncancelai}>İptal</button>
  </div>
{/if}

{#if summaryError}
  <div class="error-box">
    <span>{summaryError}</span>
    <button class="error-retry-btn" onclick={onloadsummary}>Tekrar Dene</button>
  </div>
{/if}

{#if summary}
  {#if hallucinationScore < 0.7}
    <div class="hallucination-warning">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/>
      </svg>
      <span>Düşük kaynak benzerliği (%{Math.round(hallucinationScore * 100)}). Bu özet kaynak metinle uyumlu olmayabilir. Lütfen doğrulayın.</span>
    </div>
  {:else}
    <div class="hallucination-ok">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <polyline points="20 6 9 17 4 12"/>
      </svg>
      <span>Kaynak benzerliği: %{Math.round(hallucinationScore * 100)}</span>
    </div>
  {/if}

  <div class="detail-section">
    <div class="section-header">
      <h2>YZ Özeti</h2>
      <div class="copy-actions">
        <button class="copy-btn" onclick={() => oncopy(summary, false)}>
          {copyMsg || 'Kopyala'}
        </button>
        <button class="copy-btn" onclick={() => oncopy(summary, true, 'YZ Özeti')}>
          Kaynaklı Kopyala
        </button>
        <select class="section-format" bind:value={sectionFormats.ozet} aria-label="Özet dosya biçimi">
          <option value="txt">TXT</option>
          <option value="docx">DOCX</option>
          <option value="pdf">PDF</option>
        </select>
        <button class="copy-btn" disabled={sectionBusy.ozet} onclick={() => onexportsection('ozet', 'YZ Özeti', summary)}>
          {sectionBusy.ozet ? 'Kaydediliyor…' : 'İndir'}
        </button>
      </div>
    </div>
    {#if sectionMsgs.ozet}
      <span class="section-export-msg">{sectionMsgs.ozet}</span>
    {/if}
    <p class="summary-text">{summary}</p>
  </div>
{/if}

{#if sourceCitation}
  <div class="detail-section">
    <div class="section-header">
      <h2>Kaynak Referansı</h2>
      <button class="copy-btn" onclick={() => oncopy(sourceCitation, true, 'Kaynak')}>Kaynaklı Kopyala</button>
    </div>
    <p class="citation-text">{sourceCitation}</p>
  </div>
{/if}

{#if ratioDecidendi}
  <div class="detail-section">
    <div class="section-header">
      <h2>Ratio Decidendi</h2>
      <div class="copy-actions">
        <button class="copy-btn" onclick={() => oncopy(ratioDecidendi, false)}>Kopyala</button>
        <button class="copy-btn" onclick={() => oncopy(ratioDecidendi, true, 'Ratio Decidendi')}>Kaynaklı Kopyala</button>
        <select class="section-format" bind:value={sectionFormats.ratio} aria-label="Ratio decidendi dosya biçimi">
          <option value="txt">TXT</option>
          <option value="docx">DOCX</option>
          <option value="pdf">PDF</option>
        </select>
        <button class="copy-btn" disabled={sectionBusy.ratio} onclick={() => onexportsection('ratio', 'Ratio Decidendi', ratioDecidendi)}>
          {sectionBusy.ratio ? 'Kaydediliyor…' : 'İndir'}
        </button>
      </div>
    </div>
    {#if sectionMsgs.ratio}
      <span class="section-export-msg">{sectionMsgs.ratio}</span>
    {/if}
    <p class="summary-text">{ratioDecidendi}</p>
  </div>
{/if}

<style>
  .detail-section {
    margin-bottom: 24px;
  }

  h2 {
    font-size: 14px;
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-bottom: 0;
  }

  .summary-prompt {
    background: var(--accent-muted);
    border: 1px solid rgba(99, 102, 241, 0.3);
    border-radius: var(--radius);
    padding: 20px;
    text-align: center;
    margin-bottom: 24px;
  }

  .summary-prompt p {
    color: var(--text-secondary);
    margin-bottom: 12px;
    font-size: 14px;
  }

  .summarize-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: var(--accent);
    color: white;
    padding: 8px 16px;
    border-radius: var(--radius);
    font-weight: 600;
    transition: background 0.15s;
  }

  .summarize-btn:hover {
    background: var(--accent-hover);
  }

  .loading-summary {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 24px;
    color: var(--text-secondary);
    font-size: 13px;
  }

  .ai-preview {
    width: 100%;
    max-height: 160px;
    overflow: hidden;
    text-align: left;
    white-space: pre-wrap;
    word-break: break-word;
    background: var(--bg-tertiary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 10px 12px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-secondary);
    opacity: 0.9;
  }

  .cancel-ai-btn {
    background: rgba(239, 68, 68, 0.12);
    color: var(--danger);
    border: 1px solid rgba(239, 68, 68, 0.35);
    padding: 4px 14px;
    border-radius: var(--radius);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .cancel-ai-btn:hover {
    background: rgba(239, 68, 68, 0.22);
  }

  .ai-retry-note {
    font-size: 12px;
    color: var(--warning, #d97706);
    text-align: center;
    max-width: 420px;
  }

  .spinner {
    width: 24px;
    height: 24px;
    border: 3px solid var(--bg-tertiary);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .error-box {
    background: rgba(239, 68, 68, 0.1);
    color: var(--danger);
    padding: 10px 14px;
    border-radius: var(--radius);
    font-size: 13px;
    margin-bottom: 24px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }

  .error-retry-btn {
    background: rgba(239, 68, 68, 0.2);
    color: var(--danger);
    padding: 4px 12px;
    border-radius: var(--radius);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }

  .error-retry-btn:hover {
    background: rgba(239, 68, 68, 0.3);
  }

  .summary-text {
    font-size: 14px;
    line-height: 1.7;
    color: var(--text-primary);
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 16px;
    white-space: pre-wrap;
  }

  .hallucination-warning {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    background: rgba(239, 68, 68, 0.1);
    border: 1px solid rgba(239, 68, 68, 0.3);
    color: var(--danger);
    padding: 10px 14px;
    border-radius: var(--radius);
    font-size: 13px;
    margin-bottom: 24px;
  }

  .hallucination-warning svg {
    flex-shrink: 0;
    margin-top: 1px;
  }

  .hallucination-ok {
    display: flex;
    align-items: center;
    gap: 6px;
    background: rgba(34, 197, 94, 0.1);
    color: #4ade80;
    padding: 8px 14px;
    border-radius: var(--radius);
    font-size: 12px;
    margin-bottom: 16px;
  }

  .citation-text {
    font-size: 13px;
    color: var(--accent);
    background: var(--accent-muted);
    border: 1px solid rgba(99, 102, 241, 0.2);
    border-radius: var(--radius);
    padding: 12px;
    font-style: italic;
  }

  .section-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 12px;
  }

  .copy-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--text-muted);
    background: var(--bg-tertiary);
    padding: 4px 8px;
    border-radius: var(--radius);
    transition: all 0.15s;
  }

  .copy-btn:hover {
    background: var(--accent-muted);
    color: var(--accent);
  }

  .copy-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }

  .section-format {
    font-size: 11px;
    color: var(--text-secondary);
    background: var(--bg-tertiary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 3px 6px;
    cursor: pointer;
  }

  .section-format:hover {
    border-color: var(--accent);
  }

  .section-export-msg {
    display: block;
    font-size: 11px;
    color: var(--text-muted);
    word-break: break-all;
    margin-bottom: 8px;
  }
</style>
