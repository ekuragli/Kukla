<script>
  let { queryPlan = null, onchipschange = null, isLoading = false } = $props();

  let newChip = $state('');

  function intentLabel(intent) {
    if (intent === 'citation') return 'Künye';
    if (intent === 'statute') return 'Kanun Maddesi';
    return 'Olay Anlatımı';
  }

  function removeChip(chip) {
    if (!queryPlan || !onchipschange || isLoading) return;
    const next = (queryPlan.chips || []).filter((c) => c !== chip);
    if (next.length > 0) onchipschange(next);
  }

  function addChip(e) {
    e.preventDefault();
    const val = newChip.trim();
    if (!val || !queryPlan || !onchipschange || isLoading) return;
    const current = queryPlan.chips || [];
    if (!current.includes(val)) {
      onchipschange([...current, val]);
    }
    newChip = '';
  }
</script>

{#if queryPlan}
  <div class="chips-bar">
    <div class="chips-top">
      <span class="intent-badge {queryPlan.intent}">{intentLabel(queryPlan.intent)}</span>
      <div class="chips-list">
        {#each queryPlan.chips || [] as chip}
          <span class="chip">
            {chip}
            {#if (queryPlan.chips || []).length > 1 && onchipschange}
              <button
                type="button"
                class="chip-x"
                disabled={isLoading}
                onclick={() => removeChip(chip)}
                aria-label={`${chip} çıkar`}
              >×</button>
            {/if}
          </span>
        {/each}
        {#if onchipschange}
          <form class="add-chip-form" onsubmit={addChip}>
            <input
              type="text"
              class="chip-input"
              placeholder="+ terim"
              bind:value={newChip}
              disabled={isLoading}
            />
          </form>
        {/if}
      </div>
    </div>
    <div class="outbound-row">
      {#if queryPlan.pii_stripped}
        <span class="pii-badge" title={(queryPlan.pii_warnings || []).join(' · ')}>
          KVKK Korumalı
        </span>
      {/if}
      {#if queryPlan.bedesten_variants?.length}
        <span class="outbound-preview">
          Bedesten sorgusu: <strong>{queryPlan.bedesten_variants[0]}</strong>
          {#if queryPlan.bedesten_variants.length > 1}
            <span class="variant-count">+{queryPlan.bedesten_variants.length - 1} varyant</span>
          {/if}
        </span>
      {/if}
    </div>
  </div>
{/if}

<style>
  .chips-bar {
    padding: 8px 24px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-secondary);
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12px;
  }
  .chips-top {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .intent-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 4px;
    background: rgba(99, 102, 241, 0.15);
    color: #818cf8;
    white-space: nowrap;
  }
  .intent-badge.citation { background: rgba(16, 185, 129, 0.15); color: #34d399; }
  .intent-badge.statute { background: rgba(245, 158, 11, 0.15); color: #fbbf24; }
  .chips-list {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    flex: 1;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: var(--bg-tertiary);
    border: 1px solid var(--border);
    color: var(--text-primary);
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
  }
  .chip-x {
    background: transparent;
    color: var(--text-muted);
    font-size: 13px;
    line-height: 1;
    padding: 0 2px;
  }
  .chip-x:hover:not(:disabled) { color: var(--danger); }
  .add-chip-form { display: inline-flex; }
  .chip-input {
    width: 84px;
    padding: 2px 8px;
    font-size: 11px;
    border-radius: 999px;
    background: transparent;
    border: 1px dashed var(--border);
    color: var(--text-secondary);
  }
  .chip-input:focus {
    outline: none;
    border-color: var(--accent);
    color: var(--text-primary);
  }
  .outbound-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    color: var(--text-muted);
    font-size: 11px;
  }
  .pii-badge {
    background: rgba(34, 197, 94, 0.15);
    color: #4ade80;
    padding: 1px 7px;
    border-radius: 4px;
    font-weight: 600;
  }
  .outbound-preview strong { color: var(--text-secondary); font-weight: 600; }
  .variant-count {
    margin-left: 4px;
    color: var(--accent);
    font-weight: 600;
  }
</style>
