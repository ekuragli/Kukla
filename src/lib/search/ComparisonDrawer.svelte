<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { selected = [], query = '', onclose } = $props();
  let busy = $state(false);
  let statusText = $state('Seçili kararlar karşılaştırılıyor...');
  let error = $state('');
  let matrix = $state(null);

  async function resolveDecisionText(r) {
    const existing = (r.snippet || r.decision.summary || '').trim();
    if (existing.length > 0) return existing;
    const isBedesten = r.online_source === 'bedesten' || r.sourceType === 'bedesten';
    if (!isBedesten || !r.decision?.id) return '';
    try {
      const doc = await invoke('get_bedesten_document', {
        documentId: String(r.decision.id),
        source: r.decision.source || null,
        esasNo: r.decision.esas_no || null,
        kararNo: r.decision.karar_no || null,
        daire: r.decision.daire || null,
        kararTarihi: r.decision.karar_tarihi || null,
      });
      return (doc?.summary || '').trim();
    } catch (_) {
      return '';
    }
  }

  async function runCompare() {
    if (selected.length < 2 || busy) return;
    busy = true;
    error = '';
    try {
      const picks = selected.slice(0, 5);
      const payload = [];
      for (let i = 0; i < picks.length; i++) {
        const r = picks[i];
        statusText = `Karar metinleri hazırlanıyor (${i + 1}/${picks.length})...`;
        const text = await resolveDecisionText(r);
        if (text.length > 0) {
          payload.push({
            label: r.decision.esas_no || String(r.decision.id),
            daire: r.decision.daire || r.decision.source || '',
            esas_no: r.decision.esas_no || '',
            karar_no: r.decision.karar_no || '',
            text,
          });
        }
      }
      if (payload.length < 2) {
        error = 'Karşılaştırma için en az 2 kararın tam metni alınabilmeli. Lütfen kararları açıp tekrar deneyin.';
        return;
      }
      statusText = 'Seçili kararlar karşılaştırılıyor...';
      matrix = await invoke('compare_decisions_cmd', {
        decisions: payload,
        query: query || 'emsal değerlendirmesi',
        requestId: null,
      });
    } catch (e) {
      error = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    if (selected.length >= 2 && !matrix && !busy) {
      runCompare();
    }
  });
</script>

<div class="drawer-backdrop">
  <div class="drawer">
    <div class="drawer-head">
      <h2>Lehe / Aleyhe Karar Karşılaştırma ({selected.length})</h2>
      <button type="button" class="close-btn" onclick={onclose}>Kapat</button>
    </div>
    {#if busy}
      <p class="hint">{statusText}</p>
    {/if}
    {#if error}
      <div class="err-box">{error}</div>
    {/if}
    {#if matrix}
      <div class="common">
        <strong>Ortak İlke:</strong> {matrix.common_principle}
      </div>
      <table>
        <thead>
          <tr>
            <th>Karar / Hüküm</th>
            <th>Yön</th>
            <th>Temel Gerekçe &amp; Bozma Sebebi</th>
            <th>Ayırt Edici Olgu Farkı</th>
            <th>Doğrulanmış Alıntı</th>
          </tr>
        </thead>
        <tbody>
          {#each matrix.rows as row}
            <tr>
              <td>
                <div>{row.label}</div>
                {#if row.outcome_label}<span class="mini-pill">{row.outcome_label}</span>{/if}
              </td>
              <td class="stance">{row.stance}</td>
              <td>
                <div>{row.core_principle}</div>
                {#if row.reversal_reasons?.length}
                  <div class="reason-list">{row.reversal_reasons.join(' · ')}</div>
                {/if}
              </td>
              <td>{row.key_fact_difference || row.distinction}</td>
              <td>
                {#if row.evidence_quote}
                  <div class="quote-txt">"{row.evidence_quote}"</div>
                  <span class="verif-pill" class:ok={row.quote_verified}>
                    {row.quote_verified ? 'Doğrulandı' : 'Doğrulanamadı'}
                  </span>
                {:else}
                  <span class="muted">—</span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="disc">{matrix.disclaimer}</p>
    {/if}
  </div>
</div>

<style>
  .drawer-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 60;
    padding: 20px;
  }
  .drawer {
    width: min(880px, 100%);
    max-height: 85vh;
    overflow-y: auto;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .drawer-head { display: flex; justify-content: space-between; align-items: center; }
  h2 { font-size: 16px; margin: 0; }
  .close-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 5px 12px; border-radius: var(--radius); font-size: 12px; }
  .hint { font-size: 13px; color: var(--text-secondary); }
  .err-box { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 10px; border-radius: var(--radius); font-size: 13px; }
  .common { background: var(--accent-muted); color: var(--text-primary); padding: 10px 12px; border-radius: var(--radius); font-size: 13px; }
  table { width: 100%; border-collapse: collapse; font-size: 12px; }
  th, td { border: 1px solid var(--border); padding: 8px; text-align: left; vertical-align: top; }
  th { background: var(--bg-tertiary); }
  .stance { font-weight: 600; white-space: nowrap; }
  .mini-pill { display: inline-block; margin-top: 4px; font-size: 10px; padding: 1px 6px; border-radius: 4px; background: var(--bg-tertiary); color: var(--text-secondary); }
  .reason-list { margin-top: 4px; font-size: 11px; color: #818cf8; }
  .quote-txt { font-size: 11px; font-style: italic; color: var(--text-secondary); }
  .verif-pill { display: inline-block; margin-top: 4px; font-size: 10px; font-weight: 600; padding: 1px 6px; border-radius: 4px; background: rgba(234, 179, 8, 0.15); color: #facc15; }
  .verif-pill.ok { background: rgba(34, 197, 94, 0.15); color: #4ade80; }
  .muted { color: var(--text-muted); }
  .disc { font-size: 11px; color: var(--text-muted); font-style: italic; margin: 0; }
</style>
