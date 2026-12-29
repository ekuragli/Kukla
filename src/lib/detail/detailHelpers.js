import { invoke } from '@tauri-apps/api/core';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { formatDecisionDate, formatInvokeError } from '../formatters.js';

export function decisionCitationHeader(decision) {
  const refs = [];
  if (decision.esas_no) refs.push(`Esas: ${decision.esas_no}`);
  if (decision.karar_no) refs.push(`Karar: ${decision.karar_no}`);
  if (decision.daire) refs.push(decision.daire);
  const date = formatDecisionDate(decision.karar_tarihi);
  if (date) refs.push(date);
  return refs.length ? refs.join(' | ') : 'Kaynak bilgisi yok';
}

export function getDecisionSourceLabel(result) {
  if (result.sourceType === 'yargitay') return 'Yargıtay (resmi)';
  const labels = {
    Yargitay: 'Yargıtay',
    Danistay: 'Danıştay',
    Bam: 'BAM',
    UserUploaded: 'Kullanıcı Yüklemesi',
  };
  const court = labels[result.decision?.source] || result.decision?.source || 'Karar';
  if (result.sourceType === 'bedesten') return `${court} (Bedesten)`;
  return court;
}

export async function exportDecisionReport({
  result,
  format,
  fullText,
  summary,
  ratioDecidendi,
  sourceCitation,
}) {
  const path = await invoke('export_report', {
    decisionIds: [result.decision.id],
    format,
    contexts: [{
      decisionId: result.decision.id,
      sourceType: result.sourceType || null,
      esasNo: result.decision.esas_no || null,
      kararNo: result.decision.karar_no || null,
      daire: result.decision.daire || null,
      fullText: fullText || null,
      summary: summary || result.decision.summary || null,
      ratioDecidendi: ratioDecidendi || null,
      sourceCitation: sourceCitation || null,
    }],
  });
  try { await revealItemInDir(path); } catch (_) {}
  return `Rapor kaydedildi: ${path}`;
}

export async function exportDecisionSection({ kind, title, body, format }) {
  const path = await invoke('export_section', { kind, title, body, format });
  try { await revealItemInDir(path); } catch (_) {}
  return `Kaydedildi: ${path}`;
}

export function formatError(err, fallback) {
  return formatInvokeError(err) || fallback;
}
