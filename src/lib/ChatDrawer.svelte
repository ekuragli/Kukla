<script>
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { formatInvokeError } from './formatters.js';
  import ChatHeader from './chat/ChatHeader.svelte';
  import ChatSessionList from './chat/ChatSessionList.svelte';
  import ChatMessages from './chat/ChatMessages.svelte';
  import ChatComposer from './chat/ChatComposer.svelte';

  let { onclose, context = null } = $props();

  let sessions = $state([]);
  let activeSessionId = $state(null);
  let allowExternal = $state(false);
  let maskExternalPii = $state(true);
  let pendingExternal = $state(false);
  let consentPending = $state(false);
  let webStatus = $state(null);
  let aiStatus = $state(null);
  let notice = $state('');
  let messages = $state([]);
  let input = $state('');
  let sending = $state(false);
  let error = $state('');
  let loadingHistory = $state(false);

  let aiRequestId = $state('');
  let aiSessionId = $state('');
  let aiPreview = $state('');
  let aiElapsed = $state(0);
  let aiCancelled = false;
  let aiRetryNote = $state('');
  let aiTimer = null;

  let attachedContext = $state(null);

  const CONSENT_KEY = 'kukla_web_consent_v1';

  const SUGGESTIONS = [
    'Kira uyarlma davalarında içtihat ne diyor?',
    'İş kazası tazminatında kusur hesabı nasıl yapılır?',
    'Boşanmada kazanılmış mallara katılma koşulları neler?',
  ];

  function hasConsent() {
    try {
      return !!localStorage.getItem(CONSENT_KEY);
    } catch (_) {
      return false;
    }
  }

  $effect(() => {
    if (context) {
      attachedContext = { label: context.label || 'Seçili karar', text: context.text || '' };
    }
  });

  $effect(() => {
    loadSessions();
    invoke('get_web_search_status')
      .then((status) => { webStatus = status; })
      .catch(() => { webStatus = null; });
    invoke('get_ai_status')
      .then((status) => { aiStatus = status; })
      .catch(() => { aiStatus = null; });
  });

  async function loadSessions() {
    try {
      sessions = await invoke('chat_sessions');
    } catch (err) {
      error = formatInvokeError(err) || 'Sohbetler yüklenemedi.';
    }
  }

  async function openSession(session) {
    activeSessionId = session.id;
    allowExternal = !!session.allow_external;
    loadingHistory = true;
    try {
      messages = await invoke('chat_history', { sessionId: session.id });
    } catch (err) {
      error = formatInvokeError(err) || 'Sohbet geçmişi yüklenemedi.';
      messages = [];
    } finally {
      loadingHistory = false;
    }
  }

  function newSession() {
    activeSessionId = null;
    messages = [];
    allowExternal = false;
    attachedContext = null;
    error = '';
    notice = '';
  }

  function requestExternalToggle() {
    if (allowExternal) {
      applyExternal(false);
      return;
    }
    if (!hasConsent()) {
      consentPending = true;
      return;
    }
    applyExternal(true);
  }

  function confirmConsent() {
    consentPending = false;
    try {
      localStorage.setItem(CONSENT_KEY, '1');
    } catch (_) {}
    applyExternal(true);
  }

  async function applyExternal(value) {
    allowExternal = value;
    if (!activeSessionId) {
      pendingExternal = value;
      return;
    }
    try {
      await invoke('chat_set_external', { sessionId: activeSessionId, allowExternal: value });
    } catch (err) {
      error = formatInvokeError(err) || 'Paylaşım tercihi güncellenemedi.';
    }
  }

  async function deleteSession(session) {
    try {
      await invoke('chat_delete_session', { sessionId: session.id });
      if (activeSessionId === session.id) {
        activeSessionId = null;
        messages = [];
      }
      await loadSessions();
    } catch (err) {
      error = formatInvokeError(err) || 'Sohbet silinemedi.';
    }
  }

  function buildOutgoing(text) {
    if (!attachedContext) return text;
    const header = `[Bağlam: ${attachedContext.label}]\n\n${attachedContext.text}\n\nSoru: ${text}`;
    attachedContext = null;
    return header;
  }

  async function send(prefilled) {
    const raw = (prefilled ?? input).trim();
    if (!raw || sending) return;
    let text = buildOutgoing(raw);
    if (allowExternal && maskExternalPii) {
      try {
        const masked = await invoke('anonymize_text_cmd', { text, customTerms: [] });
        text = masked.masked_text;
      } catch (_) {}
    }
    error = '';
    notice = '';
    sending = true;
    beginAiRequest();
    const requestId = aiRequestId;

    let sessionId = activeSessionId;
    if (!sessionId) {
      try {
        sessionId = await invoke('chat_new_session', { allowExternal: pendingExternal });
        activeSessionId = sessionId;
        pendingExternal = false;
      } catch (err) {
        error = formatInvokeError(err) || 'Sohbet oturumu açılamadı.';
        sending = false;
        endAiRequest();
        return;
      }
    }

    messages = [
      ...messages,
      {
        id: -Date.now(),
        session_id: sessionId,
        role: 'user',
        content: text,
        sources_json: null,
        created_at: new Date().toISOString(),
      },
    ];
    input = '';
    scrollToBottom();

    try {
      const response = await invoke('chat_send', { sessionId, message: text, requestId });
      if (aiCancelled || requestId !== aiRequestId) return;
      notice = response.notice || '';
      messages = [
        ...messages,
        {
          id: response.message_id,
          session_id: sessionId,
          role: 'assistant',
          content: response.reply,
          sources_json: JSON.stringify(response.sources || []),
          created_at: new Date().toISOString(),
        },
      ];
      await loadSessions();
    } catch (err) {
      if (aiCancelled) return;
      error = formatInvokeError(err) || 'Yanıt alınamadı.';
    } finally {
      if (requestId === aiRequestId || !aiRequestId) endAiRequest();
      sending = false;
      scrollToBottom();
    }
  }

  function beginAiRequest() {
    aiRequestId =
      typeof crypto !== 'undefined' && crypto.randomUUID
        ? crypto.randomUUID()
        : `${Date.now()}-${Math.random().toString(16).slice(2)}`;
    aiSessionId = '';
    aiPreview = '';
    aiRetryNote = '';
    aiElapsed = 0;
    aiCancelled = false;
    if (aiTimer) clearInterval(aiTimer);
    const startedAt = Date.now();
    aiTimer = setInterval(() => {
      aiElapsed = Math.floor((Date.now() - startedAt) / 1000);
    }, 1000);
  }

  function endAiRequest() {
    if (aiTimer) {
      clearInterval(aiTimer);
      aiTimer = null;
    }
    aiRequestId = '';
    aiPreview = '';
    aiRetryNote = '';
  }

  async function cancelAiRequest() {
    aiCancelled = true;
    const sessionId = aiSessionId;
    endAiRequest();
    sending = false;
    if (sessionId) {
      try {
        await invoke('abort_ai_request', { sessionId });
      } catch (_) {}
    }
  }

  function aiBadge() {
    if (aiStatus === null) return { text: 'YZ kontrol ediliyor', cls: 'pending' };
    const cloud = aiStatus.chat_backend === 'cloud';
    if (aiStatus.opencode?.healthy || cloud) {
      return { text: cloud ? 'YZ: bulut sağlayıcı' : 'YZ: hazır', cls: 'on' };
    }
    return { text: 'YZ: sunucu bekleniyor', cls: 'pending' };
  }

  $effect(() => {
    const unlisteners = [];
    let disposed = false;
    const track = (promise) => {
      promise.then((unlisten) => {
        if (disposed) unlisten();
        else unlisteners.push(unlisten);
      }).catch(() => {});
    };
    track(
      listen('ai://session', (event) => {
        const payload = event.payload || {};
        if (payload.requestId && payload.requestId !== aiRequestId) return;
        if (payload.sessionId) aiSessionId = payload.sessionId;
      }),
    );
    track(
      listen('ai://progress', (event) => {
        const payload = event.payload || {};
        if (payload.requestId && payload.requestId !== aiRequestId) return;
        if (payload.sessionId) aiSessionId = payload.sessionId;
        if (payload.text) aiPreview = payload.text;
      }),
    );
    track(
      listen('ai://retry', (event) => {
        const payload = event.payload || {};
        if (payload.requestId && payload.requestId !== aiRequestId) return;
        aiRetryNote = 'Seçili model yanıt vermedi; yedek modelle tekrar deneniyor...';
      }),
    );
    return () => {
      disposed = true;
      unlisteners.forEach((unlisten) => unlisten());
    };
  });

  function scrollToBottom() {
    requestAnimationFrame(() => {
      const box = document.querySelector('.chat-messages');
      if (box) box.scrollTop = box.scrollHeight;
    });
  }
</script>

<aside class="chat-drawer" aria-label="Sohbet asistanı">
  <ChatHeader
    {allowExternal}
    badge={aiBadge()}
    {consentPending}
    {webStatus}
    onrequestexternal={requestExternalToggle}
    onconfirmconsent={confirmConsent}
    oncancelconsent={() => (consentPending = false)}
    onnewsession={newSession}
    {onclose}
  />

  <ChatSessionList
    {sessions}
    {activeSessionId}
    onopen={openSession}
    ondelete={deleteSession}
  />

  <ChatMessages
    {messages}
    {error}
    {notice}
    {loadingHistory}
    {sending}
    {aiRetryNote}
    {aiPreview}
    {aiElapsed}
    suggestions={SUGGESTIONS}
    onselectsuggestion={(suggestion) => send(suggestion)}
  />

  <ChatComposer
    bind:input
    bind:maskExternalPii
    {allowExternal}
    {sending}
    {attachedContext}
    onclearcontext={() => (attachedContext = null)}
    onsend={() => send()}
    oncancel={cancelAiRequest}
  />
</aside>

<style>
  .chat-drawer {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: 380px;
    max-width: 100%;
    background: var(--bg-secondary);
    border-left: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    z-index: 30;
    box-shadow: -8px 0 24px rgba(0, 0, 0, 0.25);
  }
</style>
