<script>
  import { formatDecisionDate } from '../formatters.js';

  let {
    result,
    loadingDoc,
    docError,
    fullText,
    isOnline,
    sectionFormats,
    sectionMsgs,
    sectionBusy,
    onretry,
    onopenbrowser,
    oncopy,
    onexportsection,
  } = $props();

  let findQuery = $state('');
  let quoteMsg = $state('');

  function splitHighlight(text, query) {
    const q = (query || '').trim();
    if (!q || !text) return [{ text: text || '', match: false }];
    const lowerText = text.toLocaleLowerCase('tr-TR');
    const lowerQ = q.toLocaleLowerCase('tr-TR');
    const parts = [];
    let start = 0;
    let idx = lowerText.indexOf(lowerQ, start);
    while (idx !== -1) {
      if (idx > start) parts.push({ text: text.slice(start, idx), match: false });
      parts.push({ text: text.slice(idx, idx + q.length), match: true });
      start = idx + q.length;
      idx = lowerText.indexOf(lowerQ, start);
    }
    if (start < text.length) parts.push({ text: text.slice(start), match: false });
    return parts;
  }

  const tokens = $derived(splitHighlight(fullText, findQuery));
  const matchCount = $derived(findQuery.trim() ? tokens.filter((t) => t.match).length : 0);

  function copySelectedQuote() {
    const sel = window.getSelection?.()?.toString().trim();
    if (!sel) {
      quoteMsg = 'Önce metinden bir bölüm seçin.';
      setTimeout(() => { quoteMsg = ''; }, 1800);
      return;
    }
    oncopy(`"${sel}"`, true, 'Seçili Alıntı');
    quoteMsg = 'Atıflı alıntı kopyalandı.';
    setTimeout(() => { quoteMsg = ''; }, 1800);
  }
</script>

<div class="detail-section">
  <h2>Karar Bilgileri</h2>
  <div class="info-grid">
    {#if result.decision.esas_no}
      <div class="info-item"><span class="info-label">Esas No</span><span class="info-value">{result.decision.esas_no}</span></div>
    {/if}
    {#if result.decision.karar_no}
      <div class="info-item"><span class="info-label">Karar No</span><span class="info-value">{result.decision.karar_no}</span></div>
    {/if}
    {#if result.decision.daire}
      <div class="info-item"><span class="info-label">Daire</span><span class="info-value">{result.decision.daire}</span></div>
    {/if}
    {#if formatDecisionDate(result.decision.karar_tarihi)}
      <div class="info-item"><span class="info-label">Karar Tarihi</span><span class="info-value">{formatDecisionDate(result.decision.karar_tarihi)}</span></div>
    {/if}
  </div>
</div>

{#if loadingDoc}
  <div class="loading-summary"><div class="spinner"></div><p>Döküman indiriliyor...</p></div>
{/if}

{#if docError}
  <div class="error-box">
    <span>{docError}</span>
    <button class="error-retry-btn" onclick={onretry}>Tekrar Dene</button>
  </div>
{/if}

{#if fullText}
  <div class="detail-section">
    <div class="section-header">
      <h2>Karar Metni</h2>
      <div class="copy-actions">
        <input type="search" class="find-input" bind:value={findQuery} placeholder="Metinde ara..." aria-label="Karar metninde ara" />
        {#if findQuery.trim()}
          <span class="match-count">{matchCount} eşleşme</span>
        {/if}
        <button type="button" class="copy-btn" onclick={copySelectedQuote}>Seçimi Atıflı Kopyala</button>
        <button class="copy-btn" onclick={() => oncopy(fullText, true, 'Karar Metni')}>Kaynaklı Kopyala</button>
        <select class="section-format" bind:value={sectionFormats.karar} aria-label="Karar metni dosya biçimi">
          <option value="txt">TXT</option><option value="docx">DOCX</option><option value="pdf">PDF</option><option value="udf">UDF</option>
        </select>
        <button class="copy-btn" disabled={sectionBusy.karar} onclick={() => onexportsection('karar_metni', 'Karar Metni', fullText)}>
          {sectionBusy.karar ? 'Kaydediliyor…' : 'İndir'}
        </button>
      </div>
    </div>
    {#if quoteMsg}
      <span class="section-export-msg">{quoteMsg}</span>
    {/if}
    {#if sectionMsgs.karar_metni}
      <span class="section-export-msg">{sectionMsgs.karar_metni}</span>
    {/if}
    <div class="summary-text">
      {#each tokens as part}{#if part.match}<mark class="hl">{part.text}</mark>{:else}{part.text}{/if}{/each}
    </div>
    <p class="source-link">
      <button type="button" class="source-open-btn" onclick={onopenbrowser}>
        {result.sourceType === 'yargitay' ? 'Tarayıcıda görüntüle' : 'Adalet Bakanlığı\'nda görüntüle'}
      </button>
    </p>
  </div>
{:else if !isOnline}
  <div class="detail-section">
    <div class="section-header">
      <h2>Karar Metni (Önizleme)</h2>
      <button class="copy-btn" onclick={() => oncopy(result.snippet || (result.decision.summary || ''), true, 'Önizleme')}>Kaynaklı Kopyala</button>
    </div>
    <p class="snippet-full">{result.snippet || (result.decision.summary || '')}</p>
  </div>
{/if}

<style>
  .detail-section { margin-bottom: 24px; }
  h2 { font-size: 14px; font-weight: 600; color: var(--text-secondary); text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 12px; }
  .info-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 12px; }
  .info-item { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px; }
  .info-label { display: block; font-size: 11px; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 4px; }
  .info-value { font-size: 14px; font-weight: 500; }
  .loading-summary { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 24px; color: var(--text-secondary); font-size: 13px; }
  .spinner { width: 24px; height: 24px; border: 3px solid var(--bg-tertiary); border-top-color: var(--accent); border-radius: 50%; animation: spin 0.8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .error-box { background: rgba(239, 68, 68, 0.1); color: var(--danger); padding: 10px 14px; border-radius: var(--radius); font-size: 13px; margin-bottom: 24px; display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  .error-retry-btn { background: rgba(239, 68, 68, 0.2); color: var(--danger); padding: 4px 12px; border-radius: var(--radius); font-size: 12px; font-weight: 600; white-space: nowrap; }
  .error-retry-btn:hover { background: rgba(239, 68, 68, 0.3); }
  .section-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }
  .section-header h2 { margin-bottom: 0; }
  .copy-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .copy-btn { display: flex; align-items: center; gap: 4px; font-size: 11px; color: var(--text-muted); background: var(--bg-tertiary); padding: 4px 8px; border-radius: var(--radius); transition: all 0.15s; }
  .copy-btn:hover { background: var(--accent-muted); color: var(--accent); }
  .section-format { font-size: 11px; color: var(--text-secondary); background: var(--bg-tertiary); border: 1px solid var(--border); border-radius: var(--radius); padding: 3px 6px; cursor: pointer; }
  .section-format:hover { border-color: var(--accent); }
  .section-export-msg { display: block; font-size: 11px; color: var(--text-muted); word-break: break-all; margin-bottom: 8px; }
  .summary-text { font-size: 14px; line-height: 1.7; color: var(--text-primary); background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 16px; white-space: pre-wrap; }
  .snippet-full { font-size: 13px; line-height: 1.7; color: var(--text-secondary); }
  .source-link { margin-top: 12px; font-size: 13px; }
  .source-open-btn { background: none; border: none; padding: 0; color: var(--accent); font-size: 13px; cursor: pointer; text-decoration: underline; }
  .source-open-btn:hover { color: var(--accent-hover); }
  .find-input { font-size: 11px; padding: 3px 8px; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-primary); color: var(--text-primary); width: 130px; }
  .match-count { font-size: 11px; color: var(--accent); font-weight: 600; }
  .hl { background: rgba(250, 204, 21, 0.35); color: var(--text-primary); border-radius: 2px; padding: 0 2px; }
</style>
