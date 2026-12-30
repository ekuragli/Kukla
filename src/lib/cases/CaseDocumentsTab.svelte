<script>
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { formatInvokeError } from '../formatters.js';

  let { folder, onchanged = () => {} } = $props();

  let docs = $state([]);
  let hits = $state([]);
  let searchQ = $state('');
  let channel = $state('uets');
  let track = $state('asliye_hukuk');
  let arrivalDate = $state('');
  let busy = $state(false);
  let msg = $state('');
  let err = $state('');
  let skeleton = $state('');

  async function loadDocs() {
    err = '';
    try {
      docs = (await invoke('list_case_documents_cmd', { folderId: folder.id })) || [];
    } catch (e) { err = formatInvokeError(e); }
  }

  $effect(() => { const _id = folder.id; hits = []; skeleton = ''; loadDocs(); });

  async function ingestDoc() {
    const selected = await open({
      multiple: false,
      title: 'Dosyaya Evrak Ekle (.udf / .pdf / .docx / görsel)',
      filters: [{ name: 'Hukuki Evrak', extensions: ['udf', 'pdf', 'docx', 'txt', 'md', 'png', 'jpg', 'jpeg'] }],
    });
    if (!selected) return;
    busy = true; err = ''; msg = '';
    try {
      const res = await invoke('ingest_case_document_cmd', {
        folderId: folder.id,
        filePath: String(selected),
        deliveryChannel: channel,
        arrivalDate: arrivalDate || null,
        procedureTrack: track,
      });
      msg = `${res.document.file_name} eklendi (${res.document.doc_kind}) · ${res.directives_extracted} ara karar, ${res.parties_indexed} taraf çıkarıldı.`;
      await loadDocs();
      onchanged?.();
    } catch (e) { err = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function runSearch() {
    if (!searchQ.trim()) { hits = []; return; }
    err = '';
    try {
      hits = (await invoke('search_case_documents_cmd', { folderId: folder.id, query: searchQ.trim() })) || [];
    } catch (e) { err = formatInvokeError(e); }
  }

  async function makeSkeleton(docId) {
    err = '';
    try {
      const res = await invoke('skeletonize_document_cmd', { docId, fromFirmArchive: false });
      skeleton = res.skeleton_text;
      msg = `KVKK maskeli iskelet üretildi (${res.masked_count} öğe maskelendi).`;
    } catch (e) { err = formatInvokeError(e); }
  }

  async function removeDoc(docId) {
    try {
      await invoke('delete_case_document_cmd', { docId });
      await loadDocs();
    } catch (e) { err = formatInvokeError(e); }
  }

  function sensLabel(s) {
    if (s === 'ozel_nitelikli') return 'Özel Nitelikli (m.6)';
    if (s === 'muvekkil_sirri') return 'Müvekkil Sırrı';
    return 'Genel';
  }
</script>

<div class="docs-tab">
  <div class="box">
    <div class="row">
      <select bind:value={channel}>
        <option value="uets">UETS (+5 gün)</option>
        <option value="fiziki">Fiziki Tebliğ</option>
        <option value="tefhim">Tefhim</option>
      </select>
      <select bind:value={track}>
        <option value="asliye_hukuk">Asliye Hukuk</option>
        <option value="is_mahkemesi">İş (Tatilde İşler)</option>
        <option value="icra">İcra (Tatilde İşler)</option>
        <option value="ceza">Ceza (CMK 331)</option>
        <option value="idare">İdare</option>
      </select>
      <input type="date" bind:value={arrivalDate} title="Tebliğ / Ulaşma tarihi" />
      <button type="button" class="pri-btn" onclick={ingestDoc} disabled={busy}>
        {busy ? 'Ekleniyor...' : '+ Evrak Ekle'}
      </button>
    </div>
    {#if msg}<div class="ok">{msg}</div>{/if}
    {#if err}<div class="err">{err}</div>{/if}
  </div>

  <div class="row">
    <input type="text" class="grow" bind:value={searchQ} placeholder="Yalnız bu dosya içinde ara..." onkeydown={(e) => e.key === 'Enter' && runSearch()} />
    <button type="button" class="sec-btn" onclick={runSearch}>Dosya İçi Ara</button>
  </div>

  {#if hits.length > 0}
    <div class="box">
      <strong>Arama Eşleşmeleri ({hits.length})</strong>
      {#each hits as h}
        <div class="row-item">
          <div>
            <strong>{h.file_name}</strong> <span class="pill">{sensLabel(h.sensitivity)}</span>
            <p class="snip">{h.snippet.replaceAll('[[', '').replaceAll(']]', '')}</p>
          </div>
        </div>
      {/each}
    </div>
  {/if}

  <div class="box">
    {#if docs.length === 0}
      <p class="muted">Bu dosyada henüz evrak yok. .udf / .pdf / .docx / görsel ekleyerek şifreli kasaya alın.</p>
    {:else}
      {#each docs as d}
        <div class="row-item">
          <div>
            <strong>{d.file_name}</strong>
            <span class="pill">{d.doc_kind}</span>
            <span class="pill {d.sensitivity}">{sensLabel(d.sensitivity)}</span>
            {#if d.has_signature}<span class="pill">e-İmzalı</span>{/if}
            {#if d.blob_path}<span class="pill">Şifreli Blob</span>{/if}
          </div>
          <div class="btns">
            <button type="button" class="sec-btn" onclick={() => makeSkeleton(d.id)}>İskelet</button>
            <button type="button" class="del-btn" onclick={() => removeDoc(d.id)}>Sil</button>
          </div>
        </div>
      {/each}
    {/if}
  </div>

  {#if skeleton}
    <textarea rows="8" readonly value={skeleton}></textarea>
  {/if}
</div>

<style>
  .docs-tab { display: flex; flex-direction: column; gap: 10px; }
  .box { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px; display: flex; flex-direction: column; gap: 8px; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .grow { flex: 1; min-width: 180px; }
  input, select, textarea { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 7px 10px; font-size: 12px; }
  .pri-btn { background: var(--accent); color: #fff; padding: 7px 12px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .sec-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 6px 10px; border-radius: var(--radius); font-size: 12px; }
  .del-btn { background: rgba(239, 68, 68, 0.15); color: var(--danger); padding: 6px 10px; border-radius: var(--radius); font-size: 12px; }
  .row-item { display: flex; justify-content: space-between; align-items: center; gap: 8px; border-top: 1px solid var(--border); padding-top: 8px; font-size: 12px; }
  .btns { display: flex; gap: 6px; }
  .pill { font-size: 10px; padding: 1px 6px; border-radius: 4px; background: var(--bg-tertiary); color: var(--text-secondary); margin-left: 4px; }
  .pill.ozel_nitelikli { background: rgba(239, 68, 68, 0.18); color: #f87171; }
  .pill.muvekkil_sirri { background: rgba(234, 179, 8, 0.18); color: #facc15; }
  .snip { margin: 4px 0 0; color: var(--text-secondary); font-size: 11px; }
  .ok { background: rgba(34, 197, 94, 0.12); color: #4ade80; padding: 6px 10px; border-radius: var(--radius); font-size: 12px; }
  .err { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 6px 10px; border-radius: var(--radius); font-size: 12px; }
  .muted { font-size: 12px; color: var(--text-muted); margin: 0; }
</style>
