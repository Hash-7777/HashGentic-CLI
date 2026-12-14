//! Live web checks, run on purpose: cargo test --test web_live -- --ignored
use hashgentic::keys::Keys;
use hashgentic::web;

#[tokio::test]
#[ignore]
async fn free_search_and_fetch_work() {
    let (hits, by) = web::search("rust programming language book", &Keys::default(), 5)
        .await
        .unwrap();
    println!("{by}: {} hits", hits.len());
    for h in &hits {
        println!("- {} | {}", h.title, h.url);
    }
    assert!(!hits.is_empty());
    let page = web::fetch("https://www.rust-lang.org/").await.unwrap();
    println!("fetched {} ({} chars, {})", page.url, page.total, page.kind);
    assert!(page.text.contains("Rust"));
}
