//! Regression: Tantivy can match a query only by stem ("camping" -> "camp") while the parsed
//! query, evaluated with implicit AND on the literal text, culls every hit. The Tantivy path
//! then fell back to the legacy lexical index without checking that it exists. Files indexed
//! with Tantivy have no legacy index, so `search` and `ask` failed with `LexNotEnabled`
//! instead of returning (possibly empty) results.

use memvid_core::types::AclEnforcementMode;
use memvid_core::{AskMode, AskRequest, Memvid, PutOptions, SearchRequest, VecEmbedder};

fn memory(name: &str) -> memvid_core::Result<(Memvid, std::path::PathBuf)> {
    let path = std::env::temp_dir().join(format!(
        "memvid_tantivy_lex_fallback_{name}_{}.mv2",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let mut mem = Memvid::create(&path)?;
    mem.put_bytes_with_options(
        b"Melanie camps by the lake and plans weekend trips.",
        PutOptions::builder()
            .title("camps")
            .uri("mv2://camps")
            .build(),
    )?;
    mem.put_bytes_with_options(
        b"Caroline paints portraits of her family.",
        PutOptions::builder()
            .title("portraits")
            .uri("mv2://portraits")
            .build(),
    )?;
    mem.commit()?;
    Ok((mem, path))
}

fn search_request(query: &str) -> SearchRequest {
    SearchRequest {
        query: query.to_string(),
        top_k: 5,
        snippet_chars: 200,
        uri: None,
        scope: None,
        cursor: None,
        #[cfg(feature = "temporal_track")]
        temporal: None,
        as_of_frame: None,
        as_of_ts: None,
        no_sketch: false,
        acl_context: None,
        acl_enforcement_mode: AclEnforcementMode::Audit,
    }
}

#[test]
fn search_with_stem_only_match_does_not_need_legacy_index() -> memvid_core::Result<()> {
    let (mut mem, path) = memory("search")?;
    // Every Tantivy hit is culled by the literal AND evaluation.
    let response = mem.search(search_request("camping planning"))?;
    assert!(
        response.hits.iter().all(|h| h.uri != "mv2://portraits"),
        "unrelated document returned: {:?}",
        response.hits
    );
    // A literal match still works as before.
    let response = mem.search(search_request("camps lake"))?;
    assert_eq!(
        response.hits.first().map(|h| h.uri.as_str()),
        Some("mv2://camps")
    );
    drop(mem);
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn ask_with_stem_only_match_does_not_need_legacy_index() -> memvid_core::Result<()> {
    let (mut mem, path) = memory("ask")?;
    let request = AskRequest {
        question: "camping planning".to_string(),
        top_k: 5,
        snippet_chars: 200,
        uri: None,
        scope: None,
        cursor: None,
        start: None,
        end: None,
        #[cfg(feature = "temporal_track")]
        temporal: None,
        context_only: true,
        mode: AskMode::Lex,
        as_of_frame: None,
        as_of_ts: None,
        adaptive: None,
        acl_context: None,
        acl_enforcement_mode: AclEnforcementMode::Audit,
    };
    mem.ask::<dyn VecEmbedder>(request, None)?;
    drop(mem);
    let _ = std::fs::remove_file(&path);
    Ok(())
}
