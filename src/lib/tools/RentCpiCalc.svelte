<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { rates = null } = $props();

  let currentAmountTl = $state('20000');
  let selectedPeriod = $state('');
  let customRate = $state('');
  let result = $state(null);
  let error = $state('');

  const fmt = (n) => new Intl.NumberFormat('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n || 0);

  $effect(() => {
    const periods = rates?.cpi_rates || [];
    if (!selectedPeriod && periods.length > 0) {
      selectedPeriod = periods[periods.length - 1].period;
    }
  });

  async function calculate() {
    error = '';
    result = null;
    try {
      const custom = customRate.trim() !== '' ? Number(customRate) : null;
      result = await invoke('calc_rent_cpi', {
        input: {
          current_amount_tl: Number(currentAmountTl) || 0,
          period: custom === null && selectedPeriod ? selectedPeriod : null,
          custom_rate_percent: custom,
        },
      });
    } catch (e) {
      error = formatInvokeError(e);
    }
  }
</script>

<div class="calc-card">
  <div class="grid">
    <label>Mevcut Kira / Nafaka (TL)
      <input type="number" min="0" step="0.01" bind:value={currentAmountTl} />
    </label>
    <label>TÜFE Dönemi (12 Aylık Ort.)
      <select bind:value={selectedPeriod}>
        {#each rates?.cpi_rates || [] as item}
          <option value={item.period}>{item.period} (%{item.rate_percent})</option>
        {/each}
      </select>
    </label>
    <label>Özel Oran % (isteğe bağlı)
      <input type="number" min="0" step="0.01" bind:value={customRate} placeholder="Seçili dönem kullanılır" />
    </label>
  </div>
  <button type="button" class="primary-btn" onclick={calculate}>Artış Hesapla</button>

  {#if error}<div class="err">{error}</div>{/if}
  {#if result}
    <div class="res">
      <div class="row"><span>Dönem / Oran</span><strong>{result.period_label} · %{result.applied_rate_percent}</strong></div>
      <div class="row"><span>Aylık Artış Tutarı</span><strong>{fmt(result.monthly_increase_tl)} TL</strong></div>
      <div class="row total"><span>Yeni Aylık Tutar</span><strong>{fmt(result.new_monthly_tl)} TL</strong></div>
      <div class="row"><span>12 Aylık Toplam Fark</span><strong>{fmt(result.yearly_difference_tl)} TL</strong></div>
      {#each result.notes as note}<p class="note">{note}</p>{/each}
    </div>
  {/if}
</div>

<style>
  .calc-card { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 18px; display: flex; flex-direction: column; gap: 12px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 10px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--text-secondary); }
  input, select { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 8px 10px; font-size: 13px; }
  .primary-btn { align-self: flex-start; background: var(--accent); color: #fff; padding: 8px 16px; border-radius: var(--radius); font-size: 13px; font-weight: 600; }
  .err { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 8px 10px; border-radius: var(--radius); font-size: 12px; }
  .res { display: flex; flex-direction: column; gap: 6px; border-top: 1px solid var(--border); padding-top: 12px; font-size: 13px; }
  .row { display: flex; justify-content: space-between; }
  .row.total { border-top: 1px solid var(--border); padding-top: 8px; font-size: 15px; color: var(--accent); }
  .note { font-size: 11px; color: var(--text-muted); margin: 2px 0 0; }
</style>
