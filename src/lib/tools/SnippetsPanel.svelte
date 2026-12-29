<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let snippets = $state([]);
  let query = $state('');
  let categoryFilter = $state('');
  let editId = $state(null);
  let title = $state('');
  let category = $state('Genel');
  let tags = $state('');
  let content = $state('');
  let showEditor = $state(false);
  let msg = $state('');
  let error = $state('');

  async function loadSnippets() {
    error = '';
    try {
      snippets = (await invoke('list_legal_snippets_cmd')) || [];
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  $effect(() => {
    loadSnippets();
  });

  function startNew() {
    editId = null; title = ''; category = 'Genel'; tags = ''; content = '';
    showEditor = true;
  }

  function startEdit(s) {
    editId = s.id; title = s.title; category = s.category; tags = s.tags; content = s.content;
    showEditor = true;
  }

  async function saveSnippet() {
    error = ''; msg = '';
    try {
      await invoke('save_legal_snippet_cmd', {
        input: { id: editId, title, category, tags, content },
      });
      showEditor = false;
      msg = 'Şablon kaydedildi.';
      await loadSnippets();
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  async function deleteSnippet(id) {
    try {
      await invoke('delete_legal_snippet_cmd', { id });
      await loadSnippets();
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  async function copySnippet(text) {
    try {
      await navigator.clipboard.writeText(text);
      msg = 'Şablon panoya kopyalandı.';
      setTimeout(() => { msg = ''; }, 1800);
    } catch (_) {}
  }

  async function exportSnippet(s, format) {
    msg = ''; error = '';
    try {
      const path = await invoke('export_legal_snippet_cmd', {
        title: s.title, content: s.content, format,
      });
      msg = `Şablon kaydedildi: ${path}`;
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  const categories = $derived([...new Set(snippets.map((s) => s.category))]);
  const visible = $derived(
    snippets.filter((s) => {
      if (categoryFilter && s.category !== categoryFilter) return false;
      const q = query.trim().toLocaleLowerCase('tr-TR');
      if (!q) return true;
      return `${s.title} ${s.tags} ${s.content}`.toLocaleLowerCase('tr-TR').includes(q);
    }),
  );
</script>

<div class="snippets-panel">
  <div class="header">
    <div>
      <h1>Şablonlarım</h1>
      <p class="subtitle">Sık kullanılan savunma blokları, ihtarname kapanışları ve itiraz metinleri</p>
    </div>
    <button type="button" class="primary-btn" onclick={startNew}>+ Yeni Şablon</button>
  </div>

  {#if error}<div class="err-box">{error}</div>{/if}
  {#if msg}<div class="ok-box">{msg}</div>{/if}

  {#if showEditor}
    <div class="editor">
      <div class="grid">
        <input type="text" bind:value={title} placeholder="Başlık *" />
        <input type="text" bind:value={category} placeholder="Kategori (ör. Savunma, İcra)" />
        <input type="text" bind:value={tags} placeholder="Etiketler (virgülle)" />
      </div>
      <textarea rows="5" bind:value={content} placeholder="Şablon metni..."></textarea>
      <div class="btns">
        <button type="button" class="primary-btn" onclick={saveSnippet}>Kaydet</button>
        <button type="button" class="sec-btn" onclick={() => { showEditor = false; }}>İptal</button>
      </div>
    </div>
  {/if}

  <div class="filters">
    <input type="search" bind:value={query} placeholder="Şablon ara..." />
    <select bind:value={categoryFilter}>
      <option value="">Tüm Kategoriler</option>
      {#each categories as cat}<option value={cat}>{cat}</option>{/each}
    </select>
  </div>

  <div class="list">
    {#each visible as s (s.id)}
      <div class="card">
        <div class="card-head">
          <div>
            <strong>{s.title}</strong>
            <span class="badge">{s.category}</span>
          </div>
          <div class="btns">
            <button type="button" class="sec-btn" onclick={() => copySnippet(s.content)}>Kopyala</button>
            <button type="button" class="sec-btn" onclick={() => exportSnippet(s, 'udf')}>UDF</button>
            <button type="button" class="sec-btn" onclick={() => exportSnippet(s, 'docx')}>DOCX</button>
            <button type="button" class="sec-btn" onclick={() => startEdit(s)}>Düzenle</button>
            <button type="button" class="del-btn" onclick={() => deleteSnippet(s.id)}>Sil</button>
          </div>
        </div>
        <p class="content">{s.content}</p>
        {#if s.tags}<span class="tags">{s.tags}</span>{/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .snippets-panel { padding: 24px 32px; max-width: 900px; display: flex; flex-direction: column; gap: 14px; }
  .header, .card-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 10px; flex-wrap: wrap; }
  h1 { font-size: 22px; margin: 0 0 4px; }
  .subtitle { font-size: 13px; color: var(--text-secondary); margin: 0; }
  .filters, .btns { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 8px; }
  .editor, .card { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px; display: flex; flex-direction: column; gap: 8px; }
  .list { display: flex; flex-direction: column; gap: 10px; }
  input, select, textarea { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 7px 10px; font-size: 13px; }
  textarea { width: 100%; resize: vertical; }
  .primary-btn { background: var(--accent); color: #fff; padding: 7px 14px; border-radius: var(--radius); font-size: 13px; font-weight: 600; }
  .sec-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 4px 10px; border-radius: var(--radius); font-size: 11.5px; font-weight: 600; }
  .del-btn { background: transparent; color: var(--danger); font-size: 11.5px; }
  .badge { margin-left: 8px; font-size: 10.5px; padding: 2px 7px; border-radius: 4px; background: var(--accent-muted); color: var(--accent); }
  .content { font-size: 13px; color: var(--text-secondary); margin: 0; white-space: pre-wrap; line-height: 1.5; }
  .tags { font-size: 11px; color: var(--text-muted); }
  .err-box { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 8px 10px; border-radius: var(--radius); font-size: 12px; }
  .ok-box { background: rgba(34, 197, 94, 0.12); color: #4ade80; padding: 8px 10px; border-radius: var(--radius); font-size: 12px; }
</style>
