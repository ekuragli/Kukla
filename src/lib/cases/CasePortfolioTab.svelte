<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { folder } = $props();

  let subtab = $state('playbook');
  let busy = $state(false);
  let error = $state('');
  let okMsg = $state('');

  // Sözleşme Playbook & Track Changes
  let docTitle = $state('Sözleşme İnceleme Notu');
  let originalText = $state('');
  let revisedText = $state('');
  let partyRole = $state('genel');
  let counterpartyMerchant = $state(false);
  let playbookResult = $state(null);

  // İcra Portföyü & TBK m. 100
  let files = $state([]);
  let selectedId = $state(null);
  let cockpit = $state(null);
  let fileNo = $state('');
  let debtorName = $state('');
  let trackingKind = $state('ilamsiz');
  let stage = $state('kesinlesti');
  let principalTl = $state('100000');
  let openingIntTl = $state('0');
  let expensesTl = $state('5000');
  let interestPct = $state('24');
  let trackingDate = $state('2026-01-01');
  let serviceDate = $state('');
  let objectionDate = $state('');
  let seizureDate = $state('');
  let notice89Date = $state('');
  let hasSalary = $state(false);
  let payDate = $state('');
  let payAmount = $state('');
  let payNote = $state('');

  const n0 = (v) => {
    const n = Number(String(v).trim().replace(',', '.'));
    return Number.isFinite(n) ? n : 0;
  };

  async function loadFiles() {
    try {
      files = await invoke('list_enforcement_files_cmd', { folderId: folder.id });
      if (files.length > 0 && !selectedId) {
        selectedId = files[0].id;
        await loadCockpit(selectedId);
      }
    } catch (e) { error = formatInvokeError(e); }
  }

  $effect(() => {
    const _id = folder.id;
    selectedId = null;
    cockpit = null;
    loadFiles();
  });

  async function runPlaybook() {
    busy = true; error = ''; okMsg = '';
    try {
      playbookResult = await invoke('audit_contract_playbook_cmd', {
        input: {
          contract_text: originalText,
          party_role: partyRole,
          is_counterparty_merchant: counterpartyMerchant,
          custom_rules: [],
        },
      });
      if (!revisedText.trim()) revisedText = originalText;
    } catch (e) { error = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function exportRedlineDocx() {
    busy = true; error = ''; okMsg = '';
    try {
      const res = await invoke('export_redline_docx_cmd', {
        title: docTitle.trim() || folder.title,
        author: 'Kukla Avukat',
        originalText,
        revisedText: revisedText || originalText,
        comments: playbookResult?.suggested_comments ?? [],
      });
      okMsg = `Track Changes DOCX kaydedildi: ${res.output_path} (+${res.insertions} ekleme, -${res.deletions} silme, ${res.comments_count} yorum)`;
    } catch (e) { error = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function saveEnforcementFile() {
    if (!fileNo.trim() || !debtorName.trim()) { error = 'İcra dosya no ve borçlu adı zorunludur.'; return; }
    busy = true; error = ''; okMsg = '';
    try {
      const id = await invoke('upsert_enforcement_file_cmd', {
        folderId: folder.id,
        fileId: null,
        input: {
          file_no: fileNo.trim(),
          debtor_name: debtorName.trim(),
          tracking_kind: trackingKind,
          stage,
          principal_tl: n0(principalTl),
          opening_interest_tl: n0(openingIntTl),
          expenses_and_fees_tl: n0(expensesTl),
          annual_interest_percent: n0(interestPct),
          tracking_date: trackingDate,
          service_date: serviceDate || null,
          objection_date: objectionDate || null,
          seizure_date: seizureDate || null,
          third_party_notice_date: notice89Date || null,
          has_salary_garnishment: hasSalary,
        },
      });
      fileNo = ''; debtorName = '';
      await loadFiles();
      selectedId = id;
      await loadCockpit(id);
      okMsg = 'İcra dosyası kaydedildi.';
    } catch (e) { error = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function loadCockpit(id) {
    selectedId = id; error = '';
    try {
      cockpit = await invoke('compute_enforcement_cockpit_cmd', { fileId: id, asOfDate: null });
    } catch (e) { error = formatInvokeError(e); }
  }

  async function addPayment() {
    if (!selectedId || !payDate || n0(payAmount) <= 0) return;
    busy = true; error = ''; okMsg = '';
    try {
      await invoke('add_enforcement_payment_cmd', {
        fileId: selectedId,
        paymentDate: payDate,
        amountTl: n0(payAmount),
        note: payNote.trim(),
      });
      payAmount = ''; payNote = '';
      await loadCockpit(selectedId);
      okMsg = 'Kısmi ödeme TBK m. 100 kapak hesabına işlendi.';
    } catch (e) { error = formatInvokeError(e); }
    finally { busy = false; }
  }
</script>

<div class="portfolio-tab">
  <div class="sub-nav">
    <button type="button" class:active={subtab === 'playbook'} onclick={() => { subtab = 'playbook'; }}>Sözleşme Playbook & Track Changes</button>
    <button type="button" class:active={subtab === 'enforcement'} onclick={() => { subtab = 'enforcement'; }}>İcra Yaşam Döngüsü & TBK 100</button>
  </div>

  {#if error}<div class="err-box">{error}</div>{/if}
  {#if okMsg}<div class="ok-box">{okMsg}</div>{/if}

  {#if subtab === 'playbook'}
    <section class="panel">
      <h3>Sözleşme Müzakere Playbook'u & Gerçek Word Track Changes (.docx)</h3>
      <div class="grid">
        <label>Belge Başlığı <input type="text" bind:value={docTitle} /></label>
        <label>Taraf Rolü
          <select bind:value={partyRole}>
            <option value="genel">Genel</option>
            <option value="alici">Alıcı</option>
            <option value="satici">Satıcı</option>
            <option value="kiraci">Kiracı</option>
            <option value="kiraya_veren">Kiraya Veren</option>
            <option value="isci">İşçi</option>
            <option value="isveren">İşveren</option>
          </select>
        </label>
        <label class="chk"><input type="checkbox" bind:checked={counterpartyMerchant} /> Karşı taraf tacir (HMK 17 / TTK 18/2)</label>
      </div>
      <div class="two-col">
        <label>Orijinal Sözleşme Metni <textarea rows="6" bind:value={originalText} placeholder="Karşı taraftan gelen metni yapıştırın..."></textarea></label>
        <label>Revize Önerilen Metin (Track Changes) <textarea rows="6" bind:value={revisedText} placeholder="Düzeltilmiş metni yazın..."></textarea></label>
      </div>
      <div class="row">
        <button type="button" class="primary-btn" disabled={busy || !originalText.trim()} onclick={runPlaybook}>1. Emredici Hukuk Taraması</button>
        <button type="button" class="sec-btn" disabled={busy || !originalText.trim()} onclick={exportRedlineDocx}>2. Track Changes .docx İndir</button>
      </div>
      {#if playbookResult}
        <div class="result-card">
          <div class="badge-row">
            <span class="badge" class:bad={playbookResult.risk_score >= 50} class:warn={playbookResult.risk_score >= 20 && playbookResult.risk_score < 50} class:ok={playbookResult.risk_score < 20}>
              Risk Skoru: {playbookResult.risk_score}/100 ({playbookResult.critical_count} Kritik)
            </span>
          </div>
          {#if playbookResult.findings.length === 0}
            <p class="empty">Seçili kurallar kapsamında kritik risk tespit edilmedi.</p>
          {:else}
            {#each playbookResult.findings as f}
              <div class="finding" class:crit={f.severity === 'kritik'}>
                <strong>[{f.severity.toUpperCase()}] {f.statute} — {f.title}</strong>
                <div class="quote">“{f.quote}”</div>
                <div>{f.risk_explanation}</div>
                <div class="fallback">Önerilen yedek madde: {f.suggested_fallback}</div>
              </div>
            {/each}
          {/if}
        </div>
      {/if}
    </section>
  {:else}
    <section class="panel">
      <h3>İcra Takip Dosyası Ekle (İİK 67/68/78/89/106/356)</h3>
      <div class="grid">
        <label>Dosya No <input type="text" bind:value={fileNo} placeholder="2026/4412 E." /></label>
        <label>Borçlu <input type="text" bind:value={debtorName} placeholder="Ad Soyad / Ünvan" /></label>
        <label>Takip Türü
          <select bind:value={trackingKind}>
            <option value="ilamsiz">İlamsız</option>
            <option value="kambiyo">Kambiyo</option>
            <option value="ilamli">İlamlı</option>
            <option value="kira_tahliye">Kira / Tahliye</option>
          </select>
        </label>
        <label>Aşama
          <select bind:value={stage}>
            <option value="takip_acildi">Takip Açıldı</option>
            <option value="odeme_emri_teblig">Ödeme Emri Tebliğ</option>
            <option value="itiraz_edildi">İtiraz Edildi</option>
            <option value="kesinlesti">Kesinleşti</option>
            <option value="haciz_uygulandi">Haciz Uygulandı</option>
            <option value="satis_asamasinda">Satış Aşamasında</option>
            <option value="tahsil_kapandi">Tahsil / Kapalı</option>
          </select>
        </label>
        <label>Asıl Alacak (TL) <input type="number" bind:value={principalTl} /></label>
        <label>Açılış Faizi (TL) <input type="number" bind:value={openingIntTl} /></label>
        <label>Masraf & Harç (TL) <input type="number" bind:value={expensesTl} /></label>
        <label>Yıllık Faiz (%) <input type="number" bind:value={interestPct} /></label>
        <label>Takip Tarihi <input type="date" bind:value={trackingDate} /></label>
        <label>Tebliğ Tarihi <input type="date" bind:value={serviceDate} /></label>
        <label>İtiraz Tarihi <input type="date" bind:value={objectionDate} /></label>
        <label>Haciz Tarihi <input type="date" bind:value={seizureDate} /></label>
        <label>İİK 89/1 Tarihi <input type="date" bind:value={notice89Date} /></label>
      </div>
      <div class="row">
        <label class="chk"><input type="checkbox" bind:checked={hasSalary} /> Maaş haczi var (İİK m. 356)</label>
        <button type="button" class="primary-btn" disabled={busy} onclick={saveEnforcementFile}>Dosyayı Kaydet</button>
      </div>
    </section>

    {#if files.length > 0}
      <section class="panel">
        <div class="row">
          {#each files as f}
            <button type="button" class="chip" class:active={selectedId === f.id} onclick={() => loadCockpit(f.id)}>
              {f.input.file_no} · {f.input.debtor_name}
            </button>
          {/each}
        </div>
        {#if cockpit}
          <div class="result-card">
            <p><strong>Aşama:</strong> {cockpit.lifecycle.stage_label} · <strong>{cockpit.tbk100.tbk100_summary}</strong></p>
            {#each cockpit.lifecycle.alerts as a}
              <div class="alert-line" class:crit={a.severity === 'kritik'}>
                <strong>{a.statute} — {a.title}</strong> ({a.due_date}, {a.days_left} gün): {a.action}
              </div>
            {/each}
            <div class="row pay-row">
              <input type="date" bind:value={payDate} />
              <input type="number" bind:value={payAmount} placeholder="Ödeme (TL)" />
              <input type="text" bind:value={payNote} placeholder="Açıklama" />
              <button type="button" class="sec-btn" disabled={busy} onclick={addPayment}>Kısmi Ödeme İşle</button>
            </div>
            <table class="tbl">
              <thead><tr><th>Tarih</th><th>Olay</th><th>Gün</th><th>İş. Faiz</th><th>Ödeme</th><th>Masraf</th><th>Faiz</th><th>Anapara</th><th>Kalan</th></tr></thead>
              <tbody>
                {#each cockpit.tbk100.rows as r}
                  <tr>
                    <td>{r.date}</td><td>{r.event}</td><td>{r.days_elapsed}</td>
                    <td>{r.accrued_interest_tl.toFixed(2)}</td><td>{r.payment_tl.toFixed(2)}</td>
                    <td>{r.applied_to_expenses_tl.toFixed(2)}</td><td>{r.applied_to_interest_tl.toFixed(2)}</td>
                    <td>{r.applied_to_principal_tl.toFixed(2)}</td><td><strong>{r.remaining_total_tl.toFixed(2)}</strong></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </section>
    {/if}
  {/if}
</div>

<style>
  .portfolio-tab { display: flex; flex-direction: column; gap: 10px; }
  .sub-nav { display: flex; gap: 6px; flex-wrap: wrap; }
  .sub-nav button, .chip { background: var(--bg-secondary); border: 1px solid var(--border); color: var(--text-secondary); padding: 5px 10px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .sub-nav button.active, .chip.active { border-color: var(--accent); color: var(--accent); background: var(--accent-muted); }
  .panel { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px; display: flex; flex-direction: column; gap: 8px; }
  h3 { font-size: 13px; margin: 0; color: var(--text-secondary); text-transform: uppercase; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(155px, 1fr)); gap: 8px; align-items: end; }
  .two-col { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 11.5px; color: var(--text-muted); }
  label.chk { flex-direction: row; align-items: center; gap: 6px; color: var(--text-primary); }
  input, select, textarea { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 6px 8px; font-size: 12.5px; }
  textarea { resize: vertical; width: 100%; }
  .row, .badge-row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .pay-row { margin-top: 6px; }
  .primary-btn { background: var(--accent); color: #fff; padding: 6px 12px; border-radius: var(--radius); font-size: 12.5px; font-weight: 600; }
  .sec-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 6px 10px; border-radius: var(--radius); font-size: 12px; }
  .result-card { background: var(--bg-primary); border: 1px solid var(--border); border-radius: var(--radius); padding: 10px; display: flex; flex-direction: column; gap: 6px; font-size: 12px; }
  .finding, .alert-line { border-left: 3px solid #facc15; background: rgba(234, 179, 8, 0.08); padding: 6px 8px; border-radius: 4px; }
  .finding.crit, .alert-line.crit { border-color: #ef4444; background: rgba(239, 68, 68, 0.1); }
  .quote { font-style: italic; color: var(--text-secondary); margin: 2px 0; }
  .fallback { color: #4ade80; margin-top: 2px; }
  .badge { font-size: 11px; padding: 2px 8px; border-radius: 4px; }
  .badge.ok { background: rgba(34, 197, 94, 0.16); color: #4ade80; }
  .badge.warn { background: rgba(234, 179, 8, 0.16); color: #facc15; }
  .badge.bad { background: rgba(239, 68, 68, 0.16); color: #f87171; }
  .err-box { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 8px; border-radius: var(--radius); font-size: 12.5px; }
  .ok-box { background: rgba(34, 197, 94, 0.12); color: #4ade80; padding: 8px; border-radius: var(--radius); font-size: 12.5px; }
  .tbl { width: 100%; border-collapse: collapse; font-size: 11.5px; }
  .tbl th, .tbl td { border-bottom: 1px solid var(--border); padding: 4px 6px; text-align: right; }
  .tbl th:first-child, .tbl td:first-child, .tbl th:nth-child(2), .tbl td:nth-child(2) { text-align: left; }
  .empty { color: var(--text-muted); margin: 0; }
</style>
