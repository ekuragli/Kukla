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

  const badge = $derived(getSourceBadge(result));
  const decisionDate = $derived(formatDecisionDate(result.decision.karar_tarihi));
</script>

<button class="result-card" class:focused {onclick}>
  <div class="card-header">
    {#if badge}
      <span class="source-badge {badge.cls}">{badge.label}</span>
    {/if}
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
  <p class="snippet">{result.snippet || (result.decision.summary || '')}</p>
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

  .result-card:hover,
  .result-card.focused {
    border-color: var(--accent);
    background: var(--bg-tertiary);
  }

  .result-card.focused {
    box-shadow: 0 0 0 1px var(--accent);
  }

  .card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 8px;
  }

  .source-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 8px;
    border-radius: 4px;
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  .source-badge.yargitay { background: rgba(99, 102, 241, 0.15); color: #818cf8; }
  .source-badge.danistay { background: rgba(34, 197, 94, 0.15); color: #4ade80; }
  .source-badge.bam { background: rgba(234, 179, 8, 0.15); color: #facc15; }
  .source-badge.local { background: rgba(148, 163, 184, 0.15); color: #94a3b8; }

  .score { font-size: 12px; font-weight: 600; padding: 3px 8px; border-radius: 4px; }
  .score.high { background: rgba(34, 197, 94, 0.15); color: #4ade80; }
  .score.mid { background: rgba(234, 179, 8, 0.15); color: #facc15; }
  .score.low { background: rgba(239, 68, 68, 0.1); color: #f87171; }
  .online-score { background: rgba(56, 189, 248, 0.15); color: #38bdf8; }

  .card-refs { display: flex; gap: 12px; margin-bottom: 8px; }
  .ref { font-size: 12px; color: var(--text-muted); }
  .ref.date { color: var(--text-secondary); font-weight: 500; }

  .snippet {
    font-size: 13px;
    color: var(--text-secondary);
    line-height: 1.5;
    display: -webkit-box;
    line-clamp: 3;
    -webkit-line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
