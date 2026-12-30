use kukla_lib::core::embedding::{Embedder, EmbeddingProfile};

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot / (na * nb)
}

#[tokio::test]
#[ignore = "huggingface'den multilingual-e5-small modelini indirir"]
async fn downloads_e5_small_and_embeds_asymmetrically_to_384_dims() {
    let profile = EmbeddingProfile::MultilingualE5Small;
    let dir = Embedder::download_missing_for(profile)
        .await
        .expect("model indirilemedi");
    assert!(Embedder::files_ready_for(profile));

    let embedder = tokio::task::spawn_blocking(move || Embedder::load_for(&dir, profile))
        .await
        .expect("yükleme görevi başarısız")
        .expect("model yüklenemedi");

    assert_eq!(embedder.dim(), 384);
    assert_eq!(embedder.profile(), profile);

    let q = embedder.embed_query("iş kazasından doğan manevi tazminat").unwrap();
    assert_eq!(q.len(), 384);
    let norm: f32 = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    assert!((norm - 1.0).abs() < 1e-3, "vektör normalize değil: {}", norm);

    let passages = vec![
        "İşçinin geçirdiği iş kazası nedeniyle manevi tazminat talebinin kabulü gerekir.".to_string(),
        "Kira sözleşmesinde aşırı ifa güçlüğü nedeniyle kira bedelinin uyarlanması istenmiştir.".to_string(),
    ];
    let pvecs = embedder.embed_passages_batch(&passages).unwrap();
    let related = cosine(&q, &pvecs[0]);
    let unrelated = cosine(&q, &pvecs[1]);
    println!("E5 benzerlik: ilgili={related:.4} ilgisiz={unrelated:.4}");
    assert!(related > unrelated, "E5 anlamsal sıralama ters: {related} <= {unrelated}");
}
