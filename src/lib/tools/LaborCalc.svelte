<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let startDate = $state('2023-01-01');
  let endDate = $state('2026-12-27');
  let grossMonthly = $state(50000);
  let taxRate = $state(0.15);
  let unusedLeaveDays = $state(14);
  let severanceEligible = $state(true);
  let noticeEligible = $state(true);
  let result = $state(null);
  let error = $state('');
  let copyMsg = $state('');

  const tl = (v) => new Intl.NumberFormat('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(v || 0) + ' TL';

  async function calculate() {
    error = '';
    result = null;
    try {
      result = await invoke('calc_labor', {
        input: {
          start_date: startDate,
          end_date: endDate,
          gross_monthly_tl: Number(grossMonthly),
          notice_income_tax_rate: Number(taxRate),
          unused_leave_days: Number(unusedLeaveDays) || 0,
          severance_eligible: severanceEligible,
          notice_eligible: noticeEligible,
        },
      });
    } catch (err) {
      error = formatInvokeError(err) || 'Hesaplama yapılamadı.';
    }
  }

  async function copyText() {
    if (!result?.petition_text) return;
    try {
      await navigator.clipboard.writeText(result.petition_text);
      copyMsg = 'Kopyalandı!';
      setTimeout(() => (copyMsg = ''), 2000);
    } catch (_) {
      copyMsg = 'Kopyalanamadı';
    }
  }
</script>

<div class="calc-card">
  <div class="form-grid">
    <label><span>İşe Giriş</span><input type="date" bind:value={startDate} /></label>
    <label><span>İşten Çıkış</span><input type="date" bind:value={endDate} /></label>
    <label><span>Brüt Aylık (TL)</span><input type="number" min="0" step="100" bind:value={grossMonthly} /></label>
    <label>
      <span>Gelir Vergisi Dilimi</span>
      <select bind:value={taxRate}>
        <option value={0.15}>%15</option>
        <option value={0.20}>%20</option>
        <option value={0.27}>%27</option>
        <option value={0.35}>%35</option>
      </select>
    </label>
    <label><span>Kullanılmayan İzin (gün)</span><input type="number" min="0" bind:value={unusedLeaveDays} /></label>
  </div>

  <div class="checks">
    <label class="checkbox-row"><input type="checkbox" bind:checked={severanceEligible} /><span>Kıdem tazminatına hak kazandı</span></label>
    <label class="checkbox-row"><input type="checkbox" bind:checked={noticeEligible} /><span>İhbar tazminatına hak kazandı</span></label>
  </div>

  <button type="button" class="primary-btn" onclick={calculate}>Hesapla</button>

  {#if error}<div class="err-box">{error}</div>{/if}

  {#if result}
    <div class="result-box">
      <p class="service-time">Hizmet süresi: <strong>{result.years_display}</strong> ({result.total_days} gün) · Tavan: <strong>{tl(result.severance_cap_tl)}</strong></p>
      <table class="res-table">
        <thead><tr><th>Kalem</th><th>Brüt</th><th>Net</th></tr></thead>
        <tbody>
          <tr><td>Kıdem Tazminatı</td><td>{tl(result.severance_gross_tl)}</td><td>{tl(result.severance_net_tl)}</td></tr>
          <tr><td>İhbar Tazminatı ({result.notice_weeks} hafta)</td><td>{tl(result.notice_gross_tl)}</td><td>{tl(result.notice_net_tl)}</td></tr>
          <tr><td>Yıllık İzin Ücreti</td><td>{tl(result.leave_gross_tl)}</td><td>{tl(result.leave_net_tl)}</td></tr>
          <tr class="total-row"><td>Toplam</td><td>{tl(result.total_gross_tl)}</td><td>{tl(result.total_net_tl)}</td></tr>
        </tbody>
      </table>
      <div class="petition-row">
        <code>{result.petition_text}</code>
        <button type="button" class="copy-btn" onclick={copyText}>{copyMsg || 'Dilekçeye Kopyala'}</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .calc-card { display: flex; flex-direction: column; gap: 14px; background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius-lg); padding: 20px; }
  .form-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(165px, 1fr)); gap: 12px; }
  label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; color: var(--text-muted); }
  label span { font-weight: 600; text-transform: uppercase; letter-spacing: 0.4px; }
  input, select { padding: 8px 10px; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-primary); color: var(--text-primary); font-size: 13.5px; }
  .checks { display: flex; gap: 18px; flex-wrap: wrap; }
  .checkbox-row { flex-direction: row; align-items: center; gap: 8px; font-size: 13px; color: var(--text-secondary); cursor: pointer; }
  .checkbox-row span { text-transform: none; font-weight: 400; letter-spacing: 0; }
  .primary-btn { align-self: flex-start; padding: 9px 20px; background: var(--accent); color: #fff; border: none; border-radius: var(--radius); font-size: 13.5px; font-weight: 600; cursor: pointer; }
  .err-box { padding: 10px 12px; border-radius: var(--radius); background: rgba(239, 68, 68, 0.12); color: var(--danger); font-size: 13px; }
  .result-box { border-top: 1px solid var(--border); padding-top: 14px; display: flex; flex-direction: column; gap: 12px; }
  .service-time { font-size: 13px; color: var(--text-secondary); }
  .res-table { width: 100%; border-collapse: collapse; font-size: 13px; }
  .res-table th, .res-table td { text-align: left; padding: 8px 10px; border-bottom: 1px solid var(--border); }
  .res-table th { font-size: 11px; color: var(--text-muted); text-transform: uppercase; }
  .total-row td { font-weight: 700; color: #4ade80; }
  .petition-row { display: flex; gap: 10px; align-items: center; background: var(--bg-primary); border: 1px solid var(--border); border-radius: var(--radius); padding: 10px 12px; }
  .petition-row code { flex: 1; font-size: 12px; color: var(--text-secondary); white-space: pre-wrap; }
  .copy-btn { padding: 6px 12px; font-size: 12px; font-weight: 600; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-tertiary); color: var(--text-primary); cursor: pointer; white-space: nowrap; }
</style>
