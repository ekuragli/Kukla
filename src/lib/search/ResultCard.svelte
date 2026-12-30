<script>
  import { formatDecisionDate } from '../formatters.js';

  let { result, focused, onclick } = $props();

  function getSourceBadge(item) {
    const source = item.decision?.source;
    if (source === 'Yargitay') return { label: 'Yargıtay', cls: 'yargitay' };
    if (source === 'Danistay') return { label: 'Danıştay', cls: 'danistay' };
    if (source === 'Bam') return { label: 'BAM', cls: 'bam' };
    if (source === 'UserUploaded') return { label: 'Yerel', cls: 'local' };
    if (item.sourceType === 'yargitay') return { label: 'Yargıtay', cls: 'yargitay' };
    if (item.sourceType === 'bedesten') return { label: 'Bedesten', cls: 'danistay' };
    return { label: source || 'Yerel', cls: 'local' };
  }

  function authorityLabel(tier) {
    if (tier === 'ibk') return 'İBK';
    if (tier === 'genel_kurul') return 'HGK/Kurul';
    return '';
  }

  function outcomeClass(tag) {
    if (tag === 'onama' || tag === 'bam_esastan_ret') return 'onama';
    if (tag === 'bozma' || tag === 'bam_kaldirma_yeniden' || tag === 'bam_kaldirma_gonderme') return 'bozma';
    if (tag === 'kismen_bozma' || tag === 'duzelterek_onama') return 'kismen';
    return 'belirsiz';
  }

  function formatScore(percent) {
    if (percent >= 80) return 'yüksek';
    if (percent >= 60) return 'orta';
    return 'düşük';
  }

  function scoreClass(percent) {
    if (percent >= 80) return 'high';
    if (percent >= 60) return 'mid';
    return 'low';
  }

  function splitHighlight(text) {
    if (!text || !text.includes('[[')) return [{ text: text || '', mark: false }];
    const parts = [];
    let rest = text;
    while (rest.length > 0) {
      const start = rest.indexOf('[[');
      if (start === -1) { parts.push({ text: rest, mark: false }); break; }
      if (start > 0) parts.push({ text: rest.slice(0, start), mark: false });
      const end = rest.indexOf(']]', start + 2);
      if (end === -1) { parts.push({ text: rest.slice(start), mark: false }); break; }
      parts.push({ text: rest.slice(start + 2, end), mark: true });
      rest = rest.slice(end + 2);
    }
    return parts;
  }

  const badge = $derived(getSourceBadge(result));
  const authLabel = $derived(authorityLabel(result.authority_tier));
  const decisionDate = $derived(formatDecisionDate(result.decision.karar_tarihi));
  const snippetParts = $derived(splitHighlight(result.snippet || result.decision.summary || ''));
</script>

<button class="result-card" class:focused {onclick}>
  <div class="card-header">
    <div class="badge-group">
      {#if badge}
        <span class="source-badge {badge.cls}">{badge.label}</span>
      {/if}
      {#if authLabel}
        <span class="authority-badge">{authLabel}</span>
      {/if}
      {#if result.outcome_label}
        <span
          class="outcome-badge {outcomeClass(result.outcome_tag)}"
          title={result.outcome_quote || 'Hüküm bölümünden çıkarılamadı'}
        >{result.outcome_label}</span>
      {/if}
      {#if result.has_dissent}
        <span class="dissent-badge">Karşı Oy</span>
      {/if}
    </div>
    {#if result.similarity_percent > 0}
      <span class="score {scoreClass(result.similarity_percent)}">
        {result.online_source ? 'Önbellek · ' : 'Yerel · '}%{result.similarity_percent} ({formatScore(result.similarity_percent)})
      </span>
    {:else if result.online_source === 'bedesten' || result.online_source === 'yargitay' || result.sourceType === 'yargitay' || result.sourceType === 'bedesten'}
      <span class="score online-score">
        {result.online_rank ? `Çevrimiçi #${result.online_rank}` : 'Çevrimiçi'}
      </span>
    {/if}
  </div>
  <div class="card-refs">
    {#if result.decision.esas_no}
      <span class="ref">E: {result.decision.esas_no}</span>
    {/if}
    {#if result.decision.karar_no}
      <span class="ref">K: {result.decision.karar_no}</span>
    {/if}
    {#if result.decision.daire}
      <span class="ref">{result.decision.daire}</span>
    {/if}
    {#if decisionDate}
      <span class="ref date">{decisionDate}</span>
    {/if}
  </div>
  <p class="snippet">
    {#each snippetParts as part}
      {#if part.mark}<mark class="hl">{part.text}</mark>{:else}{part.text}{/if}
    {/each}
  </p>
  {#if result.match_reasons?.length}
    <div class="reason-row">
      {#each result.match_reasons.slice(0, 3) as reason}
        <span class="reason-pill">{reason}</span>
      {/each}
    </div>
  {/if}
</button>

<style>
  .result-card {
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 16px;
    text-align: left;
    transition: border-color 0.15s, background 0.15s;
    width: 100%;
  }
  .result-card:hover, .result-card.focused { border-color: var(--accent); background: var(--bg-tertiary); }
  .result-card.focused { box-shadow: 0 0 0 1px var(--accent); }
  .card-header { display: flex; justify-content: space-between; align-items: center; gap: 8px; margin-bottom: 8px; flex-wrap: wrap; }
  .badge-group { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .source-badge { font-size: 11px; font-weight: 600; padding: 3px 8px; border-radius: 4px; text-transform: uppercase; letter-spacing: 0.5px; }
  .source-badge.yargitay { background: rgba(99, 102, 241, 0.15); color: #818cf8; }
  .source-badge.danistay { background: rgba(34, 197, 94, 0.15); color: #4ade80; }
  .source-badge.bam { background: rgba(234, 179, 8, 0.15); color: #facc15; }
  .source-badge.local { background: rgba(148, 163, 184, 0.15); color: #94a3b8; }
  .authority-badge { font-size: 10px; font-weight: 700; padding: 2px 6px; border-radius: 4px; background: rgba(245, 158, 11, 0.2); color: #fbbf24; }
  .outcome-badge { font-size: 10px; font-weight: 600; padding: 2px 6px; border-radius: 4px; }
  .outcome-badge.onama { background: rgba(34, 197, 94, 0.15); color: #4ade80; }
  .outcome-badge.bozma { background: rgba(239, 68, 68, 0.15); color: #f87171; }
  .outcome-badge.kismen { background: rgba(56, 189, 248, 0.15); color: #38bdf8; }
  .outcome-badge.belirsiz { background: rgba(148, 163, 184, 0.15); color: #94a3b8; }
  .dissent-badge { font-size: 10px; font-weight: 600; padding: 2px 6px; border-radius: 4px; background: rgba(168, 85, 247, 0.15); color: #c084fc; }
  .score { font-size: 12px; font-weight: 600; padding: 3px 8px; border-radius: 4px; white-space: nowrap; }
  .score.high { background: rgba(34, 197, 94, 0.15); color: #4ade80; }
  .score.mid { background: rgba(234, 179, 8, 0.15); color: #facc15; }
  .score.low { background: rgba(239, 68, 68, 0.1); color: #f87171; }
  .online-score { background: rgba(56, 189, 248, 0.15); color: #38bdf8; }
  .card-refs { display: flex; gap: 12px; margin-bottom: 8px; flex-wrap: wrap; }
  .ref { font-size: 12px; color: var(--text-muted); }
  .ref.date { color: var(--text-secondary); font-weight: 500; }
  .snippet { font-size: 13px; color: var(--text-secondary); line-height: 1.5; display: -webkit-box; line-clamp: 3; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
  .hl { background: rgba(250, 204, 21, 0.28); color: var(--text-primary); border-radius: 2px; padding: 0 2px; }
  .reason-row { display: flex; gap: 6px; flex-wrap: wrap; margin-top: 8px; }
  .reason-pill { font-size: 10px; color: var(--text-muted); background: var(--bg-tertiary); border: 1px solid var(--border); padding: 1px 6px; border-radius: 4px; }
</style>
