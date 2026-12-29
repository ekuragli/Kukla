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
