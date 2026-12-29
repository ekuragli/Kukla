<script>
  let {
    allowExternal,
    badge,
    consentPending,
    webStatus,
    onrequestexternal,
    onconfirmconsent,
    oncancelconsent,
    onnewsession,
    onclose,
  } = $props();
</script>

<div class="chat-header">
  <div class="chat-title">
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>
    </svg>
    Sohbet
    {#if allowExternal}
      <span class="chat-mode-badge web" title="Sorularınız Tavily ile internette de aranır">İnternet</span>
    {:else}
      <span class="chat-mode-badge" title="Bu modda veriler cihazınızdan çıkmaz">Yerel</span>
    {/if}
    <span class="chat-ai-badge {badge.cls}" title={badge.text}>{badge.text}</span>
  </div>
  <button
    class="chat-internet-toggle"
    class:active={allowExternal}
    onclick={onrequestexternal}
    title="İnternet modu: sorularınız Tavily ile internette aranır (ilk kullanımda onay istenir)"
    aria-pressed={allowExternal}
  >
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>
    </svg>
    İnternet
  </button>
  <button class="chat-new-btn" onclick={onnewsession} title="Yeni sohbet">
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>
    </svg>
  </button>
  <button class="chat-close-btn" onclick={onclose} title="Kapat" aria-label="Sohbeti kapat">
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>
    </svg>
  </button>
</div>

{#if consentPending}
  <div class="chat-consent">
    <p>
      <strong>İnternet modu</strong> açıldığında sorularınız Tavily'ye gönderilir ve yanıtlar
      internet sonuçlarına da dayanır. Yüklediğiniz belgeler gönderilmez; yalnızca soru metni
      ve arama sonuçları paylaşılır.
    </p>
    <div class="chat-consent-actions">
      <button class="chat-consent-yes" onclick={onconfirmconsent}>Anladım, etkinleştir</button>
      <button class="chat-consent-no" onclick={oncancelconsent}>Vazgeç</button>
    </div>
  </div>
{/if}

{#if allowExternal && webStatus && !webStatus.has_web_search_key}
  <div class="chat-warning">
    İnternet araması etkin ama Tavily anahtarı tanımlı değil — Ayarlar → YZ Altyapısı bölümünden
    ekleyin (ayda 1.000 arama ücretsiz).
  </div>
{/if}

<style>
  .chat-header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .chat-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
    flex: 1;
  }

  .chat-mode-badge {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.4px;
    text-transform: uppercase;
    color: var(--success);
    background: rgba(34, 197, 94, 0.12);
    border: 1px solid rgba(34, 197, 94, 0.3);
    border-radius: 999px;
    padding: 2px 8px;
  }

  .chat-mode-badge.web {
    color: var(--warning);
    background: rgba(234, 179, 8, 0.12);
    border-color: rgba(234, 179, 8, 0.35);
  }

  .chat-ai-badge {
    font-size: 10px;
    font-weight: 600;
    border-radius: 999px;
    padding: 2px 8px;
    border: 1px solid var(--border);
    color: var(--text-muted);
    white-space: nowrap;
  }

  .chat-ai-badge.on {
    color: var(--success);
    border-color: rgba(34, 197, 94, 0.3);
    background: rgba(34, 197, 94, 0.1);
  }

  .chat-ai-badge.pending {
    color: var(--text-muted);
  }

  .chat-internet-toggle {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: transparent;
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 10px;
    cursor: pointer;
    flex-shrink: 0;
    transition: all 0.15s;
  }

  .chat-internet-toggle:hover {
    color: var(--text-primary);
    border-color: var(--text-muted);
  }

  .chat-internet-toggle.active {
    color: var(--warning);
    border-color: rgba(234, 179, 8, 0.5);
    background: rgba(234, 179, 8, 0.1);
  }

  .chat-consent {
    margin: 10px 12px 0;
    padding: 10px 12px;
    border: 1px solid rgba(234, 179, 8, 0.35);
    background: rgba(234, 179, 8, 0.08);
    border-radius: var(--radius);
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .chat-consent p {
    margin: 0 0 8px;
  }

  .chat-consent strong {
    color: var(--text-primary);
  }

  .chat-consent-actions {
    display: flex;
    gap: 8px;
  }

  .chat-consent-actions button {
    flex: 1;
    border-radius: var(--radius);
    font-size: 12px;
    font-weight: 600;
    padding: 6px 10px;
    cursor: pointer;
  }

  .chat-consent-yes {
    border: none;
    background: var(--warning);
    color: #1e293b;
  }

  .chat-consent-no {
    border: 1px solid var(--border);
    background: transparent;
    color: var(--text-secondary);
  }

  .chat-warning {
    margin: 10px 12px 0;
    padding: 8px 10px;
    border: 1px solid rgba(234, 179, 8, 0.3);
    background: rgba(234, 179, 8, 0.07);
    color: var(--text-secondary);
    border-radius: var(--radius);
    font-size: 11.5px;
    line-height: 1.5;
    flex-shrink: 0;
  }

  .chat-new-btn,
  .chat-close-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border: none;
    border-radius: var(--radius);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    flex-shrink: 0;
  }

  .chat-new-btn:hover,
  .chat-close-btn:hover {
    background: var(--bg-tertiary);
    color: var(--text-primary);
  }
</style>
