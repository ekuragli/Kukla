<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { folder, onchanged = () => {} } = $props();

  let sub = $state('rebuttal');
  let err = $state('');
  let msg = $state('');
  let busy = $state(false);

  // Karşı dilekçe & sahte içtihat avcısı
  let briefText = $state('');
  let postPrelim = $state(false);
  let claims = $state([]);
  let citAudit = $state([]);
  let skeleton = $state('');

  // Çelişki matrisi
  let contradictions = $state([]);

  // Duruşma föyü & 2 dk sonrası form
  let lowPii = $state(true);
  let brief = $state(null);
  let hearingDate = $state('');
  let tefhimFlag = $state(true);
  let nextHearingDate = $state('');
  let interimNotes = $state('');
  let track = $state('asliye_hukuk');

  async function loadClaims() {
    try { claims = (await invoke('list_case_claims_cmd', { folderId: folder.id })) || []; } catch (_) {}
  }

  $effect(() => { const _id = folder.id; citAudit = []; contradictions = []; brief = null; skeleton = ''; loadClaims(); });

  async function parseBrief() {
    if (!briefText.trim()) return;
    busy = true; err = ''; msg = ''; skeleton = '';
    try {
      const res = await invoke('parse_opposing_brief_cmd', {
        folderId: folder.id, sourceName: 'Karşı Dilekçe', text: briefText, isPostPreliminary: postPrelim,
      });
      await loadClaims();
      msg = `${res.claims.length} iddia ayrıştırıldı; ${res.citations.length} içtihat atfı bulundu.`;
    } catch (e) { err = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function auditCitations() {
    if (!briefText.trim()) return;
    busy = true; err = ''; msg = '';
    try {
      citAudit = (await invoke('audit_brief_citations_cmd', { text: briefText })) || [];
      msg = `${citAudit.length} içtihat atfı denetlendi.`;
    } catch (e) { err = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function saveClaim(c) {
    try {
      await invoke('update_case_claim_cmd', {
        claimId: c.id, stance: c.stance, responseNote: c.response_note, linkedEvidence: c.linked_evidence,
      });
    } catch (e) { err = formatInvokeError(e); }
  }

  async function exportSkeleton() {
    err = ''; msg = '';
    try {
      skeleton = await invoke('export_rebuttal_skeleton_cmd', { folderId: folder.id });
      msg = 'Cevap dilekçesi iskeleti oluşturuldu.';
    } catch (e) { err = formatInvokeError(e); }
  }

  async function scanContradictions() {
    busy = true; err = ''; msg = '';
    try {
      contradictions = (await invoke('detect_case_contradictions_cmd', { folderId: folder.id })) || [];
      msg = contradictions.length > 0
        ? `${contradictions.length} olası çelişki bulundu.`
        : 'Dosya belgeleri arasında belirgin tarih/tutar/beyan çelişkisi tespit edilmedi.';
    } catch (e) { err = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function buildBrief() {
    busy = true; err = '';
    try {
      brief = await invoke('build_hearing_brief_cmd', { folderId: folder.id, lowPiiMode: lowPii });
    } catch (e) { err = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function submitPostHearing() {
    if (!hearingDate) { err = 'Duruşma tarihini girin.'; return; }
    busy = true; err = ''; msg = '';
    try {
      const res = await invoke('submit_post_hearing_form_cmd', {
        folderId: folder.id,
        hearingDate,
        tefhimFlag,
        nextHearingDate: nextHearingDate || null,
        interimNotes,
        procedureTrack: track,
      });
      msg = `Duruşma kaydedildi · ${res.directives_created} ara karar onay kuyruğuna eklendi.`;
      interimNotes = ''; nextHearingDate = '';
      onchanged?.();
    } catch (e) { err = formatInvokeError(e); }
    finally { busy = false; }
  }
</script>

<div class="lit-tab">
  <div class="sub-nav">
    <button type="button" class="s-btn" class:active={sub === 'rebuttal'} onclick={() => sub = 'rebuttal'}>Karşı Dilekçe ({claims.length})</button>
    <button type="button" class="s-btn" class:active={sub === 'contradictions'} onclick={() => sub = 'contradictions'}>Çelişki Matrisi</button>
    <button type="button" class="s-btn" class:active={sub === 'hearing'} onclick={() => sub = 'hearing'}>Duruşma Föyü (F9)</button>
  </div>

  {#if msg}<div class="ok">{msg}</div>{/if}
  {#if err}<div class="err">{err}</div>{/if}

  {#if sub === 'rebuttal'}
    <div class="box">
      <textarea rows="4" bind:value={briefText} placeholder="Karşı taraf dilekçesi metnini yapıştırın..."></textarea>
      <div class="row">
        <label class="chk"><input type="checkbox" bind:checked={postPrelim} /> Ön inceleme sonrası (HMK m. 141)</label>
        <button type="button" class="pri-btn" onclick={parseBrief} disabled={busy}>Parçala</button>
        <button type="button" class="sec-btn" onclick={auditCitations} disabled={busy}>İçtihatları Denetle</button>
        <button type="button" class="sec-btn" onclick={exportSkeleton}>Cevap İskeleti Üret</button>
      </div>
    </div>

    {#if citAudit.length > 0}
      <div class="box">
        <strong>İçtihat Doğrulama Raporu ({citAudit.length})</strong>
        {#each citAudit as a}
          <div class="item">
            <div>
              <strong>{a.citation}</strong>
              <span class="pill {a.status}">{a.status_label}</span>
              <p class="note">{a.note}</p>
            </div>
          </div>
        {/each}
      </div>
    {/if}

    {#if claims.length > 0}
      <div class="box">
        {#each claims as c}
          <div class="claim-row">
            <div class="claim-head">
              <strong>#{c.claim_index} · {c.claim_type}</strong>
              <select bind:value={c.stance} onchange={() => saveClaim(c)}>
                <option value="yanitsiz">Yanıtsız</option>
                <option value="inkar">İnkâr</option>
                <option value="kabul">Kabul</option>
                <option value="kismen">Kısmen</option>
                <option value="bilgimiz_yok">Bilgimiz Yok</option>
                <option value="bilerek_gecildi">Bilerek Geçildi</option>
              </select>
            </div>
            <p class="note">{c.claim_text}</p>
            {#each c.warnings as w}<div class="warn-txt">{w}</div>{/each}
            <div class="row">
              <input type="text" class="grow" bind:value={c.response_note} onblur={() => saveClaim(c)} placeholder="Yanıtımız..." />
              <input type="text" bind:value={c.linked_evidence} onblur={() => saveClaim(c)} placeholder="Delil (Ek-1...)" />
            </div>
          </div>
        {/each}
      </div>
    {/if}

    {#if skeleton}
      <textarea rows="10" readonly value={skeleton}></textarea>
    {/if}
  {:else if sub === 'contradictions'}
    <div class="box">
      <div class="row">
        <button type="button" class="pri-btn" onclick={scanContradictions} disabled={busy}>
          {busy ? 'Taranıyor...' : 'Dosya Belgelerinde Çelişki Tara (HMK 152 / CMK 212)'}
        </button>
      </div>
      {#each contradictions as f}
        <div class="claim-row">
          <strong>{f.kind} · {f.topic}</strong>
          <p class="note"><b>{f.doc_a}:</b> "{f.quote_a}"</p>
          <p class="note"><b>{f.doc_b}:</b> "{f.quote_b}"</p>
          <div class="q-txt">{f.suggested_question}</div>
        </div>
      {/each}
    </div>
  {:else}
    <div class="box">
      <div class="row">
        <label class="chk"><input type="checkbox" bind:checked={lowPii} /> Düşük-PII Koridor Modu (Baş Harfler)</label>
        <button type="button" class="pri-btn" onclick={buildBrief} disabled={busy}>Çevrimdışı Föy Oluştur</button>
      </div>
      {#if brief}
        <textarea rows="12" readonly value={brief.printable_text}></textarea>
      {/if}
    </div>

    <div class="box">
      <strong>Duruşma Sonrası 2 Dakikalık Ara Karar Formu</strong>
      <div class="row">
        <input type="date" bind:value={hearingDate} title="Duruşma tarihi" />
        <label class="chk"><input type="checkbox" bind:checked={tefhimFlag} /> Tefhim (yüzümüze karşı)</label>
        <input type="date" bind:value={nextHearingDate} title="Sonraki celse" />
        <select bind:value={track}>
          <option value="asliye_hukuk">Asliye Hukuk</option>
          <option value="is_mahkemesi">İş (Tatilde İşler)</option>
          <option value="icra">İcra</option>
          <option value="ceza">Ceza</option>
        </select>
      </div>
      <textarea rows="3" bind:value={interimNotes} placeholder="1- Davacı vekiline 1.500 TL avans için 2 hafta kesin süre..."></textarea>
      <button type="button" class="pri-btn" onclick={submitPostHearing} disabled={busy}>Kaydet &amp; Onay Kuyruğuna Gönder</button>
    </div>
  {/if}
</div>

<style>
  .lit-tab { display: flex; flex-direction: column; gap: 10px; }
  .sub-nav { display: flex; gap: 6px; flex-wrap: wrap; }
  .s-btn { background: var(--bg-secondary); border: 1px solid var(--border); color: var(--text-secondary); padding: 6px 12px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .s-btn.active { border-color: var(--accent); color: var(--accent); background: var(--accent-muted); }
  .box { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px; display: flex; flex-direction: column; gap: 8px; font-size: 12px; }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .grow { flex: 1; min-width: 180px; }
  .chk { display: flex; align-items: center; gap: 6px; color: var(--text-secondary); }
  input[type='text'], input[type='date'], select, textarea { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 6px 9px; font-size: 12px; }
  .pri-btn { background: var(--accent); color: #fff; padding: 6px 12px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .sec-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 6px 12px; border-radius: var(--radius); font-size: 12px; }
  .item, .claim-row { border-top: 1px solid var(--border); padding-top: 8px; display: flex; flex-direction: column; gap: 4px; }
  .claim-head { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  .note { margin: 0; color: var(--text-secondary); font-size: 12px; }
  .warn-txt { color: #facc15; font-size: 11px; }
  .q-txt { color: #818cf8; font-size: 12px; font-weight: 500; }
  .pill { font-size: 10px; padding: 1px 6px; border-radius: 4px; margin-left: 6px; background: var(--bg-tertiary); color: var(--text-secondary); }
  .pill.dogrulandi { background: rgba(34, 197, 94, 0.15); color: #4ade80; }
  .pill.kayitta_bulunamadi { background: rgba(234, 179, 8, 0.15); color: #facc15; }
  .pill.degisiklik_uyari, .pill.ters_hukum_uyarisi { background: rgba(239, 68, 68, 0.15); color: #f87171; }
  .ok { background: rgba(34, 197, 94, 0.12); color: #4ade80; padding: 6px 10px; border-radius: var(--radius); font-size: 12px; }
  .err { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 6px 10px; border-radius: var(--radius); font-size: 12px; }
</style>
