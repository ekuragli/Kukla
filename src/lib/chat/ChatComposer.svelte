<script>
  let {
    input = $bindable(''),
    maskExternalPii = $bindable(true),
    allowExternal = false,
    sending,
    attachedContext,
    onclearcontext,
    onsend,
    oncancel,
  } = $props();

  function onKeydown(event) {
    if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault();
      onsend();
    }
  }
</script>

{#if attachedContext}
  <div class="chat-context-chip">
    <span title={attachedContext.label}>Bağlam: {attachedContext.label}</span>
    <button onclick={onclearcontext} aria-label="Bağlamı kaldır">
      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>
      </svg>
    </button>
  </div>
{/if}

{#if allowExternal}
  <label class="kvkk-mask-row">
    <input type="checkbox" bind:checked={maskExternalPii} />
    <span>Göndermeden önce KVKK maskele (TCKN/IBAN/tel/e-posta/plaka)</span>
  </label>
{/if}

<div class="chat-input-area">
  <textarea
    class="chat-input"
    bind:value={input}
    onkeydown={onKeydown}
    placeholder="Sorunuzu yazın... (Enter ile gönder)"
    rows="2"
    disabled={sending}
  ></textarea>
  {#if sending}
    <button class="chat-cancel-btn" onclick={oncancel} title="Üretimi durdur">
      Durdur
    </button>
  {:else}
    <button class="chat-send-btn" onclick={() => onsend()} disabled={!input.trim()} title="Gönder">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <line x1="22" y1="2" x2="11" y2="13"/><polygon points="22 2 15 22 11 13 2 9 22 2"/>
      </svg>
    </button>
  {/if}
</div>

<style>
  .chat-context-chip {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin: 0 12px 8px;
    padding: 7px 10px;
    background: var(--accent-muted);
    border: 1px solid rgba(99, 102, 241, 0.35);
    border-radius: var(--radius);
    font-size: 11.5px;
    color: var(--text-primary);
    flex-shrink: 0;
  }

  .chat-context-chip span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chat-context-chip button {
    display: inline-flex;
    align-items: center;
    border: none;
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    padding: 2px;
    border-radius: 4px;
    flex-shrink: 0;
  }

  .chat-context-chip button:hover {
    color: var(--danger);
  }

  .chat-input-area {
    display: flex;
    align-items: flex-end;
    gap: 8px;
    padding: 10px 12px 12px;
    border-top: 1px solid var(--border);
    flex-shrink: 0;
  }

  .chat-input {
    flex: 1;
    resize: none;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-primary);
    color: var(--text-primary);
    font-family: var(--font);
    font-size: 13px;
    line-height: 1.5;
    padding: 9px 10px;
  }

  .chat-input:focus {
    outline: none;
    border-color: var(--accent);
  }

  .chat-input:disabled {
    opacity: 0.6;
  }

  .chat-send-btn,
  .chat-cancel-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: var(--radius);
    cursor: pointer;
    flex-shrink: 0;
    font-size: 12px;
    font-weight: 600;
  }

  .chat-send-btn {
    width: 36px;
    height: 36px;
    background: var(--accent);
    color: #fff;
  }

  .chat-send-btn:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .chat-send-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .chat-cancel-btn {
    height: 36px;
    padding: 0 12px;
    background: rgba(239, 68, 68, 0.15);
    color: var(--danger);
    border: 1px solid rgba(239, 68, 68, 0.3);
  }

  .chat-cancel-btn:hover {
    background: rgba(239, 68, 68, 0.25);
  }

  .kvkk-mask-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 12px 6px;
    font-size: 11px;
    color: var(--text-secondary);
    cursor: pointer;
    flex-shrink: 0;
  }
</style>
