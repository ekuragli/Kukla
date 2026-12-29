<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let principalTl = $state('100000');
  let accruedInterestTl = $state('0');
  let stage = $state('haciz_oncesi');
  let otherExpensesTl = $state('0');
  let includeAttorneyFee = $state(true);
  let result = $state(null);
  let error = $state('');

  const fmt = (n) => new Intl.NumberFormat('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n || 0);

  async function calculate() {
    error = '';
    result = null;
    try {
      result = await invoke('calc_enforcement', {
        input: {
          principal_tl: Number(principalTl) || 0,
          accrued_interest_tl: Number(accruedInterestTl) || 0,
          stage,
          other_expenses_tl: Number(otherExpensesTl) || 0,
          include_attorney_fee: includeAttorneyFee,
        },
      });
    } catch (e) {
      error = formatInvokeError(e);
    }
  }
</script>

<div class="calc-card">
  <div class="grid">
    <label>Asıl Alacak (TL)
      <input type="number" min="0" step="0.01" bind:value={principalTl} />
    </label>
    <label>İşlemiş Faiz (TL)
      <input type="number" min="0" step="0.01" bind:value={accruedInterestTl} />
    </label>
    <label>Tahsilat Aşaması
      <select bind:value={stage}>
        <option value="haciz_oncesi">Haciz Öncesi (%4,55)</option>
        <option value="haciz_sonrasi">Haciz Sonrası (%9,10)</option>
        <option value="satis_sonrasi">Satış Sonrası (%11,38)</option>
      </select>
    </label>
    <label>Diğer Masraflar (TL)
      <input type="number" min="0" step="0.01" bind:value={otherExpensesTl} />
    </label>
  </div>
  <label class="chk">
    <input type="checkbox" bind:checked={includeAttorneyFee} />
    İcra vekalet ücretini (AAÜT) dahil et
  </label>
  <button type="button" class="primary-btn" onclick={calculate}>Kapak Hesabı Yap</button>

  {#if error}<div class="err">{error}</div>{/if}
  {#if result}
    <div class="res">
      <div class="row"><span>Takip Çıkışı (Asıl + Faiz)</span><strong>{fmt(result.base_claim_tl)} TL</strong></div>
      <div class="row"><span>Başvurma Harcı</span><strong>{fmt(result.application_fee_tl)} TL</strong></div>
      <div class="row"><span>Peşin Harç</span><strong>{fmt(result.advance_fee_tl)} TL</strong></div>
      <div class="row"><span>Tahsil Harcı (%{result.collection_rate_percent})</span><strong>{fmt(result.collection_fee_tl)} TL</strong></div>
      <div class="row"><span>Vekalet Suret Harcı</span><strong>{fmt(result.power_of_attorney_copy_fee_tl)} TL</strong></div>
      <div class="row"><span>İcra Vekalet Ücreti</span><strong>{fmt(result.attorney_fee_tl)} TL</strong></div>
      <div class="row"><span>Diğer Masraflar</span><strong>{fmt(result.other_expenses_tl)} TL</strong></div>
      <div class="row total"><span>Toplam Kapak Borcu</span><strong>{fmt(result.total_cover_tl)} TL</strong></div>
      {#each result.notes as note}<p class="note">{note}</p>{/each}
    </div>
  {/if}
</div>

<style>
  .calc-card { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 18px; display: flex; flex-direction: column; gap: 12px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 10px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--text-secondary); }
  .chk { flex-direction: row; align-items: center; gap: 8px; }
  input, select { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 8px 10px; font-size: 13px; }
  .primary-btn { align-self: flex-start; background: var(--accent); color: #fff; padding: 8px 16px; border-radius: var(--radius); font-size: 13px; font-weight: 600; }
  .err { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 8px 10px; border-radius: var(--radius); font-size: 12px; }
  .res { display: flex; flex-direction: column; gap: 6px; border-top: 1px solid var(--border); padding-top: 12px; font-size: 13px; }
  .row { display: flex; justify-content: space-between; }
  .row.total { border-top: 1px solid var(--border); padding-top: 8px; font-size: 15px; color: var(--accent); }
  .note { font-size: 11px; color: var(--text-muted); margin: 2px 0 0; }
</style>
