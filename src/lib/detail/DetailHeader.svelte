<script>
  import SaveToCaseButton from '../cases/SaveToCaseButton.svelte';

  let {
    result = null,
    fullText = '',
    sourceLabel,
    isOnline,
    similarityPercent,
    exportFormat = $bindable('txt'),
    exporting,
    hasFullText,
    hasAskChat,
    onback,
    onexport,
    onaskchat,
  } = $props();
</script>

<div class="detail-header">
  <button class="back-btn" onclick={onback}>
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
      <polyline points="15 18 9 12 15 6"/>
    </svg>
    Sonuçlara Dön
  </button>
  <div class="header-meta">
    <span class="source-label" class:online={isOnline}>
      {sourceLabel}
    </span>
    {#if similarityPercent > 0}
      <span class="score-badge">%{similarityPercent} benzerlik</span>
    {:else if isOnline}
      <span class="score-badge online">Çevrimiçi</span>
    {/if}
    <select class="export-format" bind:value={exportFormat} disabled={exporting} aria-label="Dışa aktarma formatı">
      <option value="txt">TXT</option>
      <option value="docx">DOCX</option>
      <option value="pdf">PDF</option>
      <option value="udf">UDF</option>
    </select>
    <button type="button" class="export-btn" onclick={onexport} disabled={exporting}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>
      </svg>
      {exporting ? 'Aktarılıyor...' : 'Dışa Aktar'}
    </button>
    {#if result}
      <SaveToCaseButton {result} {fullText} />
    {/if}
    {#if hasAskChat}
      <button type="button" class="ask-chat-btn" onclick={onaskchat} disabled={!hasFullText} title="Kararı sohbet asistanına sor">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>
        </svg>
        Sohbette Sor
      </button>
    {/if}
  </div>
</div>

<style>
  .detail-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 24px;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .back-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 13px;
    padding: 6px 10px;
    border-radius: var(--radius);
    transition: all 0.15s;
  }

  .back-btn:hover {
    background: var(--bg-tertiary);
    color: var(--text-primary);
  }

  .header-meta {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .source-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
    background: var(--accent-muted);
    padding: 3px 8px;
    border-radius: 4px;
  }

  .source-label.online {
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.1);
  }

  .score-badge {
    font-size: 12px;
    font-weight: 600;
    color: #4ade80;
    background: rgba(34, 197, 94, 0.1);
    padding: 3px 8px;
    border-radius: 4px;
  }

  .score-badge.online {
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.1);
  }

  .export-format {
    font-size: 12px;
    padding: 5px 8px;
    border-radius: var(--radius);
    background: var(--bg-tertiary);
    color: var(--text-secondary);
    border: 1px solid var(--border);
  }

  .export-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
    background: var(--bg-tertiary);
    padding: 5px 10px;
    border-radius: var(--radius);
    transition: all 0.15s;
  }

  .export-btn:hover:not(:disabled) {
    background: var(--accent-muted);
    color: var(--accent);
  }

  .export-btn:disabled {
    opacity: 0.5;
  }

  .ask-chat-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    font-weight: 600;
    color: #fff;
    background: var(--accent);
    padding: 5px 10px;
    border-radius: var(--radius);
    transition: all 0.15s;
  }

  .ask-chat-btn:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .ask-chat-btn:disabled {
    opacity: 0.5;
  }
</style>
