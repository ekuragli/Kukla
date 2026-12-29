<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let principal = $state(100000);
  let startDate = $state('2024-01-01');
  let endDate = $state('2026-12-27');
  let kind = $state('legal');
  let result = $state(null);
  let error = $state('');
  let copyMsg = $state('');

  const tl = (v) => new Intl.NumberFormat('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(v || 0) + ' TL';

  async function calculate() {
    error = '';
    result = null;
    try {
      result = await invoke('calc_interest', {
        input: {
          principal_tl: Number(principal),
          start_date: startDate,
          end_date: endDate,
          kind,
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
    <label><span>Anapara (TL)</span><input type="number" min="0" step="1000" bind:value={principal} /></label>
    <label><span>Başlangıç</span><input type="date" bind:value={startDate} /></label>
    <label><span>Bitiş</span><input type="date" bind:value={endDate} /></label>
    <label>
      <span>Faiz Türü</span>
      <select bind:value={kind}>
        <option value="legal">Yasal Faiz</option>
        <option value="commercial_advance">Ticari Avans Faizi</option>
        <option value="max_deposit">En Yüksek Mevduat (Ref.)</option>
      </select>
    </label>
  </div>

  <button type="button" class="primary-btn" onclick={calculate}>Hesapla</button>

  {#if error}<div class="err-box">{error}</div>{/if}

  {#if result}
    <div class="result-box">
      <div class="summary-row">
        <span>Toplam Gün: <strong>{result.total_days}</strong></span>
        <span>İşlemiş Faiz: <strong>{tl(result.total_interest_tl)}</strong></span>
        <span class="grand">Genel Toplam: <strong>{tl(result.grand_total_tl)}</strong></span>
      </div>
      <table class="res-table">
        <thead><tr><th>Dönem</th><th>Gün</th><th>Oran %</th><th>Faiz</th></tr></thead>
        <tbody>
          {#each result.segments as seg}
            <tr>
              <td>{seg.from} → {seg.to}</td>
              <td>{seg.days}</td>
              <td>%{seg.annual_rate_percent}</td>
              <td>{tl(seg.interest_tl)}</td>
            </tr>
          {/each}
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
  .primary-btn { align-self: flex-start; padding: 9px 20px; background: var(--accent); color: #fff; border: none; border-radius: var(--radius); font-size: 13.5px; font-weight: 600; cursor: pointer; }
  .err-box { padding: 10px 12px; border-radius: var(--radius); background: rgba(239, 68, 68, 0.12); color: var(--danger); font-size: 13px; }
  .result-box { border-top: 1px solid var(--border); padding-top: 14px; display: flex; flex-direction: column; gap: 12px; }
  .summary-row { display: flex; gap: 20px; flex-wrap: wrap; font-size: 13.5px; color: var(--text-secondary); }
  .grand { color: #4ade80; }
  .res-table { width: 100%; border-collapse: collapse; font-size: 12.5px; }
  .res-table th, .res-table td { text-align: left; padding: 6px 8px; border-bottom: 1px solid var(--border); }
  .res-table th { font-size: 11px; color: var(--text-muted); text-transform: uppercase; }
  .petition-row { display: flex; gap: 10px; align-items: center; background: var(--bg-primary); border: 1px solid var(--border); border-radius: var(--radius); padding: 10px 12px; }
  .petition-row code { flex: 1; font-size: 12px; color: var(--text-secondary); white-space: pre-wrap; }
  .copy-btn { padding: 6px 12px; font-size: 12px; font-weight: 600; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-tertiary); color: var(--text-primary); cursor: pointer; white-space: nowrap; }
</style>
