<script>
  let { loading, loadError, decisions, onretry, ondelete } = $props();
</script>

{#if loading}
  <p class="muted">Yükleniyor...</p>
{:else if loadError}
  <div class="error-box" role="alert">{loadError}</div>
  <button class="retry-link" onclick={onretry}>Tekrar Dene</button>
{:else if decisions.length === 0}
  <div class="empty-state">
    <svg width="40" height="40" viewBox="0 0 24 24" fill="none" stroke="var(--text-muted)" stroke-width="1.5">
      <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/>
    </svg>
    <p>Henüz karar eklenmemiş. PDF yüklemek için yukarıdaki butonu kullanın.</p>
  </div>
{:else}
  <div class="decision-list">
    {#each decisions as decision}
      <div class="decision-card">
        <div class="card-info">
          <p class="card-preview">{decision.text_preview}</p>
          <p class="card-id">Karar No: {decision.decision_id ?? decision.id}</p>
        </div>
        <button class="delete-btn" onclick={() => ondelete(decision.id)} aria-label="Kararı sil">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
          </svg>
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .error-box {
    background: rgba(239, 68, 68, 0.1);
    color: var(--danger);
    padding: 10px 14px;
    border-radius: var(--radius);
    font-size: 13px;
    margin-bottom: 16px;
  }

  .retry-link {
    color: var(--accent);
    font-size: 13px;
    margin-bottom: 16px;
  }

  .retry-link:hover {
    text-decoration: underline;
  }

  .muted {
    color: var(--text-muted);
    font-size: 14px;
    padding: 20px 0;
  }

  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    padding: 48px 24px;
    color: var(--text-muted);
    font-size: 14px;
    text-align: center;
  }

  .decision-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .decision-card {
    display: flex;
    align-items: center;
    gap: 12px;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 12px 16px;
  }

  .card-info {
    flex: 1;
    min-width: 0;
  }

  .card-preview {
    font-size: 13px;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card-id {
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .delete-btn {
    color: var(--text-muted);
    padding: 6px;
    border-radius: var(--radius);
    transition: all 0.15s;
    flex-shrink: 0;
  }

  .delete-btn:hover {
    background: rgba(239, 68, 68, 0.1);
    color: var(--danger);
  }
</style>
