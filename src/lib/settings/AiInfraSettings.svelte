<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { settings, savingSettings, onmodelchange } = $props();

  let aiStatus = $state(null);
  let aiLoading = $state(false);
  let aiMessage = $state('');
  let aiError = $state(false);

  onMount(() => {
    loadAiStatus();
  });

  async function loadAiStatus() {
    try {
      aiStatus = await invoke('get_ai_status');
    } catch (err) {
      aiError = true;
      aiMessage = formatInvokeError(err) || 'YZ durumu okunamadı.';
    }
  }

  async function handleStartServer() {
    aiLoading = true;
    aiMessage = '';
    aiError = false;
    try {
      const url = await invoke('start_opencode_server');
      aiMessage = `opencode sunucusu hazır: ${url}`;
    } catch (err) {
      aiError = true;
      aiMessage = formatInvokeError(err) || 'Sunucu başlatılamadı.';
    } finally {
      aiLoading = false;
      await loadAiStatus();
    }
  }

  async function handleClearOnlineIndex() {
    if (!window.confirm('Çevrimiçi kararların indeksi temizlenecek. Kararları yeniden açtığınızda güncel biçimde indekslenir. Devam edilsin mi?')) {
      return;
    }
    aiLoading = true;
    aiMessage = '';
    aiError = false;
    try {
      const removed = await invoke('clear_online_index_command');
      aiMessage = removed > 0
        ? `${removed} eski kayıt temizlendi. Kararları yeniden açarak indeksleyebilirsiniz.`
        : 'Temizlenecek eski kayıt bulunamadı.';
    } catch (err) {
      aiError = true;
      aiMessage = formatInvokeError(err) || 'İndeks temizlenemedi.';
    } finally {
      aiLoading = false;
    }
  }

  async function handlePrepareEmbedding() {
    aiLoading = true;
    aiMessage = '';
    aiError = false;
    try {
      const status = await invoke('prepare_embedding');
      aiStatus = { ...(aiStatus || {}), embedding: status };
      aiMessage = 'Embedding modeli hazır.';
    } catch (err) {
      aiError = true;
      aiMessage = formatInvokeError(err) || 'Embedding modeli hazırlanamadı.';
    } finally {
      aiLoading = false;
    }
  }

  async function handleModelChange(e) {
    const value = e.currentTarget.value.trim();
    const ok = await onmodelchange?.(value);
    if (ok && aiStatus) {
      aiStatus = { ...aiStatus, selected_model: value || null };
    } else if (!ok) {
      e.currentTarget.value = settings.ai_model ?? '';
    }
  }

  async function handleEmbeddingProfileChange(e) {
    const profileId = e.currentTarget.value;
    aiLoading = true;
    aiMessage = '';
    aiError = false;
    try {
      const status = await invoke('set_embedding_profile', { profileId });
      aiStatus = { ...(aiStatus || {}), embedding: status };
      settings.embedding_profile = profileId;
      aiMessage = 'Embedding profili güncellendi; model değişikliğinde yerel vektör indeksi sıfırlandı.';
    } catch (err) {
      aiError = true;
      aiMessage = formatInvokeError(err) || 'Embedding profili değiştirilemedi.';
    } finally {
      aiLoading = false;
    }
  }

  const DEFAULT_PROFILES = [
    { id: 'multilingual-e5-small', label: 'Çok Dilli E5 Küçük (Önerilen · 384 boyut · ~470 MB)' },
    { id: 'mursit-base-tr', label: 'Türkçe Pro · Mursit ModernBERT (768 boyut · ~600 MB)' },
    { id: 'all-minilm-l6-v2', label: 'Hafif · MiniLM (384 boyut · ~90 MB)' },
  ];

  function embeddingStateLabel() {
    const state = aiStatus?.embedding?.state;
    switch (state) {
      case 'ready': return 'Hazır';
      case 'loading': return 'İndiriliyor / yükleniyor...';
      case 'not_loaded': return 'İndirildi, yüklenmedi';
      case 'missing': return 'İndirilmedi';
      case 'error': return 'Hata';
      default: return 'Bilinmiyor';
    }
  }

  function embeddingStateClass() {
    const state = aiStatus?.embedding?.state;
    if (state === 'ready') return 'on';
    if (state === 'error') return 'err';
    return 'off';
  }

  function opencodeModelLabel() {
    const model = aiStatus?.opencode?.model;
    const agent = aiStatus?.opencode?.agent;
    if (!model) return 'Model seçilmedi';
    return agent ? `${model} · ${agent}` : model;
  }
</script>

<div class="settings-section">
  <h2>YZ Altyapısı</h2>
  <p class="field-hint section-hint">
    Özet, dilekçe ve sohbet üretimi <code>opencode</code> üzerinden yapılır; sunucuya
    uygulama kendisi bağlanır, gerekirse gizli olarak başlatır. Modeli
    aşağıdan seçersiniz (seçilmezse sunucudaki ilk model kullanılır). Semantik arama
    yerel embedding modeliyle çalışır.
  </p>

  <div class="ai-status-grid">
    <div class="ai-status-row">
      <span class="ai-status-label">opencode sunucusu</span>
      <span class="status-pill" class:on={aiStatus?.opencode?.healthy} class:err={aiStatus && !aiStatus.opencode.healthy}>
        {aiStatus?.opencode?.healthy ? 'Bağlı' : aiStatus ? 'Bağlı değil' : 'Kontrol ediliyor'}
      </span>
      <span class="ai-status-value">
        {aiStatus?.opencode?.base_url || ''}{#if aiStatus?.opencode?.managed_by_app}
          <span class="ai-managed-note" title="Sunucuyu Kukla başlattı; uygulama kapanınca durdurulur">(uygulama yönetti)</span>
        {/if}
      </span>
    </div>
    <div class="ai-status-row">
      <span class="ai-status-label">Seçili model</span>
      <span class="ai-status-value">{settings.ai_model || 'otomatik (sunucudaki ilk model)'}</span>
    </div>
    <div class="ai-status-row">
      <span class="ai-status-label">Son kullanılan model</span>
      <span class="ai-status-value">{opencodeModelLabel()}</span>
    </div>
    <div class="ai-status-row">
      <span class="ai-status-label">Embedding · {aiStatus?.embedding?.model || 'multilingual-e5-small'} ({aiStatus?.embedding?.dim || 384} boyut)</span>
      <span
        class="status-pill"
        class:on={embeddingStateClass() === 'on'}
        class:err={embeddingStateClass() === 'err'}
      >
        {embeddingStateLabel()}
      </span>
    </div>
  </div>

  <div class="field">
    <label for="embedding-profile">Yerel Embedding Profili</label>
    <select
      id="embedding-profile"
      value={settings.embedding_profile ?? aiStatus?.embedding?.model ?? 'multilingual-e5-small'}
      onchange={handleEmbeddingProfileChange}
      disabled={aiLoading}
    >
      {#each aiStatus?.embedding?.profiles?.length ? aiStatus.embedding.profiles : DEFAULT_PROFILES as p (p.id)}
        <option value={p.id}>{p.label}</option>
      {/each}
    </select>
    <p class="field-hint">
      Profil değiştiğinde eski model vektörleri güvenle sıfırlanır (<code>KKLV2</code> başlık doğrulaması).
    </p>
  </div>

  <div class="field">
    <label for="ai-model">Model</label>
    <select
      id="ai-model"
      value={settings.ai_model ?? ''}
      onchange={handleModelChange}
      disabled={savingSettings}
    >
      <option value="">Otomatik (sunucudaki ilk model)</option>
      {#each aiStatus?.models ?? [] as model (model.provider_id + '/' + model.id)}
        <option value="{model.provider_id}/{model.id}">{model.provider_id}/{model.id}</option>
      {/each}
    </select>
    <p class="field-hint">
      Özet ve dilekçe istekleri bu modelle çalışır; liste terminaldeki opencode sunucusundan gelir.
      Seçili model hata verirse uygulama otomatik olarak hızlı bir yedeğe geçer.
      Ölçümlere göre özet için hızlı olanlar: <code>space-bunny-free</code>, <code>big-pickle</code>.
      {#if aiStatus?.opencode?.healthy && (aiStatus?.models?.length ?? 0) === 0}
        Model listesi alınamadı, sunucuyu yeniden kontrol edin.
      {/if}
    </p>
  </div>

  {#if aiStatus && !aiStatus.opencode.healthy}
    <p class="field-hint">
      Terminalde başlatın: <code>opencode serve --port 4096</code>
      {#if aiStatus.opencode.detail}<span class="ai-detail">({aiStatus.opencode.detail})</span>{/if}
    </p>
  {/if}
  {#if aiStatus?.embedding?.path}
    <p class="field-hint">Model dizini: <code>{aiStatus.embedding.path}</code></p>
  {/if}

  <div class="ai-actions">
    <button type="button" onclick={handlePrepareEmbedding} disabled={aiLoading || embeddingStateClass() === 'on'}>
      {aiLoading
        ? 'Model hazırlanıyor...'
        : embeddingStateClass() === 'on'
          ? 'Model Hazır'
          : 'Embedding Modelini İndir'}
    </button>
    <button type="button" onclick={loadAiStatus} disabled={aiLoading}>Durumu Yenile</button>
    <button
      type="button"
      onclick={handleStartServer}
      disabled={aiLoading || aiStatus?.opencode?.healthy}
      title="opencode sunucusunu uygulama yönetiminde başlatır"
    >
      {aiLoading ? 'Başlatılıyor...' : 'Sunucuyu Başlat'}
    </button>
    <button
      type="button"
      onclick={handleClearOnlineIndex}
      disabled={aiLoading}
      title="Eski sürümde indekslenen kimliksiz çevrimiçi kayıtları temizler; kararları yeniden açtığınızda düzgün şekilde indekslenir"
    >
      Çevrimiçi İndeksi Temizle
    </button>
  </div>

  {#if aiStatus?.embedding?.detail}
    <div class="message error">{aiStatus.embedding.detail}</div>
  {/if}
  {#if aiMessage}
    <div class="message" class:error={aiError} class:success={!aiError}>{aiMessage}</div>
  {/if}
</div>

<style>
  .settings-section {
    margin-bottom: 32px;
  }

  h2 {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-bottom: 16px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  label {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  select {
    width: 100%;
    font-size: 14px;
    padding: 8px 12px;
    border-radius: var(--radius);
    background: var(--bg-primary);
    border: 1px solid var(--border);
    color: var(--text-primary);
  }

  .field-hint {
    font-size: 11px;
    color: var(--text-muted);
    margin: 0;
  }

  .section-hint {
    margin: -8px 0 12px;
  }

  button {
    background: var(--accent);
    color: white;
    padding: 10px 20px;
    border-radius: var(--radius);
    font-weight: 600;
    transition: background 0.15s;
    align-self: flex-start;
  }

  button:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .message {
    padding: 10px 14px;
    border-radius: var(--radius);
    font-size: 13px;
    margin-top: 10px;
  }

  .message.error {
    background: rgba(239, 68, 68, 0.1);
    color: var(--danger);
  }

  .message.success {
    background: rgba(34, 197, 94, 0.1);
    color: #4ade80;
  }

  .ai-status-grid {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 12px 16px;
    margin-bottom: 12px;
  }

  .ai-status-row {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    flex-wrap: wrap;
  }

  .ai-status-label {
    color: var(--text-muted);
    min-width: 180px;
  }

  .ai-status-value {
    color: var(--text-secondary);
    font-family: monospace;
    font-size: 12px;
    word-break: break-all;
  }

  .status-pill {
    padding: 2px 10px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    background: rgba(148, 163, 184, 0.18);
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .status-pill.on {
    background: rgba(34, 197, 94, 0.15);
    color: #4ade80;
  }

  .status-pill.err {
    background: rgba(239, 68, 68, 0.15);
    color: var(--danger);
  }

  .ai-actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    margin-top: 8px;
  }

  .ai-managed-note {
    color: var(--success);
    font-size: 11px;
    margin-left: 4px;
  }

  .ai-detail {
    display: block;
    margin-top: 4px;
  }
</style>
