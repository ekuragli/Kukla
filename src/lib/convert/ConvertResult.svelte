<script>
  let { error, result, onreveal } = $props();
</script>

{#if error}
  <div class="error-box" role="alert" aria-live="polite">{error}</div>
{/if}

{#if result}
  <div class="success-box" role="status" aria-live="polite">
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <polyline points="20 6 9 17 4 12"/>
    </svg>
    <span>
      {result.source_format.toUpperCase()} → {result.target_format.toUpperCase()} tamamlandı
      ({result.char_count.toLocaleString('tr-TR')} karakter)
    </span>
    <button type="button" class="link-btn" onclick={onreveal}>Klasörde göster</button>
  </div>
  {#if result.warning}
    <div class="warning-box" role="status">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/>
      </svg>
      {result.warning}
    </div>
  {/if}
  <p class="output-path">{result.output_path}</p>
{/if}

<div class="notes">
  <p><strong>UDF (UYAP):</strong> .udf dosyası bir ZIP arşividir; metin <code>content.xml</code> içinden okunur. E-imza (<code>sign.sgn</code>) PDF'e taşınmaz.</p>
  <p><strong>PDF:</strong> Görüntü tabanlı (taranmış) PDF'lerden metin çıkarılamaz. DOCX ve UDF çevirileri metni olduğu gibi aktarır; görseller taşınmaz.</p>
</div>

<style>
  .link-btn {
    background: none;
    border: none;
    color: var(--accent);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    padding: 0;
    flex-shrink: 0;
  }

  .link-btn:hover {
    text-decoration: underline;
  }

  .error-box {
    background: rgba(239, 68, 68, 0.1);
    color: var(--danger);
    padding: 12px 16px;
    border-radius: var(--radius);
    font-size: 13px;
    margin-top: 14px;
  }

  .success-box {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    background: rgba(34, 197, 94, 0.1);
    color: #4ade80;
    padding: 12px 16px;
    border-radius: var(--radius);
    font-size: 13px;
    margin-top: 14px;
  }

  .warning-box {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    background: rgba(234, 179, 8, 0.1);
    color: #facc15;
    padding: 12px 16px;
    border-radius: var(--radius);
    font-size: 13px;
    margin-top: 8px;
  }

  .warning-box svg {
    flex-shrink: 0;
    margin-top: 1px;
  }

  .output-path {
    font-size: 11px;
    color: var(--text-muted);
    word-break: break-all;
    margin-top: 8px;
  }

  .notes {
    margin-top: 24px;
    border-top: 1px solid var(--border);
    padding-top: 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .notes p {
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.55;
  }

  .notes strong {
    color: var(--text-secondary);
  }

  .notes code {
    font-size: 12px;
    background: var(--bg-tertiary);
    padding: 1px 5px;
    border-radius: 4px;
  }
</style>
