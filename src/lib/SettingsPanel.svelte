<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { getVersion } from '@tauri-apps/api/app';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import { formatInvokeError } from './formatters.js';
  import PasswordSettings from './settings/PasswordSettings.svelte';
  import AiInfraSettings from './settings/AiInfraSettings.svelte';
  import CloudWebSettings from './settings/CloudWebSettings.svelte';
  import BackupSettings from './settings/BackupSettings.svelte';
  import UpdaterSettings from './settings/UpdaterSettings.svelte';

  let { onlock = () => {} } = $props();

  let settings = $state({
    personal_archive_enabled: false,
    auto_lock_minutes: 15,
  });
  let settingsMessage = $state('');
  let settingsError = $state(false);
  let savingSettings = $state(false);
  let appPaths = $state(null);
  let appVersion = $state('0.2.1');

  onMount(() => {
    loadSettings();
    getVersion().then((v) => { if (v) appVersion = v; }).catch(() => {});
    invoke('get_app_paths')
      .then((paths) => { appPaths = paths; })
      .catch(() => {});
  });

  async function loadSettings() {
    try {
      const loaded = await invoke('get_settings');
      settings = { ...settings, ...loaded };
    } catch (_) {
      // ayarlar okunamazsa mevcut varsayılanlarla devam edilir
    }
  }

  async function updateSettingsField(patch, successMsg) {
    savingSettings = true;
    settingsMessage = '';
    settingsError = false;
    try {
      const updated = { ...settings, ...patch };
      await invoke('update_settings', { settings: updated });
      settings = updated;
      settingsMessage = successMsg;
      return true;
    } catch (err) {
      settingsError = true;
      settingsMessage = formatInvokeError(err) || 'Ayar güncellenemedi.';
      return false;
    } finally {
      savingSettings = false;
    }
  }

  async function handleModelChange(value) {
    const msg = value ? `Model seçildi: ${value}` : 'opencode varsayılanı kullanılacak.';
    return updateSettingsField({ ai_model: value ? value : null }, msg);
  }

  async function openDataFolder() {
    if (!appPaths?.dataDir) return;
    try {
      await revealItemInDir(appPaths.dataDir);
    } catch (_) {}
  }
</script>

<div class="settings-panel">
  <div class="settings-header">
    <h1>Ayarlar</h1>
    <p class="subtitle">Uygulama tercihleri ve güvenlik ayarları</p>
  </div>

  <PasswordSettings />

  <div class="settings-section">
    <h2>Oturum Güvenliği</h2>
    <div class="field">
      <label for="auto-lock">Otomatik Kilit (dakika)</label>
      <select
        id="auto-lock"
        value={settings.auto_lock_minutes}
        disabled={savingSettings}
        onchange={async (e) => {
          const minutes = parseInt(e.currentTarget.value, 10);
          const msg = minutes === 0
            ? 'Otomatik kilit devre dışı.'
            : `Otomatik kilit ${minutes} dakikaya ayarlandı.`;
          await updateSettingsField({ auto_lock_minutes: minutes }, msg);
        }}
      >
        <option value={0}>Kapalı</option>
        <option value={5}>5 dakika</option>
        <option value={15}>15 dakika</option>
        <option value={30}>30 dakika</option>
        <option value={60}>60 dakika</option>
      </select>
      <p class="field-hint">Hareketsizlik süresi sonunda uygulama otomatik kilitlenir.</p>
    </div>
  </div>

  <div class="settings-section">
    <h2>Veri Konumu</h2>
    <p class="field-hint section-hint">Tüm veriler yerel olarak şifreli saklanır. Denetim logları oturum açıldıktan sonra şifrelenir.</p>
    {#if appPaths}
      <div class="path-list">
        <div class="path-row">
          <span class="path-label">Veri klasörü</span>
          <code class="path-value">{appPaths.dataDir}</code>
        </div>
        <div class="path-row">
          <span class="path-label">Denetim logu</span>
          <code class="path-value">{appPaths.auditLogPath}</code>
        </div>
      </div>
      <button type="button" class="path-open-btn" onclick={openDataFolder}>Veri Klasörünü Aç</button>
    {/if}
  </div>

  <div class="settings-section">
    <h2>Gizlilik ve Arşiv</h2>
    <div class="toggle-row">
      <div>
        <span class="toggle-label">Kişisel Karar Arşivi</span>
        <p class="toggle-desc">Kendi PDF kararlarınızı yükleyip arama yapın (KVKK onayı gerekir).</p>
      </div>
      <label class="switch">
        <input
          type="checkbox"
          checked={settings.personal_archive_enabled}
          onchange={async (e) => {
            const enabled = e.currentTarget.checked;
            const msg = enabled
              ? 'Kişisel arşiv etkinleştirildi.'
              : 'Kişisel arşiv devre dışı bırakıldı.';
            const ok = await updateSettingsField({ personal_archive_enabled: enabled }, msg);
            if (!ok) e.currentTarget.checked = settings.personal_archive_enabled;
          }}
          disabled={savingSettings}
        />
        <span class="slider"></span>
      </label>
    </div>
    {#if settingsMessage}
      <div class="message" class:error={settingsError} class:success={!settingsError}>
        {settingsMessage}
      </div>
    {/if}
  </div>

  <AiInfraSettings {settings} {savingSettings} onmodelchange={handleModelChange} />

  <CloudWebSettings />

  <BackupSettings {onlock} />

  <UpdaterSettings />

  <div class="settings-section">
    <h2>Uygulama Hakkında</h2>
    <div class="about-info">
      <div class="about-row">
        <span class="about-label">Uygulama</span>
        <span>Kukla v{appVersion}</span>
      </div>
      <div class="about-row">
        <span class="about-label">Amaç</span>
        <span>İçtihat Arama Asistanı</span>
      </div>
      <div class="about-row">
        <span class="about-label">Veri Depolama</span>
        <span>Yerel (şifrelenmiş)</span>
      </div>
    </div>
  </div>
</div>

<style>
  .settings-panel {
    padding: 32px;
    max-width: 520px;
    overflow-y: auto;
    height: 100%;
  }

  .settings-header {
    margin-bottom: 32px;
  }

  h1 {
    font-size: 22px;
    font-weight: 700;
    margin-bottom: 6px;
  }

  .subtitle {
    color: var(--text-secondary);
    font-size: 14px;
  }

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

  .about-info {
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .about-row {
    display: flex;
    justify-content: space-between;
    padding: 12px 16px;
    font-size: 14px;
  }

  .about-row + .about-row {
    border-top: 1px solid var(--border);
  }

  .about-label {
    color: var(--text-muted);
  }

  .toggle-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 16px;
  }

  .toggle-label {
    font-size: 14px;
    font-weight: 600;
    display: block;
    margin-bottom: 4px;
  }

  .toggle-desc {
    font-size: 12px;
    color: var(--text-muted);
    margin: 0;
  }

  .switch {
    position: relative;
    display: inline-block;
    width: 44px;
    height: 24px;
    flex-shrink: 0;
  }

  .switch input {
    opacity: 0;
    width: 0;
    height: 0;
  }

  .slider {
    position: absolute;
    cursor: pointer;
    inset: 0;
    background: var(--bg-tertiary);
    border-radius: 24px;
    transition: 0.2s;
  }

  .slider::before {
    position: absolute;
    content: '';
    height: 18px;
    width: 18px;
    left: 3px;
    bottom: 3px;
    background: white;
    border-radius: 50%;
    transition: 0.2s;
  }

  .switch input:checked + .slider {
    background: var(--accent);
  }

  .switch input:checked + .slider::before {
    transform: translateX(20px);
  }

  .path-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-bottom: 12px;
  }

  .path-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .path-label {
    font-size: 11px;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  .path-value {
    font-size: 12px;
    color: var(--text-secondary);
    word-break: break-all;
    background: var(--bg-tertiary);
    padding: 8px 10px;
    border-radius: var(--radius);
  }

  .path-open-btn {
    background: var(--bg-tertiary);
    color: var(--text-secondary);
    padding: 8px 14px;
    border-radius: var(--radius);
    font-size: 13px;
    font-weight: 500;
  }

  .path-open-btn:hover {
    background: var(--accent-muted);
    color: var(--accent);
  }
</style>
