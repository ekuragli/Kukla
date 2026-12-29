<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let claimAmount = $state(500000);
  let courtKind = $state('asliye');
  let islahDelta = $state(0);
  let result = $state(null);
  let error = $state('');
  let copyMsg = $state('');

  const tl = (v) => new Intl.NumberFormat('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(v || 0) + ' TL';

  async function calculate() {
    error = '';
    result = null;
    try {
      result = await invoke('calc_fees', {
        input: {
          claim_amount_tl: Number(claimAmount),
          court_kind: courtKind,
          islah_delta_tl: Number(islahDelta) > 0 ? Number(islahDelta) : null,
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
    <label><span>Dava Değeri (TL)</span><input type="number" min="0" step="1000" bind:value={claimAmount} /></label>
    <label>
      <span>Mahkeme Türü</span>
      <select bind:value={courtKind}>
        <option value="asliye">Asliye Hukuk / Ticaret</option>
        <option value="sulh">Sulh Hukuk</option>
        <option value="is">İş Mahkemesi</option>
        <option value="icra">İcra Mahkemesi / Takibi</option>
        <option value="tuketici">Tüketici Mahkemesi (muaf)</option>
      </select>
    </label>
    <label><span>Islah Artırımı (TL, ops.)</span><input type="number" min="0" step="1000" bind:value={islahDelta} /></label>
  </div>

  <button type="button" class="primary-btn" onclick={calculate}>Hesapla</button>

  {#if error}<div class="err-box">{error}</div>{/if}

  {#if result}
    <div class="result-box">
      <table class="res-table">
        <tbody>
          <tr><td>Başvuru Harcı</td><td>{tl(result.application_fee_tl)}</td></tr>
          <tr><td>Nispi Karar / İlam Harcı</td><td>{tl(result.relative_decision_fee_tl)}</td></tr>
          <tr><td>Peşin Harç (1/4)</td><td>{tl(result.advance_fee_tl)}</td></tr>
          <tr><td>Islah Harcı</td><td>{tl(result.islah_fee_tl)}</td></tr>
          <tr><td>Tahmini AAÜT Vekalet Ücreti</td><td><strong>{tl(result.aaut_fee_tl)}</strong></td></tr>
          <tr class="total-row"><td>Toplam Peşin Harç</td><td>{tl(result.total_upfront_tl)}</td></tr>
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
  .form-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 12px; }
  label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; color: var(--text-muted); }
  label span { font-weight: 600; text-transform: uppercase; letter-spacing: 0.4px; }
  input, select { padding: 8px 10px; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-primary); color: var(--text-primary); font-size: 13.5px; }
  .primary-btn { align-self: flex-start; padding: 9px 20px; background: var(--accent); color: #fff; border: none; border-radius: var(--radius); font-size: 13.5px; font-weight: 600; cursor: pointer; }
  .err-box { padding: 10px 12px; border-radius: var(--radius); background: rgba(239, 68, 68, 0.12); color: var(--danger); font-size: 13px; }
  .result-box { border-top: 1px solid var(--border); padding-top: 14px; display: flex; flex-direction: column; gap: 12px; }
  .res-table { width: 100%; border-collapse: collapse; font-size: 13px; }
  .res-table td { padding: 8px 10px; border-bottom: 1px solid var(--border); }
  .total-row td { font-weight: 700; color: #4ade80; }
  .petition-row { display: flex; gap: 10px; align-items: center; background: var(--bg-primary); border: 1px solid var(--border); border-radius: var(--radius); padding: 10px 12px; }
  .petition-row code { flex: 1; font-size: 12px; color: var(--text-secondary); white-space: pre-wrap; }
  .copy-btn { padding: 6px 12px; font-size: 12px; font-weight: 600; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-tertiary); color: var(--text-primary); cursor: pointer; white-space: nowrap; }
</style>
