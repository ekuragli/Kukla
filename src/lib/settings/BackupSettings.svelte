<script>
  import { onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { formatInvokeError } from '../formatters.js';

  let { onlock = () => {} } = $props();

  let password = $state('');
  let busy = $state(false);
  let restoredPendingLock = $state(false);
  let msg = $state('');
  let isError = $state(false);
  let lockTimer = null;

  onDestroy(() => {
    if (lockTimer) clearTimeout(lockTimer);
  });

  async function createBackup() {
    if (password.length < 8) {
      isError = true;
      msg = 'Yedek parolası en az 8 karakter olmalıdır.';
      return;
    }
    const outputPath = await save({
      defaultPath: 'kukla-yedek.kukla-backup',
      filters: [{ name: 'Kukla Şifreli Yedek', extensions: ['kukla-backup'] }],
    });
    if (!outputPath) return;

    busy = true;
    msg = '';
    isError = false;
    try {
      const res = await invoke('create_encrypted_backup_cmd', { outputPath, password });
      msg = `Yedek oluşturuldu (${res.file_count} dosya): ${res.path}`;
      password = '';
    } catch (e) {
      isError = true;
      msg = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }

  async function restoreBackup() {
    if (password.length < 8) {
      isError = true;
      msg = 'Geri yükleme için yedek parolasını girin.';
      return;
    }
    const backupPath = await open({
      multiple: false,
      filters: [{ name: 'Kukla Şifreli Yedek', extensions: ['kukla-backup'] }],
    });
    if (!backupPath || Array.isArray(backupPath)) return;

    busy = true;
    msg = '';
    isError = false;
    try {
      const res = await invoke('restore_encrypted_backup_cmd', { backupPath, password });
      msg = `Yedek geri yüklendi (${res.file_count} dosya). Güvenlik için oturum kilitleniyor; yedeğin giriş parolasıyla tekrar giriş yapabilirsiniz.`;
      password = '';
      restoredPendingLock = true;
      lockTimer = setTimeout(() => {
        lockTimer = null;
        onlock();
      }, 1200);
    } catch (e) {
      isError = true;
      msg = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="settings-section">
  <h2>Şifreli Yedekleme (.kukla-backup)</h2>
  <p class="field-hint">
    Tüm veritabanı, vektör indeksi ve ayarlar Argon2id + ChaCha20-Poly1305 ile şifrelenerek taşınabilir tek dosyada saklanır.
  </p>
  <input
    type="password"
    class="pw-input"
    bind:value={password}
    placeholder="Yedek parolası (en az 8 karakter)"
    disabled={busy || restoredPendingLock}
  />
  <div class="btn-row">
    <button type="button" class="btn primary" disabled={busy || restoredPendingLock} onclick={createBackup}>
      Yedek Al
    </button>
    <button type="button" class="btn" disabled={busy || restoredPendingLock} onclick={restoreBackup}>
      Yedekten Geri Yükle
    </button>
  </div>
  {#if msg}
    <div class="msg" class:error={isError}>{msg}</div>
  {/if}
</div>

<style>
  .settings-section { margin-bottom: 32px; display: flex; flex-direction: column; gap: 10px; }
  h2 { font-size: 13px; font-weight: 600; color: var(--text-secondary); text-transform: uppercase; letter-spacing: 0.5px; margin: 0; }
  .field-hint { font-size: 12px; color: var(--text-muted); margin: 0; }
  .pw-input { padding: 8px 12px; border-radius: var(--radius); background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); font-size: 13px; }
  .btn-row { display: flex; gap: 8px; }
  .btn { padding: 8px 14px; border-radius: var(--radius); background: var(--bg-tertiary); color: var(--text-primary); font-size: 13px; font-weight: 600; }
  .btn.primary { background: var(--accent); color: #fff; }
  .btn:disabled { opacity: 0.5; }
  .msg { padding: 8px 12px; border-radius: var(--radius); font-size: 12px; background: rgba(34, 197, 94, 0.12); color: #4ade80; }
  .msg.error { background: rgba(239, 68, 68, 0.12); color: var(--danger); }
</style>
