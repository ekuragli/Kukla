<script>
  import ConvertPanel from '../ConvertPanel.svelte';
  import CalculatorPanel from './CalculatorPanel.svelte';
  import AnonymizerPanel from './AnonymizerPanel.svelte';
  import DiffReviewPanel from './DiffReviewPanel.svelte';
  import SnippetsPanel from './SnippetsPanel.svelte';

  const TABS = [
    { id: 'convert', label: 'Dosya Dönüştürücü' },
    { id: 'calculators', label: 'Hukuki Hesaplayıcılar' },
    { id: 'anonymizer', label: 'KVKK Maskeleme' },
    { id: 'review', label: 'Karşılaştır & İncele' },
    { id: 'snippets', label: 'Şablonlarım' },
  ];

  let activeTab = $state('convert');
</script>

<div class="tools-hub">
  <div class="hub-tabs" role="tablist" aria-label="Araç sekmeleri">
    {#each TABS as tab (tab.id)}
      <button
        type="button"
        role="tab"
        class="hub-tab"
        class:active={activeTab === tab.id}
        aria-selected={activeTab === tab.id}
        onclick={() => (activeTab = tab.id)}
      >
        {tab.label}
      </button>
    {/each}
  </div>

  <div class="hub-body">
    {#if activeTab === 'convert'}
      <ConvertPanel />
    {:else if activeTab === 'calculators'}
      <CalculatorPanel />
    {:else if activeTab === 'anonymizer'}
      <AnonymizerPanel />
    {:else if activeTab === 'review'}
      <DiffReviewPanel />
    {:else}
      <SnippetsPanel />
    {/if}
  </div>
</div>

<style>
  .tools-hub {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
  }

  .hub-tabs {
    display: flex;
    gap: 6px;
    padding: 14px 24px 0;
    border-bottom: 1px solid var(--border);
    background: var(--bg-secondary);
    flex-shrink: 0;
  }

  .hub-tab {
    padding: 10px 16px;
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text-secondary);
    background: transparent;
    border: none;
    border-bottom: 2px solid transparent;
    cursor: pointer;
    transition: color 0.15s, border-color 0.15s;
  }

  .hub-tab:hover {
    color: var(--text-primary);
  }

  .hub-tab.active {
    color: var(--accent);
    border-bottom-color: var(--accent);
  }

  .hub-body {
    flex: 1;
    overflow-y: auto;
  }
</style>
