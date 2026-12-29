<script>
  import { formatInvokeError } from '../formatters.js';
  import { check } from '@tauri-apps/plugin-updater';
  import { relaunch } from '@tauri-apps/plugin-process';

  let updateChecking = $state(false);
  let updateInstalling = $state(false);
  let updateMessage = $state('');
  let updateError = $state(false);
  let updateAvailable = $state(null);
  let downloadProgress = $state(0);
  let downloadTotal = $state(0);

  async function handleCheckUpdate() {
    updateChecking = true;
    updateMessage = '';
    updateError = false;
    updateAvailable = null;
    downloadProgress = 0;
    downloadTotal = 0;

    try {
      const update = await check();
      if (update) {
        updateAvailable = update;
        updateMessage = `Yeni sürüm mevcut: v${update.version}`;
      } else {
        updateMessage = 'Uygulama güncel.';
      }
    } catch (err) {
      updateError = true;
      updateMessage = formatInvokeError(err) || 'Güncelleme kontrol edilemedi.';
    } finally {
      updateChecking = false;
    }
  }

  async function handleInstallUpdate() {
    if (!updateAvailable) return;

    updateInstalling = true;
    updateMessage = 'Güncelleme indiriliyor...';
    updateError = false;
    downloadProgress = 0;
    downloadTotal = 0;

    try {
      await updateAvailable.downloadAndInstall((event) => {
        switch (event.event) {
          case 'Started':
            downloadTotal = event.data.contentLength ?? 0;
            break;
          case 'Progress':
            downloadProgress += event.data.chunkLength;
            break;
          case 'Finished':
            updateMessage = 'Güncelleme kuruluyor, uygulama yeniden başlatılacak...';
            break;
        }
      });
      await relaunch();
    } catch (err) {
      updateError = true;
      updateMessage = formatInvokeError(err) || 'Güncelleme kurulamadı.';
      updateInstalling = false;
    }
  }
</script>

<div class="settings-section">
  <h2>Güncellemeler</h2>
  <p class="field-hint section-hint">
    Güncellemeler imzalı paketlerle doğrulanır. İnternet bağlantısı gerektirir.
  </p>
  <div class="update-actions">
    <button
      type="button"
      disabled={updateChecking || updateInstalling}
      onclick={handleCheckUpdate}
    >
      {updateChecking ? 'Kontrol ediliyor...' : 'Güncellemeleri Kontrol Et'}
    </button>
    {#if updateAvailable}
      <button
        type="button"
        class="install-btn"
        disabled={updateInstalling}
        onclick={handleInstallUpdate}
      >
        {updateInstalling ? 'Kuruluyor...' : `v${updateAvailable.version} Kur`}
      </button>
    {/if}
  </div>
  {#if updateInstalling && downloadTotal > 0}
    <div class="progress-bar">
      <div
        class="progress-fill"
        style="width: {Math.min(100, (downloadProgress / downloadTotal) * 100)}%;"
      ></div>
    </div>
    <p class="field-hint">
      {Math.round((downloadProgress / downloadTotal) * 100)}% indirildi
    </p>
  {/if}
  {#if updateMessage}
    <div class="message" class:error={updateError} class:success={!updateError}>
      {updateMessage}
    </div>
  {/if}
  {#if updateAvailable?.body}
    <div class="update-notes">
      <p class="notes-title">Sürüm notları</p>
      <p class="notes-body">{updateAvailable.body}</p>
    </div>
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
  }

  button:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .update-actions {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .install-btn {
    background: #4ade80;
    color: #052e16;
  }

  .install-btn:hover:not(:disabled) {
    background: #22c55e;
  }

  .progress-bar {
    height: 6px;
    background: var(--bg-tertiary);
    border-radius: 3px;
    overflow: hidden;
    margin-top: 12px;
  }

  .progress-fill {
    height: 100%;
    background: var(--accent);
    border-radius: 3px;
    transition: width 0.2s;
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

  .update-notes {
    margin-top: 12px;
    padding: 12px 14px;
    background: var(--bg-secondary);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font-size: 13px;
  }

  .notes-title {
    font-weight: 600;
    margin: 0 0 6px;
    color: var(--text-secondary);
  }

  .notes-body {
    margin: 0;
    color: var(--text-primary);
    white-space: pre-wrap;
  }
</style>
