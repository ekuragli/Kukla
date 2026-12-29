<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let webStatus = $state(null);
  let webSearchKeyInput = $state('');
  let savingWebKey = $state(false);
  let webKeyMessage = $state('');
  let webKeyError = $state(false);
  let cloudStatus = $state(null);
  let cloudProvider = $state('');
  let cloudModel = $state('');
  let cloudBaseUrl = $state('');
  let cloudKeyInput = $state('');
  let savingCloud = $state(false);
  let cloudMessage = $state('');
  let cloudError = $state(false);

  onMount(() => {
    loadWebStatus();
    loadCloudStatus();
  });

  async function loadWebStatus() {
    try {
      webStatus = await invoke('get_web_search_status');
    } catch (_) {
      webStatus = null;
    }
  }

  async function handleSaveWebKey(clear = false) {
    if (clear && !window.confirm('Web arama anahtarı silinecek ve İnternet modu çalışmayacak. Emin misiniz?')) {
      return;
    }
    savingWebKey = true;
    webKeyMessage = '';
    webKeyError = false;
    const key = clear ? null : webSearchKeyInput.trim();
    if (!clear && !key) {
      savingWebKey = false;
      webKeyError = true;
      webKeyMessage = 'Anahtar boş olamaz.';
      return;
    }
    try {
      webStatus = await invoke('set_web_search_key', { key });
      webSearchKeyInput = '';
      webKeyMessage = clear ? 'Anahtar silindi.' : 'Anahtar kaydedildi.';
    } catch (err) {
      webKeyError = true;
      webKeyMessage = formatInvokeError(err) || 'Anahtar kaydedilemedi.';
    } finally {
      savingWebKey = false;
    }
  }

  async function loadCloudStatus() {
    try {
      cloudStatus = await invoke('get_cloud_status');
      cloudProvider = cloudStatus.provider ?? '';
      cloudModel = cloudStatus.model ?? '';
      cloudBaseUrl = cloudStatus.base_url ?? '';
    } catch (_) {
      cloudStatus = null;
    }
  }

  async function handleCloudConfigChange() {
    savingCloud = true;
    cloudMessage = '';
    cloudError = false;
    try {
      cloudStatus = await invoke('set_cloud_config', {
        provider: cloudProvider || null,
        model: cloudModel || null,
        baseUrl: cloudBaseUrl || null,
      });
      cloudMessage = 'Bulut yapılandırması kaydedildi.';
    } catch (err) {
      cloudError = true;
      cloudMessage = formatInvokeError(err) || 'Yapılandırma kaydedilemedi.';
    } finally {
      savingCloud = false;
    }
  }

  async function handleSaveCloudKey(clear = false) {
    if (clear && !window.confirm('Bulut sağlayıcı anahtarı silinecek ve sohbet yerel opencode sunucusuna dönecek. Emin misiniz?')) {
      return;
    }
    savingCloud = true;
    cloudMessage = '';
    cloudError = false;
    const key = clear ? null : cloudKeyInput.trim();
    if (!clear && !key) {
      savingCloud = false;
      cloudError = true;
      cloudMessage = 'Anahtar boş olamaz.';
      return;
    }
    try {
      await invoke('set_cloud_key', { key });
      cloudKeyInput = '';
      await loadCloudStatus();
      cloudMessage = clear ? 'Anahtar silindi.' : 'Anahtar kaydedildi.';
    } catch (err) {
      cloudError = true;
      cloudMessage = formatInvokeError(err) || 'Anahtar kaydedilemedi.';
    } finally {
      savingCloud = false;
    }
  }

  async function loadCloudModels() {
    await loadCloudStatus();
    if ((cloudStatus?.models?.length ?? 0) === 0) {
      cloudError = true;
      cloudMessage = cloudStatus?.has_key
        ? 'Model listesi alınamadı; model kimliğini elle girin.'
        : 'Önce API anahtarını kaydedin.';
    } else {
      cloudError = false;
      cloudMessage = `${cloudStatus.models.length} model bulundu.`;
    }
  }
</script>

<div class="settings-section">
  <h3 class="ai-subsection-title">İnternet Araştırması (sohbet için)</h3>
  <p class="field-hint">
    Sohbet asistanının "İnternet" modunda sorularınızı <strong>Tavily</strong> ile
    internette aramasını sağlar. Ücretsiz katman ayda 1.000 arama kredisi sunar;
    anahtar <a href="https://tavily.com" target="_blank" rel="noreferrer">tavily.com</a>
    adresinden alınır ve şifreli veritabanınızda saklanır.
  </p>
  <div class="ai-key-row">
    <label for="web-search-key">Tavily API anahtarı</label>
    <input
      id="web-search-key"
      type="password"
      bind:value={webSearchKeyInput}
      placeholder={webStatus?.has_web_search_key ? `Tanımlı (${webStatus.web_search_key_hint})` : 'tvly-...'}
      disabled={savingWebKey}
      autocomplete="off"
    />
    <button type="button" onclick={() => handleSaveWebKey()} disabled={savingWebKey}>
      {savingWebKey ? 'Kaydediliyor...' : 'Kaydet'}
    </button>
    {#if webStatus?.has_web_search_key}
      <button type="button" class="ai-key-clear" onclick={() => handleSaveWebKey(true)} disabled={savingWebKey}>
        Sil
      </button>
    {/if}
  </div>
  {#if webKeyMessage}
    <div class="message" class:error={webKeyError} class:success={!webKeyError}>{webKeyMessage}</div>
  {/if}
  {#if webStatus && !webStatus.has_web_search_key}
    <p class="field-hint">Anahtar tanımlı değil — sohbette İnternet modu kapalı kalır.</p>
  {/if}

  <h3 class="ai-subsection-title">Bulut YZ Sağlayıcıları (ücretsiz katmanlar)</h3>
  <p class="field-hint">
    Kendi <code>opencode</code> sunucunuz yerine ücretsiz bulut katmanlarından birini
    kullanabilirsiniz. Sağlayıcı, model ve API anahtarı kaydedildiğinde YZ özet, dilekçe,
    risk inceleme ve karar karşılaştırma bu sağlayıcıyla çalışır; sohbette ise
    <strong>İnternet modu</strong> açıkken kullanılır. "Yok (yerel opencode kullan)" seçiliyse
    tüm YZ işlemleri yerel kalır.
  </p>

  <div class="ai-key-row">
    <label for="cloud-provider">Sağlayıcı</label>
    <select id="cloud-provider" bind:value={cloudProvider} onchange={handleCloudConfigChange} disabled={savingCloud}>
      <option value="">Yok (yerel opencode kullan)</option>
      {#each cloudStatus?.presets ?? [] as preset (preset.id)}
        <option value={preset.id}>{preset.label}</option>
      {/each}
    </select>
  </div>

  {#if cloudProvider}
    {#each cloudStatus?.presets ?? [] as preset (preset.id)}
      {#if preset.id === cloudProvider}
        <p class="field-hint">{preset.hint}</p>
        {#if preset.needs_base_url}
          <div class="ai-key-row">
            <label for="cloud-base-url">Temel adres (OpenAI uyumlu)</label>
            <input
              id="cloud-base-url"
              type="text"
              bind:value={cloudBaseUrl}
              onchange={handleCloudConfigChange}
              placeholder="https://api.example.com/v1"
              disabled={savingCloud}
            />
          </div>
        {/if}
      {/if}
    {/each}

    <div class="ai-key-row">
      <label for="cloud-model">Model</label>
      {#if (cloudStatus?.models?.length ?? 0) > 0}
        <select id="cloud-model" bind:value={cloudModel} onchange={handleCloudConfigChange} disabled={savingCloud}>
          <option value="">Seçilmedi</option>
          {#each cloudStatus.models ?? [] as model (model)}
            <option value={model}>{model}</option>
          {/each}
        </select>
      {:else}
        <input
          id="cloud-model"
          type="text"
          bind:value={cloudModel}
          onchange={handleCloudConfigChange}
          placeholder="örn. llama-3.3-70b-versatile"
          disabled={savingCloud}
        />
      {/if}
      <button type="button" onclick={loadCloudModels} disabled={savingCloud || !cloudStatus?.has_key}>
        Modelleri Getir
      </button>
    </div>

    <div class="ai-key-row">
      <label for="cloud-key">API anahtarı</label>
      <input
        id="cloud-key"
        type="password"
        bind:value={cloudKeyInput}
        placeholder={cloudStatus?.has_key ? `Tanımlı (${cloudStatus.key_hint})` : 'sk-...'}
        disabled={savingCloud}
        autocomplete="off"
      />
      <button type="button" onclick={() => handleSaveCloudKey()} disabled={savingCloud}>
        Kaydet
      </button>
      {#if cloudStatus?.has_key}
        <button type="button" class="ai-key-clear" onclick={() => handleSaveCloudKey(true)} disabled={savingCloud}>
          Sil
        </button>
      {/if}
    </div>

    {#if cloudStatus?.quota}
      <p class="field-hint">Kalan kota: {cloudStatus.quota}</p>
    {/if}
    {#if cloudMessage}
      <div class="message" class:error={cloudError} class:success={!cloudError}>{cloudMessage}</div>
    {/if}
  {/if}
</div>

<style>
  .settings-section {
    margin-bottom: 32px;
  }

  .field-hint {
    font-size: 11px;
    color: var(--text-muted);
    margin: 0 0 8px;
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

  button {
    background: var(--accent);
    color: white;
    padding: 10px 20px;
    border-radius: var(--radius);
    font-weight: 600;
    transition: background 0.15s;
    flex-shrink: 0;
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
    margin-top: 8px;
  }

  .message.error {
    background: rgba(239, 68, 68, 0.1);
    color: var(--danger);
  }

  .message.success {
    background: rgba(34, 197, 94, 0.1);
    color: #4ade80;
  }

  .ai-subsection-title {
    font-size: 13px;
    color: var(--text-secondary);
    margin: 22px 0 8px;
  }

  .ai-subsection-title:first-child {
    margin-top: 0;
  }

  .ai-key-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    margin-bottom: 8px;
  }

  .ai-key-row label {
    font-size: 12px;
    color: var(--text-secondary);
    flex-basis: 100%;
  }

  .ai-key-row input {
    flex: 1;
    min-width: 220px;
  }

  .ai-key-clear {
    background: rgba(239, 68, 68, 0.15) !important;
    color: var(--danger) !important;
  }
</style>
