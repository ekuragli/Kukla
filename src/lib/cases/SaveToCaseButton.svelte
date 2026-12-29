<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { result, fullText = '' } = $props();

  let open = $state(false);
  let folders = $state([]);
  let folderId = $state('');
  let stance = $state('lehe');
  let note = $state('');
  let busy = $state(false);
  let statusMsg = $state('');
  let isError = $state(false);

  async function toggle() {
    open = !open;
    statusMsg = '';
    if (!open) return;
    try {
      const rows = (await invoke('list_case_folders')) || [];
      folders = rows;
      if (rows.length > 0 && !folderId) {
        folderId = String(rows[0].id);
      }
    } catch (e) {
      isError = true;
      statusMsg = formatInvokeError(e);
    }
  }

  async function saveToCase() {
    if (!folderId || !result?.decision) return;
    busy = true;
    statusMsg = '';
    isError = false;
    try {
      const d = result.decision;
      const key = `${result.sourceType || d.source || 'karar'}-${d.esas_no || d.id}-${d.karar_no || ''}`;
      await invoke('attach_case_decision', {
        input: {
          folder_id: Number(folderId),
          decision_key: key,
          source: d.source || result.sourceType || '',
          daire: d.daire || '',
          esas_no: d.esas_no || '',
          karar_no: d.karar_no || '',
          karar_tarihi: d.karar_tarihi ? String(d.karar_tarihi) : '',
          snippet: result.snippet || d.summary || '',
          full_text: fullText || '',
          stance,
          note: note.trim(),
        },
      });
      statusMsg = 'Dosyaya kaydedildi.';
      note = '';
      setTimeout(() => { open = false; statusMsg = ''; }, 1100);
    } catch (e) {
      isError = true;
      statusMsg = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="save-wrap">
  <button type="button" class="save-trigger" onclick={toggle} title="Kararı dava dosyasına ekle">
    Dosyaya Kaydet
  </button>

  {#if open}
    <div class="popover">
      {#if folders.length === 0}
        <p class="empty">Önce "Dosyalarım" bölümünden bir dava dosyası oluşturun.</p>
      {:else}
        <label for="case-folder-sel">Dava Dosyası</label>
        <select id="case-folder-sel" bind:value={folderId}>
          {#each folders as f}
            <option value={String(f.id)}>{f.title}</option>
          {/each}
        </select>

        <label for="case-stance-sel">Yön</label>
        <select id="case-stance-sel" bind:value={stance}>
          <option value="lehe">Lehe</option>
          <option value="aleyhe">Aleyhe</option>
          <option value="notr">Nötr</option>
        </select>

        <input type="text" bind:value={note} placeholder="Kısa not (isteğe bağlı)" />
        <button type="button" class="confirm-btn" disabled={busy} onclick={saveToCase}>
          {busy ? 'Kaydediliyor...' : 'Kaydet'}
        </button>
      {/if}
      {#if statusMsg}
        <p class="status" class:err={isError}>{statusMsg}</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .save-wrap { position: relative; }
  .save-trigger {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
    background: var(--bg-tertiary);
    padding: 5px 10px;
    border-radius: var(--radius);
    white-space: nowrap;
  }
  .save-trigger:hover { background: var(--accent-muted); color: var(--accent); }
  .popover {
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    z-index: 30;
    width: 240px;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    box-shadow: 0 10px 24px rgba(0, 0, 0, 0.3);
  }
  label { font-size: 11px; color: var(--text-muted); }
  select, input {
    background: var(--bg-primary);
    border: 1px solid var(--border);
    color: var(--text-primary);
    border-radius: var(--radius);
    padding: 6px 8px;
    font-size: 12px;
  }
  .confirm-btn {
    background: var(--accent);
    color: #fff;
    padding: 6px 10px;
    border-radius: var(--radius);
    font-size: 12px;
    font-weight: 600;
    margin-top: 2px;
  }
  .empty { font-size: 12px; color: var(--text-muted); margin: 0; }
  .status { font-size: 11px; color: #4ade80; margin: 2px 0 0; }
  .status.err { color: var(--danger); }
</style>
