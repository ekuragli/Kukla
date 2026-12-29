<script>
  import { invoke } from '@tauri-apps/api/core';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { formatInvokeError } from '../formatters.js';

  let { rates, onupdated } = $props();

  let editorText = $state('');
  let msg = $state('');
  let error = $state('');
  let saving = $state(false);

  $effect(() => {
    if (rates) {
      editorText = JSON.stringify(rates, null, 2);
    }
  });

  async function saveRates() {
    error = '';
    msg = '';
    saving = true;
    try {
      const parsed = JSON.parse(editorText);
      const saved = await invoke('save_legal_rates', { newRates: parsed });
      onupdated?.(saved);
      msg = 'Özel tarife ve oranlar kaydedildi (%APPDATA%\\Kukla\\legal_rates.json).';
    } catch (err) {
      error = formatInvokeError(err) || 'JSON geçersiz veya kaydedilemedi.';
    } finally {
      saving = false;
    }
  }

  async function resetRates() {
    error = '';
    msg = '';
    saving = true;
    try {
      const restored = await invoke('reset_legal_rates');
      editorText = JSON.stringify(restored, null, 2);
      onupdated?.(restored);
      msg = 'Varsayılan gömülü tarife tablosuna dönüldü.';
    } catch (err) {
      error = formatInvokeError(err) || 'Sıfırlanamadı.';
    } finally {
      saving = false;
    }
  }

  async function exportRates() {
    error = '';
    msg = '';
    const outputPath = await save({
      defaultPath: 'legal_rates.json',
      filters: [{ name: 'Tarife JSON', extensions: ['json'] }],
    });
    if (!outputPath) return;
    saving = true;
    try {
      const savedPath = await invoke('export_legal_rates_file', { outputPath });
      msg = `Tarife dışa aktarıldı: ${savedPath}`;
    } catch (err) {
      error = formatInvokeError(err) || 'Dışa aktarılamadı.';
    } finally {
      saving = false;
    }
  }

  async function importRates() {
    error = '';
    msg = '';
    const inputPath = await open({
      multiple: false,
      filters: [{ name: 'Tarife JSON', extensions: ['json'] }],
    });
    if (!inputPath || Array.isArray(inputPath)) return;
    saving = true;
    try {
      const loaded = await invoke('import_legal_rates_file', { inputPath });
      editorText = JSON.stringify(loaded, null, 2);
      onupdated?.(loaded);
      msg = 'Tarife dosyadan içe aktarıldı ve doğrulandı.';
    } catch (err) {
      error = formatInvokeError(err) || 'İçe aktarılamadı.';
    } finally {
      saving = false;
    }
  }
</script>

<div class="rates-card">
  <p class="note">
    Resmî Gazete tebliğleriyle değişen kıdem tavanı, resmi tatiller, harç, AAÜT ve faiz dönemlerini
    uygulama güncellemesi beklemeden buradan güncelleyebilirsiniz.
  </p>

  <textarea
    class="json-editor"
    bind:value={editorText}
    rows="16"
    spellcheck="false"
    aria-label="Hukuki tarife JSON düzenleyici"
  ></textarea>

  <div class="actions">
    <button type="button" class="primary-btn" onclick={saveRates} disabled={saving}>
      {saving ? 'Kaydediliyor...' : 'Kaydet'}
    </button>
    <button type="button" class="secondary-btn" onclick={exportRates} disabled={saving}>
      JSON Dışa Aktar
    </button>
    <button type="button" class="secondary-btn" onclick={importRates} disabled={saving}>
      JSON İçe Aktar
    </button>
    <button type="button" class="secondary-btn" onclick={resetRates} disabled={saving}>
      Varsayılana Sıfırla
    </button>
  </div>

  {#if error}<div class="err-box">{error}</div>{/if}
  {#if msg}<div class="ok-box">{msg}</div>{/if}
</div>

<style>
  .rates-card { display: flex; flex-direction: column; gap: 12px; background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius-lg); padding: 20px; }
  .note { font-size: 13px; color: var(--text-secondary); line-height: 1.5; }
  .json-editor { width: 100%; font-family: ui-monospace, Consolas, monospace; font-size: 12px; line-height: 1.45; padding: 12px; border-radius: var(--radius); border: 1px solid var(--border); background: var(--bg-primary); color: var(--text-primary); resize: vertical; }
  .actions { display: flex; gap: 10px; }
  .primary-btn { padding: 8px 18px; background: var(--accent); color: #fff; border: none; border-radius: var(--radius); font-size: 13px; font-weight: 600; cursor: pointer; }
  .secondary-btn { padding: 8px 14px; background: var(--bg-tertiary); color: var(--text-secondary); border: 1px solid var(--border); border-radius: var(--radius); font-size: 13px; cursor: pointer; }
  .err-box { padding: 10px 12px; border-radius: var(--radius); background: rgba(239, 68, 68, 0.12); color: var(--danger); font-size: 13px; }
  .ok-box { padding: 10px 12px; border-radius: var(--radius); background: rgba(34, 197, 94, 0.12); color: #4ade80; font-size: 13px; }
</style>
