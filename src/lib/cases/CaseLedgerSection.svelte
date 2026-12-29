<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { folderId } = $props();

  let entries = $state([]);
  let summary = $state({ total_expense_tl: 0, total_income_tl: 0, balance_tl: 0 });
  let entryDate = $state(new Date().toISOString().slice(0, 10));
  let category = $state('harc');
  let direction = $state('gider');
  let amountTl = $state('');
  let description = $state('');
  let exportFormat = $state('pdf');
  let clientReport = $state('');
  let timelineData = $state(null);
  let msg = $state('');
  let error = $state('');

  const fmt = (n) => new Intl.NumberFormat('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n || 0);

  async function loadLedger() {
    error = '';
    try {
      const res = await invoke('list_case_expenses_cmd', { folderId });
      entries = res.entries || [];
      summary = res.summary || summary;
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  $effect(() => {
    const _id = folderId;
    clientReport = '';
    timelineData = null;
    loadLedger();
  });

  async function addEntry() {
    const amt = Number(amountTl);
    if (!amt || amt <= 0) {
      error = 'Pozitif bir tutar girin.';
      return;
    }
    error = '';
    try {
      await invoke('add_case_expense_cmd', {
        input: {
          folder_id: folderId,
          entry_date: entryDate,
          category,
          direction,
          amount_tl: amt,
          description: description.trim(),
        },
      });
      amountTl = '';
      description = '';
      await loadLedger();
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  async function removeEntry(id) {
    try {
      await invoke('delete_case_expense_cmd', { id });
      await loadLedger();
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  async function exportLedger() {
    msg = '';
    error = '';
    try {
      const path = await invoke('export_case_ledger_cmd', { folderId, format: exportFormat });
      msg = `Masraf defteri kaydedildi: ${path}`;
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  async function makeClientReport() {
    error = '';
    try {
      clientReport = await invoke('generate_client_status_report_cmd', { folderId });
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  async function makeTimeline() {
    error = '';
    try {
      timelineData = await invoke('generate_case_timeline_cmd', { folderId });
    } catch (e) {
      error = formatInvokeError(e);
    }
  }

  async function copyText(text, label) {
    try {
      await navigator.clipboard.writeText(text);
      msg = `${label} kopyalandı.`;
    } catch (_) {}
  }
</script>

<div class="ledger-wrap">
  {#if error}<div class="err-box">{error}</div>{/if}
  {#if msg}<div class="ok-box">{msg}</div>{/if}

  <div class="stats">
    <div class="stat"><span class="lbl">Toplam Avans/Tahsilat</span><strong class="inc">{fmt(summary.total_income_tl)} TL</strong></div>
    <div class="stat"><span class="lbl">Toplam Masraf/Harç</span><strong class="exp">{fmt(summary.total_expense_tl)} TL</strong></div>
    <div class="stat"><span class="lbl">Kalan Bakiye</span><strong>{fmt(summary.balance_tl)} TL</strong></div>
  </div>

  <div class="card">
    <div class="card-head">
      <h3>Masraf / Avans Kaydı</h3>
      <div class="exp-row">
        <select bind:value={exportFormat}>
          <option value="pdf">PDF</option>
          <option value="docx">DOCX</option>
          <option value="txt">TXT</option>
          <option value="udf">UDF</option>
        </select>
        <button type="button" class="sec-btn" onclick={exportLedger}>Defteri Dışa Aktar</button>
      </div>
    </div>
    <div class="form-row">
      <input type="date" bind:value={entryDate} />
      <select bind:value={category}>
        <option value="harc">Harç</option>
        <option value="bilirkisi">Bilirkişi</option>
        <option value="tebligat">Tebligat</option>
        <option value="masraf">Masraf</option>
        <option value="avans">Avans</option>
        <option value="tahsilat">Tahsilat</option>
      </select>
      <select bind:value={direction}>
        <option value="gider">Gider (-)</option>
        <option value="gelir">Gelir (+)</option>
      </select>
      <input type="number" min="0" step="0.01" bind:value={amountTl} placeholder="Tutar (TL)" />
      <input type="text" bind:value={description} placeholder="Açıklama" />
      <button type="button" class="primary-btn" onclick={addEntry}>Ekle</button>
    </div>
    {#if entries.length > 0}
      <div class="list">
        {#each entries as e}
          <div class="row-item">
            <span><strong>{e.entry_date}</strong> · {e.category} · {e.description || '-'}</span>
            <span class="right">
              <strong class={e.direction === 'gelir' ? 'inc' : 'exp'}>
                {e.direction === 'gelir' ? '+' : '-'}{fmt(e.amount_tl)} TL
              </strong>
              <button type="button" class="del-btn" onclick={() => removeEntry(e.id)}>Sil</button>
            </span>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  <div class="action-bar">
    <button type="button" class="sec-btn" onclick={makeClientReport}>Müvekkil Durum Özeti Üret</button>
    <button type="button" class="sec-btn" onclick={makeTimeline}>Olay Kronolojisi & Delil Listesi</button>
  </div>

  {#if clientReport}
    <div class="card">
      <div class="card-head">
        <h3>Müvekkil Durum Özeti</h3>
        <button type="button" class="sec-btn" onclick={() => copyText(clientReport, 'Durum özeti')}>Kopyala</button>
      </div>
      <pre class="report">{clientReport}</pre>
    </div>
  {/if}

  {#if timelineData}
    <div class="card">
      <h3>Olay Kronolojisi ({timelineData.timeline.length})</h3>
      {#each timelineData.timeline as ev}
        <div class="tl-item"><strong>{ev.date}</strong> · {ev.event} <span class="src">({ev.source})</span></div>
      {/each}
      <h3 class="mt">Delil ve Ekler Listesi ({timelineData.evidence.length})</h3>
      {#each timelineData.evidence as item}
        <div class="tl-item"><strong>{item.code}:</strong> {item.label} — <span class="src">{item.basis}</span></div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .ledger-wrap { display: flex; flex-direction: column; gap: 14px; }
  .stats { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px; }
  .stat { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px; display: flex; flex-direction: column; gap: 4px; }
  .lbl { font-size: 11px; color: var(--text-muted); }
  .inc { color: #4ade80; }
  .exp { color: #f87171; }
  .card { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px; display: flex; flex-direction: column; gap: 10px; }
  .card-head { display: flex; justify-content: space-between; align-items: center; gap: 8px; flex-wrap: wrap; }
  h3 { font-size: 13px; text-transform: uppercase; color: var(--text-secondary); margin: 0; }
  .mt { margin-top: 8px; }
  .form-row, .exp-row, .action-bar { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  input, select { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 6px 8px; font-size: 12px; }
  .primary-btn { background: var(--accent); color: #fff; padding: 6px 14px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .sec-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 6px 12px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .del-btn { background: transparent; color: var(--danger); font-size: 11px; }
  .list { display: flex; flex-direction: column; gap: 6px; }
  .row-item { display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 6px 8px; background: var(--bg-primary); border-radius: var(--radius); font-size: 12px; }
  .right { display: flex; gap: 10px; align-items: center; }
  .report { white-space: pre-wrap; font-family: inherit; font-size: 12.5px; background: var(--bg-primary); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px; margin: 0; }
  .tl-item { font-size: 12px; padding: 4px 0; border-bottom: 1px solid var(--border); }
  .src { color: var(--text-muted); }
  .err-box { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 8px 10px; border-radius: var(--radius); font-size: 12px; }
  .ok-box { background: rgba(34, 197, 94, 0.12); color: #4ade80; padding: 8px 10px; border-radius: var(--radius); font-size: 12px; }
</style>
