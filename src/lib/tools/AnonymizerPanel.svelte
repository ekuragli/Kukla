<script>
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import { formatInvokeError } from '../formatters.js';

  let rawText = $state('');
  let customTermsText = $state('');
  let result = $state(null);
  let exportFormat = $state('udf');
  let statusMsg = $state('');
  let error = $state('');
  let busy = $state(false);

  function parsedTerms() {
    return customTermsText
      .split(/\r?\n|,/)
      .map((s) => s.trim())
      .filter((s) => s.length >= 2);
  }

  async function runMaskText() {
    if (!rawText.trim()) return;
    busy = true;
    error = '';
    statusMsg = '';
    try {
      result = await invoke('anonymize_text_cmd', {
        text: rawText,
        customTerms: parsedTerms(),
      });
    } catch (err) {
      error = formatInvokeError(err) || 'Maskeleme başarısız.';
    } finally {
      busy = false;
    }
  }

  async function runMaskFile() {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Belgeler', extensions: ['pdf', 'docx', 'txt', 'md', 'udf', 'zip'] }],
    });
    if (!selected) return;
    busy = true;
    error = '';
    statusMsg = '';
    try {
      result = await invoke('anonymize_file_cmd', {
        filePath: selected,
        customTerms: parsedTerms(),
      });
      statusMsg = `Dosya yerel olarak maskelendi: ${selected.split(/[/\\]/).pop()}`;
    } catch (err) {
      error = formatInvokeError(err) || 'Dosya maskelenemedi.';
    } finally {
      busy = false;
    }
  }

  async function copyMasked() {
    if (!result?.masked_text) return;
    try {
      await navigator.clipboard.writeText(result.masked_text);
      statusMsg = 'Maskeli metin panoya kopyalandı.';
    } catch (_) {
      error = 'Kopyalanamadı.';
    }
  }

  async function exportMasked() {
    if (!result?.masked_text) return;
    error = '';
    try {
      const path = await invoke('export_anonymized_text', {
        text: result.masked_text,
        format: exportFormat,
      });
      try { await revealItemInDir(path); } catch (_) {}
      statusMsg = `Kaydedildi: ${path}`;
    } catch (err) {
      error = formatInvokeError(err) || 'Dışa aktarılamadı.';
    }
  }
</script>

<div class="anon-panel">
  <div class="header">
    <h1>KVKK Yerel Anonimleştirici</h1>
    <p class="subtitle">TCKN (algoritma doğrulamalı), IBAN, telefon, e-posta, plaka ve taraf adlarını cihazdan çıkmadan maskeleyin.</p>
  </div>

  <div class="card">
    <label>
      <span>Özel Taraf / Şirket / Kişi Adları (her satıra bir tane veya virgülle)</span>
      <input type="text" bind:value={customTermsText} placeholder="Örn: Ahmet Yılmaz, Örnek Ltd. Şti." />
    </label>

    <label>
      <span>Metin Girin</span>
      <textarea rows="6" bind:value={rawText} placeholder="Maskelenecek dilekçe, sözleşme veya karar metnini yapıştırın..."></textarea>
    </label>

    <div class="actions">
      <button type="button" class="primary-btn" onclick={runMaskText} disabled={busy || !rawText.trim()}>
        Metni Maskele
      </button>
      <button type="button" class="secondary-btn" onclick={runMaskFile} disabled={busy}>
        Dosyadan Maskele (PDF/DOCX/UDF/TXT)
      </button>
    </div>

    {#if error}<div class="err-box">{error}</div>{/if}
    {#if statusMsg}<div class="ok-box">{statusMsg}</div>{/if}

    {#if result}
      <div class="summary-badges">
        <span>Toplam: <strong>{result.counts.total}</strong></span>
        <span>TCKN: {result.counts.tckn}</span>
        <span>IBAN: {result.counts.iban}</span>
        <span>Tel: {result.counts.phone}</span>
        <span>E-posta: {result.counts.email}</span>
        <span>Plaka: {result.counts.plate}</span>
        <span>Özel: {result.counts.custom}</span>
      </div>

      <textarea rows="8" readonly value={result.masked_text} aria-label="Maskelenmiş çıktı"></textarea>

      <div class="actions">
        <button type="button" class="secondary-btn" onclick={copyMasked}>Kopyala</button>
        <select bind:value={exportFormat} aria-label="Dışa aktarma formatı">
          <option value="txt">TXT</option>
          <option value="docx">DOCX</option>
          <option value="pdf">PDF</option>
          <option value="udf">UDF (UYAP)</option>
        </select>
        <button type="button" class="primary-btn" onclick={exportMasked}>Dışa Aktar</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .anon-panel { padding: 24px 32px; max-width: 780px; }
  .header { margin-bottom: 16px; }
  h1 { font-size: 22px; font-weight: 700; margin-bottom: 6px; }
  .subtitle { color: var(--text-secondary); font-size: 13.5px; }
  .card { display: flex; flex-direction: column; gap: 14px; background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius-lg); padding: 20px; }
  label { display: flex; flex-direction: column; gap: 6px; font-size: 12px; color: var(--text-muted); }
  label span { font-weight: 600; text-transform: uppercase; letter-spacing: 0.4px; }
  input, textarea, select { padding: 9px 11px; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-primary); color: var(--text-primary); font-size: 13px; }
  textarea { resize: vertical; line-height: 1.5; }
  .actions { display: flex; gap: 10px; flex-wrap: wrap; align-items: center; }
  .primary-btn { padding: 8px 18px; background: var(--accent); color: #fff; border: none; border-radius: var(--radius); font-size: 13px; font-weight: 600; cursor: pointer; }
  .primary-btn:disabled { opacity: 0.5; cursor: not-allowed; }
  .secondary-btn { padding: 8px 14px; background: var(--bg-tertiary); color: var(--text-secondary); border: 1px solid var(--border); border-radius: var(--radius); font-size: 13px; cursor: pointer; }
  .summary-badges { display: flex; gap: 10px; flex-wrap: wrap; font-size: 12px; color: var(--text-secondary); background: var(--bg-primary); padding: 8px 12px; border-radius: var(--radius); border: 1px solid var(--border); }
  .err-box { padding: 10px 12px; border-radius: var(--radius); background: rgba(239, 68, 68, 0.12); color: var(--danger); font-size: 13px; }
  .ok-box { padding: 10px 12px; border-radius: var(--radius); background: rgba(34, 197, 94, 0.12); color: #4ade80; font-size: 13px; }
</style>
