<script>
  import { invoke } from '@tauri-apps/api/core';
  import DeadlineCalc from './DeadlineCalc.svelte';
  import LaborCalc from './LaborCalc.svelte';
  import FeesCalc from './FeesCalc.svelte';
  import InterestCalc from './InterestCalc.svelte';
  import EnforcementCalc from './EnforcementCalc.svelte';
  import MediationCalc from './MediationCalc.svelte';
  import RentCpiCalc from './RentCpiCalc.svelte';
  import RatesEditor from './RatesEditor.svelte';

  const SUB_TABS = [
    { id: 'deadline', label: 'Süre (Adli Tatil)' },
    { id: 'labor', label: 'Kıdem / İhbar' },
    { id: 'fees', label: 'Harç & AAÜT' },
    { id: 'interest', label: 'Kademeli Faiz' },
    { id: 'enforcement', label: 'İcra Kapak' },
    { id: 'mediation', label: 'Arabuluculuk' },
    { id: 'rent', label: 'Kira / TÜFE' },
    { id: 'rates', label: 'Tarife & Oranlar' },
  ];

  let activeTab = $state('deadline');
  let rates = $state(null);

  async function loadRates() {
    try {
      rates = await invoke('get_legal_rates');
    } catch (_) {
      rates = null;
    }
  }

  $effect(() => {
    loadRates();
  });
</script>

<div class="calc-panel">
  <div class="calc-header">
    <h1>Hukuki Hesaplayıcılar</h1>
    <p class="subtitle">
      Tamamen yerel ve çevrimdışı çalışır.
      {#if rates?.updated_at}
        <span class="rate-badge">Tarife: {rates.updated_at}</span>
      {/if}
    </p>
  </div>

  <div class="sub-tabs" role="tablist" aria-label="Hesaplayıcı türleri">
    {#each SUB_TABS as tab (tab.id)}
      <button
        type="button"
        role="tab"
        class="sub-tab"
        class:active={activeTab === tab.id}
        aria-selected={activeTab === tab.id}
        onclick={() => (activeTab = tab.id)}
      >
        {tab.label}
      </button>
    {/each}
  </div>

  <div class="sub-body">
    {#if activeTab === 'deadline'}
      <DeadlineCalc />
    {:else if activeTab === 'labor'}
      <LaborCalc />
    {:else if activeTab === 'fees'}
      <FeesCalc />
    {:else if activeTab === 'interest'}
      <InterestCalc />
    {:else if activeTab === 'enforcement'}
      <EnforcementCalc />
    {:else if activeTab === 'mediation'}
      <MediationCalc />
    {:else if activeTab === 'rent'}
      <RentCpiCalc {rates} />
    {:else}
      <RatesEditor {rates} onupdated={(r) => (rates = r)} />
    {/if}
  </div>
</div>

<style>
  .calc-panel {
    padding: 24px 32px;
    max-width: 780px;
  }

  .calc-header {
    margin-bottom: 16px;
  }

  h1 {
    font-size: 22px;
    font-weight: 700;
    margin-bottom: 6px;
  }

  .subtitle {
    color: var(--text-secondary);
    font-size: 13.5px;
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .rate-badge {
    font-size: 11px;
    font-weight: 600;
    color: var(--accent);
    background: var(--accent-muted);
    padding: 2px 8px;
    border-radius: 4px;
  }

  .sub-tabs {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-bottom: 18px;
  }

  .sub-tab {
    padding: 7px 12px;
    font-size: 12.5px;
    font-weight: 600;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--bg-secondary);
    color: var(--text-secondary);
    cursor: pointer;
  }

  .sub-tab:hover {
    border-color: var(--accent);
    color: var(--text-primary);
  }

  .sub-tab.active {
    background: var(--accent-muted);
    border-color: var(--accent);
    color: var(--accent);
  }
</style>
