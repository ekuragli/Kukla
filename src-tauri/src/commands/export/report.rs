use std::collections::HashMap;
use std::io::Write;

use crate::models::{ChunkMetadata, Decision, ExportDecisionContext};
use crate::AppState;

async fn fetch_online_text_with_fallback(
    state: &AppState,
    document_id: i64,
    source_type: Option<&str>,
) -> Option<String> {
    let doc_id = document_id.to_string();

    match source_type {
        Some("yargitay") => {
            if let Ok(doc) = state.yargitay_client.get_document(&doc_id).await {
                if !doc.text.trim().is_empty() {
                    return Some(doc.text);
                }
            }
        }
        Some("bedesten") => {
            if let Ok(doc) = state.bedesten_client.get_document_markdown(&doc_id).await {
                if !doc.markdownContent.trim().is_empty() {
                    return Some(doc.markdownContent);
                }
            }
        }
        _ => {}
    }

    if let Ok(doc) = state.yargitay_client.get_document(&doc_id).await {
        if !doc.text.trim().is_empty() {
            return Some(doc.text);
        }
    }

    if let Ok(doc) = state.bedesten_client.get_document_markdown(&doc_id).await {
        if !doc.markdownContent.trim().is_empty() {
            return Some(doc.markdownContent);
        }
    }

    None
}

fn collect_indexed_chunks(
    vector_db: &crate::db::vector_store::VectorDb,
) -> Vec<ChunkMetadata> {
    let mut chunks = Vec::new();
    for source in ["user_uploaded", "bedesten_online"] {
        if let Ok(mut found) = vector_db.list_chunks(source) {
            chunks.append(&mut found);
        }
    }
    chunks
}

fn chunks_for_decision(
    chunks: &[ChunkMetadata],
    decision_id: i64,
) -> Vec<&ChunkMetadata> {
    let doc_id = decision_id.to_string();
    chunks
        .iter()
        .filter(|c| {
            crate::utils::chunk_meta::decision_id_from_chunk(c) == Some(decision_id)
                || crate::utils::chunk_meta::document_id_from_chunk(c).as_deref() == Some(&doc_id)
        })
        .collect()
}

struct PreparedDecisionExport {
    context: Option<ExportDecisionContext>,
    local_decision: Option<Decision>,
    chunk_texts: Vec<String>,
    needs_online_fetch: bool,
}

pub(super) async fn generate_report_text(
    state: &AppState,
    decision_ids: &[i64],
    contexts: Option<&[ExportDecisionContext]>,
) -> Result<String, anyhow::Error> {
    let context_map: HashMap<i64, ExportDecisionContext> = contexts
        .unwrap_or(&[])
        .iter()
        .cloned()
        .map(|ctx| (ctx.decision_id, ctx))
        .collect();

    let (local_decisions, chunks) = {
        let db = state
            .db
            .read()
            .map_err(|_| anyhow::anyhow!("Veritabanı kilitli."))?;
        let vector_db = state
            .vector_db
            .read()
            .map_err(|_| anyhow::anyhow!("Vector store kilitli."))?;

        let mut local_decisions = HashMap::new();
        for id in decision_ids {
            local_decisions.insert(*id, db.get_decision(*id)?);
        }

        let chunks = collect_indexed_chunks(&vector_db);
        (local_decisions, chunks)
    };

    let mut prepared = Vec::new();
    for id in decision_ids {
        let ctx = context_map.get(id).cloned();
        let has_context_text = ctx
            .as_ref()
            .and_then(|c| c.full_text.as_ref())
            .map(|t| !t.trim().is_empty())
            .unwrap_or(false);

        let matching_chunks = chunks_for_decision(&chunks, *id);
        let chunk_texts: Vec<String> = matching_chunks
            .iter()
            .map(|c| c.text_chunk.clone())
            .collect();

        let needs_online_fetch = !has_context_text && chunk_texts.is_empty();

        prepared.push(PreparedDecisionExport {
            context: ctx,
            local_decision: local_decisions.get(id).cloned().flatten(),
            chunk_texts,
            needs_online_fetch,
        });
    }

    let mut online_texts = HashMap::new();
    for (id, item) in decision_ids.iter().zip(prepared.iter()) {
        if !item.needs_online_fetch {
            continue;
        }
        let source_type = item.context.as_ref().and_then(|c| c.source_type.clone());
        if let Some(text) =
            fetch_online_text_with_fallback(state, *id, source_type.as_deref()).await
        {
            online_texts.insert(*id, text);
        }
    }

    let mut report = Vec::new();
    writeln!(report, "========================================")?;
    writeln!(report, "KUKLA İÇTİHAT RAPORU")?;
    writeln!(
        report,
        "Oluşturma Tarihi: {}",
        chrono::Utc::now().format("%d.%m.%Y %H:%M")
    )?;
    writeln!(report, "========================================\n")?;

    for (id, item) in decision_ids.iter().zip(prepared.iter()) {
        write_decision_entry(&mut report, *id, item, online_texts.get(id))?;
    }

    writeln!(report, "\n========================================")?;
    writeln!(report, "Rapor Sonu")?;
    writeln!(report, "Bu rapor Kukla tarafından oluşturulmuştur.")?;
    writeln!(report, "Tavsiye niteliğindedir, hukuki bağlayıcılığı yoktur.")?;
    writeln!(
        report,
        "Kaynak: Yargıtay Karar Arama, Adalet Bakanlığı Bedesten API ve yerel veritabanı"
    )?;

    String::from_utf8(report).map_err(|e| anyhow::anyhow!("Rapor format hatası: {}", e))
}

fn write_decision_entry(
    report: &mut Vec<u8>,
    id: i64,
    item: &PreparedDecisionExport,
    online_text: Option<&String>,
) -> Result<(), anyhow::Error> {
    let ctx = item.context.as_ref();
    writeln!(report, "--- Karar ID: {} ---", id)?;

    let mut wrote_metadata = false;
    if let Some(ctx) = ctx {
        wrote_metadata = write_context_section(report, ctx)?;
    }

    if let Some(ref decision) = item.local_decision {
        write_local_metadata(report, decision, ctx, wrote_metadata)?;
    }

    let mut body_written = false;
    if let Some(full_text) = ctx.and_then(|c| c.full_text.as_ref()) {
        if !full_text.trim().is_empty() {
            writeln!(report)?;
            writeln!(report, "Karar Metni:")?;
            writeln!(report, "{}", full_text)?;
            body_written = true;
        }
    }

    if !body_written && !item.chunk_texts.is_empty() {
        writeln!(report)?;
        writeln!(report, "Karar Metni:")?;
        for chunk_text in &item.chunk_texts {
            writeln!(report, "{}", chunk_text)?;
        }
        body_written = true;
    }

    if !body_written {
        if let Some(text) = online_text {
            writeln!(report)?;
            writeln!(report, "Karar Metni:")?;
            writeln!(report, "{}", text)?;
            body_written = true;
        }
    }

    if !body_written {
        writeln!(
            report,
            "(Karar metni bulunamadı — detay ekranında metin yüklenene kadar bekleyin)"
        )?;
    }

    writeln!(report)?;
    Ok(())
}

fn write_context_section(
    report: &mut Vec<u8>,
    ctx: &ExportDecisionContext,
) -> Result<bool, anyhow::Error> {
    let mut wrote_metadata = false;
    if let Some(ref source_type) = ctx.source_type {
        let label = match source_type.as_str() {
            "yargitay" => "Yargıtay",
            "bedesten" => "Bedesten",
            _ => source_type.as_str(),
        };
        writeln!(report, "Kaynak: {}", label)?;
        wrote_metadata = true;
    }
    if let Some(ref esas) = ctx.esas_no {
        writeln!(report, "Esas No: {}", esas)?;
        wrote_metadata = true;
    }
    if let Some(ref karar) = ctx.karar_no {
        writeln!(report, "Karar No: {}", karar)?;
        wrote_metadata = true;
    }
    if let Some(ref daire) = ctx.daire {
        writeln!(report, "Daire: {}", daire)?;
        wrote_metadata = true;
    }
    if let Some(ref summary) = ctx.summary {
        if !summary.trim().is_empty() {
            writeln!(report)?;
            writeln!(report, "YZ Özeti:")?;
            writeln!(report, "{}", summary)?;
        }
    }
    if let Some(ref ratio) = ctx.ratio_decidendi {
        if !ratio.trim().is_empty() {
            writeln!(report)?;
            writeln!(report, "Ratio Decidendi:")?;
            writeln!(report, "{}", ratio)?;
        }
    }
    if let Some(ref citation) = ctx.source_citation {
        if !citation.trim().is_empty() {
            writeln!(report)?;
            writeln!(report, "Kaynak Referansı:")?;
            writeln!(report, "{}", citation)?;
        }
    }
    Ok(wrote_metadata)
}

fn write_local_metadata(
    report: &mut Vec<u8>,
    decision: &Decision,
    ctx: Option<&ExportDecisionContext>,
    wrote_metadata: bool,
) -> Result<(), anyhow::Error> {
    if !wrote_metadata {
        writeln!(report, "Kaynak: {}", decision.source.as_str())?;
    }
    if ctx.is_none() || ctx.and_then(|c| c.esas_no.as_ref()).is_none() {
        if let Some(ref esas) = decision.esas_no {
            writeln!(report, "Esas No: {}", esas)?;
        }
    }
    if ctx.is_none() || ctx.and_then(|c| c.karar_no.as_ref()).is_none() {
        if let Some(ref karar) = decision.karar_no {
            writeln!(report, "Karar No: {}", karar)?;
        }
    }
    if ctx.is_none() || ctx.and_then(|c| c.daire.as_ref()).is_none() {
        if let Some(ref daire) = decision.daire {
            writeln!(report, "Daire: {}", daire)?;
        }
    }
    if ctx.is_none() {
        if let Some(ref summary) = decision.summary {
            writeln!(report)?;
            writeln!(report, "Özet:")?;
            writeln!(report, "{}", summary)?;
        }
    }
    Ok(())
}
