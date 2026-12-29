<script>
  let { filters, hasActiveFilters, onupdate, onclear } = $props();
</script>

<div class="filter-panel">
  <div class="filter-row">
    <label for="filter-court">Mahkeme</label>
    <select id="filter-court" value={filters?.court_type || ''} onchange={(e) => onupdate('court_type', e.target.value || null)}>
      <option value="">Tümü</option>
      <option value="YARGITAYKARARI">Yargıtay</option>
      <option value="DANISTAYKARAR">Danıştay</option>
      <option value="ISTINAFHUKUK">BAM Hukuk</option>
      <option value="ISTINAFCEZA">BAM Ceza</option>
      <option value="YERELHUKUK">Yerel Hukuk</option>
    </select>
  </div>
  <div class="filter-row">
    <label for="filter-source">Kaynak</label>
    <select id="filter-source" value={filters?.source || ''} onchange={(e) => onupdate('source', e.target.value || null)}>
      <option value="">Tümü</option>
      <option value="online">Çevrimiçi (Yargıtay / Danıştay)</option>
      <option value="local">Yerel (PDF / Arşiv)</option>
    </select>
  </div>
  <div class="filter-row">
    <label for="filter-daire">Daire</label>
    <select id="filter-daire" value={filters?.daire || ''} onchange={(e) => onupdate('daire', e.target.value || null)}>
      <option value="">Tümü</option>
      <option value="Hukuk Genel Kurulu">Hukuk Genel Kurulu</option>
      <option value="Ceza Genel Kurulu">Ceza Genel Kurulu</option>
      <option value="1. Hukuk Dairesi">1. Hukuk Dairesi</option>
      <option value="2. Hukuk Dairesi">2. Hukuk Dairesi</option>
      <option value="3. Hukuk Dairesi">3. Hukuk Dairesi</option>
      <option value="4. Hukuk Dairesi">4. Hukuk Dairesi</option>
      <option value="5. Hukuk Dairesi">5. Hukuk Dairesi</option>
      <option value="6. Hukuk Dairesi">6. Hukuk Dairesi</option>
      <option value="7. Hukuk Dairesi">7. Hukuk Dairesi</option>
      <option value="8. Hukuk Dairesi">8. Hukuk Dairesi</option>
      <option value="9. Hukuk Dairesi">9. Hukuk Dairesi</option>
      <option value="10. Hukuk Dairesi">10. Hukuk Dairesi</option>
      <option value="11. Hukuk Dairesi">11. Hukuk Dairesi</option>
      <option value="12. Hukuk Dairesi">12. Hukuk Dairesi</option>
      <option value="13. Hukuk Dairesi">13. Hukuk Dairesi</option>
      <option value="14. Hukuk Dairesi">14. Hukuk Dairesi</option>
      <option value="15. Hukuk Dairesi">15. Hukuk Dairesi</option>
      <option value="16. Hukuk Dairesi">16. Hukuk Dairesi</option>
      <option value="17. Hukuk Dairesi">17. Hukuk Dairesi</option>
      <option value="18. Hukuk Dairesi">18. Hukuk Dairesi</option>
      <option value="19. Hukuk Dairesi">19. Hukuk Dairesi</option>
      <option value="20. Hukuk Dairesi">20. Hukuk Dairesi</option>
      <option value="21. Hukuk Dairesi">21. Hukuk Dairesi</option>
      <option value="22. Hukuk Dairesi">22. Hukuk Dairesi</option>
      <option value="23. Hukuk Dairesi">23. Hukuk Dairesi</option>
    </select>
  </div>
  <div class="filter-row">
    <label for="filter-year-start">Yıl Başlangıç</label>
    <input id="filter-year-start" type="number" placeholder="örn. 2020" min="1950" max="2030"
      value={filters?.year_start || ''}
      onchange={(e) => onupdate('year_start', e.target.value ? parseInt(e.target.value) : null)} />
  </div>
  <div class="filter-row">
    <label for="filter-year-end">Yıl Bitiş</label>
    <input id="filter-year-end" type="number" placeholder="örn. 2024" min="1950" max="2030"
      value={filters?.year_end || ''}
      onchange={(e) => onupdate('year_end', e.target.value ? parseInt(e.target.value) : null)} />
  </div>
  <div class="filter-row">
    <label for="filter-score-min">Min. Benzerlik %</label>
    <input id="filter-score-min" type="number" placeholder="örn. 60" min="0" max="100"
      value={filters?.score_min ?? ''}
      onchange={(e) => onupdate('score_min', e.target.value !== '' ? parseInt(e.target.value) : null)} />
  </div>
  <div class="filter-row">
    <label for="filter-score-max">Maks. Benzerlik %</label>
    <input id="filter-score-max" type="number" placeholder="örn. 100" min="0" max="100"
      value={filters?.score_max ?? ''}
      onchange={(e) => onupdate('score_max', e.target.value !== '' ? parseInt(e.target.value) : null)} />
  </div>
  <div class="filter-row">
    <label for="filter-esas">Esas No</label>
    <input id="filter-esas" type="text" placeholder="örn. 2024/123"
      value={filters?.esas_no || ''}
      onchange={(e) => onupdate('esas_no', e.target.value.trim() || null)} />
  </div>
  <div class="filter-row">
    <label for="filter-karar">Karar No</label>
    <input id="filter-karar" type="text" placeholder="örn. 2024/456"
      value={filters?.karar_no || ''}
      onchange={(e) => onupdate('karar_no', e.target.value.trim() || null)} />
  </div>
  {#if hasActiveFilters}
    <button type="button" class="clear-filters-btn" onclick={onclear}>Filtreleri Temizle</button>
  {/if}
</div>

<style>
  .filter-panel {
    padding: 12px 24px;
    background: var(--bg-secondary);
    border-bottom: 1px solid var(--border);
    display: flex;
    gap: 16px;
    flex-wrap: wrap;
  }

  .filter-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 140px;
  }

  .filter-row label {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
  }

  .filter-row select,
  .filter-row input {
    font-size: 13px;
    padding: 6px 10px;
    border-radius: var(--radius);
    background: var(--bg-primary);
    border: 1px solid var(--border);
    color: var(--text-primary);
  }

  .clear-filters-btn {
    align-self: flex-end;
    font-size: 12px;
    color: var(--text-muted);
    padding: 6px 10px;
    border-radius: var(--radius);
    background: var(--bg-primary);
    border: 1px solid var(--border);
  }

  .clear-filters-btn:hover {
    color: var(--text-primary);
    border-color: var(--accent);
  }
</style>
