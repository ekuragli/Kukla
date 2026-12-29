<script>
  import { invoke } from '@tauri-apps/api/core';

  let { text = '' } = $props();
  let hits = $state([]);
  let active = $state(null);

  $effect(() => {
    const sample = (text || '').trim();
    if (sample.length < 10) {
      hits = [];
      active = null;
      return;
    }
    invoke('extract_statutes_cmd', { text: sample })
      .then((rows) => { hits = Array.isArray(rows) ? rows : []; })
      .catch(() => { hits = []; });
  });
</script>

{#if hits.length > 0}
  <div class="statutes-bar">
    <span class="label">Atıf Yapılan Maddeler:</span>
    {#each hits as h}
      <button
        type="button"
        class="statute-chip"
        class:selected={active?.code === h.code && active?.article === h.article}
        onclick={() => {
          active = active?.code === h.code && active?.article === h.article ? null : h;
        }}
      >
        {h.code} m. {h.article}
      </button>
    {/each}
  </div>
  {#if active}
    <div class="statute-preview">
      <strong>{active.code} m. {active.article} — {active.title}</strong>
      <p>{active.summary}</p>
      <a href={active.url} target="_blank" rel="noreferrer">Mevzuat Bilgi Sistemi (mevzuat.gov.tr)</a>
    </div>
  {/if}
{/if}

<style>
  .statutes-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin-bottom: 12px; }
  .label { font-size: 11px; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.4px; }
  .statute-chip {
    background: var(--accent-muted);
    color: var(--accent);
    padding: 3px 8px;
    border-radius: 4px;
    font-size: 11px;
    font-weight: 600;
  }
  .statute-chip.selected { background: var(--accent); color: #fff; }
  .statute-preview {
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 10px 12px;
    margin-bottom: 14px;
    font-size: 12px;
  }
  .statute-preview p { margin: 4px 0 6px; color: var(--text-secondary); line-height: 1.5; }
  .statute-preview a { color: var(--accent); font-weight: 600; text-decoration: none; }
</style>
