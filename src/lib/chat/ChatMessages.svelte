<script>
  let {
    messages,
    error,
    notice,
    loadingHistory,
    sending,
    aiRetryNote,
    aiPreview,
    aiElapsed,
    suggestions,
    onselectsuggestion,
  } = $props();

  function formatElapsed(seconds) {
    const m = Math.floor(seconds / 60);
    const s = seconds % 60;
    return `${m}:${String(s).padStart(2, '0')}`;
  }

  function parseSources(json) {
    if (!json) return [];
    try {
      const parsed = JSON.parse(json);
      return Array.isArray(parsed) ? parsed : [];
    } catch (_) {
      return [];
    }
  }
</script>

<div class="chat-messages">
  {#if error}
    <div class="chat-error" role="alert">{error}</div>
  {/if}

  {#if notice}
    <div class="chat-notice" role="status">{notice}</div>
  {/if}

  {#if loadingHistory}
    <p class="chat-empty">Yükleniyor...</p>
  {:else if messages.length === 0}
    <div class="chat-empty">
      <p class="chat-empty-title">Nasıl yardımcı olabilirim?</p>
      <p class="chat-empty-hint">
        Yerel arşivinizdeki kararlar ve genel hukuki bilgilerle yanıt veririm.
      </p>
      <div class="chat-suggestions">
        {#each suggestions as suggestion}
          <button class="chat-suggestion" onclick={() => onselectsuggestion(suggestion)}>
            {suggestion}
          </button>
        {/each}
      </div>
    </div>
  {:else}
    {#each messages as message (message.id)}
      <div class="chat-message" class:user={message.role === 'user'}>
        <div class="chat-bubble">
          <p class="chat-text">{message.content}</p>
          {#if parseSources(message.sources_json).length > 0}
            <div class="chat-sources">
              {#each parseSources(message.sources_json) as source, index (index)}
                <span
                  class="chat-source-chip"
                  class:web={source.kind === 'web'}
                  title={source.url || source.label}
                >
                  [{index + 1}] {source.label}
                </span>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    {/each}

    {#if sending}
      <div class="chat-message assistant">
        <div class="chat-bubble streaming">
          {#if aiRetryNote}
            <p class="chat-text thinking">{aiRetryNote}</p>
          {/if}
          {#if aiPreview}
            <p class="chat-text">{aiPreview}</p>
          {:else if !aiRetryNote}
            <p class="chat-text thinking">Düşünüyor... {formatElapsed(aiElapsed)}</p>
          {/if}
        </div>
      </div>
    {/if}
  {/if}
</div>

<style>
  .chat-messages {
    flex: 1;
    overflow-y: auto;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .chat-notice {
    background: rgba(99, 102, 241, 0.08);
    border: 1px solid rgba(99, 102, 241, 0.25);
    color: var(--text-secondary);
    border-radius: var(--radius);
    padding: 8px 10px;
    font-size: 11.5px;
    line-height: 1.5;
  }

  .chat-empty {
    margin: auto;
    text-align: center;
    color: var(--text-muted);
    max-width: 280px;
  }

  .chat-empty-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-secondary);
    margin: 0 0 6px;
  }

  .chat-empty-hint {
    font-size: 12.5px;
    margin: 0 0 14px;
    line-height: 1.5;
  }

  .chat-suggestions {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .chat-suggestion {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-tertiary);
    color: var(--text-secondary);
    font-size: 12px;
    padding: 8px 10px;
    cursor: pointer;
    text-align: left;
    transition: all 0.15s;
  }

  .chat-suggestion:hover {
    border-color: var(--accent);
    color: var(--text-primary);
  }

  .chat-message {
    display: flex;
  }

  .chat-message.user {
    justify-content: flex-end;
  }

  .chat-bubble {
    max-width: 88%;
    border-radius: var(--radius-lg);
    padding: 9px 12px;
    background: var(--bg-tertiary);
    border: 1px solid var(--border);
  }

  .chat-message.user .chat-bubble {
    background: var(--accent-muted);
    border-color: rgba(99, 102, 241, 0.35);
  }

  .chat-bubble.streaming {
    border-style: dashed;
  }

  .chat-text {
    margin: 0;
    font-size: 13px;
    line-height: 1.55;
    color: var(--text-primary);
    white-space: pre-wrap;
    word-break: break-word;
  }

  .chat-text.thinking {
    color: var(--text-muted);
    font-style: italic;
  }

  .chat-sources {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
  }

  .chat-source-chip {
    font-size: 10.5px;
    color: var(--text-secondary);
    background: var(--bg-primary);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 3px 8px;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chat-source-chip.web {
    color: var(--warning);
    border-color: rgba(234, 179, 8, 0.4);
  }

  .chat-error {
    background: rgba(239, 68, 68, 0.1);
    border: 1px solid rgba(239, 68, 68, 0.3);
    color: var(--danger);
    border-radius: var(--radius);
    padding: 8px 10px;
    font-size: 12px;
  }
</style>
