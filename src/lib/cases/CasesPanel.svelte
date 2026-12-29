<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';
  import CaseDetailView from './CaseDetailView.svelte';

  let folders = $state([]);
  let selectedFolder = $state(null);
  let showForm = $state(false);
  let error = $state('');
  let title = $state('');
  let clientName = $state('');
  let courtInfo = $state('');
  let esasNo = $state('');
  let tags = $state('');
  let notes = $state('');
  let icsMsg = $state('');

  async function exportAllIcs() {
    error = '';
    icsMsg = '';
    try {
      const saved = await invoke('export_deadlines_ics_cmd', { folderId: null, outputPath: null });
      icsMsg = `Takvim dosyası kaydedildi: ${saved}`;
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  async function loadFolders() {
    error = '';
    try {
      folders = (await invoke('list_case_folders')) || [];
      if (selectedFolder) {
        selectedFolder = folders.find((f) => f.id === selectedFolder.id) || null;
      }
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  $effect(() => {
    loadFolders();
  });

  async function createFolder() {
    if (!title.trim()) return;
    try {
      await invoke('create_case_folder', {
        input: {
          title: title.trim(),
          client_name: clientName.trim(),
          court_info: courtInfo.trim(),
          esas_no: esasNo.trim(),
          tags: tags.trim(),
          notes: notes.trim(),
          status: 'acik',
        },
      });
      title = '';
      clientName = '';
      courtInfo = '';
      esasNo = '';
      tags = '';
      notes = '';
      showForm = false;
      await loadFolders();
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  async function removeFolder(id) {
    try {
      await invoke('delete_case_folder', { id });
      await loadFolders();
    } catch (e) {
      error = formatInvokeError(e);
    }
  }
</script>

<div class="cases-panel">
  {#if selectedFolder}
    <CaseDetailView
      folder={selectedFolder}
      onback={() => { selectedFolder = null; }}
      onchanged={loadFolders}
    />
  {:else}
    <div class="header">
      <div>
        <h1>Dosyalarım</h1>
        <p class="subtitle">Müvekkil/dava klasörleri, lehe-aleyhe emsaller ve süre takibi</p>
      </div>
      <div class="header-btns">
        <button type="button" class="sec-btn" onclick={exportAllIcs}>Takvime Aktar (.ics)</button>
        <button type="button" class="primary-btn" onclick={() => { showForm = !showForm; }}>
          {showForm ? 'İptal' : '+ Yeni Dosya'}
        </button>
      </div>
    </div>

    {#if icsMsg}
      <div class="ok-box">{icsMsg}</div>
    {/if}

    {#if error}
      <div class="err-box">{error}</div>
    {/if}

    {#if showForm}
      <div class="form-card">
        <div class="grid">
          <input type="text" bind:value={title} placeholder="Dosya Başlığı *" />
          <input type="text" bind:value={clientName} placeholder="Müvekkil Adı" />
          <input type="text" bind:value={courtInfo} placeholder="Mahkeme" />
          <input type="text" bind:value={esasNo} placeholder="Esas No (ör. 2026/104)" />
          <input type="text" bind:value={tags} placeholder="Etiketler (virgülle)" />
        </div>
        <textarea rows="3" bind:value={notes} placeholder="Kısa dosya notları..."></textarea>
        <button type="button" class="primary-btn" disabled={!title.trim()} onclick={createFolder}>
          Dosya Oluştur
        </button>
      </div>
    {/if}

    {#if folders.length === 0}
      <div class="empty-card">
        Henüz kayıtlı dava dosyası yok. "Yeni Dosya" ile ilk çalışma alanınızı oluşturun.
      </div>
    {:else}
      <div class="folder-grid">
        {#each folders as f}
          <div class="folder-card">
            <button type="button" class="folder-main" onclick={() => { selectedFolder = f; }}>
              <strong>{f.title}</strong>
              <span class="meta">{[f.client_name, f.court_info, f.esas_no].filter(Boolean).join(' · ') || 'Genel dosya'}</span>
              <div class="badges">
                <span>{f.decision_count} karar</span>
                <span>{f.deadline_count} açık süre</span>
              </div>
            </button>
            <button type="button" class="del-btn" onclick={() => removeFolder(f.id)} aria-label="Dosyayı sil">Sil</button>
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .cases-panel { padding: 28px 32px; overflow-y: auto; height: 100%; display: flex; flex-direction: column; gap: 18px; }
  .header { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
  h1 { font-size: 22px; margin: 0 0 4px; }
  .subtitle { font-size: 13px; color: var(--text-secondary); margin: 0; }
  .primary-btn { background: var(--accent); color: #fff; padding: 8px 16px; border-radius: var(--radius); font-size: 13px; font-weight: 600; }
  .sec-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 8px 14px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .header-btns { display: flex; gap: 8px; flex-wrap: wrap; }
  .ok-box { background: rgba(34, 197, 94, 0.12); color: #4ade80; padding: 10px; border-radius: var(--radius); font-size: 12px; }
  .primary-btn:disabled { opacity: 0.5; }
  .err-box { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 10px; border-radius: var(--radius); font-size: 13px; }
  .form-card { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 16px; display: flex; flex-direction: column; gap: 10px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 8px; }
  input, textarea { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 8px 10px; font-size: 13px; }
  .empty-card { background: var(--bg-secondary); border: 1px dashed var(--border); border-radius: var(--radius); padding: 24px; color: var(--text-muted); font-size: 13px; text-align: center; }
  .folder-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 12px; }
  .folder-card { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px; display: flex; flex-direction: column; gap: 8px; }
  .folder-main { background: transparent; text-align: left; display: flex; flex-direction: column; gap: 4px; color: var(--text-primary); }
  .meta { font-size: 12px; color: var(--text-secondary); }
  .badges { display: flex; gap: 8px; font-size: 11px; color: var(--accent); margin-top: 4px; }
  .del-btn { align-self: flex-end; background: transparent; color: var(--danger); font-size: 11px; }
</style>
