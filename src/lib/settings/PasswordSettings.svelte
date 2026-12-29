<script>
  import { invoke } from '@tauri-apps/api/core';
  import {
    formatInvokeError,
    validatePasswordRules,
    computeStrength,
    strengthLabel,
    strengthColor,
  } from '../formatters.js';

  let currentPassword = $state('');
  let newPassword = $state('');
  let confirmPassword = $state('');
  let message = $state('');
  let isError = $state(false);
  let changing = $state(false);

  async function handleChangePassword(e) {
    e.preventDefault();
    message = '';
    isError = false;

    if (newPassword.trim().length === 0) {
      message = 'Yeni şifre boş olamaz.';
      isError = true;
      return;
    }
    const ruleErrors = validatePasswordRules(newPassword);
    if (ruleErrors.length > 0) {
      message = ruleErrors[0];
      isError = true;
      return;
    }
    if (newPassword !== confirmPassword) {
      message = 'Yeni şifreler eşleşmiyor.';
      isError = true;
      return;
    }

    changing = true;
    try {
      await invoke('auth_set_password', {
        currentPassword,
        newPassword,
      });
      try {
        await invoke('log_audit_event', { eventType: 'settings_change', details: 'password_changed' });
      } catch (_) {}
      message = 'Şifre başarıyla değiştirildi.';
      isError = false;
      currentPassword = '';
      newPassword = '';
      confirmPassword = '';
    } catch (err) {
      message = formatInvokeError(err) || 'Şifre değiştirilemedi.';
      isError = true;
    } finally {
      changing = false;
    }
  }
</script>

<div class="settings-section">
  <h2>Şifre Değiştir</h2>
  <form onsubmit={handleChangePassword}>
    <div class="field">
      <label for="current">Mevcut Şifre</label>
      <input
        id="current"
        type="password"
        bind:value={currentPassword}
        placeholder="Mevcut şifrenizi girin"
      />
    </div>
    <div class="field">
      <label for="new">Yeni Şifre</label>
      <input
        id="new"
        type="password"
        bind:value={newPassword}
        placeholder="En az 12 karakter"
      />
    </div>
    {#if newPassword.length > 0}
      {@const score = computeStrength(newPassword)}
      <div class="strength-meter">
        <div class="strength-bar" style="width: {score}%; background: {strengthColor(score)};"></div>
        <span class="strength-label" style="color: {strengthColor(score)};">
          {strengthLabel(score)} ({score}%)
        </span>
      </div>
    {/if}
    <div class="field">
      <label for="confirm">Yeni Şifre (Tekrar)</label>
      <input
        id="confirm"
        type="password"
        bind:value={confirmPassword}
        placeholder="Yeni şifrenizi tekrar girin"
      />
    </div>
    {#if message}
      <div class="message" class:error={isError} class:success={!isError}>
        {message}
      </div>
    {/if}
    <button type="submit" disabled={changing || !currentPassword || !newPassword || !confirmPassword}>
      {changing ? 'Değiştiriliyor...' : 'Şifreyi Değiştir'}
    </button>
  </form>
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

  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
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

  input {
    width: 100%;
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
  }

  .message.error {
    background: rgba(239, 68, 68, 0.1);
    color: var(--danger);
  }

  .message.success {
    background: rgba(34, 197, 94, 0.1);
    color: #4ade80;
  }

  .strength-meter {
    height: 6px;
    background: var(--bg-tertiary);
    border-radius: 3px;
    overflow: hidden;
    position: relative;
    margin-top: -4px;
  }

  .strength-bar {
    height: 100%;
    border-radius: 3px;
    transition: width 0.3s, background 0.3s;
  }

  .strength-label {
    font-size: 11px;
    font-weight: 600;
    margin-top: 4px;
    display: block;
  }
</style>
