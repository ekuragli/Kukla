export function applyScoreFilter(list, filters) {
  let out = list;
  if (filters.score_min != null) {
    // Çevrimiçi sonuçların benzerliği 0 olabilir; bunları filtre dışı bırak.
    out = out.filter((r) => r.similarity_percent === 0 || r.similarity_percent >= filters.score_min);
  }
  if (filters.score_max != null) {
    out = out.filter((r) => r.similarity_percent === 0 || r.similarity_percent <= filters.score_max);
  }
  return out;
}

export function mapSearchResults(items) {
  return items.map((r) => ({
    ...r,
    sourceType: r.online_source || (r.snippet ? 'local' : 'yargitay'),
  }));
}

export function dedupeSearchResults(list) {
  const seen = new Set();
  return list.filter((r) => {
    const id = r.decision?.id;
    if (id && id > 0) {
      if (seen.has(id)) return false;
      seen.add(id);
    }
    return true;
  });
}

export function fillSearchTextarea(query) {
  const textarea = document.querySelector('.search-bar textarea');
  if (!textarea) return;
  const nativeInputValueSetter = Object.getOwnPropertyDescriptor(
    window.HTMLTextAreaElement.prototype,
    'value',
  ).set;
  nativeInputValueSetter.call(textarea, query);
  textarea.dispatchEvent(new Event('input', { bubbles: true }));
}

export function applyHydratedEvent(list, payload) {
  let updated = false;
  const next = list.map((item) => {
    if (item.decision?.id !== payload.decision_id) return item;
    updated = true;
    return {
      ...item,
      snippet: payload.snippet || item.snippet,
      similarity_percent: payload.similarity_percent ?? item.similarity_percent,
      authority_tier: payload.authority_tier || item.authority_tier,
      outcome_tag: payload.outcome_tag || item.outcome_tag,
      outcome_label: payload.outcome_label || item.outcome_label,
      outcome_quote: payload.outcome_quote ?? item.outcome_quote,
      has_dissent: Boolean(payload.has_dissent),
      match_reasons: payload.match_reasons?.length ? payload.match_reasons : item.match_reasons,
      hydrated: true,
    };
  });
  return { list: next, updated };
}

export function reorderByVerifiedScore(list) {
  const rank = (r) => {
    if (r.match_reasons?.includes('Tam künye')) return 0;
    if (r.authority_tier === 'ibk' || r.authority_tier === 'genel_kurul') return 1;
    if (r.hydrated || r.similarity_percent > 0) return 2;
    return 3;
  };
  return [...list].sort((a, b) => {
    const d = rank(a) - rank(b);
    if (d !== 0) return d;
    if ((b.similarity_percent || 0) !== (a.similarity_percent || 0)) {
      return (b.similarity_percent || 0) - (a.similarity_percent || 0);
    }
    return (a.online_rank || 9999) - (b.online_rank || 9999);
  });
}
