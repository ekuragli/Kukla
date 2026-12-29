<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { selected = [], query = '', onclose } = $props();
  let busy = $state(false);
  let error = $state('');
  let matrix = $state(null);

  async function runCompare() {
    if (selected.length < 2 || busy) return;
    busy = true;
    error = '';
    try {
      const payload = selected.slice(0, 5).map((r) => ({
        label: r.decision.esas_no || String(r.decision.id),
        daire: r.decision.daire || r.decision.source || '',
        esas_no: r.decision.esas_no || '',
        karar_no: r.decision.karar_no || '',
        text: r.snippet || r.decision.summary || '',
      }));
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
      <p class="hint">Seçili kararlar karşılaştırılıyor...</p>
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
            <th>Karar</th>
            <th>Yön</th>
            <th>Temel Gerekçe</th>
            <th>Ayrışan Yön</th>
          </tr>
        </thead>
        <tbody>
          {#each matrix.rows as row}
            <tr>
              <td>{row.label}</td>
              <td class="stance">{row.stance}</td>
              <td>{row.core_principle}</td>
              <td>{row.distinction}</td>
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
  .disc { font-size: 11px; color: var(--text-muted); font-style: italic; margin: 0; }
</style>
