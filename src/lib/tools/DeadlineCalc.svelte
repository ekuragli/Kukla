<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  const PRESETS = [
    { id: 'hmk_istinaf_2w', label: 'HMK İstinaf (2 hafta)' },
    { id: 'hmk_temyiz_2w', label: 'HMK Temyiz (2 hafta)' },
    { id: 'hmk_cevap_2w', label: 'HMK Cevap Dilekçesi (2 hafta)' },
    { id: 'iik_itiraz_7d', label: 'İİK Ödeme Emrine İtiraz (7 gün)' },
    { id: 'iyuk_dava_60d', label: 'İYUK Dava Süresi (60 gün)' },
    { id: 'iyuk_istinaf_30d', label: 'İYUK İstinaf/Temyiz (30 gün)' },
    { id: 'cmk_istinaf_2w', label: 'CMK İstinaf/Temyiz (2 hafta)' },
    { id: 'custom', label: 'Özel Süre' },
  ];

  let notificationDate = $state('2026-07-10');
  let preset = $state('hmk_istinaf_2w');
  let customAmount = $state(14);
  let customUnit = $state('days');
  let subjectToJudicialRecess = $state(true);
  let result = $state(null);
  let error = $state('');
  let copyMsg = $state('');

  async function calculate() {
    error = '';
    result = null;
    try {
      result = await invoke('calc_deadline', {
        input: {
          notification_date: notificationDate,
          preset,
          custom_amount: preset === 'custom' ? Number(customAmount) : null,
          custom_unit: preset === 'custom' ? customUnit : null,
          subject_to_judicial_recess: subjectToJudicialRecess,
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

  function formatTr(iso) {
    if (!iso) return '';
    const [y, m, d] = iso.split('-');
    return `${d}.${m}.${y}`;
  }
</script>

<div class="calc-card">
  <div class="form-grid">
    <label>
      <span>Tebliğ Tarihi</span>
      <input type="date" bind:value={notificationDate} />
    </label>
    <label>
      <span>Süre Türü</span>
      <select bind:value={preset}>
        {#each PRESETS as p (p.id)}
          <option value={p.id}>{p.label}</option>
        {/each}
      </select>
    </label>
    {#if preset === 'custom'}
      <label>
        <span>Miktar</span>
        <input type="number" min="1" bind:value={customAmount} />
      </label>
      <label>
        <span>Birim</span>
        <select bind:value={customUnit}>
          <option value="days">Gün</option>
          <option value="weeks">Hafta</option>
          <option value="months">Ay</option>
        </select>
      </label>
    {/if}
  </div>

  <label class="checkbox-row">
    <input type="checkbox" bind:checked={subjectToJudicialRecess} />
    <span>Adli tatile tabi (20 Temmuz – 31 Ağustos → 7 Eylül uzaması)</span>
  </label>

  <button type="button" class="primary-btn" onclick={calculate}>Hesapla</button>

  {#if error}
    <div class="err-box">{error}</div>
  {/if}

  {#if result}
    <div class="result-box">
      <div class="result-main">
        <div>
          <span class="meta-label">Kesin Son Gün</span>
          <strong class="big-date">{formatTr(result.final_date)}</strong>
        </div>
        <div>
          <span class="meta-label">Ham Son Gün</span>
          <span>{formatTr(result.raw_end_date)}</span>
        </div>
        {#if result.extended_days > 0}
          <div>
            <span class="meta-label">Uzama</span>
            <span class="accent-text">+{result.extended_days} gün</span>
          </div>
        {/if}
      </div>

      {#if result.reasons.length > 0}
        <ul class="reasons">
          {#each result.reasons as r}
            <li>{r}</li>
          {/each}
        </ul>
      {/if}

      <div class="petition-row">
        <code>{result.petition_text}</code>
        <button type="button" class="copy-btn" onclick={copyText}>
          {copyMsg || 'Dilekçeye Kopyala'}
        </button>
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
  .checkbox-row { flex-direction: row; align-items: center; gap: 8px; font-size: 13px; color: var(--text-secondary); cursor: pointer; }
  .checkbox-row span { text-transform: none; font-weight: 400; letter-spacing: 0; }
  .primary-btn { align-self: flex-start; padding: 9px 20px; background: var(--accent); color: #fff; border: none; border-radius: var(--radius); font-size: 13.5px; font-weight: 600; cursor: pointer; }
  .primary-btn:hover { background: var(--accent-hover); }
  .err-box { padding: 10px 12px; border-radius: var(--radius); background: rgba(239, 68, 68, 0.12); color: var(--danger); font-size: 13px; }
  .result-box { border-top: 1px solid var(--border); padding-top: 14px; display: flex; flex-direction: column; gap: 12px; }
  .result-main { display: flex; gap: 24px; flex-wrap: wrap; align-items: flex-end; }
  .result-main div { display: flex; flex-direction: column; gap: 2px; }
  .meta-label { font-size: 11px; color: var(--text-muted); text-transform: uppercase; }
  .big-date { font-size: 22px; color: #4ade80; }
  .accent-text { color: var(--accent); font-weight: 600; }
  .reasons { margin: 0; padding-left: 18px; font-size: 12.5px; color: var(--text-secondary); line-height: 1.5; }
  .petition-row { display: flex; gap: 10px; align-items: center; background: var(--bg-primary); border: 1px solid var(--border); border-radius: var(--radius); padding: 10px 12px; }
  .petition-row code { flex: 1; font-size: 12px; color: var(--text-secondary); white-space: pre-wrap; }
  .copy-btn { padding: 6px 12px; font-size: 12px; font-weight: 600; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-tertiary); color: var(--text-primary); cursor: pointer; white-space: nowrap; }
  .copy-btn:hover { border-color: var(--accent); color: var(--accent); }
</style>
