<script>
  import { invoke } from '@tauri-apps/api/core';
  import { formatInvokeError } from '../formatters.js';

  let { folder } = $props();

  let subtab = $state('expert');
  let busy = $state(false);
  let error = $state('');
  let okMsg = $state('');

  // Expert audit state
  let reportText = $state('');
  let expStart = $state('');
  let expEnd = $state('');
  let expGross = $state('');
  let expLeaveDays = $state('0');
  let expRepSev = $state('');
  let expRepNot = $state('');
  let expRepTotal = $state('0');
  let expClaimed = $state('0');
  let expPrevRoot = $state('');
  let expCourt = $state('is');
  let expBelirsiz = $state(true);
  let expertResult = $state(null);

  // Appeal autopsy state
  let judgmentText = $state('');
  let appStage = $state('istinaf');
  let appCourt = $state('asliye');
  let appYear = $state(new Date().getFullYear());
  let appDisputed = $state('100000');
  let appAwardedAaut = $state('');
  let appClaimedItems = $state('Kıdem tazminatı\nFazla mesai\nVekalet ücreti');
  let appDraft = $state('');
  let appealResult = $state(null);

  // Preflight & UYAP bundle state
  let pfTitle = $state('');
  let pfDraft = $state('');
  let pfExhibitPaths = $state('');
  let pfMaxMb = $state('5');
  let preflightResult = $state(null);
  let bundleResult = $state(null);

  // Mediation & 107/109 simulator state
  let medText = $state('');
  let petText = $state('');
  let medAppDate = $state('');
  let medEndDate = $state('');
  let simTotal = $state('300000');
  let simPartial = $state('10000');
  let simMonths = $state('24');
  let simRate = $state('24');
  let simCourt = $state('is');
  let simDefaultNotice = $state(false);
  let medResult = $state(null);

  const numOrNull = (v) => {
    const n = Number(String(v).trim().replace(',', '.'));
    return String(v).trim() !== '' && Number.isFinite(n) ? n : null;
  };
  const numOrZero = (v) => numOrNull(v) ?? 0;

  async function runExpertAudit() {
    busy = true; error = ''; okMsg = '';
    try {
      expertResult = await invoke('audit_expert_report_cmd', {
        input: {
          report_text: reportText,
          start_date: expStart || null,
          end_date: expEnd || null,
          gross_monthly_tl: numOrNull(expGross),
          unused_leave_days: numOrNull(expLeaveDays) ? Math.max(0, Math.trunc(numOrZero(expLeaveDays))) : null,
          reported_severance_tl: numOrNull(expRepSev),
          reported_notice_tl: numOrNull(expRepNot),
          reported_total_tl: numOrZero(expRepTotal),
          claimed_amount_tl: numOrZero(expClaimed),
          court_kind: expCourt,
          is_belirsiz_alacak: expBelirsiz,
          previous_root_total_tl: numOrNull(expPrevRoot),
        },
      });
    } catch (e) { error = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function runAppealAutopsy() {
    busy = true; error = ''; okMsg = '';
    try {
      appealResult = await invoke('run_appeal_autopsy_cmd', {
        input: {
          judgment_text: judgmentText,
          stage: appStage,
          court_kind: appCourt,
          decision_year: Number(appYear) || new Date().getFullYear(),
          disputed_amount_tl: numOrZero(appDisputed),
          awarded_aaut_tl: numOrNull(appAwardedAaut),
          claimed_items: appClaimedItems.split('\n').map((s) => s.trim()).filter(Boolean),
          appeal_draft_text: appDraft,
        },
      });
    } catch (e) { error = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function runPreflight() {
    busy = true; error = ''; okMsg = ''; bundleResult = null;
    try {
      preflightResult = await invoke('run_preflight_audit_cmd', {
        folderId: folder.id,
        draftText: pfDraft,
        maxFileMb: Number(pfMaxMb) || 5,
      });
    } catch (e) { error = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function buildBundle() {
    busy = true; error = ''; okMsg = '';
    try {
      const paths = pfExhibitPaths.split('\n').map((s) => s.trim()).filter(Boolean);
      bundleResult = await invoke('build_uyap_dispatch_bundle_cmd', {
        folderId: folder.id,
        title: pfTitle.trim() || folder.title,
        draftText: pfDraft,
        exhibitPaths: paths,
        maxFileMb: Number(pfMaxMb) || 5,
      });
      okMsg = `UYAP sevk paketi oluşturuldu: ${bundleResult.bundle_dir}`;
    } catch (e) { error = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function runMediationAudit() {
    busy = true; error = ''; okMsg = '';
    try {
      medResult = await invoke('audit_mediation_and_simulate_cmd', {
        mediationText: medText,
        petitionText: petText,
        applicationDate: medAppDate || null,
        finalMinutesDate: medEndDate || null,
        strategy: {
          estimated_total_tl: numOrZero(simTotal),
          initial_partial_tl: numOrZero(simPartial),
          expected_months: Math.max(1, Math.trunc(numOrZero(simMonths))),
          annual_interest_percent: numOrZero(simRate),
          court_kind: simCourt,
          has_prior_default_notice: simDefaultNotice,
        },
      });
    } catch (e) { error = formatInvokeError(e); }
    finally { busy = false; }
  }

  async function copyText(text) {
    try {
      await navigator.clipboard.writeText(text);
      okMsg = 'Taslak panoya kopyalandı.';
    } catch { error = 'Panoya kopyalanamadı.'; }
  }
</script>

<div class="filing-tab">
  <div class="sub-nav">
    <button type="button" class:active={subtab === 'expert'} onclick={() => { subtab = 'expert'; }}>Bilirkişi & Islah</button>
    <button type="button" class:active={subtab === 'appeal'} onclick={() => { subtab = 'appeal'; }}>Kanun Yolu Otopsisi</button>
    <button type="button" class:active={subtab === 'preflight'} onclick={() => { subtab = 'preflight'; }}>UYAP Sevk Paketi</button>
    <button type="button" class:active={subtab === 'mediation'} onclick={() => { subtab = 'mediation'; }}>Arabuluculuk & 107/109</button>
  </div>

  {#if error}<div class="err-box">{error}</div>{/if}
  {#if okMsg}<div class="ok-box">{okMsg}</div>{/if}

  {#if subtab === 'expert'}
    <section class="panel">
      <h3>Bilirkişi Raporu Çapraz Denetim (HMK m. 281) & Islah / HMK m. 107</h3>
      <textarea rows="4" bind:value={reportText} placeholder="Bilirkişi raporu metnini yapıştırın..."></textarea>
      <div class="grid">
        <label>İşe Giriş <input type="date" bind:value={expStart} /></label>
        <label>İşten Çıkış <input type="date" bind:value={expEnd} /></label>
        <label>Brüt Ücret (TL) <input type="number" bind:value={expGross} placeholder="ör. 45000" /></label>
        <label>Kalan İzin (Gün) <input type="number" bind:value={expLeaveDays} /></label>
        <label>Rapor Kıdem (TL) <input type="number" bind:value={expRepSev} /></label>
        <label>Rapor İhbar (TL) <input type="number" bind:value={expRepNot} /></label>
        <label>Rapor Toplam (TL) <input type="number" bind:value={expRepTotal} /></label>
        <label>Dava Talebi (TL) <input type="number" bind:value={expClaimed} /></label>
        <label>Önceki Kök Rapor (TL) <input type="number" bind:value={expPrevRoot} /></label>
        <label>Mahkeme
          <select bind:value={expCourt}>
            <option value="is">İş</option>
            <option value="asliye">Asliye</option>
            <option value="sulh">Sulh</option>
            <option value="tuketici">Tüketici</option>
            <option value="icra">İcra</option>
          </select>
        </label>
      </div>
      <div class="row">
        <label class="chk"><input type="checkbox" bind:checked={expBelirsiz} /> Belirsiz alacak davası (HMK m. 107)</label>
        <button type="button" class="primary-btn" disabled={busy} onclick={runExpertAudit}>Denetle & Harç Hesapla</button>
      </div>
      {#if expertResult}
        <div class="result-card">
          <p><strong>Artırım Modu:</strong> {expertResult.amendment_mode} · <strong>Artırım Farkı:</strong> {expertResult.amendment_delta_tl.toFixed(2)} TL · <strong>Tamamlama/Islah Harcı:</strong> {expertResult.amendment_fee_tl.toFixed(2)} TL</p>
          {#if expertResult.root_vs_supplement_delta_tl !== null}
            <p><strong>Kök vs Ek Rapor Farkı:</strong> {expertResult.root_vs_supplement_delta_tl.toFixed(2)} TL</p>
          {/if}
          {#each expertResult.warnings as w}<div class="warn-line">⚠ {w}</div>{/each}
          {#each expertResult.deltas as d}
            <div class="delta-row"><strong>{d.label}:</strong> Rapor {d.reported_tl.toFixed(2)} TL / Hesap {d.recalculated_tl.toFixed(2)} TL (Fark: {d.delta_tl.toFixed(2)} TL — {d.status})</div>
          {/each}
          {#each expertResult.overreach_flags as f}
            <div class="flag-box"><strong>HMK m. 266 — {f.pattern}</strong>: “{f.quote}”</div>
          {/each}
          <div class="row"><button type="button" class="sec-btn" onclick={() => copyText(expertResult.draft_skeleton)}>Taslağı Kopyala</button></div>
          <pre>{expertResult.draft_skeleton}</pre>
        </div>
      {/if}
    </section>
  {:else if subtab === 'appeal'}
    <section class="panel">
      <h3>Kanun Yolu Otopsisi (HMK m. 355 / İİK m. 36 / AYM 30 Gün)</h3>
      <textarea rows="4" bind:value={judgmentText} placeholder="Gerekçeli karar / hüküm metnini yapıştırın..."></textarea>
      <div class="grid">
        <label>Aşama
          <select bind:value={appStage}>
            <option value="istinaf">HMK İstinaf (341)</option>
            <option value="temyiz">HMK Temyiz (362)</option>
            <option value="icra_istinaf">İcra İstinaf (İİK 363)</option>
            <option value="idari_istinaf">İdari İstinaf (İYUK 45)</option>
            <option value="idari_temyiz">İdari Temyiz (İYUK 46)</option>
          </select>
        </label>
        <label>Mahkeme
          <select bind:value={appCourt}>
            <option value="asliye">Asliye</option>
            <option value="is">İş</option>
            <option value="sulh">Sulh</option>
            <option value="tuketici">Tüketici</option>
            <option value="icra">İcra</option>
          </select>
        </label>
        <label>Karar Yılı <input type="number" bind:value={appYear} /></label>
        <label>Uyuşmazlık Tutarı (TL) <input type="number" bind:value={appDisputed} /></label>
        <label>Hükmedilen AAÜT (TL) <input type="number" bind:value={appAwardedAaut} /></label>
      </div>
      <div class="two-col">
        <label>Talep Kalemleri (satır satır) <textarea rows="3" bind:value={appClaimedItems}></textarea></label>
        <label>İstinaf/Temyiz Taslağınız <textarea rows="3" bind:value={appDraft} placeholder="HMK m. 355 kapsam kontrolü için..."></textarea></label>
      </div>
      <div class="row"><button type="button" class="primary-btn" disabled={busy} onclick={runAppealAutopsy}>Otopsi Yap</button></div>
      {#if appealResult}
        <div class="result-card">
          <div class="badge-row">
            <span class="badge" class:ok={appealResult.threshold_status === 'acik'} class:bad={appealResult.threshold_status === 'kesin'} class:warn={appealResult.threshold_status === 'sinirda_ihtiyatli'}>
              Sınır: {appealResult.threshold_status} ({appealResult.threshold_tl.toFixed(0)} TL)
            </span>
            <span class="badge" class:warn={appealResult.enforceability_status === 'derhal_icra_edilebilir'} class:ok={appealResult.enforceability_status === 'kesinlesmeden_icra_edilemez'}>
              {appealResult.enforceability_status}
            </span>
            <span class="badge">Beklenen AAÜT: {appealResult.expected_aaut_tl.toFixed(2)} TL</span>
          </div>
          <p>{appealResult.threshold_note}</p>
          {#if appealResult.aym_30_day_reminder}<div class="warn-line">⏱ {appealResult.aym_30_day_reminder}</div>{/if}
          {#each appealResult.warnings as w}<div class="warn-line">⚠ {w}</div>{/each}
          <div class="mini-title">HMK m. 355 Kontrolü</div>
          {#each appealResult.hmk_355_checks as c}
            <div class="delta-row" class:bad-txt={!c.addressed_in_draft}>{c.addressed_in_draft ? '✓' : '✗'} <strong>{c.item}</strong> — {c.note}</div>
          {/each}
          <div class="mini-title">İcra / Tehir-i İcra Kontrol Listesi</div>
          {#each appealResult.tehir_i_icra_checklist as t}<div class="delta-row">• {t}</div>{/each}
        </div>
      {/if}
    </section>
  {:else if subtab === 'preflight'}
    <section class="panel">
      <h3>UYAP Gönderim Öncesi Malpractice Kapısı & Sevk Paketi</h3>
      <input type="text" bind:value={pfTitle} placeholder="Dilekçe başlığı (ör. İSTANBUL NÖBETÇİ İŞ MAHKEMESİNE)" />
      <textarea rows="5" bind:value={pfDraft} placeholder="Son dilekçe metnini yapıştırın (EK-1, Yargıtay atıfları, HMK m. 74 ve çapraz dosya sızıntısı denetlenir)..."></textarea>
      <div class="two-col">
        <label>Ek Dosya Yolları (satır satır, isteğe bağlı) <textarea rows="3" bind:value={pfExhibitPaths} placeholder="C:\...\ek1.pdf"></textarea></label>
        <label>Dosya Boyut Sınırı (MB) <input type="number" bind:value={pfMaxMb} /></label>
      </div>
      <div class="row">
        <button type="button" class="sec-btn" disabled={busy || !pfDraft.trim()} onclick={runPreflight}>1. Malpractice Kapısını Çalıştır</button>
        <button type="button" class="primary-btn" disabled={busy || !pfDraft.trim()} onclick={buildBundle}>2. UYAP Sevk Paketi Oluştur (.udf + Fihrist PDF)</button>
      </div>
      {#if preflightResult}
        <div class="result-card">
          <div class="badge-row">
            <span class="badge" class:ok={preflightResult.passed} class:bad={!preflightResult.passed}>
              {preflightResult.passed ? 'GEÇTİ (0 Kritik)' : `BLOKAJ (${preflightResult.critical_count} Kritik, ${preflightResult.warning_count} Uyarı)`}
            </span>
          </div>
          {#each preflightResult.issues as issue}
            <div class="delta-row" class:bad-txt={issue.severity === 'kritik'}>[{issue.severity.toUpperCase()}] <strong>{issue.category}:</strong> {issue.message}</div>
          {/each}
        </div>
      {/if}
      {#if bundleResult}
        <div class="result-card">
          <p><strong>Klasör:</strong> {bundleResult.bundle_dir}</p>
          <p><strong>UDF Roundtrip:</strong> {bundleResult.udf_roundtrip_ok ? 'Başarılı ✓' : 'Kontrol edin'}</p>
          <p><strong>Ekler Fihristi:</strong> {bundleResult.index_pdf_path}</p>
          {#each bundleResult.oversized_warnings as ow}<div class="warn-line">⚠ {ow}</div>{/each}
        </div>
      {/if}
    </section>
  {:else}
    <section class="panel">
      <h3>Arabuluculuk Son Tutanağı Denetçisi (HUAK m. 18/A) & HMK 107 / 109 Simülatörü</h3>
      <div class="two-col">
        <label>Arabuluculuk Son Tutanağı <textarea rows="4" bind:value={medText} placeholder="Tutanak metni..."></textarea></label>
        <label>Dava Dilekçesi Taslağı <textarea rows="4" bind:value={petText} placeholder="Dilekçe metni..."></textarea></label>
      </div>
      <div class="grid">
        <label>Arabuluculuk Başvuru <input type="date" bind:value={medAppDate} /></label>
        <label>Son Tutanak Tarihi <input type="date" bind:value={medEndDate} /></label>
        <label>Tahmini Toplam (TL) <input type="number" bind:value={simTotal} /></label>
        <label>İlk Kısmi Tutar (TL) <input type="number" bind:value={simPartial} /></label>
        <label>Tahmini Süre (Ay) <input type="number" bind:value={simMonths} /></label>
        <label>Yıllık Faiz (%) <input type="number" bind:value={simRate} /></label>
        <label>Mahkeme
          <select bind:value={simCourt}>
            <option value="is">İş</option>
            <option value="asliye">Asliye</option>
            <option value="sulh">Sulh</option>
            <option value="tuketici">Tüketici</option>
          </select>
        </label>
      </div>
      <div class="row">
        <label class="chk"><input type="checkbox" bind:checked={simDefaultNotice} /> Dava öncesi temerrüt ihtarı var</label>
        <button type="button" class="primary-btn" disabled={busy} onclick={runMediationAudit}>Denetle & Simüle Et</button>
      </div>
      {#if medResult}
        <div class="result-card">
          {#if medResult.mediation.pause_days !== null}
            <p><strong>HUAK m. 18/A-15 Durma Süresi:</strong> {medResult.mediation.pause_days} gün</p>
          {/if}
          {#each medResult.mediation.warnings as w}<div class="warn-line">⚠ {w}</div>{/each}
          {#if medResult.strategy}
            <p class="rec">{medResult.strategy.summary_recommendation}</p>
            <table class="sim-tbl">
              <thead><tr><th>Senaryo</th><th>Peşin Harç</th><th>Sonraki Harç</th><th>Tah. Faiz</th><th>Kısmi Ret AAÜT</th></tr></thead>
              <tbody>
                {#each medResult.strategy.options as opt}
                  <tr>
                    <td><strong>{opt.label}</strong></td>
                    <td>{opt.upfront_fee_tl.toFixed(0)} TL</td>
                    <td>{opt.later_amendment_fee_tl.toFixed(0)} TL</td>
                    <td>{opt.projected_interest_tl.toFixed(0)} TL</td>
                    <td>{opt.partial_rejection_aaut_risk_tl.toFixed(0)} TL</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </div>
      {/if}
    </section>
  {/if}
</div>

<style>
  .filing-tab { display: flex; flex-direction: column; gap: 10px; }
  .sub-nav { display: flex; gap: 6px; flex-wrap: wrap; }
  .sub-nav button { background: var(--bg-secondary); border: 1px solid var(--border); color: var(--text-secondary); padding: 5px 10px; border-radius: var(--radius); font-size: 12px; font-weight: 600; }
  .sub-nav button.active { border-color: var(--accent); color: var(--accent); background: var(--accent-muted); }
  .panel { background: var(--bg-secondary); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px; display: flex; flex-direction: column; gap: 8px; }
  h3 { font-size: 13px; margin: 0; color: var(--text-secondary); text-transform: uppercase; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 8px; }
  .two-col { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 11.5px; color: var(--text-muted); }
  label.chk { flex-direction: row; align-items: center; gap: 6px; color: var(--text-primary); }
  input, select, textarea { background: var(--bg-primary); border: 1px solid var(--border); color: var(--text-primary); border-radius: var(--radius); padding: 6px 8px; font-size: 12.5px; }
  textarea { resize: vertical; width: 100%; }
  .row, .badge-row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; justify-content: space-between; }
  .badge-row { justify-content: flex-start; }
  .primary-btn { background: var(--accent); color: #fff; padding: 6px 12px; border-radius: var(--radius); font-size: 12.5px; font-weight: 600; }
  .sec-btn { background: var(--bg-tertiary); color: var(--text-primary); padding: 6px 10px; border-radius: var(--radius); font-size: 12px; }
  .result-card { background: var(--bg-primary); border: 1px solid var(--border); border-radius: var(--radius); padding: 10px; display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; }
  .warn-line { background: rgba(234, 179, 8, 0.14); color: #facc15; padding: 6px 8px; border-radius: 4px; font-size: 12px; }
  .flag-box { background: rgba(239, 68, 68, 0.12); color: #fca5a5; padding: 6px 8px; border-radius: 4px; font-size: 12px; }
  .delta-row { font-size: 12px; color: var(--text-secondary); }
  .bad-txt { color: var(--danger); }
  .mini-title { font-size: 11px; text-transform: uppercase; color: var(--text-muted); margin-top: 4px; font-weight: 700; }
  .badge { font-size: 11px; padding: 2px 8px; border-radius: 4px; background: var(--bg-tertiary); color: var(--text-primary); }
  .badge.ok { background: rgba(34, 197, 94, 0.16); color: #4ade80; }
  .badge.warn { background: rgba(234, 179, 8, 0.16); color: #facc15; }
  .badge.bad { background: rgba(239, 68, 68, 0.16); color: #f87171; }
  .err-box { background: rgba(239, 68, 68, 0.12); color: var(--danger); padding: 8px; border-radius: var(--radius); font-size: 12.5px; }
  .ok-box { background: rgba(34, 197, 94, 0.12); color: #4ade80; padding: 8px; border-radius: var(--radius); font-size: 12.5px; }
  pre { white-space: pre-wrap; margin: 0; font-family: inherit; font-size: 12px; background: var(--bg-secondary); padding: 8px; border-radius: 4px; }
  .sim-tbl { width: 100%; border-collapse: collapse; font-size: 12px; }
  .sim-tbl th, .sim-tbl td { border-bottom: 1px solid var(--border); padding: 5px 6px; text-align: left; }
  .rec { color: var(--accent); margin: 0; }
</style>
