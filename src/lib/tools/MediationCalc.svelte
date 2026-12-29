<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let disputeAmountTl = $state('500000');
  let agreed = $state(true);
  let partyCount = $state('2');
  let hours = $state('2');
  let vatPercent = $state('20');
  let result = $state(null);
  let error = $state('');

  const fmt = (n) => new Intl.NumberFormat('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n || 0);

  async function calculate() {
    error = '';
    result = null;
    try {
      result = await invoke('calc_mediation', {
        input: {
          dispute_amount_tl: Number(disputeAmountTl) || 0,
          agreed,
          party_count: Math.max(2, Number(partyCount) || 2),
          hours: Math.max(1, Number(hours) || 2),
          vat_percent: Number(vatPercent) || 20,
        },
      });
    } catch (e) {
      error = formatInvokeError(e);
    }
  }
</script>

<div class="calc-card">
  <div class="grid">
    <label>Uyuşmazlık Tutarı (TL)
      <input type="number" min="0" step="0.01" bind:value={disputeAmountTl} />
    </label>
    <label>Sonuç
      <select value={agreed ? 'yes' : 'no'} onchange={(e) => { agreed = e.currentTarget.value === 'yes'; }}>
        <option value="yes">Anlaşma</option>
        <option value="no">Anlaşmama (Saatlik)</option>
      </select>
    </label>
    <label>Taraf Sayısı
      <input type="number" min="2" step="1" bind:value={partyCount} />
    </label>
    {#if !agreed}
      <label>Görüşme Süresi (Saat)
        <input type="number" min="1" step="0.5" bind:value={hours} />
      </label>
    {/if}
    <label>KDV (%)
      <input type="number" min="0" max="40" step="1" bind:value={vatPercent} />
    </label>
  </div>
  <button type="button" class="primary-btn" onclick={calculate}>Ücret Hesapla</button>

  {#if error}<div class="err">{error}</div>{/if}
  {#if result}
    <div class="res">
      <div class="row"><span>Yöntem</span><strong>{result.method_label}</strong></div>
      <div class="row"><span>Matrah Ücret</span><strong>{fmt(result.base_fee_tl)} TL</strong></div>
      <div class="row"><span>KDV</span><strong>{fmt(result.vat_tl)} TL</strong></div>
      <div class="row total"><span>Toplam Ücret</span><strong>{fmt(result.total_tl)} TL</strong></div>
      <div class="row"><span>Taraf Başına Pay</span><strong>{fmt(result.per_party_tl)} TL</strong></div>
      {#each result.notes as note}<p class="note">{note}</p>{/each}
    </div>
  {/if}
</div>

<style>
  .calc-card { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 18px; display: flex; flex-direction: column; gap: 12px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 10px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--text-secondary); }
  input, select { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 8px 10px; font-size: 13px; }
  .primary-btn { align-self: flex-start; background: var(--accent); color: #fff; padding: 8px 16px; border-radius: var(--radius); font-size: 13px; font-weight: 600; }
  .err { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 8px 10px; border-radius: var(--radius); font-size: 12px; }
  .res { display: flex; flex-direction: column; gap: 6px; border-top: 1px solid var(--border); padding-top: 12px; font-size: 13px; }
  .row { display: flex; justify-content: space-between; }
  .row.total { border-top: 1px solid var(--border); padding-top: 8px; font-size: 15px; color: var(--accent); }
  .note { font-size: 11px; color: var(--text-muted); margin: 2px 0 0; }
</style>
