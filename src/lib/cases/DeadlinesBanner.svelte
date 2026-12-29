<script>
  import { invoke } from '@tauri-apps/api/core';

  let { onopen } = $props();
  let deadlines = $state([]);
  let dismissed = $state(false);

  $effect(() => {
    invoke('list_upcoming_deadlines', { withinDays: 7 })
      .then((rows) => { deadlines = Array.isArray(rows) ? rows : []; })
      .catch(() => { deadlines = []; });
  });

  function kindLabel(kind) {
    if (kind === 'durusma') return 'Duruşma';
    if (kind === 'kesin_sure') return 'Kesin Süre';
    if (kind === 'istinaf') return 'İstinaf';
    if (kind === 'temyiz') return 'Temyiz';
    return 'Süre';
  }
</script>

{#if !dismissed && deadlines.length > 0}
  <div class="deadlines-banner" role="status">
    <div class="banner-text">
      <strong>Yaklaşan Süreler ({deadlines.length}):</strong>
      {#each deadlines.slice(0, 3) as item, idx}
        <span class="dl-chip">
          {kindLabel(item.kind)} · {item.title} ({item.due_date})
        </span>
        {#if idx < Math.min(deadlines.length, 3) - 1}<span class="sep">|</span>{/if}
      {/each}
    </div>
    <div class="banner-actions">
      <button type="button" class="open-btn" onclick={onopen}>Dosyalarım</button>
      <button type="button" class="close-btn" onclick={() => { dismissed = true; }} aria-label="Bildirimi kapat">×</button>
    </div>
  </div>
{/if}

<style>
  .deadlines-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 18px;
    background: rgba(234, 179, 8, 0.12);
    border-bottom: 1px solid rgba(234, 179, 8, 0.3);
    font-size: 12px;
    color: var(--text-primary);
  }
  .banner-text {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .dl-chip { color: var(--text-secondary); }
  .sep { color: var(--text-muted); }
  .banner-actions { display: flex; align-items: center; gap: 6px; }
  .open-btn {
    background: rgba(234, 179, 8, 0.22);
    color: var(--text-primary);
    padding: 3px 10px;
    border-radius: var(--radius);
    font-size: 11px;
    font-weight: 600;
  }
  .close-btn {
    background: transparent;
    color: var(--text-muted);
    font-size: 16px;
    padding: 0 4px;
  }
</style>
