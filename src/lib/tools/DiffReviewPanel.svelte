<script>
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { formatInvokeError } from '../formatters.js';

  let leftText = $state('');
  let rightText = $state('');
  let diffResult = $state(null);
  let reviewMode = $state('sozlesme');
  let riskResult = $state(null);
  let busy = $state(false);
  let error = $state('');

  const FILE_EXTS = ['pdf', 'docx', 'txt', 'md', 'udf', 'png', 'jpg', 'jpeg'];

  async function pickFile(side) {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Belgeler & Görseller', extensions: FILE_EXTS }],
    });
    if (!selected || Array.isArray(selected)) return;
    busy = true;
    error = '';
    try {
      const res = await invoke('compare_documents', {
        leftText: side === 'left' ? null : leftText,
        leftPath: side === 'left' ? selected : null,
        rightText: side === 'right' ? null : rightText,
        rightPath: side === 'right' ? selected : null,
      });
      if (side === 'left') {
        leftText = res.lines.filter((l) => l.op !== 'added').map((l) => l.text).join('\n');
      } else {
        rightText = res.lines.filter((l) => l.op !== 'removed').map((l) => l.text).join('\n');
      }
      diffResult = res;
    } catch (e) {
      error = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }

  async function runDiff() {
    busy = true;
    error = '';
    try {
      diffResult = await invoke('compare_documents', {
        leftText,
        leftPath: null,
        rightText,
        rightPath: null,
      });
    } catch (e) {
      error = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }

  async function runRiskReview() {
    const target = rightText.trim() || leftText.trim();
    if (!target) {
      error = 'Risk analizi için metin girin.';
      return;
    }
    busy = true;
    error = '';
    try {
      riskResult = await invoke('analyze_document_risks', {
        text: target,
        mode: reviewMode,
        requestId: null,
      });
    } catch (e) {
      error = formatInvokeError(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="diff-review">
  <h1>Belge Karşılaştırma & Risk İnceleme</h1>
  <p class="subtitle">İki metni/dosyayı satır bazlı karşılaştırın veya sözleşme / bilirkişi raporu risklerini tarayın.</p>

  {#if error}
    <div class="err-box">{error}</div>
  {/if}

  <div class="two-col">
    <div class="col">
      <div class="col-head">
        <span>Eski / Kaynak Metin</span>
        <button type="button" class="mini-btn" onclick={() => pickFile('left')}>Dosya Seç</button>
      </div>
      <textarea rows="8" bind:value={leftText} placeholder="İlk metni yapıştırın veya dosya seçin..."></textarea>
    </div>
    <div class="col">
      <div class="col-head">
        <span>Yeni / İncelenecek Metin</span>
        <button type="button" class="mini-btn" onclick={() => pickFile('right')}>Dosya Seç</button>
      </div>
      <textarea rows="8" bind:value={rightText} placeholder="İkinci metni yapıştırın veya dosya seçin..."></textarea>
    </div>
  </div>

  <div class="actions">
    <button type="button" class="primary-btn" disabled={busy} onclick={runDiff}>Karşılaştır</button>
    <select bind:value={reviewMode}>
      <option value="sozlesme">Sözleşme Risk Analizi</option>
      <option value="bilirkisi">Bilirkişi Raporu İncelemesi</option>
    </select>
    <button type="button" class="secondary-btn" disabled={busy} onclick={runRiskReview}>
      {busy ? 'İnceleniyor...' : 'YZ Risk Analizi'}
    </button>
  </div>

  {#if diffResult}
    <div class="panel">
      <div class="diff-stats">
        <span class="add">+{diffResult.added} eklendi</span>
        <span class="rem">-{diffResult.removed} silindi</span>
        <span>{diffResult.unchanged} aynı</span>
        {#if diffResult.truncated}<span class="warn">(ilk 1500 satır)</span>{/if}
      </div>
      <div class="diff-lines">
        {#each diffResult.lines as line}
          <div class="dline" class:added={line.op === 'added'} class:removed={line.op === 'removed'}>
            <span class="sym">{line.op === 'added' ? '+' : line.op === 'removed' ? '-' : ' '}</span>
            <span>{line.text || ' '}</span>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  {#if riskResult}
    <div class="panel">
      <h3>{riskResult.mode === 'bilirkisi' ? 'Bilirkişi Raporu Bulguları' : 'Sözleşme Risk Bulguları'}</h3>
      <p class="summary">{riskResult.summary}</p>
      {#each riskResult.findings as f}
        <div class="finding {f.risk_level}">
          <div class="f-head">
            <strong>{f.clause}</strong>
            <span class="badge">{f.risk_level}</span>
          </div>
          <p>{f.explanation}</p>
          <p class="sug"><strong>Öneri:</strong> {f.suggestion}</p>
        </div>
      {/each}
      <p class="disc">{riskResult.disclaimer}</p>
    </div>
  {/if}
</div>

<style>
  .diff-review { padding: 24px 28px; display: flex; flex-direction: column; gap: 14px; }
  h1 { font-size: 20px; margin: 0; }
  h3 { font-size: 14px; margin: 0 0 8px; }
  .subtitle { font-size: 13px; color: var(--text-secondary); margin: 0; }
  .err-box { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 10px; border-radius: var(--radius); font-size: 13px; }
  .two-col { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .col { display: flex; flex-direction: column; gap: 6px; }
  .col-head { display: flex; justify-content: space-between; align-items: center; font-size: 12px; color: var(--text-secondary); }
  textarea { width: 100%; background: var(--bg-secondary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 10px; font-size: 13px; resize: vertical; }
  .actions { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  select { background: var(--bg-secondary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 7px 10px; font-size: 13px; }
  .primary-btn { background: var(--accent); color: #fff; padding: 7px 16px; border-radius: var(--radius); font-size: 13px; font-weight: 600; }
  .secondary-btn, .mini-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 7px 12px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .mini-btn { padding: 4px 8px; font-size: 11px; }
  .panel { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px; display: flex; flex-direction: column; gap: 8px; }
  .diff-stats { display: flex; gap: 12px; font-size: 12px; font-weight: 600; }
  .diff-stats .add { color: #4ade80; }
  .diff-stats .rem { color: #f87171; }
  .diff-stats .warn { color: #facc15; }
  .diff-lines { max-height: 300px; overflow-y: auto; font-family: monospace; font-size: 12px; background: var(--bg-primary); border-radius: var(--radius); padding: 6px; }
  .dline { display: flex; gap: 8px; padding: 1px 6px; white-space: pre-wrap; }
  .dline.added { background: rgba(34, 197, 94, 0.14); color: #86efac; }
  .dline.removed { background: rgba(239, 68, 68, 0.14); color: #fca5a5; }
  .sym { width: 12px; flex-shrink: 0; }
  .summary { font-size: 13px; color: var(--text-secondary); margin: 0; }
  .finding { background: var(--bg-primary); border: 1px solid var(--border); border-left: 3px solid var(--accent); border-radius: var(--radius); padding: 10px; font-size: 12px; }
  .finding.yuksek { border-left-color: #ef4444; }
  .finding.orta { border-left-color: #eab308; }
  .f-head { display: flex; justify-content: space-between; margin-bottom: 4px; }
  .badge { text-transform: uppercase; font-size: 10px; padding: 2px 6px; border-radius: 4px; background: var(--bg-tertiary); }
  .sug { color: #4ade80; margin: 4px 0 0; }
  .disc { font-size: 11px; color: var(--text-muted); font-style: italic; margin: 0; }
</style>
