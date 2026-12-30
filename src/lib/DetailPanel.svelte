<script>
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { formatInvokeError } from './formatters.js';
  import DetailHeader from './detail/DetailHeader.svelte';
  import DecisionTextSection from './detail/DecisionTextSection.svelte';
  import AiSummarySection from './detail/AiSummarySection.svelte';
  import PetitionSection from './detail/PetitionSection.svelte';
  import StatuteBadges from './detail/StatuteBadges.svelte';
  import DecisionIntelCard from './detail/DecisionIntelCard.svelte';
  import {
    decisionCitationHeader as buildCitation,
    exportDecisionReport,
    exportDecisionSection,
    getDecisionSourceLabel,
  } from './detail/detailHelpers.js';

  let { result, onback, searchQuery = '', onaskchat = null } = $props();

  let summary = $state('');
  let ratioDecidendi = $state('');
  let fullText = $state('');
  let sourceUrl = $state('');
  let sourceCitation = $state('');
  let hallucinationScore = $state(1.0);
  let loadingSummary = $state(false);
  let loadingDoc = $state(false);
  let summaryError = $state('');
  let docError = $state('');
  let exporting = $state(false);
  let exportMsg = $state('');
  let exportFormat = $state('txt');
  let copyMsg = $state('');
  let loadingPetition = $state(false);
  let aiRequestId = $state('');
  let aiSessionId = $state('');
  let aiPreview = $state('');
  let aiElapsed = $state(0);
  let aiCancelled = $state(false);
  let aiRetryNote = $state('');
  let aiTimer = null;

  const sectionFormats = $state({ karar: 'txt', ozet: 'txt', ratio: 'txt' });
  const sectionMsgs = $state({});
  const sectionBusy = $state({});

  const MIN_SUMMARY_CHARS = 500;
  const MIN_PETITION_CONTEXT_CHARS = 200;

  $effect(() => {
    const _id = result.decision.id;
    summary = '';
    ratioDecidendi = '';
    fullText = '';
    sourceUrl = '';
    sourceCitation = '';
    hallucinationScore = 1.0;
    summaryError = '';
    docError = '';
    exportMsg = '';
    copyMsg = '';
    aiRequestId = '';
    aiSessionId = '';
    aiPreview = '';
    aiElapsed = 0;
    aiCancelled = false;
    if (aiTimer) {
      clearInterval(aiTimer);
      aiTimer = null;
    }
  });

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
        aiRetryNote = 'Seçili model yanıt vermedi; yedek modelle tekrar deneniyor…';
      }),
    );
    return () => {
      disposed = true;
      unlisteners.forEach((unlisten) => unlisten());
    };
  });

  function beginAiRequest() {
    aiRequestId =
      typeof crypto !== 'undefined' && crypto.randomUUID
        ? crypto.randomUUID()
        : `${Date.now()}-${Math.random().toString(16).slice(2)}`;
    aiSessionId = '';
    aiPreview = '';
    aiElapsed = 0;
    aiCancelled = false;
    aiRetryNote = '';
    if (aiTimer) clearInterval(aiTimer);
    const startedAt = Date.now();
    aiTimer = setInterval(() => {
      aiElapsed = Math.floor((Date.now() - startedAt) / 1000);
    }, 1000);
    return aiRequestId;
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
    loadingSummary = false;
    loadingPetition = false;
    if (sessionId) {
      try {
        await invoke('abort_ai_request', { sessionId });
      } catch (_) {}
    }
  }

  function documentCommand() {
    if (result.sourceType === 'yargitay') return 'get_yargitay_document';
    if (result.sourceType === 'bedesten') return 'get_bedesten_document';
    return null;
  }

  function documentSourceArg() {
    if (result.sourceType !== 'bedesten') return {};
    const src = result.decision?.source;
    return src ? { source: src } : {};
  }

  $effect(() => {
    const command = documentCommand();
    if (!command) return;
    const docId = result.decision.id;
    if (!docId) return;

    let cancelled = false;
    loadingDoc = true;
    docError = '';

    invoke(command, {
      documentId: String(docId),
      ...documentSourceArg(),
      esasNo: result.decision.esas_no || null,
      kararNo: result.decision.karar_no || null,
      daire: result.decision.daire || null,
      kararTarihi: result.decision.karar_tarihi || null,
    })
      .then((doc) => {
        if (cancelled) return;
        fullText = doc.summary;
        sourceUrl = doc.source_citation;
      })
      .catch((err) => {
        if (cancelled) return;
        docError = formatInvokeError(err) || 'Döküman alınamadı.';
      })
      .finally(() => {
        if (!cancelled) loadingDoc = false;
      });

    return () => {
      cancelled = true;
    };
  });

  function summaryContext() {
    return fullText || result.snippet || (result.decision.summary || '');
  }

  function canSummarize() {
    return summaryContext().trim().length >= MIN_SUMMARY_CHARS;
  }

  function canDraftPetition() {
    return summaryContext().trim().length >= MIN_PETITION_CONTEXT_CHARS;
  }

  function decisionCitationHeader() {
    return buildCitation(result.decision);
  }

  async function copyToClipboard(text, withCitation = false, section = 'Özet') {
    const payload = withCitation
      ? `${text}\n\n[${decisionCitationHeader()}]\n— Kukla İçtihat Raporu (${section})`
      : text;
    try {
      await navigator.clipboard.writeText(payload);
      copyMsg = 'Kopyalandı!';
      setTimeout(() => { copyMsg = ''; }, 2000);
    } catch (_) {
      copyMsg = 'Kopyalanamadı';
      setTimeout(() => { copyMsg = ''; }, 2000);
    }
  }

  async function loadSummary() {
    loadingSummary = true;
    summaryError = '';
    const requestId = beginAiRequest();
    try {
      const llmResponse = await invoke('summarize_decision', {
        decisionId: result.decision.id,
        context: summaryContext(),
        query: searchQuery || null,
        requestId,
      });
      if (aiCancelled || requestId !== aiRequestId) return;
      summary = llmResponse.summary;
      ratioDecidendi = llmResponse.ratio_decidendi;
      sourceCitation = llmResponse.source_citation;
      hallucinationScore = llmResponse.hallucination_score;
    } catch (err) {
      if (aiCancelled) return;
      summaryError = formatInvokeError(err) || 'Özet alınamadı.';
    } finally {
      if (requestId === aiRequestId || !aiRequestId) endAiRequest();
      loadingSummary = false;
    }
  }

  async function openInBrowser() {
    if (!fullText) return;
    try {
      await invoke('open_decision_in_browser', {
        title: decisionCitationHeader(),
        body: fullText,
        sourceType: result.sourceType,
        externalUrl: sourceUrl || null,
      });
    } catch (err) {
      docError = formatInvokeError(err) || 'Tarayıcıda açılamadı.';
    }
  }

  async function loadFullText() {
    const command = documentCommand();
    if (!command) return;
    loadingDoc = true;
    docError = '';
    try {
      const doc = await invoke(command, { documentId: String(result.decision.id), ...documentSourceArg() });
      fullText = doc.summary;
      sourceUrl = doc.source_citation;
    } catch (err) {
      docError = formatInvokeError(err) || 'Döküman alınamadı.';
    } finally {
      loadingDoc = false;
    }
  }

  async function handleExport() {
    if (exporting) return;
    exporting = true;
    exportMsg = '';
    try {
      exportMsg = await exportDecisionReport({
        result,
        format: exportFormat,
        fullText,
        summary,
        ratioDecidendi,
        sourceCitation,
      });
    } catch (err) {
      exportMsg = formatInvokeError(err) || 'Dışa aktarılamadı.';
    } finally {
      exporting = false;
    }
  }

  async function exportSection(kind, title, body) {
    if (!body || !body.trim() || sectionBusy[kind]) return;
    sectionMsgs[kind] = '';
    sectionBusy[kind] = true;
    try {
      sectionMsgs[kind] = await exportDecisionSection({
        kind,
        title,
        body,
        format: sectionFormats[kind] || 'txt',
      });
    } catch (err) {
      sectionMsgs[kind] = formatInvokeError(err) || 'Dışa aktarılamadı.';
    } finally {
      sectionBusy[kind] = false;
    }
  }

  function isOnlineResult() {
    return result.sourceType === 'yargitay' || result.sourceType === 'bedesten';
  }

  function getSourceLabel() {
    return getDecisionSourceLabel(result);
  }

  function askChat() {
    if (!onaskchat || !fullText) return;
    onaskchat({ label: decisionCitationHeader(), text: fullText });
  }
</script>

<div class="detail-panel">
  <DetailHeader
    {result}
    {fullText}
    sourceLabel={getSourceLabel()}
    isOnline={isOnlineResult()}
    similarityPercent={result.similarity_percent}
    bind:exportFormat
    {exporting}
    hasFullText={Boolean(fullText)}
    hasAskChat={Boolean(onaskchat)}
    {onback}
    onexport={handleExport}
    onaskchat={askChat}
  />

  <div class="detail-body">
    {#if exportMsg}
      <div class="export-msg">{exportMsg}</div>
    {/if}

    <StatuteBadges text={fullText} />
    <DecisionIntelCard {result} {fullText} />
    <DecisionTextSection
      {result}
      {loadingDoc}
      {docError}
      {fullText}
      isOnline={isOnlineResult()}
      {sectionFormats}
      {sectionMsgs}
      {sectionBusy}
      onretry={loadFullText}
      onopenbrowser={openInBrowser}
      oncopy={copyToClipboard}
      onexportsection={exportSection}
    />

    {#if canSummarize()}
      <AiSummarySection
        {summary}
        {ratioDecidendi}
        {sourceCitation}
        {hallucinationScore}
        {loadingSummary}
        {summaryError}
        {aiElapsed}
        {aiRetryNote}
        {aiPreview}
        {copyMsg}
        {sectionFormats}
        {sectionMsgs}
        {sectionBusy}
        onloadsummary={loadSummary}
        oncancelai={cancelAiRequest}
        oncopy={copyToClipboard}
        onexportsection={exportSection}
      />
    {/if}

    {#if canDraftPetition()}
      <PetitionSection
        decisionId={result.decision.id}
        decisionCitation={decisionCitationHeader()}
        decisionContext={summaryContext()}
        {summary}
        {ratioDecidendi}
        {searchQuery}
        {aiElapsed}
        {aiRetryNote}
        {aiPreview}
        bind:loadingPetition
        onbeginai={beginAiRequest}
        onendai={endAiRequest}
        oncancelai={cancelAiRequest}
        isCancelled={() => aiCancelled}
        getActiveRequestId={() => aiRequestId}
      />
    {/if}

  </div>
</div>

<style>
  .detail-panel { display: flex; flex-direction: column; height: 100%; overflow: hidden; }
  .detail-body { flex: 1; overflow-y: auto; padding: 24px; }
  .export-msg { background: rgba(34, 197, 94, 0.1); color: #4ade80; padding: 8px 14px; border-radius: var(--radius); font-size: 12px; margin-bottom: 16px; }
</style>
