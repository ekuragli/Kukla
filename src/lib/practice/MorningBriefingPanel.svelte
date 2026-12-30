<script>
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { formatInvokeError } from '../formatters.js';

  let { onopencases = () => {} } = $props();

  let subtab = $state('briefing');
  let briefing = $state({ upcoming_deadlines: [], pending_directives: [], expiring_poas: [], unread_alert_count: 0, firm_archive_count: 0 });
  let msg = $state('');
  let err = $state('');
  let busy = $state(false);

  // Büro .udf arşivi
  let archiveQuery = $state('');
  let archiveHits = $state([]);
  let skeletonOut = $state('');

  // Menfaat çatışması
  let conflictName = $state('');
  let conflictId = $state('');
  let conflictReport = $state(null);

  // Vekaletname kasası
  let poas = $state([]);
  let poaClient = $state('');

  // Hızlı UETS süre hesaplayıcı
  let dlTrigger = $state('');
  let dlChannel = $state('uets');
  let dlTrack = $state('asliye_hukuk');
  let dlAmount = $state(2);
  let dlUnit = $state('weeks');
  let dlResult = $state(null);

  async function loadBriefing() {
    err = '';
    try {
      briefing = await invoke('get_morning_briefing_cmd');
    } catch (e) { err = formatInvokeError(e); }
  }

  async function loadPoas() {
    try { poas = (await invoke('list_poas_cmd', { folderId: null })) || []; } catch (_) {}
  }

  $effect(() => { loadBriefing(); loadPoas(); });

  async function calcQuickDeadline() {
    if (!dlTrigger) return;
    err = '';
    try {
      dlResult = await invoke('calc_procedural_deadline_cmd', {
        input: { trigger_date: dlTrigger, channel: dlChannel, track: dlTrack, amount: Number(dlAmount), unit: dlUnit },
      });
    } catch (e) { err = formatInvokeError(e); }
  }

  async function approveDirective(d) {
    try {
      const res = await invoke('approve_directive_cmd', { directiveId: d.id, finalDueDate: d.computed_due_date || null, titleOverride: null });
      msg = res.deadline_id ? 'Ara karar onaylandı ve dosya takvimine eklendi.' : 'Ara karar onaylandı.';
      await loadBriefing();
    } catch (e) { err = formatInvokeError(e); }
  }

  async function rejectDirective(id) {
    try {
      await invoke('reject_directive_cmd', { directiveId: id });
      await loadBriefing();
    } catch (e) { err = formatInvokeError(e); }
  }

  async function scanArchiveFolder() {
    const selected = await open({ directory: true, multiple: false, title: 'Büro .udf / Evrak Klasörünü Seç' });
    if (!selected) return;
    busy = true; err = ''; msg = '';
    try {
      const res = await invoke('scan_firm_archive_folder_cmd', { folderPath: String(selected) });
      msg = `Tarandı: ${res.scanned} · İndekslendi: ${res.indexed} · Değişmemiş: ${res.skipped} · Hata: ${res.errors}`;
      await loadBriefing();
    } catch (e) { err = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function searchArchive() {
    if (!archiveQuery.trim()) return;
    err = '';
    try {
      archiveHits = (await invoke('search_firm_archive_cmd', { query: archiveQuery.trim() })) || [];
    } catch (e) { err = formatInvokeError(e); }
  }

  async function skeletonize(docId) {
    err = '';
    try {
      const res = await invoke('skeletonize_document_cmd', { docId, fromFirmArchive: true });
      skeletonOut = res.skeleton_text;
      msg = `KVKK maskeli iskelet hazır (${res.masked_count} hassas öğe gizlendi).`;
    } catch (e) { err = formatInvokeError(e); }
  }

  async function runConflict() {
    if (!conflictName.trim() && !conflictId.trim()) return;
    err = '';
    try {
      conflictReport = await invoke('run_conflict_check_cmd', { queryName: conflictName.trim(), taxOrTckn: conflictId.trim() || null });
    } catch (e) { err = formatInvokeError(e); }
  }

  async function addPoa() {
    if (!poaClient.trim()) { err = 'Önce müvekkil adını yazın.'; return; }
    const file = await open({ multiple: false, filters: [{ name: 'Belgeler', extensions: ['pdf', 'udf', 'docx', 'png', 'jpg', 'jpeg', 'txt'] }] });
    if (!file) return;
    busy = true; err = ''; msg = '';
    try {
      await invoke('parse_and_save_poa_cmd', { folderId: null, clientName: poaClient.trim(), filePath: String(file) });
      poaClient = ''; msg = 'Vekaletname ayrıştırıldı; lütfen özel yetkileri kontrol edip onaylayın.';
      await loadPoas(); await loadBriefing();
    } catch (e) { err = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function verifyPoa(poa) {
    try {
      const flags = JSON.parse(poa.flags_json || '[]').map((f) => ({ ...f, verified: f.detected }));
      await invoke('verify_poa_cmd', { poaId: poa.id, flagsJson: JSON.stringify(flags) });
      msg = 'Vekaletname HMK m. 74 yetkileri onaylandı.';
      await loadPoas();
    } catch (e) { err = formatInvokeError(e); }
  }

  async function deletePoa(id) {
    try { await invoke('delete_poa_cmd', { poaId: id }); await loadPoas(); } catch (e) { err = formatInvokeError(e); }
  }
</script>

<div class="briefing-panel">
  <div class="top">
    <div>
      <h1>Sabah Brifingi</h1>
      <p class="sub">Kesin süre radarı, büro .udf hafızası, menfaat çatışması ve vekaletname kasası</p>
    </div>
    <button type="button" class="sec-btn" onclick={onopencases}>Dosyalarım</button>
  </div>

  <div class="tabs">
    <button type="button" class="tab" class:active={subtab === 'briefing'} onclick={() => subtab = 'briefing'}>
      Bugün ({briefing.pending_directives.length} onay)
    </button>
    <button type="button" class="tab" class:active={subtab === 'archive'} onclick={() => subtab = 'archive'}>
      Büro Arşivi ({briefing.firm_archive_count})
    </button>
    <button type="button" class="tab" class:active={subtab === 'conflict'} onclick={() => subtab = 'conflict'}>
      Menfaat Çatışması
    </button>
    <button type="button" class="tab" class:active={subtab === 'poa'} onclick={() => subtab = 'poa'}>
      Vekaletname ({poas.length})
    </button>
  </div>

  {#if msg}<div class="ok">{msg}</div>{/if}
  {#if err}<div class="err">{err}</div>{/if}

  {#if subtab === 'briefing'}
    <div class="grid-cards">
      <div class="stat"><span>Yaklaşan Süre (7g)</span><strong>{briefing.upcoming_deadlines.length}</strong></div>
      <div class="stat" class:warn={briefing.pending_directives.length > 0}><span>Onay Bekleyen</span><strong>{briefing.pending_directives.length}</strong></div>
      <div class="stat"><span>Süresi Dolan Vekalet</span><strong>{briefing.expiring_poas.length}</strong></div>
      <div class="stat"><span>Yeni İçtihat Alarmı</span><strong>{briefing.unread_alert_count}</strong></div>
    </div>

    <div class="card">
      <h3>UETS / Usul Süre Hesaplayıcı (Tebligat K. m.7/a &amp; Adli Tatil)</h3>
      <div class="row">
        <input type="date" bind:value={dlTrigger} />
        <select bind:value={dlChannel}>
          <option value="uets">UETS (+5 gün)</option>
          <option value="fiziki">Fiziki Tebliğ</option>
          <option value="tefhim">Tefhim (Duruşma)</option>
          <option value="ilanen">İlanen</option>
        </select>
        <select bind:value={dlTrack}>
          <option value="asliye_hukuk">Asliye Hukuk (HMK 104)</option>
          <option value="asliye_ticaret">Asliye Ticaret</option>
          <option value="is_mahkemesi">İş (Tatilde İşler)</option>
          <option value="icra">İcra (Tatilde İşler)</option>
          <option value="aile_nafaka">Nafaka (Tatilde İşler)</option>
          <option value="ceza">Ceza (CMK 331/4)</option>
          <option value="idare">İdare (İYUK 61)</option>
        </select>
        <input type="number" min="1" class="num" bind:value={dlAmount} />
        <select bind:value={dlUnit}>
          <option value="weeks">hafta</option>
          <option value="days">gün</option>
          <option value="months">ay</option>
        </select>
        <button type="button" class="pri-btn" onclick={calcQuickDeadline}>Hesapla</button>
      </div>
      {#if dlResult}
        <div class="dl-out">
          <strong>Son Gün: {dlResult.final_date}</strong> (Tebliğ: {dlResult.deemed_service_date}, Ham: {dlResult.raw_end_date})
          {#if dlResult.arife_warning}<div class="warn-txt">{dlResult.arife_warning}</div>{/if}
          {#if dlResult.holiday_table_warning}<div class="warn-txt">{dlResult.holiday_table_warning}</div>{/if}
          <ul>{#each dlResult.reasons as r}<li>{r}</li>{/each}</ul>
        </div>
      {/if}
    </div>

    <div class="card">
      <h3>Onay Bekleyen Ara Kararlar</h3>
      {#if briefing.pending_directives.length === 0}
        <p class="muted">Onay bekleyen ara karar yok. Dava klasöründen .udf/PDF zapt yükleyerek otomatik çıkarabilirsiniz.</p>
      {:else}
        {#each briefing.pending_directives as d}
          <div class="item">
            <div>
              <strong>{d.is_peremptory ? 'KESİN SÜRE' : 'Ara Karar'} #{d.clause_no} · {d.actor}</strong>
              {#if d.computed_due_date}<span class="pill">Önerilen: {d.computed_due_date}</span>{/if}
              <p class="quote">{d.verbatim_quote}</p>
            </div>
            <div class="btns">
              <button type="button" class="pri-btn" onclick={() => approveDirective(d)}>Onayla</button>
              <button type="button" class="del-btn" onclick={() => rejectDirective(d.id)}>Reddet</button>
            </div>
          </div>
        {/each}
      {/if}
    </div>
  {:else if subtab === 'archive'}
    <div class="card">
      <div class="row">
        <button type="button" class="pri-btn" onclick={scanArchiveFolder} disabled={busy}>
          {busy ? 'Taranıyor...' : 'Büro Klasörünü İndeksle (Salt-Okunur)'}
        </button>
        <input type="text" class="grow" bind:value={archiveQuery} placeholder=".udf / dilekçe içinde ara..." onkeydown={(e) => e.key === 'Enter' && searchArchive()} />
        <button type="button" class="sec-btn" onclick={searchArchive}>Ara</button>
      </div>
      {#each archiveHits as h}
        <div class="item">
          <div>
            <strong>{h.file_name}</strong> <span class="pill">{h.doc_kind}</span>
            <p class="quote">{h.snippet.replaceAll('[[', '').replaceAll(']]', '')}</p>
          </div>
          <button type="button" class="sec-btn" onclick={() => skeletonize(h.doc_id)}>Maskeli İskelet</button>
        </div>
      {/each}
      {#if skeletonOut}
        <textarea rows="8" readonly value={skeletonOut}></textarea>
      {/if}
    </div>
  {:else if subtab === 'conflict'}
    <div class="card">
      <h3>Menfaat Çatışması Taraması (Av.K. m. 38)</h3>
      <div class="row">
        <input type="text" class="grow" bind:value={conflictName} placeholder="Kişi / şirket unvanı" />
        <input type="text" bind:value={conflictId} placeholder="VKN / TCKN (opsiyonel)" />
        <button type="button" class="pri-btn" onclick={runConflict}>Tara</button>
      </div>
      {#if conflictReport}
        <p class="muted">{conflictReport.disclaimer}</p>
        {#if conflictReport.hits.length === 0}
          <div class="ok">Yerel kasada eşleşme bulunamadı.</div>
        {:else}
          {#each conflictReport.hits as h}
            <div class="item">
              <div>
                <strong>{h.full_name}</strong> <span class="pill">{h.risk_level} · %{Math.round(h.score * 100)}</span>
                <p class="quote">{h.role} · {h.source_label} · {h.match_reason}</p>
              </div>
            </div>
          {/each}
        {/if}
      {/if}
    </div>
  {:else}
    <div class="card">
      <h3>Vekaletname Özel Yetki Kasası (HMK m. 74)</h3>
      <div class="row">
        <input type="text" class="grow" bind:value={poaClient} placeholder="Müvekkil adı" />
        <button type="button" class="pri-btn" onclick={addPoa} disabled={busy}>Vekaletname Yükle &amp; Tara</button>
      </div>
      {#each poas as p}
        {@const flags = (() => { try { return JSON.parse(p.flags_json || '[]'); } catch { return []; } })()}
        <div class="item">
          <div>
            <strong>{p.client_name}</strong>
            <span class="pill">{p.verified ? 'Avukat Onaylı' : 'Onay Bekliyor'}</span>
            {#if p.expiry_date}<span class="pill">Bitiş: {p.expiry_date}</span>{/if}
            <p class="quote">{flags.filter((f) => f.detected).map((f) => f.label).join(', ') || 'Özel yetki tespit edilmedi'}</p>
          </div>
          <div class="btns">
            {#if !p.verified}<button type="button" class="pri-btn" onclick={() => verifyPoa(p)}>Onayla</button>{/if}
            <button type="button" class="del-btn" onclick={() => deletePoa(p.id)}>Sil</button>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .briefing-panel { padding: 24px 28px; overflow-y: auto; height: 100%; display: flex; flex-direction: column; gap: 14px; }
  .top { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
  h1 { font-size: 22px; margin: 0 0 4px; }
  h3 { font-size: 14px; margin: 0 0 8px; }
  .sub { font-size: 13px; color: var(--text-secondary); margin: 0; }
  .tabs { display: flex; gap: 6px; border-bottom: 1px solid var(--border); padding-bottom: 8px; flex-wrap: wrap; }
  .tab { background: transparent; color: var(--text-secondary); padding: 6px 12px; border-radius: var(--radius); font-size: 13px; font-weight: 600; }
  .tab.active { background: var(--accent-muted); color: var(--accent); }
  .grid-cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 10px; }
  .stat { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px; display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--text-muted); }
  .stat strong { font-size: 22px; color: var(--text-primary); }
  .stat.warn { border-color: rgba(234, 179, 8, 0.5); }
  .card { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px; display: flex; flex-direction: column; gap: 10px; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .grow { flex: 1; min-width: 180px; }
  .num { width: 64px; }
  input, select, textarea { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 7px 10px; font-size: 12px; }
  .pri-btn { background: var(--accent); color: #fff; padding: 7px 12px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .sec-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 7px 12px; border-radius: var(--radius); font-size: 12px; }
  .del-btn { background: rgba(239, 68, 68, 0.15); color: var(--danger); padding: 7px 10px; border-radius: var(--radius); font-size: 12px; }
  .item { display: flex; justify-content: space-between; gap: 10px; border-top: 1px solid var(--border); padding-top: 8px; align-items: flex-start; }
  .btns { display: flex; gap: 6px; flex-shrink: 0; }
  .pill { font-size: 10px; padding: 1px 6px; border-radius: 4px; background: var(--bg-tertiary); color: var(--accent); margin-left: 6px; }
  .quote { margin: 4px 0 0; font-size: 12px; color: var(--text-secondary); }
  .dl-out { font-size: 12px; background: var(--bg-primary); padding: 10px; border-radius: var(--radius); }
  .dl-out ul { margin: 6px 0 0; padding-left: 18px; color: var(--text-secondary); }
  .warn-txt { color: #facc15; margin-top: 4px; }
  .ok { background: rgba(34, 197, 94, 0.12); color: #4ade80; padding: 8px 12px; border-radius: var(--radius); font-size: 12px; }
  .err { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 8px 12px; border-radius: var(--radius); font-size: 12px; }
  .muted { font-size: 12px; color: var(--text-muted); margin: 0; }
</style>
