use crate::core::rag::retrieve::RetrievedSource;
use crate::models::{ChatMessage, ChatSource};

/// Prompt'a dahil edilen son mesaj sayısı (token bütçesi için sınırlı).
const HISTORY_WINDOW: usize = 8;
/// Geçmiş metninin toplam karakter sınırı.
const HISTORY_CHAR_CAP: usize = 6_000;

const CHAT_SYSTEM_PROMPT: &str = "Sen Türk hukuku ve Yargıtay/Danıştay içtihatları konusunda uzman bir hukuk asistanısın.\n\
ZORUNLU KURALLAR:\n\
- Yanıt dili TÜRKÇE olacak.\n\
- Yalnızca KAYNAK METİNLER ile genel hukuki bilgilerine dayanarak yanıt ver.\n\
- Her önemli iddia için dayandığın kaynağı [Kaynak N] biçiminde belirt.\n\
- Kaynaklarda bilgi yoksa bunu açıkça söyle; metin uydurma.\n\
- Dosya, terminal, tarayıcı veya başka bir araç KULLANMA; yalnızca yanıt metnini üret.\n\
- Yanıtın sonuna şu uyarıyı ekle: 'Bu yanıt bilgilendirme amaçlıdır; hukuki danışmanlık yerine geçmez.'";

/// Sohbet isteğinin yapısal parçaları.
pub struct ChatPromptParts {
    /// Sistem promptu + kaynaklar.
    pub system: String,
    /// Son N mesaj (rol, içerik).
    pub history: Vec<(String, String)>,
    /// Kullanıcının güncel sorusu.
    pub question: String,
}

/// Prompt parçalarını kurar (OpenAI uyumlu mesaj dizisi ve opencode metni
/// aynı içerikten türetilir).
pub fn build_chat_parts(
    history: &[ChatMessage],
    sources: &[RetrievedSource],
    question: &str,
) -> ChatPromptParts {
    let mut system = String::from(CHAT_SYSTEM_PROMPT);
    system.push_str("\n\n");
    system.push_str(&render_sources_block(sources));

    ChatPromptParts {
        system,
        history: history_pairs(history),
        question: question.to_string(),
    }
}

/// opencode için tek metin prompt'u.
pub fn build_chat_prompt(
    history: &[ChatMessage],
    sources: &[RetrievedSource],
    question: &str,
) -> String {
    render_opencode_prompt(&build_chat_parts(history, sources, question))
}

/// opencode için tek metin prompt'u (parçalardan üretilir).
pub(super) fn render_opencode_prompt(parts: &ChatPromptParts) -> String {
    let mut prompt = parts.system.clone();
    prompt.push('\n');

    if !parts.history.is_empty() {
        let mut transcript = String::new();
        for (role, content) in &parts.history {
            let label = if role == "assistant" {
                "Asistan"
            } else {
                "Kullanıcı"
            };
            transcript.push_str(&format!("{}: {}\n", label, content));
        }
        prompt.push_str("KONUŞMA GEÇMİŞİ:\n");
        prompt.push_str(&crate::utils::truncate_prompt_text(
            &transcript,
            HISTORY_CHAR_CAP,
        ));
        prompt.push_str("\n\n");
    }

    prompt.push_str("KULLANICI MESAJI:\n");
    prompt.push_str(&parts.question);
    prompt
}

/// Bulut sağlayıcıları için OpenAI uyumlu mesaj dizisi.
pub(super) fn cloud_messages(
    parts: &ChatPromptParts,
) -> Vec<crate::core::cloud_llm::ChatCompletionMessage> {
    let mut messages = vec![crate::core::cloud_llm::ChatCompletionMessage::system(
        parts.system.clone(),
    )];
    for (role, content) in &parts.history {
        let message = if role == "assistant" {
            crate::core::cloud_llm::ChatCompletionMessage::assistant(content.clone())
        } else {
            crate::core::cloud_llm::ChatCompletionMessage::user(content.clone())
        };
        messages.push(message);
    }
    messages.push(crate::core::cloud_llm::ChatCompletionMessage::user(
        parts.question.clone(),
    ));
    messages
}

/// Kaynak metinleri bloğunu üretir (hem opencode prompt'u hem bulut mesajı için).
fn render_sources_block(sources: &[RetrievedSource]) -> String {
    if sources.is_empty() {
        return "KAYNAK METİNLER: bu tur için yerel arşivden kaynak bulunamadı.\n".to_string();
    }

    let mut block = String::from("KAYNAK METİNLER:\n");
    for (index, source) in sources.iter().enumerate() {
        let origin = if source.kind == "web" {
            " [internet kaynağı]"
        } else {
            ""
        };
        block.push_str(&format!(
            "\n[Kaynak {}] {}{}\n{}\n",
            index + 1,
            source.label,
            origin,
            source.text
        ));
    }
    block.push('\n');
    block
}

/// Geçmiş penceresini (rol, içerik) çiftleri olarak döner.
fn history_pairs(history: &[ChatMessage]) -> Vec<(String, String)> {
    history
        .iter()
        .rev()
        .take(HISTORY_WINDOW)
        .rev()
        .map(|message| {
            let role = if message.role == "assistant" {
                "assistant".to_string()
            } else {
                "user".to_string()
            };
            (role, message.content.clone())
        })
        .collect()
}

pub(super) fn source_to_public(source: &RetrievedSource) -> ChatSource {
    ChatSource {
        label: source.label.clone(),
        url: source.url.clone(),
        kind: source.kind.to_string(),
        score: Some(source.score),
    }
}
