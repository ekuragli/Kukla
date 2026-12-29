<script>
  let { sessions, activeSessionId, onopen, ondelete } = $props();
</script>

{#if sessions.length > 0}
  <div class="chat-sessions">
    {#each sessions.slice(0, 8) as session (session.id)}
      <div class="chat-session-item" class:active={session.id === activeSessionId}>
        <button class="chat-session-open" onclick={() => onopen(session)}>
          <span class="chat-session-title">{session.title}</span>
          <span class="chat-session-count">{session.message_count}</span>
        </button>
        <button
          class="chat-session-delete"
          onclick={() => ondelete(session)}
          title="Sohbeti sil"
          aria-label="Sohbeti sil"
        >
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
          </svg>
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .chat-sessions {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 168px;
    overflow-y: auto;
    padding: 8px;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .chat-session-item {
    display: flex;
    align-items: center;
    border-radius: var(--radius);
  }

  .chat-session-item.active {
    background: var(--accent-muted);
  }

  .chat-session-open {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12.5px;
    padding: 7px 9px;
    cursor: pointer;
    text-align: left;
    border-radius: var(--radius);
  }

  .chat-session-item.active .chat-session-open {
    color: var(--text-primary);
  }

  .chat-session-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chat-session-count {
    font-size: 11px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .chat-session-delete {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border: none;
    border-radius: var(--radius);
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    margin-right: 4px;
    flex-shrink: 0;
  }

  .chat-session-delete:hover {
    background: rgba(239, 68, 68, 0.15);
    color: var(--danger);
  }
</style>
