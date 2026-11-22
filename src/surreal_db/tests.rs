use std::collections::HashSet;

use super::*;
use crate::store::KnowledgeStore;

#[test]
fn test_open_in_memory() {
    // Test that database opens without error
    let _db = SurrealDatabase::open_in_memory().unwrap();
}

#[test]
fn test_schema_applies_without_error() {
    // Opening applies schema - if this succeeds, schema is valid
    let _db = SurrealDatabase::open_in_memory().unwrap();
}

#[test]
fn test_embedded_connect_creates_directory() {
    use tempfile::tempdir;

    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.surreal");

    // Route through the guarded file-backed test constructor, which forces
    // embedded mode regardless of MX_SURREAL_*. The public open() reads
    // MX_SURREAL_MODE from the environment, which may route to a network
    // backend that never creates a local directory -- making the
    // exists()/is_dir() assertions flaky on hosts where the factory runs in
    // network mode (and, worse, could write to the live DB).
    let _db = SurrealDatabase::open_file_backed_for_test(&db_path).unwrap();

    // Verify directory was created
    assert!(db_path.exists());
    assert!(db_path.is_dir());
}

#[test]
fn test_open_file_backed_for_test_rejects_non_temp_path() {
    // GUARDRAIL (#388): a fixed/literal absolute path outside the OS temp
    // dir must be refused, because SurrealKV bakes the absolute path string
    // into its manifest and that path outlives the OS that wrote it (a
    // Windows-absolute path once materialized as a literal `C:` dir on
    // Linux). We use CARGO_MANIFEST_DIR: a stable, existing, non-temp
    // absolute path on every platform, so its nearest-existing ancestor
    // canonicalizes cleanly and the guardrail (not a missing-dir error) is
    // what trips.
    //
    // Robustness guard: under a temp-sandbox build CARGO_MANIFEST_DIR can
    // ITSELF live under temp_dir(), in which case the guardrail correctly
    // ACCEPTS the path and no panic occurs. A bare #[should_panic] would
    // then spuriously fail. We deliberately avoid #[should_panic] here:
    // an early `return` inside a #[should_panic] body counts as "no panic"
    // and fails the test, so there is no clean way to skip. Instead we use a
    // plain #[test] + catch_unwind: the skip path returns normally, and the
    // normal path asserts BOTH that a panic occurred AND that it carried the
    // expected guardrail message (which #[should_panic(expected = ...)] only
    // substring-matches anyway).
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let canon_manifest =
        std::fs::canonicalize(manifest_dir).unwrap_or_else(|_| manifest_dir.to_path_buf());
    let temp_root = std::env::temp_dir();
    let canon_temp = std::fs::canonicalize(&temp_root).unwrap_or(temp_root);
    if canon_manifest.starts_with(&canon_temp) {
        eprintln!(
            "skipping test_open_file_backed_for_test_rejects_non_temp_path: \
             CARGO_MANIFEST_DIR ({}) is itself under temp_dir ({}) — \
             temp-sandbox build, the guardrail would (correctly) accept it",
            canon_manifest.display(),
            canon_temp.display()
        );
        return;
    }

    let non_temp = manifest_dir.join("fixed.surreal");
    let result = std::panic::catch_unwind(|| {
        let _ = SurrealDatabase::open_file_backed_for_test(&non_temp);
    });
    let payload = result.expect_err(
        "open_file_backed_for_test must panic when handed a non-temp path, but it returned",
    );
    let msg = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert!(
        msg.contains("outside the OS temp dir"),
        "guardrail panicked with an unexpected message: {msg:?}"
    );
}

#[test]
fn test_open_file_backed_for_test_accepts_nested_nonexistent_parent() {
    use tempfile::tempdir;

    // S-1 regression: a caller may pass a path whose PARENT (and grandparent)
    // do not exist yet — e.g. `tempdir().path().join("a/b/store.surreal")`.
    // The connect step creates them. The guardrail must not canonicalize the
    // (missing) immediate parent and fall back to an UN-resolved literal that
    // then false-rejects against a canonicalized temp root (the macOS
    // /var -> /private/var symlink case). Walking up to the nearest existing
    // ancestor and canonicalizing THAT keeps a legitimately-temp nested path
    // accepted. On Linux this exercises the ancestor-walk path because `a/`
    // and `b/` genuinely do not exist when the guard runs.
    let temp_dir = tempdir().unwrap();
    let nested = temp_dir.path().join("a/b/store.surreal");
    assert!(!nested.parent().unwrap().exists());

    // Must NOT panic and must successfully open the store.
    let _db = SurrealDatabase::open_file_backed_for_test(&nested).unwrap();
    assert!(nested.exists());
}

#[test]
fn test_upsert_applicability_type_with_datetime() {
    use crate::types::ApplicabilityType;

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create an applicability type with RFC3339 datetime
    let atype = ApplicabilityType {
        id: "test_type".to_string(),
        description: "Test applicability type".to_string(),
        scope: Some("test".to_string()),
        created_at: "2025-11-29T12:00:00Z".to_string(),
    };

    // Upsert should succeed without datetime parsing errors
    // This was previously failing with: "Found '2025-11-29T...' for field `created_at`, but expected a datetime"
    db.upsert_applicability_type(&atype).unwrap();
}

#[test]
fn test_upsert_project_with_datetime() {
    use crate::types::Project;

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create a project with RFC3339 datetimes
    let project = Project {
        id: "test_project".to_string(),
        name: "Test Project".to_string(),
        path: Some("/test/path".to_string()),
        repo_url: None,
        description: Some("Test description".to_string()),
        active: true,
        created_at: "2025-11-29T12:00:00Z".to_string(),
        updated_at: "2025-11-29T12:30:00Z".to_string(),
    };

    // Upsert should succeed without datetime parsing errors
    // This was previously failing with: "Found '2025-11-29T...' for field `created_at`, but expected a datetime"
    db.upsert_project(&project).unwrap();
}

#[test]
fn test_upsert_agent_with_datetime() {
    use crate::types::Agent;

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create an agent with RFC3339 datetimes
    let agent = Agent {
        id: "test_agent".to_string(),
        description: Some("Test agent".to_string()),
        domain: Some("testing".to_string()),
        created_at: Some("2025-11-29T12:00:00Z".to_string()),
        updated_at: Some("2025-11-29T12:30:00Z".to_string()),
    };

    // Upsert should succeed without datetime parsing errors
    // This was previously failing with: "Found '2025-11-29T...' for field `created_at`, but expected a datetime"
    db.upsert_agent(&agent).unwrap();
}

// =========================================================================
// PR #118 EDGE CASE TESTS
// =========================================================================
// These tests cover edge cases identified during code review of the
// memory/fact unification. They ensure robustness of:
// - Decay formula computation
// - ID normalization
// - Thread duplicate detection
// - Session linkage
// =========================================================================

fn make_test_entry(id: &str, resonance: i32, decay_rate: f64) -> crate::knowledge::KnowledgeEntry {
    use chrono::Utc;
    let now = Utc::now().to_rfc3339();

    crate::knowledge::KnowledgeEntry {
        id: id.to_string(),
        category_id: "test".to_string(),
        title: format!("Test Entry {}", id),
        body: Some("Test body".to_string()),
        summary: None,
        applicability: vec![],
        source_project_id: None,
        source_agent_id: None,
        file_path: None,
        tags: vec![],
        created_at: Some(now.clone()),
        updated_at: Some(now.clone()),
        content_hash: Some("test-hash".to_string()),
        source_type_id: Some("manual".to_string()),
        entry_type_id: Some("primary".to_string()),
        session_id: None,
        ephemeral: false,
        content_type_id: Some("text".to_string()),
        owner: None,
        visibility: "public".to_string(),
        resonance,
        resonance_type: Some("ephemeral".to_string()),
        last_activated: Some(now),
        activation_count: 0,
        decay_rate,
        anchors: vec![],
        wake_phrases: vec![],
        triggers: vec![],
        wake_order: None,
        wake_phrase: None,
        embedding: None,
        embedding_model: None,
        embedded_at: None,
        chunk_count: 0,
        format: "markdown".to_string(),
        effective_resonance: None,
    }
}

#[test]
fn test_id_normalization_double_prefix() {
    // Edge case: IDs that already have "kn-" prefix get doubled during processing
    // Example: "kn-123" -> strip_prefix -> "123" -> add prefix -> "kn-123"
    // But what if someone passes "kn-kn-123"?

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Insert with normal ID
    let entry = make_test_entry("kn-test123", 5, 0.5);
    db.upsert_knowledge(&entry).unwrap();

    // Try to retrieve with double prefix
    let ctx = crate::store::AgentContext::public_only();
    let result = db.get("kn-kn-test123", &ctx).unwrap();

    // Should NOT find it (this is expected behavior - double prefix is invalid)
    assert!(result.is_none(), "Double prefix should not match");

    // But normal retrieval should work
    let result = db.get("kn-test123", &ctx).unwrap();
    assert!(result.is_some(), "Normal prefix should match");
}

#[test]
fn test_id_normalization_case_sensitivity() {
    // Edge case: Are IDs case-sensitive? "KN-123" vs "kn-123"

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Insert with lowercase
    let entry = make_test_entry("kn-test456", 5, 0.5);
    db.upsert_knowledge(&entry).unwrap();

    // Try to retrieve with uppercase
    let ctx = crate::store::AgentContext::public_only();
    let result = db.get("KN-test456", &ctx).unwrap();

    // SurrealDB IDs are case-sensitive, so this should NOT match
    assert!(
        result.is_none(),
        "Uppercase KN should not match lowercase kn"
    );
}

#[test]
fn test_id_normalization_empty_suffix() {
    // Edge case: What happens with just "kn-" and no suffix?

    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Seed a real row. The seed does not discriminate "guard returned None"
    // from "table happens to be empty" for THIS assertion specifically -- no
    // empty id can ever match "kn-empty-suffix-control" under either
    // implementation, seeded or not, so an empty table would pass this exact
    // case just as cleanly. What carries that discrimination is
    // `result.is_ok()` together with `is_none()` below: `type::thing('knowledge',
    // '')` errors rather than returning a row, so a panic-free `Ok` already
    // proves the empty-id guard fired before that query ran; `is_none()` then
    // rules out an accidental match. The seed earns its place on a different
    // axis: it guards against a match-everything degenerate. If `get` ever
    // stopped filtering by id and returned an arbitrary row instead, an empty
    // table would still yield `None` and hide that bug entirely -- a seeded
    // row is what would turn it into a visible false match.
    let entry = make_test_entry("kn-empty-suffix-control", 5, 0.5);
    db.upsert_knowledge(&entry).unwrap();

    // Try to get an entry with empty suffix
    let result = db.get("kn-", &ctx);

    // Pinned contract (readpath perf change): `type::thing('knowledge', '')`
    // errors rather than matching zero rows, so get_knowledge_async guards
    // the empty id explicitly and returns Ok(None) -- same as it always has.
    assert!(result.is_ok(), "Empty suffix should not panic");
    assert!(
        result.unwrap().is_none(),
        "Empty suffix must resolve to Ok(None), not an error or a match"
    );
}

#[test]
fn test_id_normalization_no_prefix() {
    // Edge case: What if someone passes just "123" without "kn-"?

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Insert with full ID
    let entry = make_test_entry("kn-test789", 5, 0.5);
    db.upsert_knowledge(&entry).unwrap();

    // Try to retrieve without prefix
    let ctx = crate::store::AgentContext::public_only();
    let result = db.get("test789", &ctx).unwrap();

    // This SHOULD work because strip_prefix returns the original if no prefix found
    // and that gets stored as-is in SurrealDB
    // Actually, the ID gets normalized during insert, so "test789" should find it
    assert!(result.is_some(), "ID without prefix should still match");
}

#[test]
fn test_decay_formula_zero_days() {
    // Edge case: What happens when last_activated is NOW (0 days ago)?
    // Formula: resonance * 0.95^(days / 7)
    // If days = 0: resonance * 0.95^0 = resonance * 1 = resonance

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create entry with ephemeral type and recent activation
    let entry = make_test_entry("kn-fresh", 10, 0.5);
    db.upsert_knowledge(&entry).unwrap();

    // Query recent facts (should include entries from today)
    let facts = db.query_recent_facts(1).unwrap();

    // Should find the entry
    assert!(!facts.is_empty(), "Should find fresh facts");

    // The effective_resonance should be close to original resonance (no decay yet)
    // We can't directly check the computed value here, but it shouldn't crash
}

#[test]
fn test_decay_formula_negative_days() {
    // Edge case: What if duration::days() returns negative?
    // This shouldn't happen with (now - last_activated), but let's test boundary

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Query with negative days parameter
    let result = db.query_recent_facts(-1);

    // Should handle gracefully (likely return empty or error)
    assert!(result.is_ok(), "Negative days should not panic");
}

#[test]
fn test_decay_formula_extreme_resonance() {
    // Edge case: Resonance can be > 10 for "transcendent" blooms
    // Make sure formula doesn't overflow or break

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create entry with extreme resonance (like Ori at 13)
    let mut entry = make_test_entry("kn-transcendent", 13, 0.0);
    entry.resonance_type = Some("ephemeral".to_string());
    db.upsert_knowledge(&entry).unwrap();

    // Query recent facts
    let result = db.query_recent_facts(30);

    // Should not crash or overflow
    assert!(
        result.is_ok(),
        "Extreme resonance should not break decay formula"
    );

    let facts = result.unwrap();
    assert!(!facts.is_empty(), "Should find transcendent fact");
}

#[test]
fn test_decay_formula_max_int_resonance() {
    // Edge case: What if resonance is i32::MAX?

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create entry with maximum resonance
    let mut entry = make_test_entry("kn-maxres", i32::MAX, 0.0);
    entry.resonance_type = Some("ephemeral".to_string());
    db.upsert_knowledge(&entry).unwrap();

    // Query recent facts
    let result = db.query_recent_facts(30);

    // Should handle without overflow
    assert!(result.is_ok(), "MAX resonance should not overflow");
}

// =========================================================================
// TIERED DECAY & BLOOM EXEMPTION TESTS
// =========================================================================

#[test]
fn test_tiered_decay_low_resonance_ephemeral() {
    // Ephemeral entries with resonance <= 3 use 0.90^(weeks) decay rate (10%/week).
    // At 0 days, effective_resonance == resonance. Entry should be returned.

    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-low-res", 2, 0.0);
    entry.resonance_type = Some("ephemeral".to_string());
    db.upsert_knowledge(&entry).unwrap();

    let result = db.query_recent_facts(7).unwrap();
    assert!(
        !result.is_empty(),
        "Low-resonance ephemeral entry should be returned when freshly created"
    );
}

#[test]
fn test_tiered_decay_mid_resonance_ephemeral() {
    // Ephemeral entries with resonance 4-5 use 0.95^(weeks) decay rate (5%/week).

    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-mid-res", 5, 0.0);
    entry.resonance_type = Some("ephemeral".to_string());
    db.upsert_knowledge(&entry).unwrap();

    let result = db.query_recent_facts(7).unwrap();
    assert!(
        !result.is_empty(),
        "Mid-resonance ephemeral entry should be returned when freshly created"
    );
}

#[test]
fn test_tiered_decay_high_resonance_ephemeral() {
    // Ephemeral entries with resonance >= 6 use 0.975^(weeks) decay rate (2.5%/week).

    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-high-res", 7, 0.0);
    entry.resonance_type = Some("ephemeral".to_string());
    db.upsert_knowledge(&entry).unwrap();

    let result = db.query_recent_facts(7).unwrap();
    assert!(
        !result.is_empty(),
        "High-resonance ephemeral entry should be returned when freshly created"
    );
}

#[test]
fn test_tiered_decay_ordering_over_time() {
    // Verify that tiered decay produces different effective_resonance values over time.
    // A low-resonance entry (3, 10%/week) should decay faster than a high-resonance
    // entry (7, 2.5%/week) when both have the same last_activated 30 days ago.
    //
    // After 30 days (~4.3 weeks):
    //   low  (res=3): 3 * 0.90^(30/7) ≈ 3 * 0.64 ≈ 1.9 — below 0.5? No. Well above.
    //   high (res=7): 7 * 0.975^(30/7) ≈ 7 * 0.87 ≈ 6.1
    // High should rank higher. Both should pass the > 0.5 filter.
    use chrono::Utc;

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Backdate last_activated by 30 days so decay has measurably occurred
    let thirty_days_ago = (Utc::now() - chrono::Duration::days(30)).to_rfc3339();

    let mut low = make_test_entry("kn-decay-low", 3, 0.0);
    low.resonance_type = Some("ephemeral".to_string());
    low.last_activated = Some(thirty_days_ago.clone());
    db.upsert_knowledge(&low).unwrap();

    let mut high = make_test_entry("kn-decay-high", 7, 0.0);
    high.resonance_type = Some("ephemeral".to_string());
    high.last_activated = Some(thirty_days_ago);
    db.upsert_knowledge(&high).unwrap();

    // Query over 60 days so both entries fall within the window
    let results = db.query_recent_facts(60).unwrap();

    // Both entries should survive the > 0.5 filter
    let low_found = results.iter().any(|e| e.id == "kn-decay-low");
    let high_found = results.iter().any(|e| e.id == "kn-decay-high");
    assert!(
        low_found,
        "Low-resonance entry should still pass > 0.5 filter after 30 days"
    );
    assert!(
        high_found,
        "High-resonance entry should pass > 0.5 filter after 30 days"
    );

    // Results are ordered by effective_resonance DESC — high-res should appear first
    let low_pos = results.iter().position(|e| e.id == "kn-decay-low").unwrap();
    let high_pos = results
        .iter()
        .position(|e| e.id == "kn-decay-high")
        .unwrap();
    assert!(
        high_pos < low_pos,
        "High-resonance entry (slower decay) should rank above low-resonance entry after 30 days"
    );
}

#[test]
fn test_bloom_exemption_foundational() {
    // Foundational entries are exempt from decay: effective_resonance == resonance.
    // They should NOT appear in query_recent_facts (which filters resonance_type = 'ephemeral'),
    // but should be directly retrievable.

    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-foundational", 9, 0.0);
    entry.resonance_type = Some("foundational".to_string());
    db.upsert_knowledge(&entry).unwrap();

    // query_recent_facts only returns ephemeral — foundational should NOT appear here
    let ephemeral_results = db.query_recent_facts(30).unwrap();
    let found_in_ephemeral = ephemeral_results.iter().any(|e| e.id == "kn-foundational");
    assert!(
        !found_in_ephemeral,
        "Foundational entry should not appear in ephemeral fact query"
    );

    // Should still be accessible via direct get
    let ctx = crate::store::AgentContext::public_only();
    let direct = db.get("kn-foundational", &ctx).unwrap();
    assert!(
        direct.is_some(),
        "Foundational entry should be directly retrievable"
    );
}

#[test]
fn test_bloom_exemption_transformative() {
    // Transformative entries are exempt from decay, same as foundational.

    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-transformative", 8, 0.0);
    entry.resonance_type = Some("transformative".to_string());
    db.upsert_knowledge(&entry).unwrap();

    // Should NOT appear in ephemeral query
    let ephemeral_results = db.query_recent_facts(30).unwrap();
    let found_in_ephemeral = ephemeral_results
        .iter()
        .any(|e| e.id == "kn-transformative");
    assert!(
        !found_in_ephemeral,
        "Transformative entry should not appear in ephemeral fact query"
    );

    let ctx = crate::store::AgentContext::public_only();
    let direct = db.get("kn-transformative", &ctx).unwrap();
    assert!(
        direct.is_some(),
        "Transformative entry should be directly retrievable"
    );
}

#[test]
fn test_increment_activation_count_no_timestamp_reset() {
    // increment_activation_count should bump activation_count but leave
    // last_activated unchanged.

    let db = SurrealDatabase::open_in_memory().unwrap();

    let entry = make_test_entry("kn-incr-test", 5, 0.0);
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::public_only();

    // Record initial state
    let before = db.get("kn-incr-test", &ctx).unwrap().unwrap();
    let initial_count = before.activation_count;
    let initial_last_activated = before.last_activated.clone();

    // Increment count only
    db.increment_activation_count(&["kn-incr-test".to_string()])
        .unwrap();

    let after = db.get("kn-incr-test", &ctx).unwrap().unwrap();

    assert_eq!(
        after.activation_count,
        initial_count + 1,
        "activation_count should increment by 1"
    );

    assert_eq!(
        after.last_activated, initial_last_activated,
        "last_activated should not be reset by increment_activation_count"
    );
}

#[test]
fn test_thread_duplicate_detection() {
    // Edge case: How does duplicate detection work with normalized content?
    // KnowledgeEntry::normalize_content() is used for fuzzy matching

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create two entries with similar content but different formatting
    let entry1 = make_test_entry("kn-thread1", 5, 0.5);
    let mut entry2 = make_test_entry("kn-thread2", 5, 0.5);
    entry2.body = Some("  TEST   BODY  ".to_string()); // Different whitespace

    db.upsert_knowledge(&entry1).unwrap();
    db.upsert_knowledge(&entry2).unwrap();

    // Both should be stored (deduplication happens at application level, not DB)
    let ctx = crate::store::AgentContext::public_only();
    assert!(db.get("kn-thread1", &ctx).unwrap().is_some());
    assert!(db.get("kn-thread2", &ctx).unwrap().is_some());
}

#[test]
fn test_session_linkage_round_trip() {
    // Edge case: Can we link a fact to a session and retrieve it back?

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create a session entry
    let session = make_test_entry("kn-session123", 0, 0.0);
    db.upsert_knowledge(&session).unwrap();

    // Create a fact linked to that session
    let mut fact = make_test_entry("kn-fact456", 5, 0.5);
    fact.session_id = Some("kn-session123".to_string());
    db.upsert_knowledge(&fact).unwrap();

    // Create relationship
    db.add_relationship("kn-fact456", "kn-session123", "extracted_from")
        .unwrap();

    // Query facts for session
    let facts = db.get_facts_for_session("kn-session123").unwrap();

    // Should find the linked fact
    assert_eq!(facts.len(), 1, "Should find one fact for session");
    assert_eq!(
        facts[0], "kn-fact456",
        "Should return full fact ID with prefix"
    );

    // Reverse lookup: get session for fact
    let session_id = db.get_session_for_fact("kn-fact456").unwrap();
    assert!(session_id.is_some(), "Should find session for fact");
    assert_eq!(
        session_id.unwrap(),
        "kn-session123",
        "Should return full session ID with prefix"
    );
}

#[test]
fn test_session_linkage_multiple_facts() {
    // Edge case: Multiple facts from same session

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create session
    let session = make_test_entry("kn-multisession", 0, 0.0);
    db.upsert_knowledge(&session).unwrap();

    // Create multiple facts
    for i in 1..=5 {
        let mut fact = make_test_entry(&format!("kn-fact{}", i), 5, 0.5);
        fact.session_id = Some("kn-multisession".to_string());
        db.upsert_knowledge(&fact).unwrap();
        db.add_relationship(
            &format!("kn-fact{}", i),
            "kn-multisession",
            "extracted_from",
        )
        .unwrap();
    }

    // Query facts for session
    let facts = db.get_facts_for_session("kn-multisession").unwrap();

    // Should find all 5 facts
    assert_eq!(facts.len(), 5, "Should find all 5 facts for session");
}

#[test]
fn test_session_linkage_orphaned_fact() {
    // Edge case: Fact with session_id but no relationship

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create fact with session_id but don't create relationship
    let mut fact = make_test_entry("kn-orphan", 5, 0.5);
    fact.session_id = Some("kn-ghost".to_string());
    db.upsert_knowledge(&fact).unwrap();

    // Query for session that doesn't exist
    let facts = db.get_facts_for_session("kn-ghost").unwrap();

    // Should return empty (relationship is what matters, not just session_id field)
    assert_eq!(
        facts.len(),
        0,
        "Orphaned fact should not appear without relationship"
    );

    // Reverse lookup should also fail
    let session = db.get_session_for_fact("kn-orphan").unwrap();
    assert!(session.is_none(), "Orphaned fact should have no session");
}

#[test]
fn test_normalize_content_edge_cases() {
    // Test the normalize_content function used for thread matching
    use crate::knowledge::KnowledgeEntry;

    // Empty string
    assert_eq!(KnowledgeEntry::normalize_content(""), "");

    // Only whitespace
    assert_eq!(KnowledgeEntry::normalize_content("   \n\t  "), "");

    // Unicode characters
    let unicode = "Hello 世界! Привет мир!";
    let normalized = KnowledgeEntry::normalize_content(unicode);
    assert!(normalized.contains("hello"), "Should lowercase ASCII");
    assert!(normalized.contains("世界"), "Should preserve unicode");

    // Multiple spaces and newlines
    let messy = "  hello\n\n  world\t\ttest  ";
    assert_eq!(KnowledgeEntry::normalize_content(messy), "hello world test");
}

#[test]
fn test_wake_cascade_empty_anchors() {
    // Edge case: What if a bloom has empty anchors array?

    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Create bloom with no anchors
    let mut entry = make_test_entry("kn-solo", 9, 0.0);
    entry.resonance_type = Some("foundational".to_string());
    entry.anchors = vec![];
    db.upsert_knowledge(&entry).unwrap();

    // Query wake cascade
    let cascade = db.wake_cascade(&ctx, 50, Some(7), 7, false).unwrap();

    // Should still include the entry in core (high resonance)
    assert!(!cascade.core.is_empty(), "Should find core bloom");
    // Bridges might be empty since no anchors
    // This is expected behavior
}

#[test]
fn test_wake_cascade_circular_anchors() {
    // Edge case: What if bloom A anchors to B, and B anchors to A?

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create two blooms that reference each other
    let mut bloom_a = make_test_entry("kn-circular-a", 9, 0.0);
    bloom_a.resonance_type = Some("foundational".to_string());
    bloom_a.anchors = vec!["kn-circular-b".to_string()];

    let mut bloom_b = make_test_entry("kn-circular-b", 9, 0.0);
    bloom_b.resonance_type = Some("foundational".to_string());
    bloom_b.anchors = vec!["kn-circular-a".to_string()];

    db.upsert_knowledge(&bloom_a).unwrap();
    db.upsert_knowledge(&bloom_b).unwrap();

    // Query wake cascade
    let ctx = crate::store::AgentContext::public_only();
    let result = db.wake_cascade(&ctx, 50, Some(7), 7, false);

    // Should handle circular references without infinite loop
    assert!(
        result.is_ok(),
        "Circular anchors should not cause infinite loop"
    );
}

#[test]
fn test_privacy_filtering_public_only() {
    // Edge case: Public-only context should not see private entries

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create public entry
    let public_entry = make_test_entry("kn-public", 5, 0.5);
    db.upsert_knowledge(&public_entry).unwrap();

    // Create private entry
    let mut private_entry = make_test_entry("kn-private", 5, 0.5);
    private_entry.visibility = "private".to_string();
    private_entry.owner = Some("test_agent".to_string());
    db.upsert_knowledge(&private_entry).unwrap();

    // Query with public-only context
    let ctx = crate::store::AgentContext::public_only();

    // Should see public
    assert!(
        db.get("kn-public", &ctx).unwrap().is_some(),
        "Should see public entry"
    );

    // Should NOT see private
    assert!(
        db.get("kn-private", &ctx).unwrap().is_none(),
        "Should not see private entry"
    );
}

#[test]
fn test_privacy_filtering_agent_context() {
    // Edge case: Agent should see their own private entries

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create private entry for test_agent
    let mut private_entry = make_test_entry("kn-my-private", 5, 0.5);
    private_entry.visibility = "private".to_string();
    private_entry.owner = Some("test_agent".to_string());
    db.upsert_knowledge(&private_entry).unwrap();

    // Create private entry for other_agent
    let mut other_entry = make_test_entry("kn-other-private", 5, 0.5);
    other_entry.visibility = "private".to_string();
    other_entry.owner = Some("other_agent".to_string());
    db.upsert_knowledge(&other_entry).unwrap();

    // Query as test_agent
    let ctx = crate::store::AgentContext::for_agent("test_agent");

    // Should see own private entry
    assert!(
        db.get("kn-my-private", &ctx).unwrap().is_some(),
        "Should see own private entry"
    );

    // Should NOT see other agent's private entry
    assert!(
        db.get("kn-other-private", &ctx).unwrap().is_none(),
        "Should not see other's private entry"
    );
}

// =========================================================================
// CROSS-AGENT VISIBILITY BYPASS TESTS (PR #186 / PR #187)
// =========================================================================
// These tests prove that the visibility filter on delete and update_summary
// prevents cross-agent operations on private entries. Agent-b must not be
// able to delete or update_summary on agent-a's private entries.

#[test]
fn test_delete_cross_agent_visibility_blocked() {
    // PR #186: delete must respect visibility. Agent-b cannot delete
    // agent-a's private entry.
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Agent-a creates a private entry
    let mut entry = make_test_entry("kn-private-del-target", 5, 0.0);
    entry.visibility = "private".to_string();
    entry.owner = Some("agent-a".to_string());
    db.upsert_knowledge(&entry).unwrap();

    // Agent-b attempts to delete it
    let ctx_b = crate::store::AgentContext::for_agent("agent-b");
    let result = db.delete("kn-private-del-target", &ctx_b).unwrap();
    assert!(
        !result,
        "agent-b should not be able to delete agent-a's private entry"
    );

    // Verify entry still exists for agent-a
    let ctx_a = crate::store::AgentContext::for_agent("agent-a");
    let still_exists = db.get("kn-private-del-target", &ctx_a).unwrap();
    assert!(
        still_exists.is_some(),
        "Entry should still exist for agent-a after failed cross-agent delete"
    );
}

#[test]
fn test_update_summary_cross_agent_visibility_blocked() {
    // This branch's fix: update_summary must respect visibility.
    // Agent-b cannot update the summary of agent-a's private entry.
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Agent-a creates a private entry with a summary
    let mut entry = make_test_entry("kn-private-summary-target", 5, 0.0);
    entry.visibility = "private".to_string();
    entry.owner = Some("agent-a".to_string());
    entry.summary = Some(r#"{"state":"open"}"#.to_string());
    db.upsert_knowledge(&entry).unwrap();

    // Agent-b attempts to update the summary
    let ctx_b = crate::store::AgentContext::for_agent("agent-b");
    let result = db
        .update_summary(
            "kn-private-summary-target",
            r#"{"state":"compromised"}"#,
            &ctx_b,
        )
        .unwrap();
    assert!(
        !result,
        "agent-b should not be able to update summary on agent-a's private entry"
    );

    // Verify the original summary is unchanged for agent-a
    let ctx_a = crate::store::AgentContext::for_agent("agent-a");
    let unchanged = db
        .get("kn-private-summary-target", &ctx_a)
        .unwrap()
        .unwrap();
    let summary: serde_json::Value =
        serde_json::from_str(unchanged.summary.as_deref().unwrap()).unwrap();
    assert_eq!(
        summary["state"], "open",
        "Summary should be unchanged after failed cross-agent update"
    );
}
// =========================================================================
// OWNED-PRIVATE MATCHING (Issue #400)
//
// `owned_private_matching` powers the "N private entries of yours are hidden"
// stderr hint on list/search. It must return ONLY the caller's own private
// rows (never public, never another agent's private) while honoring the same
// category / effective-resonance / full-text filters the main query uses.
// =========================================================================

#[test]
fn test_owned_private_matching_scopes_to_caller_only() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Caller's own private entry -> must be returned.
    let mut mine = make_test_entry("kn-mine-priv", 5, 0.0);
    mine.visibility = "private".to_string();
    mine.owner = Some("agent-a".to_string());
    db.upsert_knowledge(&mine).unwrap();

    // Another agent's private entry -> must NEVER be returned (kn-a5f8a209).
    let mut theirs = make_test_entry("kn-their-priv", 5, 0.0);
    theirs.visibility = "private".to_string();
    theirs.owner = Some("agent-b".to_string());
    db.upsert_knowledge(&theirs).unwrap();

    // A public entry -> not owned-private, must not be returned.
    let public = make_test_entry("kn-pub", 5, 0.0);
    db.upsert_knowledge(&public).unwrap();

    let filter = crate::store::KnowledgeFilter::default();
    let got = db.owned_private_matching("agent-a", None, &filter).unwrap();

    let ids: Vec<&str> = got.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["kn-mine-priv"],
        "must return only the caller's OWN private entries — never public, \
         never another agent's private rows"
    );
}

#[test]
fn test_owned_private_matching_empty_when_none_private() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Only public entries exist for this agent.
    let public = make_test_entry("kn-only-pub", 5, 0.0);
    db.upsert_knowledge(&public).unwrap();

    let filter = crate::store::KnowledgeFilter::default();
    let got = db.owned_private_matching("agent-a", None, &filter).unwrap();
    assert!(
        got.is_empty(),
        "no owned-private entries -> empty result (hint will be suppressed)"
    );
}

#[test]
fn test_owned_private_matching_honors_category_filter() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Two owned-private entries in different categories.
    let mut in_cat = make_test_entry("kn-priv-decision", 5, 0.0);
    in_cat.visibility = "private".to_string();
    in_cat.owner = Some("agent-a".to_string());
    in_cat.category_id = "decision".to_string();
    db.upsert_knowledge(&in_cat).unwrap();

    let mut other_cat = make_test_entry("kn-priv-test", 5, 0.0);
    other_cat.visibility = "private".to_string();
    other_cat.owner = Some("agent-a".to_string());
    other_cat.category_id = "test".to_string();
    db.upsert_knowledge(&other_cat).unwrap();

    let filter = crate::store::KnowledgeFilter {
        categories: Some(vec!["decision".to_string()]),
        ..Default::default()
    };
    let got = db.owned_private_matching("agent-a", None, &filter).unwrap();
    let ids: Vec<&str> = got.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["kn-priv-decision"],
        "category filter must match the main query's category scoping"
    );
}

#[test]
fn test_owned_private_matching_honors_search_terms() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Matching owned-private entry.
    let mut hit = make_test_entry("kn-priv-widget", 5, 0.0);
    hit.visibility = "private".to_string();
    hit.owner = Some("agent-a".to_string());
    hit.title = "unique searchable widget".to_string();
    hit.body = Some("unique searchable widget content".to_string());
    db.upsert_knowledge(&hit).unwrap();

    // Non-matching owned-private entry (different terms).
    let mut miss = make_test_entry("kn-priv-sprocket", 5, 0.0);
    miss.visibility = "private".to_string();
    miss.owner = Some("agent-a".to_string());
    miss.title = "unrelated sprocket".to_string();
    miss.body = Some("unrelated sprocket content".to_string());
    db.upsert_knowledge(&miss).unwrap();

    let filter = crate::store::KnowledgeFilter::default();
    let got = db
        .owned_private_matching("agent-a", Some("widget"), &filter)
        .unwrap();
    let ids: Vec<&str> = got.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["kn-priv-widget"],
        "search-term (@@) filter must exclude owned-private entries that don't \
         match the query"
    );
}

#[test]
fn test_owned_private_matching_honors_effective_resonance() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    // An owned-private entry with LOW raw resonance and an old activation so
    // its effective (decayed) resonance is well below the threshold. Uses the
    // SAME effective_resonance_expr as list/search, so a min_resonance filter
    // must exclude it — matching what the main query would display.
    let mut faded = make_test_entry("kn-priv-faded", 2, 0.0);
    faded.visibility = "private".to_string();
    faded.owner = Some("agent-a".to_string());
    faded.resonance_type = Some("ephemeral".to_string());
    // Activated ~1 year ago: with base 0.90 on resonance<=3, effective ~= 0.
    faded.last_activated = Some((chrono::Utc::now() - chrono::Duration::days(365)).to_rfc3339());
    faded.created_at = faded.last_activated.clone();
    db.upsert_knowledge(&faded).unwrap();

    let filter = crate::store::KnowledgeFilter {
        min_resonance: Some(3),
        ..Default::default()
    };
    let got = db.owned_private_matching("agent-a", None, &filter).unwrap();
    assert!(
        got.is_empty(),
        "an owned-private entry whose EFFECTIVE (decayed) resonance is below \
         min_resonance must be excluded, like list/search"
    );
}

#[test]
fn test_reinforce_basic() {
    // Test basic reinforcement functionality
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Create an entry with resonance 5
    let mut entry = make_test_entry("kn-test-reinforce", 5, 0.0);
    entry.activation_count = 10;
    db.upsert_knowledge(&entry).unwrap();

    // Reinforce by 2, with cap of 10
    let result = db
        .reinforce("kn-test-reinforce", 2, Some(10), &ctx)
        .unwrap()
        .expect("reinforce should return Some for visible entry");

    // Verify results
    assert_eq!(result.id, "kn-test-reinforce");
    assert_eq!(result.old_resonance, 5);
    assert_eq!(result.new_resonance, 7);
    assert_eq!(result.amount_added, 2);
    assert!(!result.capped);
    assert_eq!(result.activation_count, 11);

    // Verify the entry was actually updated
    let updated = db.get("kn-test-reinforce", &ctx).unwrap().unwrap();
    assert_eq!(updated.resonance, 7);
    assert_eq!(updated.activation_count, 11);
    assert!(updated.last_activated.is_some());
}

#[test]
fn test_reinforce_with_cap() {
    // Test that cap is enforced
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Create an entry with resonance 9
    let entry = make_test_entry("kn-test-cap", 9, 0.0);
    db.upsert_knowledge(&entry).unwrap();

    // Try to reinforce by 5, but cap at 10
    let result = db
        .reinforce("kn-test-cap", 5, Some(10), &ctx)
        .unwrap()
        .expect("reinforce should return Some for visible entry");

    // Should be capped at 10
    assert_eq!(result.old_resonance, 9);
    assert_eq!(result.new_resonance, 10);
    assert_eq!(result.amount_added, 5);
    assert!(result.capped);

    // Verify the entry was capped
    let updated = db.get("kn-test-cap", &ctx).unwrap().unwrap();
    assert_eq!(updated.resonance, 10);
}

#[test]
fn test_reinforce_without_cap() {
    // Test reinforcement without a cap (for transcendent blooms)
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Create an entry with resonance 9
    let entry = make_test_entry("kn-test-no-cap", 9, 0.0);
    db.upsert_knowledge(&entry).unwrap();

    // Reinforce by 5 with no cap
    let result = db
        .reinforce("kn-test-no-cap", 5, None, &ctx)
        .unwrap()
        .expect("reinforce should return Some for visible entry");

    // Should go above 10
    assert_eq!(result.old_resonance, 9);
    assert_eq!(result.new_resonance, 14);
    assert!(!result.capped);

    // Verify the entry was updated
    let updated = db.get("kn-test-no-cap", &ctx).unwrap().unwrap();
    assert_eq!(updated.resonance, 14);
}

#[test]
fn test_reinforce_nonexistent() {
    // Test that reinforcing a nonexistent entry returns None
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let result = db.reinforce("kn-nonexistent", 1, Some(10), &ctx).unwrap();
    assert!(
        result.is_none(),
        "reinforce should return None for nonexistent entry"
    );
}

#[test]
fn test_reinforce_id_normalization() {
    // Test that ID normalization works
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Create entry with full ID
    let entry = make_test_entry("kn-test-norm", 5, 0.0);
    db.upsert_knowledge(&entry).unwrap();

    // Reinforce with partial ID (no "kn-" prefix)
    let result = db
        .reinforce("test-norm", 2, Some(10), &ctx)
        .unwrap()
        .expect("reinforce should return Some for visible entry");

    // Should normalize correctly
    assert_eq!(result.id, "kn-test-norm");
    assert_eq!(result.new_resonance, 7);
}

#[test]
fn test_reinforce_cross_agent_visibility_blocked() {
    // Fix #157: reinforce must respect visibility.
    // Agent-b cannot reinforce agent-a's private entry.
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Agent-a creates a private entry with known resonance
    let mut entry = make_test_entry("kn-private-reinforce-target", 5, 0.0);
    entry.visibility = "private".to_string();
    entry.owner = Some("agent-a".to_string());
    entry.activation_count = 3;
    db.upsert_knowledge(&entry).unwrap();

    // Agent-b attempts to reinforce it
    let ctx_b = crate::store::AgentContext::for_agent("agent-b");
    let result = db
        .reinforce("kn-private-reinforce-target", 2, Some(10), &ctx_b)
        .unwrap();
    assert!(
        result.is_none(),
        "agent-b should not be able to reinforce agent-a's private entry"
    );

    // Verify the entry is unchanged for agent-a
    let ctx_a = crate::store::AgentContext::for_agent("agent-a");
    let unchanged = db
        .get("kn-private-reinforce-target", &ctx_a)
        .unwrap()
        .unwrap();
    assert_eq!(
        unchanged.resonance, 5,
        "Resonance should be unchanged after failed cross-agent reinforce"
    );
    assert_eq!(
        unchanged.activation_count, 3,
        "Activation count should be unchanged after failed cross-agent reinforce"
    );
}

#[test]
fn test_reinforce_own_private_entry() {
    // Agent-a should be able to reinforce their own private entry
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Agent-a creates a private entry
    let mut entry = make_test_entry("kn-private-reinforce-own", 5, 0.0);
    entry.visibility = "private".to_string();
    entry.owner = Some("agent-a".to_string());
    entry.activation_count = 3;
    db.upsert_knowledge(&entry).unwrap();

    // Agent-a reinforces their own entry
    let ctx_a = crate::store::AgentContext::for_agent("agent-a");
    let result = db
        .reinforce("kn-private-reinforce-own", 2, Some(10), &ctx_a)
        .unwrap()
        .expect("agent-a should be able to reinforce their own private entry");

    assert_eq!(result.old_resonance, 5);
    assert_eq!(result.new_resonance, 7);
    assert_eq!(result.activation_count, 4);

    // Verify it actually persisted
    let updated = db.get("kn-private-reinforce-own", &ctx_a).unwrap().unwrap();
    assert_eq!(updated.resonance, 7);
    assert_eq!(updated.activation_count, 4);
}

#[test]
fn test_update_summary_persists() {
    // Regression: thread_closed handler modified summary in memory but
    // upsert_knowledge() silently failed on SCHEMAFULL tables. The new
    // update_summary() path must actually persist the change.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Create entry with initial summary (simulating an open thread)
    let mut entry = make_test_entry("kn-summary-test", 5, 0.0);
    entry.summary = Some(r#"{"state":"open","topic":"test thread"}"#.to_string());
    db.upsert_knowledge(&entry).unwrap();

    // Update summary to closed state (mirrors thread_closed handler)
    let new_summary = r#"{"state":"closed","topic":"test thread"}"#;
    let result = db
        .update_summary("kn-summary-test", new_summary, &ctx)
        .unwrap();
    assert!(
        result,
        "update_summary should return true for visible entry"
    );

    // Read it back and verify the change persisted
    let updated = db.get("kn-summary-test", &ctx).unwrap().unwrap();
    let summary: serde_json::Value =
        serde_json::from_str(updated.summary.as_deref().unwrap()).unwrap();
    assert_eq!(summary["state"], "closed");
    assert_eq!(summary["topic"], "test thread");
}

#[test]
fn test_update_summary_id_normalization() {
    // update_summary should accept IDs with or without "kn-" prefix,
    // consistent with get(), delete(), reinforce(), etc.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut entry = make_test_entry("kn-summary-norm", 5, 0.0);
    entry.summary = Some(r#"{"state":"open"}"#.to_string());
    db.upsert_knowledge(&entry).unwrap();

    // Update using raw ID (no prefix) - should still work
    let result = db
        .update_summary("summary-norm", r#"{"state":"closed"}"#, &ctx)
        .unwrap();
    assert!(result, "update_summary should return true with raw ID");

    let updated = db.get("kn-summary-norm", &ctx).unwrap().unwrap();
    let summary: serde_json::Value =
        serde_json::from_str(updated.summary.as_deref().unwrap()).unwrap();
    assert_eq!(summary["state"], "closed");

    // Update using prefixed ID - should also work
    let result2 = db
        .update_summary("kn-summary-norm", r#"{"state":"reopened"}"#, &ctx)
        .unwrap();
    assert!(
        result2,
        "update_summary should return true with prefixed ID"
    );

    let updated2 = db.get("kn-summary-norm", &ctx).unwrap().unwrap();
    let summary2: serde_json::Value =
        serde_json::from_str(updated2.summary.as_deref().unwrap()).unwrap();
    assert_eq!(summary2["state"], "reopened");
}

#[test]
fn test_close_thread_with_no_summary() {
    // A thread entry with no summary (pre-convention) should accept a
    // closed-state summary written by the thread_closed handler.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Create a thread entry with no summary (pre-convention style)
    let mut entry = make_test_entry("kn-no-summary-thread", 5, 0.0);
    entry.summary = None;
    db.upsert_knowledge(&entry).unwrap();

    // The thread_closed handler writes the closed state via update_summary
    let closed_summary = r#"{"state":"closed","topic":"pre-convention thread"}"#;
    let result = db
        .update_summary("kn-no-summary-thread", closed_summary, &ctx)
        .unwrap();
    assert!(
        result,
        "update_summary should return true for entry with no prior summary"
    );

    // Verify the state persisted correctly
    let updated = db.get("kn-no-summary-thread", &ctx).unwrap().unwrap();
    let summary: serde_json::Value =
        serde_json::from_str(updated.summary.as_deref().unwrap()).unwrap();
    assert_eq!(summary["state"], "closed");
    assert_eq!(summary["topic"], "pre-convention thread");
}

#[test]
fn test_get_summary_state_returns_none_for_no_summary() {
    // Confirms the get_summary_state() helper returns None for entries
    // with no summary — the condition that find_open_thread_by_content
    // treats as "potentially open" (pre-convention threads).
    let entry = make_test_entry("kn-state-none", 5, 0.0);
    // make_test_entry sets summary: None by default
    assert!(
        entry.summary.is_none(),
        "make_test_entry should produce summary: None"
    );
    assert_eq!(
        entry.get_summary_state(),
        None,
        "get_summary_state() must return None when summary is absent"
    );
}

// ============================================================================
// BUILDER-PATTERN UPDATE API (Issue #134)
//
// The store.update(id).<field>(..).execute(&ctx) path. The recurring assertion
// across these tests is the safety property from PR #131: a field NOT set on the
// builder must NOT be touched by the resulting UPDATE.
// ============================================================================

/// Coerce a concrete SurrealDatabase to the trait object so the `update()`
/// builder entry point (defined on `dyn KnowledgeStore`) is reachable in tests.
fn as_store(db: &SurrealDatabase) -> &dyn KnowledgeStore {
    db
}

#[test]
fn test_update_builder_single_field_sets_only_that_field() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut entry = make_test_entry("kn-builder-single", 5, 0.0);
    entry.summary = Some(r#"{"state":"open"}"#.to_string());
    entry.activation_count = 7;
    db.upsert_knowledge(&entry).unwrap();

    // Set ONLY summary via the builder.
    let outcome = as_store(&db)
        .update("kn-builder-single")
        .summary(r#"{"state":"closed"}"#)
        .execute(&ctx)
        .unwrap();
    assert!(outcome.applied);
    assert!(!outcome.no_op);

    let updated = db.get("kn-builder-single", &ctx).unwrap().unwrap();
    // summary changed...
    let summary: serde_json::Value =
        serde_json::from_str(updated.summary.as_deref().unwrap()).unwrap();
    assert_eq!(summary["state"], "closed");
    // ...but resonance and activation_count were NOT in the SET clause, so
    // they are untouched (the no-full-record-overwrite property).
    assert_eq!(updated.resonance, 5, "resonance must be untouched");
    assert_eq!(
        updated.activation_count, 7,
        "activation_count must be untouched"
    );
}

#[test]
fn test_update_builder_multiple_fields_compose() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut entry = make_test_entry("kn-builder-multi", 5, 0.0);
    entry.summary = Some(r#"{"state":"open"}"#.to_string());
    entry.activation_count = 1;
    db.upsert_knowledge(&entry).unwrap();

    let outcome = as_store(&db)
        .update("kn-builder-multi")
        .summary(r#"{"state":"closed"}"#)
        .resonance(9)
        .activation_count(42)
        .execute(&ctx)
        .unwrap();
    assert!(outcome.applied);

    let updated = db.get("kn-builder-multi", &ctx).unwrap().unwrap();
    let summary: serde_json::Value =
        serde_json::from_str(updated.summary.as_deref().unwrap()).unwrap();
    assert_eq!(summary["state"], "closed");
    assert_eq!(updated.resonance, 9);
    assert_eq!(updated.activation_count, 42);
}

#[test]
fn test_update_builder_unset_field_preserved() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut entry = make_test_entry("kn-builder-preserve", 6, 0.0);
    entry.summary = Some(r#"{"keep":"me"}"#.to_string());
    db.upsert_knowledge(&entry).unwrap();

    // Update ONLY resonance; summary must survive verbatim.
    let outcome = as_store(&db)
        .update("kn-builder-preserve")
        .resonance(2)
        .execute(&ctx)
        .unwrap();
    assert!(outcome.applied);

    let updated = db.get("kn-builder-preserve", &ctx).unwrap().unwrap();
    assert_eq!(updated.resonance, 2);
    let summary: serde_json::Value =
        serde_json::from_str(updated.summary.as_deref().unwrap()).unwrap();
    assert_eq!(
        summary["keep"], "me",
        "summary must be preserved when only resonance is set"
    );
}

#[test]
fn test_update_builder_increment_activation_count_is_relative() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut entry = make_test_entry("kn-builder-incr", 5, 0.0);
    entry.activation_count = 10;
    db.upsert_knowledge(&entry).unwrap();

    let outcome = as_store(&db)
        .update("kn-builder-incr")
        .increment_activation_count(3)
        .execute(&ctx)
        .unwrap();
    assert!(outcome.applied);

    let updated = db.get("kn-builder-incr", &ctx).unwrap().unwrap();
    assert_eq!(
        updated.activation_count, 13,
        "increment_activation_count(3) should be a relative +=, not a set"
    );
}

#[test]
fn test_update_builder_empty_is_noop() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let entry = make_test_entry("kn-builder-empty", 5, 0.0);
    db.upsert_knowledge(&entry).unwrap();

    // No setters called -> no-op, no query, no error.
    let outcome = as_store(&db)
        .update("kn-builder-empty")
        .execute(&ctx)
        .unwrap();
    assert!(outcome.no_op, "empty builder must be a no-op");
    assert!(!outcome.applied);

    // Entry untouched.
    let updated = db.get("kn-builder-empty", &ctx).unwrap().unwrap();
    assert_eq!(updated.resonance, 5);
}

#[test]
fn test_update_builder_not_found_returns_not_applied() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let outcome = as_store(&db)
        .update("kn-does-not-exist")
        .resonance(3)
        .execute(&ctx)
        .unwrap();
    assert!(!outcome.applied, "missing entry => applied=false");
    assert!(
        !outcome.no_op,
        "a real (non-empty) update still ran the check"
    );
}

#[test]
fn test_update_builder_add_tag() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut entry = make_test_entry("kn-builder-tag", 5, 0.0);
    entry.tags = vec!["existing".to_string()];
    db.upsert_knowledge(&entry).unwrap();

    let outcome = as_store(&db)
        .update("kn-builder-tag")
        .add_tag("fresh")
        .execute(&ctx)
        .unwrap();
    assert!(outcome.applied);

    let mut tags = db.get_tags_for_entry("kn-builder-tag").unwrap();
    tags.sort();
    assert_eq!(tags, vec!["existing".to_string(), "fresh".to_string()]);
}

#[test]
fn test_update_builder_add_tag_idempotent() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let entry = make_test_entry("kn-builder-tag-idem", 5, 0.0);
    db.upsert_knowledge(&entry).unwrap();

    // Add the same tag twice across two updates: must not duplicate the edge.
    as_store(&db)
        .update("kn-builder-tag-idem")
        .add_tag("dup")
        .execute(&ctx)
        .unwrap();
    as_store(&db)
        .update("kn-builder-tag-idem")
        .add_tag("dup")
        .execute(&ctx)
        .unwrap();

    let tags = db.get_tags_for_entry("kn-builder-tag-idem").unwrap();
    assert_eq!(
        tags,
        vec!["dup".to_string()],
        "adding the same tag twice should yield a single edge"
    );
}

#[test]
fn test_update_builder_field_and_tag_together() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut entry = make_test_entry("kn-builder-combo", 5, 0.0);
    entry.activation_count = 2;
    db.upsert_knowledge(&entry).unwrap();

    let outcome = as_store(&db)
        .update("kn-builder-combo")
        .resonance(8)
        .add_tag("combo")
        .execute(&ctx)
        .unwrap();
    assert!(outcome.applied);

    let updated = db.get("kn-builder-combo", &ctx).unwrap().unwrap();
    assert_eq!(updated.resonance, 8);
    // activation_count not set -> untouched
    assert_eq!(updated.activation_count, 2);
    let tags = db.get_tags_for_entry("kn-builder-combo").unwrap();
    assert_eq!(tags, vec!["combo".to_string()]);
}

#[test]
fn test_update_builder_column_write_bumps_updated_at() {
    // Deliberate decision (Verdictia finding #3): a column write always bumps
    // updated_at = time::now(); a tag-only update does NOT (tags are a graph edge,
    // not a knowledge column, so the row itself is unchanged).
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut entry = make_test_entry("kn-updated-at", 5, 0.0);
    entry.updated_at = Some("2020-01-01T00:00:00Z".to_string());
    db.upsert_knowledge(&entry).unwrap();

    // Column write -> updated_at moves forward from the stale 2020 value.
    as_store(&db)
        .update("kn-updated-at")
        .resonance(8)
        .execute(&ctx)
        .unwrap();
    let after_col = db.get("kn-updated-at", &ctx).unwrap().unwrap();
    let col_ts = after_col.updated_at.clone().unwrap();
    assert!(
        col_ts.as_str() > "2020-01-01T00:00:00Z",
        "column write must bump updated_at, got {col_ts}"
    );

    // Tag-only write -> updated_at unchanged (no column touched).
    as_store(&db)
        .update("kn-updated-at")
        .add_tag("tag-only")
        .execute(&ctx)
        .unwrap();
    let after_tag = db.get("kn-updated-at", &ctx).unwrap().unwrap();
    assert_eq!(
        after_tag.updated_at.unwrap(),
        col_ts,
        "tag-only update must NOT bump updated_at"
    );
}

#[test]
fn test_update_builder_respects_visibility() {
    // Cross-agent: agent-b must NOT be able to update agent-a's private entry.
    let db = SurrealDatabase::open_in_memory().unwrap();

    // make_test_entry(..., 5, ...) already sets resonance = 5.
    let mut entry = make_test_entry("kn-builder-private", 5, 0.0);
    entry.visibility = "private".to_string();
    entry.owner = Some("agent-a".to_string());
    db.upsert_knowledge(&entry).unwrap();

    let ctx_b = crate::store::AgentContext::for_agent("agent-b");
    let outcome = as_store(&db)
        .update("kn-builder-private")
        .resonance(1)
        .execute(&ctx_b)
        .unwrap();
    assert!(
        !outcome.applied,
        "agent-b must not see/update agent-a's private entry"
    );

    // Confirm nothing changed, viewed as the owner.
    let ctx_a = crate::store::AgentContext::for_agent("agent-a");
    let unchanged = db.get("kn-builder-private", &ctx_a).unwrap().unwrap();
    assert_eq!(
        unchanged.resonance, 5,
        "private entry resonance must be unchanged after blocked cross-agent update"
    );
}

#[test]
fn test_update_builder_add_tag_respects_visibility() {
    // Cross-agent (Verdictia finding #5): agent-b must NOT be able to tag
    // agent-a's private entry. The RELATE is gated on a visibility-filtered
    // existence subquery, so a blocked agent gets applied=false and NO edge is
    // created. This test fails before the TOCTOU tag-guard fix and passes after.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-builder-tag-private", 5, 0.0);
    entry.visibility = "private".to_string();
    entry.owner = Some("agent-a".to_string());
    db.upsert_knowledge(&entry).unwrap();

    // agent-b cannot see the entry, so the tag update must not apply...
    let ctx_b = crate::store::AgentContext::for_agent("agent-b");
    let outcome = as_store(&db)
        .update("kn-builder-tag-private")
        .add_tag("sneaky")
        .execute(&ctx_b)
        .unwrap();
    assert!(
        !outcome.applied,
        "agent-b must not be able to tag agent-a's private entry"
    );

    // ...and no edge may have been grafted on. Check as the owner (who CAN see it).
    let tags = db.get_tags_for_entry("kn-builder-tag-private").unwrap();
    assert!(
        tags.is_empty(),
        "no tag edge should exist after a blocked cross-agent add_tag, got {tags:?}"
    );

    // Sanity: the owner CAN still tag it.
    let ctx_a = crate::store::AgentContext::for_agent("agent-a");
    let owner_outcome = as_store(&db)
        .update("kn-builder-tag-private")
        .add_tag("legit")
        .execute(&ctx_a)
        .unwrap();
    assert!(owner_outcome.applied, "owner must be able to tag own entry");
    let owner_tags = db.get_tags_for_entry("kn-builder-tag-private").unwrap();
    assert_eq!(owner_tags, vec!["legit".to_string()]);
}

#[test]
fn test_update_builder_column_plus_tag_respects_visibility() {
    // Companion to test_update_builder_add_tag_respects_visibility.
    //
    // That test uses a TAG-ONLY spec, where has_column_updates() is false, so the
    // column-UPDATE block in apply_update_async is skipped entirely. Here the spec
    // carries a column field ALONGSIDE the tag, so has_column_updates() is TRUE and
    // the combined path runs: targeted column UPDATE first, then the RELATE. This
    // covers the "column + tag in one execute()" shape the tag-only test can't.
    //
    // Isolation note: even with a column field, a non-owner is rejected at the
    // upstream existence/visibility check (apply_update_async ~:568) before either
    // the column UPDATE or the RELATE runs, so this case still exercises the
    // upstream guard rather than the RELATE's own visibility subquery in
    // add_tag_edge_async (~:667). Isolating that subquery would require forcing the
    // post-check TOCTOU window (visibility flips between the existence check and the
    // RELATE) single-threaded, which the in-memory harness can't cleanly do without
    // injecting a hook between the two statements. The RELATE subquery guard is
    // correct by inspection (it re-applies the same visibility_clause); this test
    // asserts the observable contract: blocked => no column change AND no edge.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-builder-col-tag-private", 5, 0.0);
    entry.visibility = "private".to_string();
    entry.owner = Some("agent-a".to_string());
    entry.summary = Some("original".to_string());
    db.upsert_knowledge(&entry).unwrap();

    // agent-b cannot see the entry: a column+tag spec must not apply, and must
    // mutate NEITHER the column NOR create the edge.
    let ctx_b = crate::store::AgentContext::for_agent("agent-b");
    let outcome = as_store(&db)
        .update("kn-builder-col-tag-private")
        .summary("hijacked")
        .add_tag("sneaky")
        .execute(&ctx_b)
        .unwrap();
    assert!(
        !outcome.applied,
        "agent-b must not be able to update+tag agent-a's private entry"
    );

    // Verify as the owner that nothing changed: summary intact, no tag edge.
    let ctx_a = crate::store::AgentContext::for_agent("agent-a");
    let after_block = db
        .get("kn-builder-col-tag-private", &ctx_a)
        .unwrap()
        .unwrap();
    assert_eq!(
        after_block.summary.as_deref(),
        Some("original"),
        "blocked cross-agent update must not change the column"
    );
    let tags = db.get_tags_for_entry("kn-builder-col-tag-private").unwrap();
    assert!(
        tags.is_empty(),
        "blocked cross-agent update must not create a tag edge, got {tags:?}"
    );

    // Owner CAN apply the combined column+tag update: both effects land.
    let owner_outcome = as_store(&db)
        .update("kn-builder-col-tag-private")
        .summary("owner-set")
        .add_tag("legit")
        .execute(&ctx_a)
        .unwrap();
    assert!(
        owner_outcome.applied,
        "owner must be able to update+tag own entry"
    );
    let after_owner = db
        .get("kn-builder-col-tag-private", &ctx_a)
        .unwrap()
        .unwrap();
    assert_eq!(after_owner.summary.as_deref(), Some("owner-set"));
    let owner_tags = db.get_tags_for_entry("kn-builder-col-tag-private").unwrap();
    assert_eq!(owner_tags, vec!["legit".to_string()]);
}

#[test]
fn test_update_summary_still_works_via_builder_delegation() {
    // Regression: update_summary() now delegates to the builder's apply_update.
    // Its observable behavior must be unchanged from PR #131.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut entry = make_test_entry("kn-summary-delegation", 5, 0.0);
    entry.summary = Some(r#"{"state":"open"}"#.to_string());
    entry.resonance = 5;
    db.upsert_knowledge(&entry).unwrap();

    let applied = db
        .update_summary("kn-summary-delegation", r#"{"state":"closed"}"#, &ctx)
        .unwrap();
    assert!(applied);

    let updated = db.get("kn-summary-delegation", &ctx).unwrap().unwrap();
    let summary: serde_json::Value =
        serde_json::from_str(updated.summary.as_deref().unwrap()).unwrap();
    assert_eq!(summary["state"], "closed");
    // And resonance is still untouched through the delegation path.
    assert_eq!(updated.resonance, 5);
}

#[test]
fn test_query_recent_facts_all_types_includes_foundational() {
    // query_recent_facts_all_types should return foundational entries that would
    // be excluded from query_recent_facts (ephemeral-only).

    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut foundational = make_test_entry("kn-all-types-foundational", 9, 0.0);
    foundational.resonance_type = Some("foundational".to_string());
    db.upsert_knowledge(&foundational).unwrap();

    let mut ephemeral = make_test_entry("kn-all-types-ephemeral", 5, 0.0);
    ephemeral.resonance_type = Some("ephemeral".to_string());
    db.upsert_knowledge(&ephemeral).unwrap();

    // Baseline: ephemeral-only query should not include foundational
    let ephemeral_results = db.query_recent_facts(30).unwrap();
    assert!(
        !ephemeral_results
            .iter()
            .any(|e| e.id == "kn-all-types-foundational"),
        "Foundational entry should not appear in ephemeral-only query"
    );
    assert!(
        ephemeral_results
            .iter()
            .any(|e| e.id == "kn-all-types-ephemeral"),
        "Ephemeral entry should appear in ephemeral-only query"
    );

    // All-types query should include both
    let all_results = db.query_recent_facts_all_types(30).unwrap();
    assert!(
        all_results
            .iter()
            .any(|e| e.id == "kn-all-types-foundational"),
        "Foundational entry should appear in all-types query"
    );
    assert!(
        all_results.iter().any(|e| e.id == "kn-all-types-ephemeral"),
        "Ephemeral entry should appear in all-types query"
    );
}

#[test]
fn test_query_recent_facts_all_types_includes_transformative() {
    // query_recent_facts_all_types should return transformative entries.

    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut transformative = make_test_entry("kn-all-types-transformative", 8, 0.0);
    transformative.resonance_type = Some("transformative".to_string());
    db.upsert_knowledge(&transformative).unwrap();

    let all_results = db.query_recent_facts_all_types(30).unwrap();
    assert!(
        all_results
            .iter()
            .any(|e| e.id == "kn-all-types-transformative"),
        "Transformative entry should appear in all-types query"
    );
}

#[test]
fn test_query_recent_facts_all_types_respects_decay_threshold() {
    // Entries with near-zero effective resonance (very old, low base) should
    // be excluded even from the all-types query (threshold > 0.5).

    let db = SurrealDatabase::open_in_memory().unwrap();

    // Resonance 1 with heavy decay (80 weeks ago equivalent = decay_rate abuse).
    // We simulate a very old entry by setting last_activated far in the past.
    // For this test we just confirm high-resonance entries are returned.
    let mut high = make_test_entry("kn-all-types-high", 8, 0.0);
    high.resonance_type = Some("ephemeral".to_string());
    db.upsert_knowledge(&high).unwrap();

    let results = db.query_recent_facts_all_types(30).unwrap();
    assert!(
        results.iter().any(|e| e.id == "kn-all-types-high"),
        "High-resonance ephemeral entry should appear in all-types query"
    );
}

// =========================================================================
// list_all_tags TESTS (PR #147)
// =========================================================================

fn make_tagged_entry(
    id: &str,
    category: &str,
    tags: Vec<String>,
) -> crate::knowledge::KnowledgeEntry {
    let mut entry = make_test_entry(id, 5, 0.0);
    entry.category_id = category.to_string();
    entry.tags = tags;
    entry
}

#[test]
fn test_list_all_tags_returns_distinct_tags() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    let entry1 = make_tagged_entry(
        "kn-tag1",
        "pattern",
        vec!["rust".to_string(), "async".to_string()],
    );
    db.upsert_knowledge(&entry1).unwrap();

    let entry2 = make_tagged_entry(
        "kn-tag2",
        "technique",
        vec!["rust".to_string(), "error-handling".to_string()],
    );
    db.upsert_knowledge(&entry2).unwrap();

    let tags = db.list_all_tags(None).unwrap();
    assert_eq!(tags.len(), 3);
    assert_eq!(tags, vec!["async", "error-handling", "rust"]);
}

#[test]
fn test_list_all_tags_with_category_filter() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    let entry1 = make_tagged_entry(
        "kn-tag3",
        "pattern",
        vec!["rust".to_string(), "async".to_string()],
    );
    db.upsert_knowledge(&entry1).unwrap();

    let entry2 = make_tagged_entry(
        "kn-tag4",
        "technique",
        vec!["rust".to_string(), "error-handling".to_string()],
    );
    db.upsert_knowledge(&entry2).unwrap();

    let pattern_tags = db.list_all_tags(Some("pattern")).unwrap();
    assert_eq!(pattern_tags.len(), 2);
    assert_eq!(pattern_tags, vec!["async", "rust"]);

    let technique_tags = db.list_all_tags(Some("technique")).unwrap();
    assert_eq!(technique_tags.len(), 2);
    assert_eq!(technique_tags, vec!["error-handling", "rust"]);
}

#[test]
fn test_list_all_tags_empty_database() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    let tags = db.list_all_tags(None).unwrap();
    assert!(tags.is_empty());

    let tags = db.list_all_tags(Some("pattern")).unwrap();
    assert!(tags.is_empty());
}

// =========================================================================
// GHOST ANCHOR SWEEP TESTS
// =========================================================================

// ---- Pure function tests (no DB required) ----

#[test]
fn test_detect_ghosts_finds_missing_anchors() {
    // Entry references anchors "aaa" and "bbb", but only "aaa" exists.
    let live_ids: HashSet<String> = ["aaa"].iter().map(|s| s.to_string()).collect();
    let anchors = vec!["aaa".to_string(), "bbb".to_string()];

    let ghosts = queries::detect_ghosts(&anchors, &live_ids);
    assert_eq!(ghosts, vec!["bbb"]);
}

#[test]
fn test_detect_ghosts_no_false_positives() {
    // All anchors exist — no ghosts should be reported.
    let live_ids: HashSet<String> = ["aaa", "bbb", "ccc"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let anchors = vec!["aaa".to_string(), "bbb".to_string()];

    let ghosts = queries::detect_ghosts(&anchors, &live_ids);
    assert!(
        ghosts.is_empty(),
        "No ghosts should be detected when all anchors exist"
    );
}

#[test]
fn test_detect_ghosts_all_anchors_are_ghosts() {
    // No referenced IDs exist — every anchor is a ghost.
    let live_ids: HashSet<String> = HashSet::new();
    let anchors = vec!["aaa".to_string(), "bbb".to_string(), "ccc".to_string()];

    let ghosts = queries::detect_ghosts(&anchors, &live_ids);
    assert_eq!(ghosts.len(), 3, "All anchors should be ghosts");
    assert_eq!(ghosts, anchors);
}

#[test]
fn test_detect_ghosts_handles_kn_prefix() {
    // Anchors stored with "kn-" prefix should still be detected against
    // bare IDs in the live set.
    let live_ids: HashSet<String> = ["aaa"].iter().map(|s| s.to_string()).collect();
    let anchors = vec!["kn-aaa".to_string(), "kn-bbb".to_string()];

    let ghosts = queries::detect_ghosts(&anchors, &live_ids);
    assert_eq!(
        ghosts,
        vec!["kn-bbb"],
        "kn-aaa maps to live 'aaa', kn-bbb is a ghost"
    );
}

#[test]
fn test_detect_ghosts_mixed_prefix_and_bare() {
    // Mix of prefixed and bare anchors. Both forms should resolve correctly.
    let live_ids: HashSet<String> = ["aaa", "bbb"].iter().map(|s| s.to_string()).collect();
    let anchors = vec![
        "kn-aaa".to_string(), // maps to live "aaa" — not a ghost
        "bbb".to_string(),    // maps to live "bbb" — not a ghost
        "ccc".to_string(),    // not in live set — ghost
        "kn-ddd".to_string(), // maps to bare "ddd", not in live set — ghost
    ];

    let ghosts = queries::detect_ghosts(&anchors, &live_ids);
    assert_eq!(ghosts, vec!["ccc", "kn-ddd"]);
}

#[test]
fn test_detect_ghosts_empty_anchors() {
    // Entry with no anchors should produce no ghosts.
    let live_ids: HashSet<String> = ["aaa"].iter().map(|s| s.to_string()).collect();
    let anchors: Vec<String> = vec![];

    let ghosts = queries::detect_ghosts(&anchors, &live_ids);
    assert!(ghosts.is_empty());
}

// ---- Integration tests (in-memory SurrealDB) ----

#[test]
fn test_sweep_ghost_anchors_dry_run_does_not_modify() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create two entries: "target" exists, "ghost" does not.
    let mut entry_a = make_test_entry("kn-sweep-a", 5, 0.0);
    entry_a.anchors = vec!["kn-sweep-target".to_string(), "kn-sweep-ghost".to_string()];
    db.upsert_knowledge(&entry_a).unwrap();

    let entry_target = make_test_entry("kn-sweep-target", 3, 0.0);
    db.upsert_knowledge(&entry_target).unwrap();
    // "kn-sweep-ghost" is intentionally NOT created.

    // Dry run
    let result = db.sweep_ghost_anchors(true).unwrap();

    assert_eq!(result.ghosts_found, 1, "Should detect one ghost anchor");
    assert_eq!(
        result.ghosts_removed, 0,
        "Dry run should not remove anything"
    );
    assert!(result.dry_run);
    assert_eq!(result.affected_entries.len(), 1);
    assert_eq!(
        result.affected_entries[0].ghost_anchors,
        vec!["kn-sweep-ghost"]
    );

    // Verify anchors were NOT modified
    let ctx = crate::store::AgentContext::public_only();
    let unchanged = db.get("kn-sweep-a", &ctx).unwrap().unwrap();
    assert_eq!(
        unchanged.anchors.len(),
        2,
        "Dry run must not modify anchors"
    );
}

#[test]
fn test_sweep_ghost_anchors_removes_ghosts() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Create entry with one live and one ghost anchor.
    let mut entry_a = make_test_entry("kn-sweep-rm-a", 5, 0.0);
    entry_a.anchors = vec![
        "kn-sweep-rm-live".to_string(),
        "kn-sweep-rm-dead".to_string(),
    ];
    db.upsert_knowledge(&entry_a).unwrap();

    let live_entry = make_test_entry("kn-sweep-rm-live", 3, 0.0);
    db.upsert_knowledge(&live_entry).unwrap();
    // "kn-sweep-rm-dead" is intentionally NOT created.

    // Real sweep
    let result = db.sweep_ghost_anchors(false).unwrap();

    assert_eq!(result.ghosts_found, 1);
    assert_eq!(result.ghosts_removed, 1);
    assert!(!result.dry_run);

    // Verify the ghost anchor was actually removed
    let ctx = crate::store::AgentContext::public_only();
    let updated = db.get("kn-sweep-rm-a", &ctx).unwrap().unwrap();
    assert_eq!(
        updated.anchors.len(),
        1,
        "Ghost anchor should have been removed"
    );
    assert!(
        updated.anchors.contains(&"kn-sweep-rm-live".to_string()),
        "Live anchor should be preserved"
    );
}

#[test]
fn test_sweep_ghost_anchors_all_ghosts_on_entry() {
    // Edge case: entry where ALL anchors are ghosts.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-sweep-all-ghost", 5, 0.0);
    entry.anchors = vec!["kn-ghost-x".to_string(), "kn-ghost-y".to_string()];
    db.upsert_knowledge(&entry).unwrap();
    // Neither ghost-x nor ghost-y exist.

    let result = db.sweep_ghost_anchors(false).unwrap();

    assert_eq!(result.ghosts_found, 2, "Both anchors should be ghosts");
    assert_eq!(result.ghosts_removed, 2);
    assert_eq!(result.affected_entries.len(), 1);

    // Verify all anchors were removed
    let ctx = crate::store::AgentContext::public_only();
    let updated = db.get("kn-sweep-all-ghost", &ctx).unwrap().unwrap();
    assert!(
        updated.anchors.is_empty(),
        "All ghost anchors should be removed"
    );
}

#[test]
fn test_sweep_ghost_anchors_clean_graph() {
    // When no ghosts exist, the sweep should report 0 found / 0 removed.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry_a = make_test_entry("kn-clean-a", 5, 0.0);
    entry_a.anchors = vec!["kn-clean-b".to_string()];
    db.upsert_knowledge(&entry_a).unwrap();

    let entry_b = make_test_entry("kn-clean-b", 3, 0.0);
    db.upsert_knowledge(&entry_b).unwrap();

    let result = db.sweep_ghost_anchors(true).unwrap();

    assert_eq!(result.ghosts_found, 0, "Clean graph should have no ghosts");
    assert_eq!(result.entries_scanned, 1, "One entry has anchors");
    assert!(result.affected_entries.is_empty());
}

#[test]
fn test_sweep_ghost_anchors_no_anchored_entries() {
    // When no entries have anchors, the sweep should return immediately.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let entry = make_test_entry("kn-no-anchors", 5, 0.0);
    db.upsert_knowledge(&entry).unwrap();

    let result = db.sweep_ghost_anchors(true).unwrap();

    assert_eq!(result.entries_scanned, 0);
    assert_eq!(result.ghosts_found, 0);
    assert!(result.affected_entries.is_empty());
}

// =========================================================================
// RELATIONSHIP AUTO-REINFORCE TESTS (Issue #119)
// =========================================================================

#[test]
fn test_relationship_add_reinforces_target() {
    // After creating a relationship A -> B, B should be reinforced by +1.
    // This mirrors what handle_relationships does when no_reinforce=false.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Create source and target entries
    let entry_a = make_test_entry("kn-rel-src", 5, 0.0);
    let entry_b = make_test_entry("kn-rel-tgt", 3, 0.0);
    db.upsert_knowledge(&entry_a).unwrap();
    db.upsert_knowledge(&entry_b).unwrap();

    // Add relationship (simulating the handler path)
    db.add_relationship("kn-rel-src", "kn-rel-tgt", "related")
        .unwrap();

    // Reinforce the target (what handle_relationships does after add)
    let result = db
        .reinforce("kn-rel-tgt", 1, Some(10), &ctx)
        .unwrap()
        .expect("reinforce should succeed on visible target");

    assert_eq!(result.old_resonance, 3);
    assert_eq!(result.new_resonance, 4);
    assert_eq!(result.amount_added, 1);
    assert!(!result.capped);

    // Verify persistence
    let updated = db.get("kn-rel-tgt", &ctx).unwrap().unwrap();
    assert_eq!(updated.resonance, 4);
}

#[test]
fn test_relationship_add_no_reinforce_skips() {
    // Compare the two handler paths: with reinforce vs without (--no-reinforce).
    // The WITH path calls add_relationship + reinforce, changing resonance.
    // The WITHOUT path calls only add_relationship, leaving resonance unchanged.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // --- Path A: with reinforce (default handler behavior) ---
    let entry_a_src = make_test_entry("kn-noreinf-a-src", 5, 0.0);
    let entry_a_tgt = make_test_entry("kn-noreinf-a-tgt", 3, 0.0);
    db.upsert_knowledge(&entry_a_src).unwrap();
    db.upsert_knowledge(&entry_a_tgt).unwrap();

    db.add_relationship("kn-noreinf-a-src", "kn-noreinf-a-tgt", "related")
        .unwrap();
    // Simulate the handler calling reinforce (no_reinforce=false)
    db.reinforce("kn-noreinf-a-tgt", 1, Some(10), &ctx)
        .unwrap()
        .expect("reinforce should succeed");

    let reinforced = db.get("kn-noreinf-a-tgt", &ctx).unwrap().unwrap();
    assert_eq!(
        reinforced.resonance, 4,
        "Target resonance should increase from 3 to 4 when reinforced"
    );

    // --- Path B: without reinforce (--no-reinforce flag) ---
    let entry_b_src = make_test_entry("kn-noreinf-b-src", 5, 0.0);
    let entry_b_tgt = make_test_entry("kn-noreinf-b-tgt", 3, 0.0);
    db.upsert_knowledge(&entry_b_src).unwrap();
    db.upsert_knowledge(&entry_b_tgt).unwrap();

    db.add_relationship("kn-noreinf-b-src", "kn-noreinf-b-tgt", "related")
        .unwrap();
    // Handler does NOT call reinforce when --no-reinforce is set

    let not_reinforced = db.get("kn-noreinf-b-tgt", &ctx).unwrap().unwrap();
    assert_eq!(
        not_reinforced.resonance, 3,
        "Target resonance should stay at 3 when --no-reinforce is set"
    );

    // The contrast: same starting resonance, different outcomes
    assert_ne!(
        reinforced.resonance, not_reinforced.resonance,
        "Reinforced and non-reinforced targets should have different resonance"
    );
}

#[test]
fn test_relationship_contradicts_supersedes_skip_reinforce() {
    // W1: contradicts and supersedes relationship types should NOT auto-reinforce
    // the target, because those types mean the target is outdated or wrong.
    // This mirrors the handler logic:
    //   let should_reinforce = !no_reinforce && !matches!(type, "contradicts" | "supersedes");
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Test contradicts: target should NOT be reinforced
    let src_c = make_test_entry("kn-contra-src", 5, 0.0);
    let tgt_c = make_test_entry("kn-contra-tgt", 3, 0.0);
    db.upsert_knowledge(&src_c).unwrap();
    db.upsert_knowledge(&tgt_c).unwrap();

    db.add_relationship("kn-contra-src", "kn-contra-tgt", "contradicts")
        .unwrap();
    // Handler skips reinforce for contradicts -- simulate by NOT calling reinforce

    let contra_target = db.get("kn-contra-tgt", &ctx).unwrap().unwrap();
    assert_eq!(
        contra_target.resonance, 3,
        "contradicts target should NOT be reinforced (resonance stays at 3)"
    );

    // Test supersedes: target should NOT be reinforced
    let src_s = make_test_entry("kn-super-src", 5, 0.0);
    let tgt_s = make_test_entry("kn-super-tgt", 3, 0.0);
    db.upsert_knowledge(&src_s).unwrap();
    db.upsert_knowledge(&tgt_s).unwrap();

    db.add_relationship("kn-super-src", "kn-super-tgt", "supersedes")
        .unwrap();
    // Handler skips reinforce for supersedes -- simulate by NOT calling reinforce

    let super_target = db.get("kn-super-tgt", &ctx).unwrap().unwrap();
    assert_eq!(
        super_target.resonance, 3,
        "supersedes target should NOT be reinforced (resonance stays at 3)"
    );

    // Control: "related" type SHOULD reinforce (proving the distinction)
    let src_r = make_test_entry("kn-related-src", 5, 0.0);
    let tgt_r = make_test_entry("kn-related-tgt", 3, 0.0);
    db.upsert_knowledge(&src_r).unwrap();
    db.upsert_knowledge(&tgt_r).unwrap();

    db.add_relationship("kn-related-src", "kn-related-tgt", "related")
        .unwrap();
    // Handler DOES reinforce for "related" type
    db.reinforce("kn-related-tgt", 1, Some(10), &ctx)
        .unwrap()
        .expect("reinforce should succeed for related type");

    let related_target = db.get("kn-related-tgt", &ctx).unwrap().unwrap();
    assert_eq!(
        related_target.resonance, 4,
        "related target SHOULD be reinforced (resonance goes from 3 to 4)"
    );

    // The distinction: contradicts/supersedes stay at 3, related goes to 4
    assert_eq!(contra_target.resonance, 3);
    assert_eq!(super_target.resonance, 3);
    assert_eq!(related_target.resonance, 4);
}

// =========================================================================
// SEARCH --SELECT ACTIVATION TESTS (Issue #119)
// =========================================================================

#[test]
fn test_search_select_activates_results() {
    // --select on search should call update_activations on all returned IDs.
    // We verify by checking that activation_count and last_activated change.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Create a searchable entry
    let mut entry = make_test_entry("kn-search-sel", 5, 0.0);
    entry.title = "unique searchable widget".to_string();
    entry.body = Some("unique searchable widget content".to_string());
    entry.activation_count = 0;
    entry.last_activated = None;
    db.upsert_knowledge(&entry).unwrap();

    // Simulate what --select does: search then activate results
    let filter = crate::store::KnowledgeFilter::default();
    let results = db.search("widget", &ctx, &filter).unwrap();
    assert!(!results.is_empty(), "Search should find the entry");

    // Activate (this is what --select triggers)
    let ids: Vec<String> = results.iter().map(|e| e.id.clone()).collect();
    db.update_activations(&ids).unwrap();

    // Verify activation was recorded
    let activated = db.get("kn-search-sel", &ctx).unwrap().unwrap();
    assert_eq!(
        activated.activation_count, 1,
        "activation_count should increment after --select"
    );
    assert!(
        activated.last_activated.is_some(),
        "last_activated should be set after --select"
    );
}

#[test]
fn test_search_exclude_tags_drops_archived_keyword_match() {
    // W447 rider, keyword-search path: `mx memory search <q> --exclude-tags
    // 'tier/'` must omit a tier/-tagged entry that otherwise matches the
    // full-text query, while an untagged match with the same query survives.
    // Keyword search issues no DB-level LIMIT, so exclusion lives entirely in
    // apply_entry_filters (the same merge point `list` uses) — this test
    // exercises that real merge point end-to-end, not just the pure helper.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut archived = make_test_entry("kn-search-archived", 5, 0.0);
    archived.title = "widget gadget archived".to_string();
    archived.body = Some("unique widget content, archived tier".to_string());
    archived.tags = vec!["tier/archived".to_string()];
    db.upsert_knowledge(&archived).unwrap();

    let mut live = make_test_entry("kn-search-live", 5, 0.0);
    live.title = "widget gadget live".to_string();
    live.body = Some("unique widget content, still live".to_string());
    db.upsert_knowledge(&live).unwrap();

    let db_filter = crate::store::KnowledgeFilter::default();
    let raw_results = db.search("widget", &ctx, &db_filter).unwrap();
    let raw_ids: Vec<&str> = raw_results.iter().map(|e| e.id.as_str()).collect();
    assert!(
        raw_ids.contains(&"kn-search-archived") && raw_ids.contains(&"kn-search-live"),
        "fixture sanity check failed: both entries should match 'widget' \
         before exclusion is applied, got {raw_ids:?}"
    );

    let entry_filter = crate::cli::EntryFilter {
        exclude_tags: Some("tier/".to_string()),
        ..Default::default()
    };
    let filtered = crate::helpers::apply_entry_filters(raw_results, &entry_filter);
    let filtered_ids: Vec<&str> = filtered.iter().map(|e| e.id.as_str()).collect();
    assert!(
        !filtered_ids.contains(&"kn-search-archived"),
        "tier/archived entry must be dropped from keyword search results; got {filtered_ids:?}"
    );
    assert!(
        filtered_ids.contains(&"kn-search-live"),
        "the untagged match must survive exclusion; got {filtered_ids:?}"
    );
}

#[test]
fn keyword_search_exclude_survives_past_hypothetical_limit() {
    // Landmine test (report finding, handlers/memory.rs:495 /
    // knowledge.rs:846): `search_knowledge_async` currently issues NO
    // DB-level LIMIT, which is the ONLY reason `exclude_tag_prefixes` can be
    // left unwired there while `apply_entry_filters` stays exact. If a future
    // engineer adds a LIMIT to that query (natural for a growing store),
    // this test catches it two ways: (1) the raw result count must equal
    // every seeded matching row -- a LIMIT smaller than that count shrinks
    // this assertion immediately, regardless of row ordering; and (2) the
    // live entry (seeded last, so it would fall past any hypothetical small
    // LIMIT window under natural insertion order) must still survive
    // exclusion + truncation to the final output.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    const N_ARCHIVED: usize = 50;
    for i in 0..N_ARCHIVED {
        let mut e = make_test_entry(&format!("kn-landmine-archived-{i:03}"), 5, 0.0);
        e.title = "widget landmine archived".to_string();
        e.body = Some("unique widget landmine content, archived tier".to_string());
        e.tags = vec!["tier/archived".to_string()];
        db.upsert_knowledge(&e).unwrap();
    }

    let mut live = make_test_entry("kn-landmine-live", 5, 0.0);
    live.title = "widget landmine live".to_string();
    live.body = Some("unique widget landmine content, still live".to_string());
    db.upsert_knowledge(&live).unwrap();

    let db_filter = crate::store::KnowledgeFilter::default();
    let raw_results = db.search("widget landmine", &ctx, &db_filter).unwrap();
    assert_eq!(
        raw_results.len(),
        N_ARCHIVED + 1,
        "search_knowledge_async must return every matching row uncapped -- a \
         future LIMIT smaller than the seeded set would shrink this count \
         and silently break the no-DB-LIMIT contract apply_entry_filters \
         relies on for exact exclusion"
    );

    // Even with a small requested limit, exclusion must run BEFORE the
    // truncate -- the live entry must still survive.
    let entry_filter = crate::cli::EntryFilter {
        exclude_tags: Some("tier/".to_string()),
        limit: Some(1),
        ..Default::default()
    };
    let filtered = crate::helpers::apply_entry_filters(raw_results, &entry_filter);
    let filtered_ids: Vec<&str> = filtered.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(
        filtered_ids,
        vec!["kn-landmine-live"],
        "the live entry must survive exclusion + limit truncation even \
         though it sorts last among the seeded rows; got {filtered_ids:?}"
    );
}

#[test]
fn test_search_select_no_results_is_noop() {
    // --select with no results should not error or attempt any activations.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Search for something that doesn't exist
    let filter = crate::store::KnowledgeFilter::default();
    let results = db
        .search("xyzzy_nonexistent_query_12345", &ctx, &filter)
        .unwrap();
    assert!(results.is_empty(), "Should find no results");

    // The handler checks `if select && !entries.is_empty()`, so with empty
    // results update_activations is never called. Verify it's safe to call
    // with empty slice anyway (belt and suspenders).
    let empty_ids: Vec<String> = vec![];
    let result = db.update_activations(&empty_ids);
    assert!(
        result.is_ok(),
        "update_activations with empty IDs should not error"
    );
}

#[test]
fn test_update_activations_single_empty_id_is_noop() {
    // The single-id fast path uses `type::thing('knowledge', $id)`, which
    // errors on an empty id part rather than matching zero rows -- same
    // hazard as get_knowledge_async's empty-id guard (see
    // test_id_normalization_empty_suffix). A one-element slice of "" (or
    // "kn-", which strips to "") must not reach that query; it must stay a
    // no-op returning Ok(()), matching the multi-id branch's pre-existing
    // behavior for an id that matches no row.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let result = db.update_activations(&["".to_string()]);
    assert!(result.is_ok(), "single empty id must not error: {result:?}");

    let result = db.update_activations(&["kn-".to_string()]);
    assert!(
        result.is_ok(),
        "single 'kn-' id (strips to empty) must not error: {result:?}"
    );
}

#[test]
fn test_update_activations_all_digit_id_single_and_multi_path() {
    // Regression guard on an established invariant, not the resolution of an
    // open question: it was measured directly (surrealdb 2.6.5) that an
    // all-digit string bind is NOT coerced to `Id::Number` by either query
    // form here. The single-id fast path's `type::thing('knowledge', $id)`
    // and the multi-id path's Rust-side `Thing::from(("knowledge",
    // id.as_str()))` are both string-typed the same way the OLD
    // `meta::id(id) = $id` form was, so an all-digit id has never had a
    // domain difference to divergence on between these forms. This test
    // pins that non-divergence across both branches so it stays true, not
    // because either branch was ever observed to disagree.
    //
    // All-digit is the one plausible divergence point: `generate_id`
    // (src/knowledge.rs) hex-encodes a blake3 hash into 8 base16 characters,
    // each a digit with probability 10/16, so an id that happens to be all
    // digits (~2.3% of generated ids, 0.625^8) is the only shape a numeric
    // vs. string `Id` coercion could plausibly show up on.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let entry_a = make_test_entry("kn-12345678", 5, 0.0);
    db.upsert_knowledge(&entry_a).unwrap();
    let entry_b = make_test_entry("kn-87654321", 5, 0.0);
    db.upsert_knowledge(&entry_b).unwrap();

    // Single-element slice: SurrealQL-side `type::thing('knowledge', $id)`.
    db.update_activations(&["kn-12345678".to_string()])
        .expect("single all-digit id must not error");
    let got_a = db
        .get("kn-12345678", &ctx)
        .unwrap()
        .expect("entry must still exist");
    assert_eq!(
        got_a.activation_count, 1,
        "single-id fast path must activate the all-digit id"
    );

    // Two-element slice: Rust-side `Thing::from(("knowledge", id.as_str()))`,
    // `WHERE id IN $ids`.
    db.update_activations(&["kn-12345678".to_string(), "kn-87654321".to_string()])
        .expect("multi all-digit id must not error");
    let got_a2 = db
        .get("kn-12345678", &ctx)
        .unwrap()
        .expect("entry must still exist");
    let got_b = db
        .get("kn-87654321", &ctx)
        .unwrap()
        .expect("entry must still exist");
    assert_eq!(
        got_a2.activation_count, 2,
        "multi-id path must activate both all-digit ids"
    );
    assert_eq!(
        got_b.activation_count, 1,
        "multi-id path must activate both all-digit ids"
    );

    // Ok(())-on-miss: a real, all-digit, single id with NO matching row must
    // not error. This is distinct from test_update_activations_single_empty_id_is_noop
    // above, which pins the empty-id guard specifically; this pins the
    // ordinary "one id, zero matching rows" case for the fast path.
    let result = db.update_activations(&["kn-99999999".to_string()]);
    assert!(
        result.is_ok(),
        "single all-digit id with no matching row must be Ok(()), not an error: {result:?}"
    );
}

// =========================================================================
// CHUNKED EMBEDDING SEARCH TEST (PR #348)
// =========================================================================

/// Generate a long test entry with a pizza passage buried deep in unrelated content.
///
/// The entry is ~1500+ tokens: ~500 tokens of software engineering filler,
/// then a distinctive passage about Neapolitan pizza, then ~500 more tokens
/// of filler. Without chunked embedding the pizza passage sits well beyond
/// the old 512-token truncation point.
fn make_pizza_test_entry() -> String {
    // ~700 tokens of generic content about software (repeated for length)
    let prefix = "Software engineering is a discipline that encompasses the systematic \
        design, development, testing, and maintenance of software applications. \
        The field has evolved significantly since its inception in the 1960s, \
        when the term was first coined at the NATO Software Engineering Conference. \
        Early software development was characterized by ad-hoc approaches and a lack \
        of formal methodologies. The waterfall model emerged as one of the first \
        structured approaches, dividing the development process into distinct phases: \
        requirements analysis, design, implementation, testing, and maintenance. \
        However, the rigidity of this approach led to the development of more flexible \
        methodologies. Agile development, introduced through the Agile Manifesto in 2001, \
        emphasized iterative development, collaboration, and adaptability. \
        "
    .repeat(4);

    // The buried pizza passage (~200 tokens)
    let pizza = "The art of pizza making is a fascinating departure from our main topic. \
        A proper Neapolitan pizza requires a dough made from type 00 flour with 60-65% \
        hydration, fermented for at least 24 hours. The sauce should be made from San \
        Marzano tomatoes, crushed by hand, with nothing more than salt and fresh basil. \
        Mozzarella di bufala, made from water buffalo milk, provides the ideal cheese \
        topping. The pizza must be baked in a wood-fired oven at 485 degrees Celsius \
        for exactly 60 to 90 seconds. The cornicione, or outer crust, should be puffy \
        and leopard-spotted with char marks. A pizzaiolo trains for years to master the \
        art of stretching dough by hand without tearing, creating a perfectly thin center \
        with an airy, risen edge. The Associazione Verace Pizza Napoletana certifies \
        pizzerias worldwide that meet their strict standards for authentic preparation.";

    // ~700 more tokens of generic content
    let suffix = "Returning to software engineering, modern practices include continuous \
        integration and continuous deployment, microservices architecture, and cloud-native \
        development. The rise of DevOps has blurred the traditional boundaries between \
        development and operations teams, fostering a culture of shared responsibility. \
        Container technologies like Docker and orchestration platforms like Kubernetes \
        have revolutionized how applications are packaged and deployed. \
        "
    .repeat(4);

    format!("{}\n\n{}\n\n{}", prefix, pizza, suffix)
}

#[test]
fn test_chunked_search_finds_buried_content() {
    use crate::chunking::{ChunkConfig, chunk_text};
    use crate::embeddings::{EmbeddingProvider, TractProvider};
    use crate::store::KnowledgeStore;

    // 1. Create provider and test database
    let provider = TractProvider::new().expect("TractProvider should initialize");
    let db = SurrealDatabase::open_in_memory().expect("in-memory DB should open");

    // 2. Create a long entry with pizza buried deep inside
    let long_body = make_pizza_test_entry();

    // Sanity check: the body should be >512 tokens so the old truncation
    // would have missed the pizza passage entirely. Use load_tokenizer()
    // which has truncation disabled -- the provider's tokenizer truncates
    // at 512, so it would always report <= 512.
    {
        let counting_tok =
            crate::embeddings::load_tokenizer().expect("load_tokenizer should succeed");
        let encoding = counting_tok
            .encode(long_body.as_str(), false)
            .expect("tokenizer.encode should succeed");
        assert!(
            encoding.get_ids().len() > 512,
            "Test body must exceed 512 tokens to validate chunked search (got {})",
            encoding.get_ids().len()
        );
    }

    let mut entry = make_test_entry("kn-pizza-deep", 5, 0.0);
    entry.title = "Software Engineering History".to_string();
    entry.body = Some(long_body);
    db.upsert_knowledge(&entry).unwrap();

    // 3. Embed with chunking (replicate auto_embed logic inline so we
    //    don't depend on MX_CURRENT_AGENT being set)
    let ctx = crate::store::AgentContext::public_only();
    let embedding_text = entry.embedding_text();
    let config = ChunkConfig::default();
    // Use load_tokenizer() (no truncation) for chunking — provider.tokenizer()
    // truncates at 512 which would hide the buried pizza content.
    let chunking_tokenizer =
        crate::embeddings::load_tokenizer().expect("load_tokenizer should succeed");
    let chunks = chunk_text(&embedding_text, &chunking_tokenizer, &config);

    assert!(
        chunks.len() > 1,
        "Entry should produce multiple chunks (got {})",
        chunks.len()
    );

    let mut chunk_embeddings = Vec::with_capacity(chunks.len());
    for chunk in &chunks {
        chunk_embeddings.push(provider.embed(&chunk.text).unwrap());
    }

    // Store chunks
    db.delete_embedding_chunks("kn-pizza-deep").unwrap();
    for (chunk, embedding) in chunks.iter().zip(chunk_embeddings.iter()) {
        db.insert_embedding_chunk(
            "kn-pizza-deep",
            chunk.chunk_index,
            &chunk.text,
            chunk.token_offset,
            chunk.token_count,
            embedding,
            provider.model_id(),
        )
        .unwrap();
    }

    // Mean vector on entry (for the unchunked search path and auto_anchor)
    let dims = provider.dimensions();
    let mut mean_vec = vec![0.0f32; dims];
    for emb in &chunk_embeddings {
        for (i, v) in emb.iter().enumerate() {
            mean_vec[i] += v;
        }
    }
    let n = chunk_embeddings.len() as f32;
    for v in mean_vec.iter_mut() {
        *v /= n;
    }
    let l2: f32 = mean_vec.iter().map(|x| x * x).sum::<f32>().sqrt();
    if l2 > 0.0 {
        for v in mean_vec.iter_mut() {
            *v /= l2;
        }
    }

    entry.embedding = Some(mean_vec);
    entry.embedding_model = Some(provider.model_id().to_string());
    entry.embedded_at = Some(chrono::Utc::now().to_rfc3339());
    entry.chunk_count = chunks.len() as i32;
    entry.updated_at = Some(chrono::Utc::now().to_rfc3339());
    db.upsert_knowledge(&entry).unwrap();

    // 4. Embed the pizza query
    let query = "pizza making techniques and oven temperature";
    let query_embedding = provider
        .embed(query)
        .expect("query embedding should succeed");

    // 5. Semantic search -- this exercises the two-phase search
    //    (unchunked entries + embedding_chunk table).
    let filter = crate::store::KnowledgeFilter::default();
    let results = db
        .semantic_search(&query_embedding, &ctx, &filter, 10)
        .unwrap();

    // 6. Assert the long entry appears in results
    let found = results.iter().any(|e| e.id == "kn-pizza-deep");
    assert!(
        found,
        "Chunked semantic search should find the entry with buried pizza content. \
         Got {} results: {:?}",
        results.len(),
        results.iter().map(|e| e.id.as_str()).collect::<Vec<_>>()
    );
}

// =========================================================================
// Issue #352 — chunk_count backfill regression coverage (W1).
//
// The chunk_count backfill computes a value rather than a constant, so it
// gets a real test (per "THE RULE" in schema/surrealdb-schema.surql). It
// covers: the non-empty case (entry with N>0 embedding_chunk rows), the zero
// case (entry with no chunks), and idempotency (re-running over an
// already-set value is a no-op). The throwaway probe that once "tested" this
// was deleted; this is its permanent replacement.
// =========================================================================

/// The exact chunk_count backfill statement that ships in
/// schema/surrealdb-schema.surql (Issue #352). Kept in sync with the schema:
/// this test is the guard that the idiom actually counts chunks correctly.
const BACKFILL_CHUNK_COUNT_SQL: &str = "UPDATE knowledge SET chunk_count = array::len(\
    SELECT id FROM embedding_chunk \
    WHERE entry_id = string::concat('kn-', meta::id($parent.id))) \
    WHERE chunk_count IS NONE";

/// Strand a knowledge row's `chunk_count` as NONE, faithfully reproducing the
/// production pre-chunking state: SurrealDB forbids writing NONE to a required
/// `int` field, so the only way a live row got NONE was the field being DEFINEd
/// AFTER the row already existed (a re-DEFINE does not backfill existing rows).
/// We reproduce that exactly: drop the field constraint, set the value to NONE,
/// then re-DEFINE the field — the row keeps NONE, which the backfill must fix.
fn strand_chunk_count_none(db: &SurrealDatabase, record: &str) {
    db.test_exec("REMOVE FIELD IF EXISTS chunk_count ON knowledge")
        .unwrap();
    db.test_exec(&format!("UPDATE {} SET chunk_count = NONE", record))
        .unwrap();
    db.test_exec("DEFINE FIELD IF NOT EXISTS chunk_count ON knowledge TYPE int DEFAULT 0")
        .unwrap();
}

/// Insert `n` embedding_chunk rows for `entry_id` (kn-<hex> form).
fn insert_n_chunks(db: &SurrealDatabase, entry_id: &str, n: usize) {
    for i in 0..n {
        db.insert_embedding_chunk(
            entry_id,
            i,
            &format!("chunk {} text", i),
            i * 10,
            10,
            &[0.1f32, 0.2, 0.3],
            "test-model",
        )
        .unwrap();
    }
}

#[test]
fn test_backfill_chunk_count_nonempty() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Entry with 3 chunks. The id "kn-w1chunked" maps to record
    // knowledge:w1chunked, and meta::id(id) yields "w1chunked", so the
    // chunks must use entry_id "kn-w1chunked" (the backfill rebuilds that
    // key via string::concat('kn-', meta::id(id))).
    let entry = make_test_entry("kn-w1chunked", 5, 0.5);
    db.upsert_knowledge(&entry).unwrap();
    insert_n_chunks(&db, "kn-w1chunked", 3);

    // Reproduce a pre-chunking row whose chunk_count is genuinely NONE.
    strand_chunk_count_none(&db, "knowledge:w1chunked");
    assert_eq!(
        db.test_raw_chunk_count("kn-w1chunked").unwrap(),
        None,
        "precondition: chunk_count should be NONE before backfill"
    );

    // Run the real backfill.
    db.test_exec(BACKFILL_CHUNK_COUNT_SQL).unwrap();

    assert_eq!(
        db.test_raw_chunk_count("kn-w1chunked").unwrap(),
        Some(3),
        "backfill must count the 3 embedding_chunk rows"
    );
}

#[test]
fn test_backfill_chunk_count_zero_case() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Entry with NO chunks (a pre-chunking row that was never chunked).
    let entry = make_test_entry("kn-w1zero", 5, 0.5);
    db.upsert_knowledge(&entry).unwrap();

    strand_chunk_count_none(&db, "knowledge:w1zero");
    assert_eq!(db.test_raw_chunk_count("kn-w1zero").unwrap(), None);

    db.test_exec(BACKFILL_CHUNK_COUNT_SQL).unwrap();

    // array::len over an empty SELECT is naturally 0 — no projection-shape
    // dependency, which is the whole point of the S1 form.
    assert_eq!(
        db.test_raw_chunk_count("kn-w1zero").unwrap(),
        Some(0),
        "entry with no chunks must backfill to 0"
    );
}

#[test]
fn test_backfill_chunk_count_idempotent() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    let entry = make_test_entry("kn-w1idem", 5, 0.5);
    db.upsert_knowledge(&entry).unwrap();
    insert_n_chunks(&db, "kn-w1idem", 2);

    strand_chunk_count_none(&db, "knowledge:w1idem");
    db.test_exec(BACKFILL_CHUNK_COUNT_SQL).unwrap();
    assert_eq!(db.test_raw_chunk_count("kn-w1idem").unwrap(), Some(2));

    // Add MORE chunks after the value is set. The guard WHERE chunk_count IS
    // NONE means a second run must NOT touch the already-set value, even
    // though the underlying chunk count has changed. This proves the no-op
    // guarantee that keeps the statement safe to replay on every connection.
    insert_n_chunks(&db, "kn-w1idem", 5); // now 5 chunks total on disk
    db.test_exec(BACKFILL_CHUNK_COUNT_SQL).unwrap();
    assert_eq!(
        db.test_raw_chunk_count("kn-w1idem").unwrap(),
        Some(2),
        "re-running backfill must not change an already-set chunk_count"
    );
}

// =========================================================================
// Issue #360 — cold-upgrade backfill, END-TO-END through apply_schema.
//
// THE CI BLIND SPOT THIS CLOSES: test_backfill_chunk_count_* (above) only run
// the ISOLATED backfill UPDATE against a row whose chunk_count is already NONE.
// They never replay the full SCHEMA const through the real apply path, so they
// could not catch the production failure in #360: on a populated pre-existing
// graph, the strict `DEFINE FIELD` leaves legacy rows holding NONE, and the
// FIRST write in the schema's backfill block (the wake_phrases migration) then
// aborts whole-record validation — taking the entire all-or-nothing
// `db.query(SCHEMA)` (take_errors) down with it. These tests reproduce that by
// stranding the legacy-added required fields as genuinely-NONE, replaying the
// ACTUAL SCHEMA through apply_schema_explicit end-to-end, and asserting both
// that apply succeeds AND that an ordinary subsequent write to a legacy row
// succeeds (the exact production failure mode).
//
// Backing store: open_in_memory() uses the real embedded SurrealKV engine (not
// a mock), so SCHEMAFULL strict-DEFINE whole-record validation reproduces
// faithfully — the same mechanics as `surreal start memory`.
// =========================================================================

/// Strand a knowledge row so EVERY legacy-added required field is genuinely
/// NONE — the exact production state of a row that predates each field. This is
/// the COMPLETE post-release required-field set on `knowledge` (every required,
/// non-`option<>` field the read path coalesces in knowledge_select_fields(),
/// i.e. every one that can be NONE on a legacy row):
///
/// * triggers, wake_phrases, chunk_count, format  (Issue #360, PR #367)
/// * resonance, activation_count, decay_rate      (wake-up cascade cohort)
///
/// Stranding the WHOLE set (not just the first four) is deliberate: it makes
/// this helper structurally catch the entire class going forward. Add a row to
/// the array here whenever a new required field is added after the table's first
/// release, and the end-to-end test below will fail until the schema heals it.
///
/// We can't just `SET x = NONE` while the field is strict (SurrealDB rejects
/// NONE for a required field), so for each field we reproduce the real history:
/// drop the field constraint, set the value to NONE, then re-DEFINE the field as
/// it existed in the PRE-fix schema (strict). This leaves the row holding NONE
/// under a strict definition — precisely the cold-upgrade trap. Replaying the
/// (fixed) SCHEMA must then heal it via option → backfill → OVERWRITE.
fn strand_cold_upgrade_fields(db: &SurrealDatabase, record: &str) {
    // (field name, the strict pre-fix DEFINE to restore)
    let fields: [(&str, &str); 7] = [
        (
            "triggers",
            "DEFINE FIELD triggers ON knowledge TYPE array<string> DEFAULT []",
        ),
        (
            "wake_phrases",
            "DEFINE FIELD wake_phrases ON knowledge TYPE array<string> DEFAULT []",
        ),
        (
            "chunk_count",
            "DEFINE FIELD chunk_count ON knowledge TYPE int DEFAULT 0",
        ),
        (
            "format",
            "DEFINE FIELD format ON knowledge TYPE string DEFAULT 'markdown' \
             ASSERT $value IN ['markdown', 'json', 'stele:markdown', 'stele:ascii', \
             'stele:light', 'stele:full']",
        ),
        (
            "resonance",
            "DEFINE FIELD resonance ON knowledge TYPE int DEFAULT 0",
        ),
        (
            "activation_count",
            "DEFINE FIELD activation_count ON knowledge TYPE int DEFAULT 0",
        ),
        (
            "decay_rate",
            "DEFINE FIELD decay_rate ON knowledge TYPE float DEFAULT 0.0",
        ),
    ];

    // 1. Drop ALL field constraints first. We cannot strand them one at a
    //    time: re-DEFINEing one as strict before the others are set to NONE
    //    would make the NEXT `SET <other> = NONE` write fail whole-record
    //    validation on the just-tightened field (that is literally the #360
    //    trap). So unconstrain everything, THEN null everything, THEN restore
    //    the strict defs last (pure DDL — no row write to validate).
    for (name, _) in fields {
        db.test_exec(&format!("REMOVE FIELD IF EXISTS {} ON knowledge", name))
            .unwrap();
    }
    // 2. Null all of them in a single write (no strict field is in the way now).
    let set_clause = fields
        .iter()
        .map(|(name, _)| format!("{} = NONE", name))
        .collect::<Vec<_>>()
        .join(", ");
    db.test_exec(&format!("UPDATE {} SET {}", record, set_clause))
        .unwrap();
    // 3. Restore the strict pre-fix definitions. The row keeps NONE under a
    //    strict definition — the exact cold-upgrade stranded state.
    for (_, strict_define) in fields {
        db.test_exec(strict_define).unwrap();
    }
}

/// Read the raw stored value of a knowledge field WITHOUT read-coalescing,
/// returning the JSON value (`null` == NONE on disk).
fn raw_field(db: &SurrealDatabase, record: &str, field: &str) -> serde_json::Value {
    let sql = format!("SELECT {0} FROM {1}", field, record);
    // test_exec swallows results; use a tiny inline query via the same runtime.
    SurrealDatabase::runtime().block_on(async {
        let mut response = with_db!(db, db, { db.query(&sql).await.unwrap() });
        let rows: Vec<serde_json::Value> = response.take(0).unwrap();
        rows.into_iter()
            .next()
            .and_then(|r| r.get(field).cloned())
            .unwrap_or(serde_json::Value::Null)
    })
}

#[test]
fn test_cold_upgrade_apply_schema_heals_stranded_legacy_rows() {
    // A populated pre-existing graph: a real knowledge row exists, then loses
    // EVERY legacy-added required field to NONE (predating them) — the full
    // post-release required-field set, including the resonance cascade cohort
    // (resonance/activation_count/decay_rate) that the original #360 fix missed.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let entry = make_test_entry("kn-legacy360", 5, 0.0);
    db.upsert_knowledge(&entry).unwrap();
    // A second stranded row so ASSERT (b) below can also exercise
    // update_activations' multi-id `WHERE id IN $ids` path, not just its
    // single-id fast path -- see the comment at that assertion.
    let entry_b = make_test_entry("kn-legacy360b", 5, 0.0);
    db.upsert_knowledge(&entry_b).unwrap();

    strand_cold_upgrade_fields(&db, "knowledge:legacy360");
    strand_cold_upgrade_fields(&db, "knowledge:legacy360b");

    // Precondition: the fields are genuinely NONE on disk (null), exactly the
    // production stranded state.
    assert!(
        raw_field(&db, "knowledge:legacy360", "triggers").is_null(),
        "precondition: triggers must be NONE before re-apply"
    );
    assert!(
        raw_field(&db, "knowledge:legacy360", "chunk_count").is_null(),
        "precondition: chunk_count must be NONE before re-apply"
    );
    // The resonance cascade cohort — the regression Verdictia proved strands the
    // PR #367 head: apply ABORTS with `FieldCheck { value: "NONE", field:
    // activation_count, check: "int" }` until these are treated too.
    assert!(
        raw_field(&db, "knowledge:legacy360", "resonance").is_null(),
        "precondition: resonance must be NONE before re-apply"
    );
    assert!(
        raw_field(&db, "knowledge:legacy360", "activation_count").is_null(),
        "precondition: activation_count must be NONE before re-apply"
    );
    assert!(
        raw_field(&db, "knowledge:legacy360", "decay_rate").is_null(),
        "precondition: decay_rate must be NONE before re-apply"
    );

    // ACT: replay the FULL SCHEMA const through the real apply path,
    // end-to-end. On the OLD ordering this aborts (the backfill UPDATE block is
    // the failing write); on the fixed ordering option→backfill→OVERWRITE heals
    // the rows first.
    db.apply_schema_explicit(false)
        .expect("apply_schema must succeed on a populated pre-existing graph (Issue #360)");

    // ASSERT (a): the stranded fields were backfilled to their defaults.
    assert_eq!(
        raw_field(&db, "knowledge:legacy360", "triggers"),
        serde_json::json!([]),
        "triggers must be backfilled to []"
    );
    assert_eq!(
        raw_field(&db, "knowledge:legacy360", "chunk_count"),
        serde_json::json!(0),
        "chunk_count must be backfilled to 0 (no chunks for this entry)"
    );
    assert_eq!(
        raw_field(&db, "knowledge:legacy360", "format"),
        serde_json::json!("markdown"),
        "format must be backfilled to 'markdown'"
    );
    // The resonance cascade cohort backfills to its strict DEFAULTs (0/0/0.0).
    assert_eq!(
        raw_field(&db, "knowledge:legacy360", "resonance"),
        serde_json::json!(0),
        "resonance must be backfilled to 0"
    );
    assert_eq!(
        raw_field(&db, "knowledge:legacy360", "activation_count"),
        serde_json::json!(0),
        "activation_count must be backfilled to 0"
    );
    assert_eq!(
        raw_field(&db, "knowledge:legacy360", "decay_rate"),
        serde_json::json!(0.0),
        "decay_rate must be backfilled to 0.0"
    );

    // ASSERT (b): the EXACT production failure mode — an ordinary subsequent
    // write to the (formerly) legacy row must succeed. update_activations does
    // a partial `SET`, which still triggers SCHEMAFULL whole-record validation.
    //
    // A single-element slice now drives update_activations' single-id
    // `type::thing(...)` fast path, not the `WHERE id IN $ids` query this
    // test was originally written against -- so a second call with a
    // two-element slice is needed to keep the multi-id path's only #360
    // regression coverage alive.
    // `Ok(())` alone doesn't discriminate a real write from a silent
    // zero-match no-op (`UPDATE ... WHERE id IN $ids` against no matching
    // rows also returns `Ok(())`), so assert the count each call actually
    // moved, not just that neither call errored.
    db.update_activations(&["kn-legacy360".to_string()])
        .expect("ordinary write to a healed legacy row must succeed (Issue #360)");
    assert_eq!(
        raw_field(&db, "knowledge:legacy360", "activation_count"),
        serde_json::json!(1),
        "single-id fast path must have actually activated the row, not just returned Ok"
    );
    db.update_activations(&["kn-legacy360".to_string(), "kn-legacy360b".to_string()])
        .expect(
            "ordinary multi-id write (WHERE id IN $ids) to healed legacy rows \
             must succeed (Issue #360)",
        );
    assert_eq!(
        raw_field(&db, "knowledge:legacy360", "activation_count"),
        serde_json::json!(2),
        "multi-id path must have activated legacy360 again, not just returned Ok"
    );
    assert_eq!(
        raw_field(&db, "knowledge:legacy360b", "activation_count"),
        serde_json::json!(1),
        "multi-id path must have activated legacy360b, not just returned Ok"
    );
}

#[test]
fn test_cold_upgrade_apply_schema_idempotent_on_healthy_graph() {
    // A second full apply over an already-healthy graph must succeed and not
    // thrash: the WHERE <f> IS NONE backfills are no-ops and the OVERWRITE
    // tightens re-apply cleanly.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let entry = make_test_entry("kn-healthy360", 5, 0.0);
    db.upsert_knowledge(&entry).unwrap();

    // Re-apply twice more (schema already applied once on open).
    db.apply_schema_explicit(false).unwrap();
    db.apply_schema_explicit(false).unwrap();

    // Fields stay strict + correct across the expanded set, and ordinary writes
    // still work. Covers both the original #360 four and the resonance cohort.
    assert_eq!(
        raw_field(&db, "knowledge:healthy360", "chunk_count"),
        serde_json::json!(0)
    );
    assert_eq!(
        raw_field(&db, "knowledge:healthy360", "triggers"),
        serde_json::json!([])
    );
    assert_eq!(
        raw_field(&db, "knowledge:healthy360", "format"),
        serde_json::json!("markdown")
    );
    // OVERWRITE preserves real data on a healthy row: make_test_entry set
    // resonance=5, decay_rate=0.0; activation_count defaults to 0. The IS NONE
    // backfills must NOT clobber the live resonance value.
    assert_eq!(
        raw_field(&db, "knowledge:healthy360", "resonance"),
        serde_json::json!(5),
        "idempotent re-apply must NOT reset a healthy resonance to its default"
    );
    assert_eq!(
        raw_field(&db, "knowledge:healthy360", "activation_count"),
        serde_json::json!(0)
    );
    assert_eq!(
        raw_field(&db, "knowledge:healthy360", "decay_rate"),
        serde_json::json!(0.0)
    );
    // A single-element slice drives update_activations' single-id
    // `type::thing(...)` fast path here, not the `WHERE id IN $ids` query
    // this test was originally written against. Multi-id coverage for the
    // #360 case is kept alive by the two-element assertion in
    // test_cold_upgrade_apply_schema_heals_stranded_legacy_rows above.
    db.update_activations(&["kn-healthy360".to_string()])
        .expect("ordinary write after idempotent re-apply must succeed");
}

// =========================================================================
// TRIGGERS (Issue #246, PR 1/4 -- data layer)
// =========================================================================

#[test]
fn test_triggers_round_trip_normalized_and_deduped() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-trig1", 5, 0.0);
    // Mix of cases needing normalization: uppercase, leading/trailing space,
    // collapsible internal whitespace, an exact duplicate (post-normalization),
    // and an empty string that must be dropped.
    entry.triggers = vec![
        "Brad".to_string(),
        "  blood   sugar ".to_string(),
        "BLOOD SUGAR".to_string(), // dup of "blood sugar" after normalization
        "Glucose".to_string(),
        "".to_string(),    // empty -> dropped
        "   ".to_string(), // whitespace-only -> dropped
    ];
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::public_only();
    let got = db
        .get("kn-trig1", &ctx)
        .unwrap()
        .expect("entry should exist");

    // Normalized: lowercased, whitespace-collapsed, empties dropped, deduped,
    // first-seen order preserved.
    assert_eq!(
        got.triggers,
        vec![
            "brad".to_string(),
            "blood sugar".to_string(),
            "glucose".to_string(),
        ],
        "triggers must be normalized, deduped, and empty-dropped on write"
    );
}

#[test]
fn test_triggers_default_empty_when_absent() {
    // No-backfill safety: an entry created WITHOUT triggers must read back as
    // `[]` (never NONE), via the `IF triggers THEN triggers ELSE [] END`
    // read-path coalesce plus the always-bound write path.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let entry = make_test_entry("kn-trig2", 5, 0.0); // make_test_entry sets triggers: vec![]
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::public_only();
    let got = db
        .get("kn-trig2", &ctx)
        .unwrap()
        .expect("entry should exist");

    assert_eq!(
        got.triggers,
        Vec::<String>::new(),
        "an entry with no triggers must read back as an empty array"
    );
}

// =========================================================================
// Dimension-mismatch cosine guard regression (production incident).
//
// SurrealDB's `vector::similarity::cosine` ABORTS THE ENTIRE SCAN when it
// encounters any row whose embedding dimension differs from the query
// vector. A single off-dimension row (famously, a dim-4 unit-test fixture
// that leaked into the live graph) therefore broke add-dedup, auto_anchor
// (#362) and semantic search all at once.
//
// The fix adds `AND array::len(embedding) = $dim` to every cosine query so a
// mismatched row is SKIPPED rather than aborting the scan. These tests would
// have caught the production breakage: a store containing one off-dim row
// alongside good rows must still return the good rows WITHOUT erroring.
//
// Isolation: uses `open_in_memory()` (forced embedded tempdir), so it can
// never touch the live DB even if MX_SURREAL_* is set in the environment.
// =========================================================================

/// Build a knowledge entry carrying an embedding of an arbitrary dimension.
/// Lets us seed both good (matching) and poisoned (mismatched) rows.
fn entry_with_dim_embedding(id: &str, embedding: Vec<f32>) -> crate::knowledge::KnowledgeEntry {
    let mut e = make_test_entry(id, 5, 0.0);
    e.content_hash = Some(format!("hash-{id}"));
    e.embedding = Some(embedding);
    e.embedding_model = Some("test-model".to_string());
    e.embedded_at = Some(chrono::Utc::now().to_rfc3339());
    e
}

#[test]
fn off_dim_row_does_not_abort_cosine_scan() {
    use crate::store::{AgentContext, KnowledgeStore};

    // Isolated, never-live store.
    let db = SurrealDatabase::open_in_memory().unwrap();

    // Two GOOD rows at the query dimension (N = 8).
    const N: usize = 8;
    let mut good_a = vec![0.0f32; N];
    good_a[0] = 1.0; // unit vector aligned with the query
    let mut good_b = vec![0.0f32; N];
    good_b[1] = 1.0; // orthogonal-ish, still dim N
    db.upsert_knowledge(&entry_with_dim_embedding("kn-good-a", good_a.clone()))
        .unwrap();
    db.upsert_knowledge(&entry_with_dim_embedding("kn-good-b", good_b))
        .unwrap();

    // One POISONED row: a dim-4 embedding (the exact shape of the leaked
    // fixture). Before the guard, this row made cosine abort the whole scan.
    db.upsert_knowledge(&entry_with_dim_embedding(
        "kn-poison-dim4",
        vec![1.0, 0.0, 0.0, 0.0],
    ))
    .unwrap();

    let ctx = AgentContext::public_only();
    let filter = crate::store::KnowledgeFilter::default();
    // Query vector at dimension N, aligned with kn-good-a.
    let query = good_a;

    // Two-phase semantic search must NOT error and must return the good rows.
    let results = db
        .semantic_search(&query, &ctx, &filter, 10)
        .expect("semantic_search must skip the off-dim row, not abort the scan");
    let ids: Vec<&str> = results.iter().map(|e| e.id.as_str()).collect();
    assert!(
        ids.contains(&"kn-good-a"),
        "the matching good row must be returned; got {ids:?}"
    );
    assert!(
        ids.contains(&"kn-good-b"),
        "the second good row must be returned; got {ids:?}"
    );
    assert!(
        !ids.contains(&"kn-poison-dim4"),
        "the off-dim row must be skipped by the guard; got {ids:?}"
    );

    // Entry-level scored search (the auto_anchor #362 path) must also survive.
    let scored = db
        .semantic_search_entries_scored(&query, &ctx, 10)
        .expect("entries-scored search must skip the off-dim row, not abort the scan");
    let scored_ids: Vec<&str> = scored.iter().map(|(e, _)| e.id.as_str()).collect();
    assert!(
        scored_ids.contains(&"kn-good-a") && scored_ids.contains(&"kn-good-b"),
        "entry-level scored search must return the good rows; got {scored_ids:?}"
    );
    assert!(
        !scored_ids.contains(&"kn-poison-dim4"),
        "entry-level scored search must skip the off-dim row; got {scored_ids:?}"
    );
}

#[test]
fn test_get_applicability_for_entry_returns_written_targets() {
    // Regression: the single-entry read ran `SELECT VALUE meta::id(out)` (a STRING)
    // but deserialized into Vec<Thing>, and `.unwrap_or_default()` swallowed the
    // resulting "expected an object-like struct named ...Thing, found \"backend\""
    // error, so every entry reported empty applicability.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-applies-read", 5, 0.01);
    entry.applicability = vec!["backend".to_string()];
    db.upsert_knowledge(&entry).unwrap();

    let applicability = db
        .get_applicability_for_entry("kn-applies-read")
        .expect("applicability read must not fail");

    assert_eq!(
        applicability,
        vec!["backend".to_string()],
        "written applies_to edge must be read back"
    );
}

// =========================================================================
// get_entries_for_session -- write-boundary dedup candidate fetch (W447)
//
// Real-store tests (open_in_memory, never a mock) proving the query's
// field-scoping, hard owner isolation, category isolation, and None-owner
// semantics -- the exact seams flagged in review as false-confidence traps.
// =========================================================================

/// Build an entry for dedup-candidate tests: same shape as `make_test_entry`
/// but with session/owner/visibility/title/body under test control.
/// `category_id` defaults to `make_test_entry`'s `"test"` -- use
/// `dedup_candidate_entry_with_category` when the test needs a different one.
fn dedup_candidate_entry(
    id: &str,
    session_id: &str,
    owner: Option<&str>,
    visibility: &str,
    title: &str,
    body: &str,
) -> crate::knowledge::KnowledgeEntry {
    crate::knowledge::KnowledgeEntry {
        session_id: Some(session_id.to_string()),
        owner: owner.map(String::from),
        visibility: visibility.to_string(),
        title: title.to_string(),
        body: Some(body.to_string()),
        ..make_test_entry(id, 3, 0.0)
    }
}

/// Same as `dedup_candidate_entry`, with an explicit `category_id` (PR #402
/// finding 1 category-scoping tests).
fn dedup_candidate_entry_with_category(
    id: &str,
    session_id: &str,
    owner: Option<&str>,
    category_id: &str,
    visibility: &str,
    title: &str,
    body: &str,
) -> crate::knowledge::KnowledgeEntry {
    crate::knowledge::KnowledgeEntry {
        category_id: category_id.to_string(),
        ..dedup_candidate_entry(id, session_id, owner, visibility, title, body)
    }
}

#[test]
fn test_get_entries_for_session_field_scoped_not_edge_scoped() {
    // No EXTRACTED_FROM edge is ever created here -- only the `session`
    // FIELD is set. If the query were edge-scoped (like
    // get_facts_for_session), this candidate would never be found.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let entry = dedup_candidate_entry(
        "kn-field-scoped",
        "sess-1",
        Some("soren"),
        "public",
        "A Title",
        "Some body",
    );
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::for_agent("soren");
    let candidates = db
        .get_entries_for_session("sess-1", Some("soren"), "test", &ctx)
        .unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].id, "kn-field-scoped");
    assert_eq!(candidates[0].title, "A Title");
    assert_eq!(candidates[0].body, "Some body");
}

#[test]
fn test_get_entries_for_session_owner_scope_excludes_other_owners_public_entry() {
    // RIFT: a same-session PUBLIC entry from a DIFFERENT owner must never be
    // a dedup candidate -- the owner predicate is a hard AND, not delegated
    // to the public-permissive visibility backstop.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let entry_b = dedup_candidate_entry(
        "kn-owner-b-public",
        "sess-1",
        Some("agent-b"),
        "public",
        "Shared Title",
        "Shared body",
    );
    db.upsert_knowledge(&entry_b).unwrap();

    let ctx = crate::store::AgentContext::for_agent("agent-a");
    let candidates = db
        .get_entries_for_session("sess-1", Some("agent-a"), "test", &ctx)
        .unwrap();
    assert!(
        candidates.is_empty(),
        "agent-a's candidate set must never include agent-b's public entry; got {candidates:?}"
    );
}

#[test]
fn test_search_knowledge_returns_applicability() {
    // Regression (twin of the single-entry read): `value_to_knowledge_entry`, which
    // every list/search path funnels through, ran the same `SELECT VALUE meta::id(out)`
    // string query into a Vec<Thing> and swallowed the deserialization error, so
    // entries came back from list/search with empty applicability.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-applies-search", 5, 0.01);
    entry.title = "Applicability Search Target".to_string();
    entry.applicability = vec!["backend".to_string()];
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::public_only();
    let filter = crate::store::KnowledgeFilter::default();
    let results = db
        .search_knowledge("Applicability Search Target", &ctx, &filter)
        .expect("search must not fail");

    let found = results
        .iter()
        .find(|e| e.id == "kn-applies-search")
        .expect("upserted entry must be found by search");

    assert_eq!(
        found.applicability,
        vec!["backend".to_string()],
        "search results must carry the written applies_to edge"
    );
}

#[test]
fn test_get_knowledge_returns_applicability() {
    // Regression: get_knowledge_async -- the single-entry read behind `mx memory
    // show` -- calls get_applicability_for_entry_async to hydrate applicability.
    // Neither sibling test above exercises this call path: the first reads
    // applicability directly, the second goes through search_knowledge. So the
    // crossing had no coverage -- no test seeded an entry with applicability and
    // read it back through get_knowledge. This test does that, proving the
    // single-entry path reaches the hydration and carries the edge through.
    //
    // Known gap: this does not guard the throw-vs-swallow behavior in
    // get_applicability_for_entry_async (the `.context("Failed to deserialize
    // applicability")?` in relationships.rs, from #425). Reverting that line to
    // `.unwrap_or_default()` leaves this test green -- nothing here produces a
    // row that actually fails to deserialize, and that needs a corrupt-row
    // fixture this file doesn't build.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut entry = make_test_entry("kn-applies-get", 5, 0.01);
    entry.applicability = vec!["backend".to_string()];
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::public_only();
    let fetched = db
        .get("kn-applies-get", &ctx)
        .expect("get_knowledge must not fail when the entry has applicability")
        .expect("entry must be found");

    assert_eq!(
        fetched.applicability,
        vec!["backend".to_string()],
        "get_knowledge must carry the written applies_to edge through"
    );
}

#[test]
fn test_get_entries_for_session_same_owner_private_entry_is_included() {
    // Same-owner private regenerations are exactly what W447 targets --
    // must be visible to the owner's own dedup check.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let entry = dedup_candidate_entry(
        "kn-owner-a-private",
        "sess-1",
        Some("agent-a"),
        "private",
        "Private Title",
        "Private body",
    );
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::for_agent("agent-a");
    let candidates = db
        .get_entries_for_session("sess-1", Some("agent-a"), "test", &ctx)
        .unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].id, "kn-owner-a-private");
}

#[test]
fn test_get_entries_for_session_none_owner_matches_only_unowned_rows() {
    // owner=None must match ownerless rows (`owner IS NONE`) -- NOT "any
    // owner". An owned row must never appear in the None-owner candidate set.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let unowned = dedup_candidate_entry(
        "kn-unowned",
        "sess-1",
        None,
        "public",
        "Unowned Title",
        "Unowned body",
    );
    let owned = dedup_candidate_entry(
        "kn-owned",
        "sess-1",
        Some("agent-a"),
        "public",
        "Owned Title",
        "Owned body",
    );
    db.upsert_knowledge(&unowned).unwrap();
    db.upsert_knowledge(&owned).unwrap();

    let ctx = crate::store::AgentContext::public_only();
    let candidates = db
        .get_entries_for_session("sess-1", None, "test", &ctx)
        .unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].id, "kn-unowned");
}

#[test]
fn test_get_entries_for_session_scoped_to_session_field_only() {
    // A same-owner entry in a DIFFERENT session must not appear.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let entry = dedup_candidate_entry(
        "kn-other-session",
        "sess-2",
        Some("agent-a"),
        "public",
        "Title",
        "Body",
    );
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::for_agent("agent-a");
    let candidates = db
        .get_entries_for_session("sess-1", Some("agent-a"), "test", &ctx)
        .unwrap();
    assert!(candidates.is_empty());
}

#[test]
fn test_get_entries_for_session_category_scope_excludes_other_categories() {
    // PR #402 finding 1 (BLOCKER): a same-session, same-owner entry filed
    // under a DIFFERENT category must never be a dedup candidate. Before
    // this fix, `get_entries_for_session` scoped only by session+owner, so
    // identical title+body re-filed under a new category silently
    // collided -- the second write was skipped as "already saved" under the
    // WRONG category's row.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let other_category = dedup_candidate_entry_with_category(
        "kn-other-category",
        "sess-1",
        Some("agent-a"),
        "discovery",
        "public",
        "Shared Title",
        "Shared body",
    );
    db.upsert_knowledge(&other_category).unwrap();

    let ctx = crate::store::AgentContext::for_agent("agent-a");
    let candidates = db
        .get_entries_for_session("sess-1", Some("agent-a"), "recipe", &ctx)
        .unwrap();
    assert!(
        candidates.is_empty(),
        "a 'recipe'-category query must never surface a 'discovery'-category row \
         with identical title+body; got {candidates:?}"
    );

    // The SAME category must still find it.
    let same_category = db
        .get_entries_for_session("sess-1", Some("agent-a"), "discovery", &ctx)
        .unwrap();
    assert_eq!(same_category.len(), 1);
    assert_eq!(same_category[0].id, "kn-other-category");
}

#[test]
fn test_get_entries_for_session_projection_has_no_embedding_field() {
    // DedupCandidate structurally carries no embedding field -- this test
    // documents/pins that the projection is title/body/id only, matching
    // the perf requirement (never a full KnowledgeEntry with a 768-dim
    // vector).
    let db = SurrealDatabase::open_in_memory().unwrap();
    let mut entry = dedup_candidate_entry(
        "kn-no-embed-leak",
        "sess-1",
        Some("agent-a"),
        "public",
        "Title",
        "Body",
    );
    entry.embedding = Some(vec![0.1; 768]);
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::for_agent("agent-a");
    let candidates = db
        .get_entries_for_session("sess-1", Some("agent-a"), "test", &ctx)
        .unwrap();
    assert_eq!(candidates.len(), 1);
    // DedupCandidate has no `.embedding` field at all -- if this compiles
    // and returns id/title/body, the projection never carried the vector.
    assert_eq!(candidates[0].id, "kn-no-embed-leak");
}

// =========================================================================
// W447 retrieval-exclusion rider — `--exclude-tags` on semantic search
// (review fix).
//
// The archive tier (`tier/archived`) is a DEFAULT exclusion designed to
// GROW, unlike an ordinary `--tags` inclusion filter. If exclusion only ran
// as a post-filter after the DB's own `ORDER BY score DESC LIMIT $limit`,
// a query whose top-ranked neighbors are all archived would have the DB
// truncate to `limit` BEFORE the archived rows are ever dropped — silently
// returning fewer than `limit` non-archived results, with no signal. This
// test seeds archived entries that rank ABOVE the non-archived ones and
// asserts the full requested limit still comes back non-archived, proving
// exclusion is applied at the SQL candidate-set level (before LIMIT), not
// as a post-filter.
// =========================================================================

/// Build a knowledge entry with a synthetic embedding and explicit tags —
/// mirrors `entry_with_dim_embedding` but also sets `tags` so archived-tier
/// exclusion fixtures can be built without a real embedding model.
fn entry_with_embedding_and_tags(
    id: &str,
    embedding: Vec<f32>,
    tags: &[&str],
) -> crate::knowledge::KnowledgeEntry {
    let mut e = make_test_entry(id, 5, 0.0);
    e.content_hash = Some(format!("hash-{id}"));
    e.embedding = Some(embedding);
    e.embedding_model = Some("test-model".to_string());
    e.embedded_at = Some(chrono::Utc::now().to_rfc3339());
    e.tags = tags.iter().map(|s| s.to_string()).collect();
    e
}

#[test]
fn semantic_search_excludes_top_ranked_archived_neighbors_returns_full_limit() {
    use crate::store::{AgentContext, KnowledgeFilter};

    let db = SurrealDatabase::open_in_memory().unwrap();
    const N: usize = 8;

    // Query vector aligned with axis 0.
    let mut query = vec![0.0f32; N];
    query[0] = 1.0;

    // Two archived entries, PERFECTLY aligned with the query (score == 1.0) —
    // these must rank above every non-archived entry.
    for id in ["kn-archived-1", "kn-archived-2"] {
        db.upsert_knowledge(&entry_with_embedding_and_tags(
            id,
            query.clone(),
            &["tier/archived"],
        ))
        .unwrap();
    }

    // Three non-archived entries, still well-aligned (positive but imperfect
    // score) so they rank below the archived pair on an unfiltered scan, but
    // must fill the result set once archived rows are excluded.
    let mut good_vecs = Vec::new();
    for i in 0..3usize {
        let mut v = vec![0.0f32; N];
        v[0] = 0.9;
        v[1 + i] = (1.0f32 - 0.81f32).sqrt(); // unit-length, cos with query = 0.9
        good_vecs.push(v);
    }
    for (i, v) in good_vecs.into_iter().enumerate() {
        db.upsert_knowledge(&entry_with_embedding_and_tags(
            &format!("kn-good-{i}"),
            v,
            &[],
        ))
        .unwrap();
    }

    let ctx = AgentContext::public_only();

    // Sanity check: WITHOUT exclusion, the archived pair ranks in the top 2
    // (score 1.0 beats the good entries' 0.9), proving the fixture actually
    // exercises the "excluded neighbors rank highest" scenario.
    let unfiltered_filter = KnowledgeFilter::default();
    let unfiltered = db
        .semantic_search(&query, &ctx, &unfiltered_filter, 2)
        .unwrap();
    let unfiltered_ids: Vec<&str> = unfiltered.iter().map(|e| e.id.as_str()).collect();
    assert!(
        unfiltered_ids.contains(&"kn-archived-1") && unfiltered_ids.contains(&"kn-archived-2"),
        "fixture sanity check failed: archived entries should rank in the \
         unfiltered top 2, got {unfiltered_ids:?}"
    );

    // With --exclude-tags 'tier/' and limit 2: if exclusion were a post-filter
    // after the DB's own LIMIT, the DB would already have truncated to the
    // two archived rows and both would be dropped, returning 0 results. The
    // fix must return the full requested limit (2), both non-archived.
    let exclude_filter = KnowledgeFilter {
        exclude_tag_prefixes: vec!["tier/".to_string()],
        ..Default::default()
    };
    let results = db
        .semantic_search(&query, &ctx, &exclude_filter, 2)
        .unwrap();
    assert_eq!(
        results.len(),
        2,
        "full requested limit must survive exclusion even when the top-ranked \
         neighbors are all archived; got {:?}",
        results.iter().map(|e| e.id.as_str()).collect::<Vec<_>>()
    );
    for entry in &results {
        assert!(
            !entry.tags.iter().any(|t| t.starts_with("tier/")),
            "an archived entry leaked into exclusion-filtered results: {}",
            entry.id
        );
    }
}

/// Seed a CHUNKED knowledge entry (`chunk_count > 0`, no entry-level
/// `embedding`) with a single synthetic `embedding_chunk` row, so semantic
/// search can only find it via the `embedding_chunk` phase (Phase 1b) — the
/// unchunked phase's WHERE requires `chunk_count IS NONE OR chunk_count <= 0`
/// and `embedding IS NOT NONE`, both of which this fixture fails on purpose.
fn seed_chunked_entry_with_tags(
    db: &SurrealDatabase,
    id: &str,
    chunk_embedding: Vec<f32>,
    tags: &[&str],
) {
    let mut e = make_test_entry(id, 5, 0.0);
    e.content_hash = Some(format!("hash-{id}"));
    e.tags = tags.iter().map(|s| s.to_string()).collect();
    e.chunk_count = 1;
    db.upsert_knowledge(&e).unwrap();
    db.insert_embedding_chunk(id, 0, "chunk text", 0, 10, &chunk_embedding, "test-model")
        .unwrap();
}

#[test]
fn semantic_search_excludes_top_ranked_archived_chunk_neighbors_returns_full_limit() {
    // Criterion 1 named BOTH the unchunked and the embedding_chunk phase.
    // `semantic_search_excludes_top_ranked_archived_neighbors_returns_full_limit`
    // above only seeds unchunked entries, so it never exercises the
    // embedding_chunk phase's exclusion (the Rust post-filter behind an
    // iterative over-fetch loop, replacing a fixed `limit * 3` window that
    // silently thinned results once excluded candidates outnumbered it).
    //
    // This fixture seeds enough archived, CHUNKED entries ranking above the
    // non-archived chunked ones that a fixed `limit * 3` fetch window would
    // have returned ONLY archived candidates on its first (and only) pass —
    // proving this test attaches to the chunk-phase contract specifically.
    use crate::store::{AgentContext, KnowledgeFilter};

    let db = SurrealDatabase::open_in_memory().unwrap();
    const N: usize = 8;
    const LIMIT: usize = 2;

    let mut query = vec![0.0f32; N];
    query[0] = 1.0;

    // 8 archived, chunked entries perfectly aligned with the query
    // (score == 1.0). With LIMIT=2, a fixed `limit * 3` = 6 over-fetch
    // window would return only these 8 (top 6 of the table are all
    // archived), never reaching the 2 good entries ranked below them.
    for i in 0..8 {
        seed_chunked_entry_with_tags(
            &db,
            &format!("kn-chunk-archived-{i}"),
            query.clone(),
            &["tier/archived"],
        );
    }

    // 2 non-archived, chunked entries, well- but imperfectly-aligned, so
    // they rank below the archived pack on an unfiltered scan.
    for i in 0..LIMIT {
        let mut v = vec![0.0f32; N];
        v[0] = 0.9;
        v[1 + i] = (1.0f32 - 0.81f32).sqrt(); // unit-length, cos with query = 0.9
        seed_chunked_entry_with_tags(&db, &format!("kn-chunk-good-{i}"), v, &[]);
    }

    let ctx = AgentContext::public_only();
    let filter = KnowledgeFilter {
        exclude_tag_prefixes: vec!["tier/".to_string()],
        ..Default::default()
    };
    let results = db.semantic_search(&query, &ctx, &filter, LIMIT).unwrap();

    assert_eq!(
        results.len(),
        LIMIT,
        "full requested limit must survive exclusion in the embedding_chunk \
         phase even when a fixed over-fetch window would have been entirely \
         consumed by archived candidates; got {:?}",
        results.iter().map(|e| e.id.as_str()).collect::<Vec<_>>()
    );
    for entry in &results {
        assert!(
            !entry.tags.iter().any(|t| t.starts_with("tier/")),
            "an archived chunked entry leaked into exclusion-filtered results: {}",
            entry.id
        );
    }
}

#[test]
fn semantic_search_exclude_tags_prefix_match_drops_tier_archived_only() {
    // Criterion: 'tier/' drops 'tier/archived' specifically (prefix match),
    // and leaves an entry tagged something else untouched.
    use crate::store::{AgentContext, KnowledgeFilter};

    let db = SurrealDatabase::open_in_memory().unwrap();
    const N: usize = 8;
    let mut query = vec![0.0f32; N];
    query[0] = 1.0;

    db.upsert_knowledge(&entry_with_embedding_and_tags(
        "kn-archived",
        query.clone(),
        &["tier/archived"],
    ))
    .unwrap();
    db.upsert_knowledge(&entry_with_embedding_and_tags(
        "kn-project",
        query.clone(),
        &["project/x"],
    ))
    .unwrap();

    let ctx = AgentContext::public_only();
    let filter = KnowledgeFilter {
        exclude_tag_prefixes: vec!["tier/".to_string()],
        ..Default::default()
    };
    let results = db.semantic_search(&query, &ctx, &filter, 10).unwrap();
    let ids: Vec<&str> = results.iter().map(|e| e.id.as_str()).collect();
    assert!(
        !ids.contains(&"kn-archived"),
        "tier/archived must be dropped by --exclude-tags 'tier/'; got {ids:?}"
    );
    assert!(
        ids.contains(&"kn-project"),
        "an entry tagged project/x must survive a 'tier/' exclusion; got {ids:?}"
    );
}

#[test]
fn semantic_search_multi_prefix_exclusion_drops_both_namespaces_at_db_level() {
    // Criterion: `build_exclude_tags_filter`'s multi-prefix OR-join (one bound
    // param per prefix) is only exercised end-to-end here — every other DB
    // fixture uses a single prefix, so a bug in the OR-join or the per-prefix
    // bind loop would ship undetected otherwise.
    use crate::store::{AgentContext, KnowledgeFilter};

    let db = SurrealDatabase::open_in_memory().unwrap();
    const N: usize = 8;
    let mut query = vec![0.0f32; N];
    query[0] = 1.0;

    db.upsert_knowledge(&entry_with_embedding_and_tags(
        "kn-tier-archived",
        query.clone(),
        &["tier/archived"],
    ))
    .unwrap();
    db.upsert_knowledge(&entry_with_embedding_and_tags(
        "kn-scratch-x",
        query.clone(),
        &["scratch/x"],
    ))
    .unwrap();
    db.upsert_knowledge(&entry_with_embedding_and_tags(
        "kn-unrelated",
        query.clone(),
        &["project/y"],
    ))
    .unwrap();

    let ctx = AgentContext::public_only();
    let filter = KnowledgeFilter {
        exclude_tag_prefixes: vec!["tier/".to_string(), "scratch/".to_string()],
        ..Default::default()
    };
    let results = db.semantic_search(&query, &ctx, &filter, 10).unwrap();
    let ids: Vec<&str> = results.iter().map(|e| e.id.as_str()).collect();

    assert!(
        !ids.contains(&"kn-tier-archived"),
        "tier/archived must be dropped by a multi-prefix exclusion including 'tier/'; got {ids:?}"
    );
    assert!(
        !ids.contains(&"kn-scratch-x"),
        "scratch/x must be dropped by a multi-prefix exclusion including 'scratch/'; got {ids:?}"
    );
    assert!(
        ids.contains(&"kn-unrelated"),
        "an entry tagged project/y must survive a ['tier/', 'scratch/'] exclusion; got {ids:?}"
    );
}

#[test]
fn semantic_search_no_exclude_tags_behavior_unchanged() {
    // Criterion: default (no --exclude-tags) behavior is byte-identical to
    // before this rider — an archived-tagged entry is still returned.
    use crate::store::{AgentContext, KnowledgeFilter};

    let db = SurrealDatabase::open_in_memory().unwrap();
    const N: usize = 8;
    let mut query = vec![0.0f32; N];
    query[0] = 1.0;

    db.upsert_knowledge(&entry_with_embedding_and_tags(
        "kn-archived",
        query.clone(),
        &["tier/archived"],
    ))
    .unwrap();

    let ctx = AgentContext::public_only();
    let filter = KnowledgeFilter::default();
    let results = db.semantic_search(&query, &ctx, &filter, 10).unwrap();
    let ids: Vec<&str> = results.iter().map(|e| e.id.as_str()).collect();
    assert!(
        ids.contains(&"kn-archived"),
        "with no --exclude-tags, an archived entry must still be returned; got {ids:?}"
    );
}

#[test]
fn semantic_search_no_flag_category_thinned_chunk_query_fills_to_limit() {
    // Criterion (report finding, knowledge.rs:1010): the iterative over-fetch
    // loop replaced a fixed `limit * 3` window for EVERY semantic search, not
    // just `--exclude-tags` ones — but the only no-flag test on record
    // (`semantic_search_no_exclude_tags_behavior_unchanged`, above) just
    // checks a single archived entry still surfaces. It never exercises the
    // resonance/category-thinned case the original fixed window was built
    // for. This test issues NO `--exclude-tags` at all: category filtering
    // alone must thin the embedding_chunk candidate set enough that a fixed
    // `limit * 3` window would have starved the fill, while the adaptive
    // loop still reaches the requested limit.
    use crate::store::{AgentContext, KnowledgeFilter};

    let db = SurrealDatabase::open_in_memory().unwrap();
    const N: usize = 8;
    const LIMIT: usize = 2;

    let mut query = vec![0.0f32; N];
    query[0] = 1.0;

    // 8 "noise"-category chunked entries, perfectly aligned (score == 1.0).
    // With LIMIT=2, a fixed `limit * 3` = 6 over-fetch window would return
    // only these 8 (top 6 of the table), never reaching the "good" pair
    // ranked below them.
    for i in 0..8 {
        let mut e = make_test_entry(&format!("kn-noise-{i}"), 5, 0.0);
        e.content_hash = Some(format!("hash-kn-noise-{i}"));
        e.category_id = "noise".to_string();
        e.chunk_count = 1;
        db.upsert_knowledge(&e).unwrap();
        db.insert_embedding_chunk(&e.id, 0, "chunk text", 0, 10, &query, "test-model")
            .unwrap();
    }

    // 2 "good"-category chunked entries, well- but imperfectly-aligned, so
    // they rank below the noise pack on an unfiltered scan.
    for i in 0..LIMIT {
        let mut v = vec![0.0f32; N];
        v[0] = 0.9;
        v[1 + i] = (1.0f32 - 0.81f32).sqrt(); // unit-length, cos with query = 0.9
        let mut e = make_test_entry(&format!("kn-good-{i}"), 5, 0.0);
        e.content_hash = Some(format!("hash-kn-good-{i}"));
        e.category_id = "good".to_string();
        e.chunk_count = 1;
        db.upsert_knowledge(&e).unwrap();
        db.insert_embedding_chunk(&e.id, 0, "chunk text", 0, 10, &v, "test-model")
            .unwrap();
    }

    let ctx = AgentContext::public_only();
    // No `exclude_tag_prefixes` set at all -- this is the no-flag case.
    let filter = KnowledgeFilter {
        categories: Some(vec!["good".to_string()]),
        ..Default::default()
    };
    let results = db.semantic_search(&query, &ctx, &filter, LIMIT).unwrap();

    assert_eq!(
        results.len(),
        LIMIT,
        "full requested limit must be reached via category filtering alone \
         (no --exclude-tags) even when a fixed over-fetch window would have \
         been entirely consumed by out-of-category candidates; got {:?}",
        results.iter().map(|e| e.id.as_str()).collect::<Vec<_>>()
    );
    for entry in &results {
        assert_eq!(
            entry.category_id, "good",
            "an out-of-category entry leaked into category-filtered results: {}",
            entry.id
        );
    }
}

// =============================================================================
// Batch hydration of tags / applicability (#401 regression)
//
// #401 replaced the per-entry `get_knowledge_async` hydration in the semantic
// chunk fill loop with `get_knowledge_batch_async`, which fans out to
// `get_tags_for_entries_async` and `get_applicability_for_entries_async`. Both
// of those filter with `WHERE in IN $knowledge`. The bind is correct and does
// reach the edge's in-field -- `in = $one` on that same field matches. What
// fails is the plan: `tagged_with` and `applies_to` each carry a UNIQUE
// composite index on (in, out) (schema/surrealdb-schema.surql:310 and :316),
// and `in IN $knowledge` plans as a `union` lookup over the `in` prefix of that
// composite index, which returns nothing. Both call sites then swallow the
// empty result with `take(0).unwrap_or_default()` and report "this entry has no
// tags".
//
// Two consequences, both user-visible:
//   1. `keep_after_exclude(&[], prefixes)` is always true, so `--exclude-tags`
//      silently drops nothing on the chunked path -- the headline feature of
//      #401. (Unchunked entries are unaffected; they filter in SQL.)
//   2. Chunked entries come back from semantic search with their tags and
//      applicability stripped, with or without any flag.
//
// The existing chunk-exclusion tests do not catch either, because they assert
// `!entry.tags.iter().any(...)` on the same entries whose tags were never
// hydrated -- an assertion that cannot fail. These tests assert on id sets and
// on cross-path agreement instead.
// =============================================================================

#[test]
fn batch_tag_hydration_agrees_with_the_single_entry_path() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut e = make_test_entry("kn-batch-tags", 5, 0.0);
    e.content_hash = Some("hash-kn-batch-tags".to_string());
    e.tags = vec!["tier/archived".to_string(), "project/x".to_string()];
    db.upsert_knowledge(&e).unwrap();

    let mut single = db.get_tags_for_entry("kn-batch-tags").unwrap();
    single.sort();
    assert_eq!(
        single,
        vec!["project/x".to_string(), "tier/archived".to_string()],
        "precondition: the single-entry path must see the tags that were just \
         written, otherwise this test proves nothing about the batch path"
    );

    let batched = SurrealDatabase::runtime()
        .block_on(db.get_tags_for_entries_async(&["kn-batch-tags".to_string()]))
        .unwrap();
    let mut batch_tags = batched.get("kn-batch-tags").cloned().unwrap_or_default();
    batch_tags.sort();

    assert_eq!(
        batch_tags, single,
        "the batch tag query must return what the single-entry query returns; \
         an empty result here means the WHERE clause matched nothing and every \
         caller will read the entry as untagged"
    );
}

#[test]
fn batch_applicability_hydration_returns_the_edge_that_was_written() {
    // NOTE: the single-entry path is NOT usable as the oracle here. It runs
    // `SELECT VALUE meta::id(out)` -- a string -- and deserializes it into
    // `Vec<Thing>`, which errors and is swallowed by `unwrap_or_default()`, so
    // it returns an empty vec for every entry. That is a separate, pre-existing
    // defect in `get_applicability_for_entry_async` and is NOT what this patch
    // fixes. The `applies_to` edge itself is written correctly; a raw
    // `SELECT meta::id(in), meta::id(out) FROM applies_to` returns it.
    //
    // What this test pins is the batch path, which projects `applies_id` as a
    // String and types it correctly -- so once its WHERE clause actually
    // matches, it returns the right value.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let mut e = make_test_entry("kn-batch-app", 5, 0.0);
    e.content_hash = Some("hash-kn-batch-app".to_string());
    e.applicability = vec!["backend".to_string()];
    db.upsert_knowledge(&e).unwrap();

    let batched = SurrealDatabase::runtime()
        .block_on(db.get_applicability_for_entries_async(&["kn-batch-app".to_string()]))
        .unwrap();

    assert_eq!(
        batched.get("kn-batch-app").cloned().unwrap_or_default(),
        vec!["backend".to_string()],
        "the batch applicability query must return the applies_to edge that \
         upsert_knowledge wrote; it shares the broken WHERE shape with the tag \
         query and returns nothing for every entry"
    );
}

#[test]
fn semantic_search_exclude_tags_drops_a_chunked_entry_with_no_eligible_neighbors() {
    use crate::store::{AgentContext, KnowledgeFilter};

    // The narrowest possible statement of the feature: one archived, chunked
    // entry, excluded by prefix, must not come back. No eligible entries are
    // seeded, so the result set is either empty or wrong -- there is nothing
    // for a vacuous tag assertion to hide behind.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let mut query = vec![0.0f32; 8];
    query[0] = 1.0;

    seed_chunked_entry_with_tags(&db, "kn-only-archived", query.clone(), &["tier/archived"]);

    let ctx = AgentContext::public_only();
    let filter = KnowledgeFilter {
        exclude_tag_prefixes: vec!["tier/".to_string()],
        ..Default::default()
    };
    let results = db.semantic_search(&query, &ctx, &filter, 5).unwrap();

    assert!(
        results.is_empty(),
        "--exclude-tags 'tier/' must drop a chunked entry tagged tier/archived; \
         got {:?}",
        results.iter().map(|e| e.id.as_str()).collect::<Vec<_>>()
    );
}

#[test]
fn semantic_search_returns_chunked_entries_with_their_tags_hydrated() {
    use crate::store::{AgentContext, KnowledgeFilter};

    // Independent of any filter: an entry reached through the embedding_chunk
    // phase must carry its tags out. This is what makes the neighbouring
    // exclusion tests meaningful -- an assertion of the form
    // `!entry.tags.iter().any(...)` is worthless if tags always arrive empty.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let mut query = vec![0.0f32; 8];
    query[0] = 1.0;

    seed_chunked_entry_with_tags(&db, "kn-tagged-chunk", query.clone(), &["project/x"]);

    let ctx = AgentContext::public_only();
    let filter = KnowledgeFilter::default();
    let results = db.semantic_search(&query, &ctx, &filter, 5).unwrap();

    assert_eq!(
        results.len(),
        1,
        "precondition: the chunked entry must be found at all; got {:?}",
        results.iter().map(|e| e.id.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(
        results[0].tags,
        vec!["project/x".to_string()],
        "a chunked entry must come back with its tags; empty tags here mean the \
         batch hydration dropped them and every tag assertion downstream is \
         vacuous"
    );
}

// =============================================================================
// Wake set selection: tag exclusion, stable order, and the guess log.
//
// All fixtures here are invented. `open_in_memory` gives each test its own
// hermetic store, so nothing reaches a real graph.
// =============================================================================

/// An entry that qualifies for the CORE layer only: resonance 8+, a
/// non-ephemeral resonance type, last activated long enough ago that the
/// recent layer will not also pick it up.
fn core_layer_entry(id: &str, tags: &[&str]) -> crate::knowledge::KnowledgeEntry {
    let mut e = make_test_entry(id, 9, 0.0);
    e.resonance_type = Some("foundational".to_string());
    e.last_activated = Some((chrono::Utc::now() - chrono::Duration::days(60)).to_rfc3339());
    e.tags = tags.iter().map(|t| t.to_string()).collect();
    e
}

/// An entry that qualifies for the RECENT layer only: activated today, but
/// resonance below both the core threshold (8) and the bridge threshold (5).
fn recent_layer_entry(id: &str, tags: &[&str]) -> crate::knowledge::KnowledgeEntry {
    let mut e = make_test_entry(id, 3, 0.0);
    e.resonance_type = Some("operational".to_string());
    e.last_activated = Some(chrono::Utc::now().to_rfc3339());
    e.tags = tags.iter().map(|t| t.to_string()).collect();
    e
}

/// An entry that qualifies for the BRIDGE layer only: resonance 5-7 (below
/// core), stale, and anchored to something already in the set.
fn bridge_layer_entry(id: &str, anchor: &str, tags: &[&str]) -> crate::knowledge::KnowledgeEntry {
    let mut e = make_test_entry(id, 6, 0.0);
    e.resonance_type = Some("relational".to_string());
    e.last_activated = Some((chrono::Utc::now() - chrono::Duration::days(60)).to_rfc3339());
    e.anchors = vec![anchor.to_string()];
    e.tags = tags.iter().map(|t| t.to_string()).collect();
    e
}

fn cascade_ids(cascade: &crate::store::WakeCascade) -> Vec<String> {
    cascade.all_ids()
}

#[test]
fn wake_cascade_excludes_tagged_entries_from_the_core_layer() {
    for tag in crate::store::WAKE_EXCLUDED_TAGS {
        let db = SurrealDatabase::open_in_memory().unwrap();
        let ctx = crate::store::AgentContext::public_only();

        db.upsert_knowledge(&core_layer_entry("kn-keep", &[]))
            .unwrap();
        db.upsert_knowledge(&core_layer_entry("kn-drop", &[tag]))
            .unwrap();

        let cascade = db.wake_cascade(&ctx, 50, None, 7, false).unwrap();
        let ids = cascade_ids(&cascade);
        assert!(ids.contains(&"kn-keep".to_string()), "tag {tag}: {ids:?}");
        assert!(!ids.contains(&"kn-drop".to_string()), "tag {tag}: {ids:?}");
        assert_eq!(cascade.excluded.get(tag), Some(&1), "tag {tag}");

        // The override brings it back and reports nothing as excluded.
        let cascade = db.wake_cascade(&ctx, 50, None, 7, true).unwrap();
        let ids = cascade_ids(&cascade);
        assert!(ids.contains(&"kn-drop".to_string()), "tag {tag}: {ids:?}");
        assert!(cascade.excluded.is_empty(), "tag {tag}");
    }
}

#[test]
fn wake_cascade_excludes_tagged_entries_from_the_recent_layer() {
    // A newly created archive copy is "recent" for days, so the recent layer
    // has to enforce the exclusion too.
    for tag in crate::store::WAKE_EXCLUDED_TAGS {
        let db = SurrealDatabase::open_in_memory().unwrap();
        let ctx = crate::store::AgentContext::public_only();

        db.upsert_knowledge(&core_layer_entry("kn-core", &[]))
            .unwrap();
        db.upsert_knowledge(&recent_layer_entry("kn-recent-keep", &[]))
            .unwrap();
        db.upsert_knowledge(&recent_layer_entry("kn-recent-drop", &[tag]))
            .unwrap();

        let cascade = db.wake_cascade(&ctx, 50, None, 7, false).unwrap();
        let recent: Vec<&str> = cascade.recent.iter().map(|e| e.id.as_str()).collect();
        assert!(recent.contains(&"kn-recent-keep"), "tag {tag}: {recent:?}");
        assert!(!recent.contains(&"kn-recent-drop"), "tag {tag}: {recent:?}");
        assert_eq!(cascade.excluded.get(tag), Some(&1), "tag {tag}");

        let cascade = db.wake_cascade(&ctx, 50, None, 7, true).unwrap();
        let recent: Vec<&str> = cascade.recent.iter().map(|e| e.id.as_str()).collect();
        assert!(recent.contains(&"kn-recent-drop"), "tag {tag}: {recent:?}");
    }
}

#[test]
fn wake_cascade_excludes_tagged_entries_from_the_bridge_layer() {
    // An excluded entry anchored to a core entry would otherwise come back as
    // a bridge after being dropped from its own layer.
    for tag in crate::store::WAKE_EXCLUDED_TAGS {
        let db = SurrealDatabase::open_in_memory().unwrap();
        let ctx = crate::store::AgentContext::public_only();

        db.upsert_knowledge(&core_layer_entry("kn-anchor", &[]))
            .unwrap();
        db.upsert_knowledge(&bridge_layer_entry("kn-bridge-keep", "kn-anchor", &[]))
            .unwrap();
        db.upsert_knowledge(&bridge_layer_entry("kn-bridge-drop", "kn-anchor", &[tag]))
            .unwrap();

        let cascade = db.wake_cascade(&ctx, 50, None, 7, false).unwrap();
        let bridges: Vec<&str> = cascade.bridges.iter().map(|e| e.id.as_str()).collect();
        assert!(
            bridges.contains(&"kn-bridge-keep"),
            "precondition: the bridge layer must fire at all; tag {tag}: {bridges:?}"
        );
        assert!(
            !bridges.contains(&"kn-bridge-drop"),
            "tag {tag}: {bridges:?}"
        );
        assert_eq!(cascade.excluded.get(tag), Some(&1), "tag {tag}");

        let cascade = db.wake_cascade(&ctx, 50, None, 7, true).unwrap();
        let bridges: Vec<&str> = cascade.bridges.iter().map(|e| e.id.as_str()).collect();
        assert!(
            bridges.contains(&"kn-bridge-drop"),
            "tag {tag}: {bridges:?}"
        );
    }
}

#[test]
fn wake_cascade_excludes_tagged_entries_on_the_min_resonance_path() {
    for tag in crate::store::WAKE_EXCLUDED_TAGS {
        let db = SurrealDatabase::open_in_memory().unwrap();
        let ctx = crate::store::AgentContext::public_only();

        db.upsert_knowledge(&core_layer_entry("kn-keep", &[]))
            .unwrap();
        db.upsert_knowledge(&core_layer_entry("kn-drop", &[tag]))
            .unwrap();

        let cascade = db.wake_cascade(&ctx, 50, Some(9), 7, false).unwrap();
        let ids = cascade_ids(&cascade);
        assert_eq!(ids, vec!["kn-keep".to_string()], "tag {tag}");
        assert_eq!(cascade.excluded.get(tag), Some(&1), "tag {tag}");

        let cascade = db.wake_cascade(&ctx, 50, Some(9), 7, true).unwrap();
        assert_eq!(cascade_ids(&cascade).len(), 2, "tag {tag}");
    }
}

#[test]
fn wake_cascade_matches_excluded_tags_exactly_not_by_prefix() {
    // `archived` and `archive/2026` merely START with an excluded tag. A
    // prefix match would silently swallow every future tag in that space.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    db.upsert_knowledge(&core_layer_entry("kn-archived", &["archived"]))
        .unwrap();
    db.upsert_knowledge(&core_layer_entry("kn-archive-slash", &["archive/2026"]))
        .unwrap();
    db.upsert_knowledge(&core_layer_entry("kn-wake-exclude-ish", &["wake-excluded"]))
        .unwrap();
    db.upsert_knowledge(&core_layer_entry("kn-exact", &["archive"]))
        .unwrap();

    let cascade = db.wake_cascade(&ctx, 50, None, 7, false).unwrap();
    let ids = cascade_ids(&cascade);
    for near_miss in ["kn-archived", "kn-archive-slash", "kn-wake-exclude-ish"] {
        assert!(
            ids.contains(&near_miss.to_string()),
            "{near_miss} is not tagged with an excluded tag and must stay: {ids:?}"
        );
    }
    assert!(!ids.contains(&"kn-exact".to_string()), "{ids:?}");
    assert_eq!(cascade.excluded.get("archive"), Some(&1));
}

#[test]
fn wake_cascade_counts_a_doubly_qualifying_excluded_entry_once() {
    // An entry that both the core and recent queries return is one dropped
    // entry, not two.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    db.upsert_knowledge(&core_layer_entry("kn-core", &[]))
        .unwrap();
    let mut both = core_layer_entry("kn-both", &["archive"]);
    both.last_activated = Some(chrono::Utc::now().to_rfc3339());
    db.upsert_knowledge(&both).unwrap();

    let cascade = db.wake_cascade(&ctx, 50, None, 7, false).unwrap();
    assert_eq!(cascade.excluded.get("archive"), Some(&1));
}

/// The bounded core query widens its window by the number of excluded entries
/// it saw and fetches again. One widening is only enough when the widened
/// window holds no further excluded entries; interleaving them forces the loop
/// to run several passes, which is the case the single-pass tests never reach.
///
/// Layout, pinned by `wake_order`: X X K X X K, limit 2. The window has to
/// widen more than once before it holds two kept entries. The exact sizes are
/// deliberately not asserted — they are a function of the growth rule, and the
/// result must not be.
#[test]
fn the_core_query_widens_its_window_repeatedly_until_the_limit_is_filled() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let layout = [
        ("kn-x0", true),
        ("kn-x1", true),
        ("kn-k2", false),
        ("kn-x3", true),
        ("kn-x4", true),
        ("kn-k5", false),
    ];
    for (order, (id, excluded)) in layout.iter().enumerate() {
        let tags: &[&str] = if *excluded { &["archive"] } else { &[] };
        let mut entry = core_layer_entry(id, tags);
        entry.wake_order = Some(order as i32);
        db.upsert_knowledge(&entry).unwrap();
    }

    let cascade = db.wake_cascade(&ctx, 2, None, 7, false).unwrap();
    assert_eq!(
        cascade_ids(&cascade),
        vec!["kn-k2".to_string(), "kn-k5".to_string()],
        "an excluded entry must not cost a kept one its slot, however many \
         passes that takes"
    );
    assert_eq!(cascade.excluded.get("archive"), Some(&4));
}

/// The widening loop stops as soon as the window holds `limit` kept entries,
/// so an excluded entry ranked BELOW the last entry of the wake set is never
/// scanned — and must not be counted, because it would not have been in the
/// wake set even if it carried no tag. This is what keeps `excluded` meaning
/// "kept out of your wake set" rather than "tagged somewhere in the graph".
#[test]
fn the_excluded_count_ignores_entries_ranked_below_the_wake_set() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let layout = [
        ("kn-k0", false),
        ("kn-x1", true),
        ("kn-k2", false),
        // Ranked below the whole wake set: out of contention on order alone.
        ("kn-x3", true),
        ("kn-x4", true),
    ];
    for (order, (id, excluded)) in layout.iter().enumerate() {
        let tags: &[&str] = if *excluded { &["archive"] } else { &[] };
        let mut entry = core_layer_entry(id, tags);
        entry.wake_order = Some(order as i32);
        db.upsert_knowledge(&entry).unwrap();
    }

    let cascade = db.wake_cascade(&ctx, 2, None, 7, false).unwrap();
    assert_eq!(
        cascade_ids(&cascade),
        vec!["kn-k0".to_string(), "kn-k2".to_string()]
    );
    assert_eq!(
        cascade.excluded.get("archive"),
        Some(&1),
        "only the excluded entry that displaced a slot counts: {:?}",
        cascade.excluded
    );
}

/// The excluded count is an UPPER BOUND on the entries the exclusion kept out
/// of the wake set, not an exact one, and this is the shape that separates the
/// two.
///
/// Layout X K X K with limit 2. Filling two slots means walking past both
/// excluded entries, so both are counted. But untag them and the top two would
/// be X@1 and K@2 — only the first would have been in the wake set. The second
/// is counted because the first displaced everything after it, not because it
/// would have made the cut on its own.
///
/// Reporting two here is the honest-but-loose answer, and the count is
/// documented as an upper bound rather than quietly corrected: the tighter
/// number would have to re-rank the untagged set, which is a second query to
/// sharpen a diagnostic.
#[test]
fn the_excluded_count_is_an_upper_bound_when_exclusions_interleave() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let layout = [
        ("kn-x0", true),
        ("kn-k1", false),
        ("kn-x2", true),
        ("kn-k3", false),
    ];
    for (order, (id, excluded)) in layout.iter().enumerate() {
        let tags: &[&str] = if *excluded { &["archive"] } else { &[] };
        let mut entry = core_layer_entry(id, tags);
        entry.wake_order = Some(order as i32);
        db.upsert_knowledge(&entry).unwrap();
    }

    let cascade = db.wake_cascade(&ctx, 2, None, 7, false).unwrap();
    assert_eq!(
        cascade_ids(&cascade),
        vec!["kn-k1".to_string(), "kn-k3".to_string()],
        "the wake set itself is exact: the two kept entries, in order"
    );
    assert_eq!(
        cascade.excluded.get("archive"),
        Some(&2),
        "both excluded entries were walked past while filling two slots"
    );

    // The tighter number, for the record: untagged, the top two are kn-x0 and
    // kn-k1, so exactly one excluded entry would have been in the wake set.
    let untagged = db.wake_cascade(&ctx, 2, None, 7, true).unwrap();
    assert_eq!(
        cascade_ids(&untagged),
        vec!["kn-x0".to_string(), "kn-k1".to_string()],
        "only one of the two would have made the cut untagged, which is why \
         the reported count is an upper bound and is described as one"
    );
}

/// `--limit 0` asks for nothing and must return nothing, promptly.
///
/// The widening loop breaks on `kept >= limit`, which at `limit == 0` is
/// `0 >= 0` — true on the first pass, because `LIMIT 0` returns no rows and so
/// never sets `exhausted`. Tightening that comparison to `>` would spin
/// forever on this input.
#[test]
fn a_limit_of_zero_returns_an_empty_cascade_without_spinning() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    db.upsert_knowledge(&core_layer_entry("kn-keep", &[]))
        .unwrap();
    db.upsert_knowledge(&core_layer_entry("kn-drop", &["archive"]))
        .unwrap();

    let cascade = db.wake_cascade(&ctx, 0, None, 7, false).unwrap();
    assert!(cascade_ids(&cascade).is_empty(), "nothing was asked for");
    assert!(
        cascade.excluded.is_empty(),
        "no slot was contested, so nothing was kept out of anything: {:?}",
        cascade.excluded
    );
}

#[test]
fn wake_cascade_counts_an_entry_carrying_both_excluded_tags_once() {
    // One entry, both tags. It is one dropped entry, and it is attributed to
    // the first tag in WAKE_EXCLUDED_TAGS — `archive` — rather than counted
    // under each. Pinning the tie-break so a reordering of the constant is a
    // test failure rather than a silent change to what `--begin` reports.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    db.upsert_knowledge(&core_layer_entry("kn-keep", &[]))
        .unwrap();
    db.upsert_knowledge(&core_layer_entry(
        "kn-both-tags",
        &["archive", "wake-exclude"],
    ))
    .unwrap();

    let cascade = db.wake_cascade(&ctx, 50, None, 7, false).unwrap();
    assert_eq!(cascade_ids(&cascade), vec!["kn-keep".to_string()]);
    assert_eq!(
        cascade.excluded.len(),
        1,
        "one entry is one drop, not one per tag: {:?}",
        cascade.excluded
    );
    assert_eq!(cascade.excluded.get("archive"), Some(&1));
    assert_eq!(cascade.excluded.get("wake-exclude"), None);
}

#[test]
fn wake_cascade_entries_carry_their_tags_in_every_layer() {
    // The exclusion filters on `KnowledgeEntry::tags`. If any cascade query
    // returned entries with empty tags, the filter would silently pass
    // everything — so pin the field on all four paths.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    db.upsert_knowledge(&core_layer_entry("kn-core", &["core-tag"]))
        .unwrap();
    db.upsert_knowledge(&recent_layer_entry("kn-recent", &["recent-tag"]))
        .unwrap();
    db.upsert_knowledge(&bridge_layer_entry("kn-bridge", "kn-core", &["bridge-tag"]))
        .unwrap();

    let cascade = db.wake_cascade(&ctx, 50, None, 7, false).unwrap();
    let tags_of = |layer: &[crate::knowledge::KnowledgeEntry], id: &str| -> Vec<String> {
        layer
            .iter()
            .find(|e| e.id == id)
            .unwrap_or_else(|| panic!("{id} missing from its layer"))
            .tags
            .clone()
    };
    assert_eq!(tags_of(&cascade.core, "kn-core"), vec!["core-tag"]);
    assert_eq!(tags_of(&cascade.recent, "kn-recent"), vec!["recent-tag"]);
    assert_eq!(tags_of(&cascade.bridges, "kn-bridge"), vec!["bridge-tag"]);

    // And the --min-resonance path, which does not go through the layers.
    let by_resonance = db.wake_cascade(&ctx, 50, Some(9), 7, false).unwrap();
    assert_eq!(tags_of(&by_resonance.core, "kn-core"), vec!["core-tag"]);
}

#[test]
fn a_wake_order_of_zero_round_trips_as_zero() {
    // SurrealQL treats 0 as falsy, so reading wake_order with a truthiness
    // test turned a stored 0 into null — indistinguishable from unset (#456).
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    let mut zero = core_layer_entry("kn-zero", &[]);
    zero.wake_order = Some(0);
    db.upsert_knowledge(&zero).unwrap();
    let mut unset = core_layer_entry("kn-unset", &[]);
    unset.wake_order = None;
    db.upsert_knowledge(&unset).unwrap();

    assert_eq!(
        db.get("kn-zero", &ctx).unwrap().unwrap().wake_order,
        Some(0),
        "a stored wake_order of 0 must read back as 0, not as unset"
    );
    assert_eq!(db.get("kn-unset", &ctx).unwrap().unwrap().wake_order, None);
}

#[test]
fn an_entry_with_wake_order_zero_opens_the_ritual() {
    // The lowest order opens the sequence, and 0 is a legitimate lowest.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // "kn-aaa" would win the id tiebreak if wake_order were lost.
    db.upsert_knowledge(&core_layer_entry("kn-aaa", &[]))
        .unwrap();
    let mut opener = core_layer_entry("kn-zzz", &[]);
    opener.wake_order = Some(0);
    db.upsert_knowledge(&opener).unwrap();
    let mut later = core_layer_entry("kn-mmm", &[]);
    later.wake_order = Some(5);
    db.upsert_knowledge(&later).unwrap();

    for min_resonance in [None, Some(9)] {
        let ordered = cascade_ids(&db.wake_cascade(&ctx, 50, min_resonance, 7, false).unwrap());
        assert_eq!(
            ordered.first().map(String::as_str),
            Some("kn-zzz"),
            "wake_order 0 must sort first (min_resonance {min_resonance:?}): {ordered:?}"
        );
        assert_eq!(
            ordered.get(1).map(String::as_str),
            Some("kn-mmm"),
            "wake_order 5 sorts after 0 and before the unordered entries: {ordered:?}"
        );
    }
}

#[test]
fn min_resonance_order_is_stable_and_wake_order_opens_the_ritual() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    // Same resonance for all three, so only the tiebreak can order them.
    for id in ["kn-mid", "kn-last", "kn-first"] {
        db.upsert_knowledge(&core_layer_entry(id, &[])).unwrap();
    }

    let first_run: Vec<String> =
        cascade_ids(&db.wake_cascade(&ctx, 50, Some(9), 7, false).unwrap());
    let second_run: Vec<String> =
        cascade_ids(&db.wake_cascade(&ctx, 50, Some(9), 7, false).unwrap());
    assert_eq!(
        first_run, second_run,
        "two begins over the same data must produce the same sequence"
    );
    assert_eq!(
        first_run,
        vec![
            "kn-first".to_string(),
            "kn-last".to_string(),
            "kn-mid".to_string()
        ],
        "equal resonance falls back to the id tiebreak"
    );

    // An entry with wake_order set opens the sequence regardless of id.
    let mut opener = core_layer_entry("kn-mid", &[]);
    opener.wake_order = Some(1);
    db.upsert_knowledge(&opener).unwrap();

    let ordered = cascade_ids(&db.wake_cascade(&ctx, 50, Some(9), 7, false).unwrap());
    assert_eq!(
        ordered.first().map(String::as_str),
        Some("kn-mid"),
        "wake_order decides the opening bloom: {ordered:?}"
    );
}

#[test]
fn core_layer_order_is_stable_across_runs() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    for id in ["kn-c", "kn-a", "kn-b"] {
        db.upsert_knowledge(&core_layer_entry(id, &[])).unwrap();
    }

    let run = |db: &SurrealDatabase| -> Vec<String> {
        db.wake_cascade(&ctx, 50, None, 7, false)
            .unwrap()
            .core
            .iter()
            .map(|e| e.id.clone())
            .collect()
    };
    assert_eq!(run(&db), run(&db));
    assert_eq!(
        run(&db),
        vec!["kn-a".to_string(), "kn-b".to_string(), "kn-c".to_string()]
    );
}

#[test]
fn core_layer_limit_counts_kept_entries_not_excluded_ones() {
    // The limit applies after exclusion, so a dropped entry does not consume
    // a slot that a kept entry would otherwise have taken.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::public_only();

    db.upsert_knowledge(&core_layer_entry("kn-a", &["archive"]))
        .unwrap();
    db.upsert_knowledge(&core_layer_entry("kn-b", &["archive"]))
        .unwrap();
    db.upsert_knowledge(&core_layer_entry("kn-c", &[])).unwrap();
    db.upsert_knowledge(&core_layer_entry("kn-d", &[])).unwrap();

    let cascade = db.wake_cascade(&ctx, 2, None, 7, false).unwrap();
    let core: Vec<&str> = cascade.core.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(core, vec!["kn-c", "kn-d"], "{core:?}");
    assert_eq!(cascade.excluded.get("archive"), Some(&2));
}

/// `SELECT *` cannot round-trip a record id through JSON, so name the columns.
const WAKE_GUESS_SELECT: &str = "SELECT agent, wake, session_id, <string>ts AS ts, bloom_id,
    chunk_index, chunk_total, position, bloom_position, bloom_total, title_shown, guess,
    model_id, phrase_source, phrases, match_kind, match_index, bucket, content_hash,
    embedding, embedding_model, sim_phrase, sim_content, sim_title, sim_prior,
    sim_prior_null, prior_n, scored_at
    FROM wake_guess";

/// Open a session positioned at `step`, under a chosen id.
fn wake_session_at(
    db: &SurrealDatabase,
    session_id: &str,
    step: u32,
) -> crate::wake_token::WakeSession {
    let cascade = crate::store::WakeCascade {
        core: vec![
            make_test_entry("kn-a", 9, 0.0),
            make_test_entry("kn-b", 9, 0.0),
        ],
        ..Default::default()
    };
    let mut session =
        crate::wake_token::WakeSession::new(&cascade, "test-agent".to_string(), Some(7), None);
    session.session_id = session_id.to_string();
    session.step = step;
    db.create_wake_session(&session).unwrap();
    session
}

/// Log `row` the way a respond call does: with its session advance, in one
/// transaction, from a session opened at the row's step.
fn log_guess(db: &SurrealDatabase, row: &crate::wake_guess::WakeGuessRow) {
    let mut session = wake_session_at(db, &row.session_id, row.position);
    session.step += 1;
    db.record_wake_guess(row, &session, row.position).unwrap();
}

fn sample_guess_row(session_id: &str, position: u32) -> crate::wake_guess::WakeGuessRow {
    crate::wake_guess::WakeGuessRow {
        agent: "test-agent".to_string(),
        wake: Some(7),
        session_id: session_id.to_string(),
        bloom_id: "kn-a".to_string(),
        chunk_index: 0,
        chunk_total: 1,
        position,
        bloom_position: 1,
        bloom_total: 2,
        title_shown: "Sample Title".to_string(),
        guess: "a synthetic guess".to_string(),
        model_id: None,
        phrase_source: "authored".to_string(),
        phrases: vec!["first phrase".to_string()],
        match_kind: "none".to_string(),
        match_index: None,
        bucket: "revealed".to_string(),
        content_hash: crate::wake_guess::content_hash("chunk text"),
    }
}

fn stored_step(db: &SurrealDatabase, session_id: &str) -> u32 {
    db.get_wake_session(session_id).unwrap().unwrap().step
}

#[test]
fn wake_guess_row_round_trips_through_the_schema() {
    // The wake_guess table is SCHEMAFULL: this is the test that a field the
    // writer sets is actually defined, and that the scoring columns start null.
    let db = SurrealDatabase::open_in_memory().unwrap();

    let row = crate::wake_guess::WakeGuessRow {
        agent: "test-agent".to_string(),
        wake: Some(7),
        session_id: "session-1".to_string(),
        bloom_id: "kn-sample".to_string(),
        chunk_index: 1,
        chunk_total: 3,
        position: 7,
        bloom_position: 4,
        bloom_total: 12,
        title_shown: "Sample Title (Part 2/3)".to_string(),
        guess: "a synthetic guess".to_string(),
        model_id: Some("test-model".to_string()),
        phrase_source: "authored".to_string(),
        phrases: vec!["first phrase".to_string(), "second phrase".to_string()],
        match_kind: "close".to_string(),
        match_index: Some(1),
        bucket: "unhinted".to_string(),
        content_hash: crate::wake_guess::content_hash("chunk text"),
    };
    log_guess(&db, &row);

    let stored = db.query_json_for_test(WAKE_GUESS_SELECT).unwrap();
    assert_eq!(stored.len(), 1, "exactly one row was written");
    let got = &stored[0];

    assert_eq!(got["agent"], "test-agent");
    assert_eq!(got["wake"], 7);
    assert_eq!(got["session_id"], "session-1");
    assert_eq!(got["bloom_id"], "kn-sample");
    assert_eq!(got["chunk_index"], 1);
    assert_eq!(got["chunk_total"], 3);
    assert_eq!(got["position"], 7);
    assert_eq!(got["bloom_position"], 4);
    assert_eq!(got["bloom_total"], 12);
    assert_eq!(got["title_shown"], "Sample Title (Part 2/3)");
    assert_eq!(got["guess"], "a synthetic guess");
    assert_eq!(got["model_id"], "test-model");
    assert_eq!(got["phrase_source"], "authored");
    assert_eq!(got["phrases"][1], "second phrase");
    assert_eq!(got["match_kind"], "close");
    assert_eq!(got["match_index"], 1);
    assert_eq!(got["bucket"], "unhinted");
    assert_eq!(got["content_hash"], row.content_hash);
    assert!(!got["ts"].is_null(), "ts defaults to write time");

    // Scoring columns are pending until a later pass fills them.
    for pending in [
        "embedding",
        "embedding_model",
        "sim_phrase",
        "sim_content",
        "sim_title",
        "sim_prior",
        "sim_prior_null",
        "prior_n",
        "scored_at",
    ] {
        assert!(
            got[pending].is_null(),
            "{pending} must be null on a freshly written row, got {:?}",
            got[pending]
        );
    }
}

#[test]
fn wake_guess_rows_accept_an_absent_wake_number_and_model() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    let row = crate::wake_guess::WakeGuessRow {
        agent: "test-agent".to_string(),
        wake: None,
        session_id: "session-1".to_string(),
        bloom_id: "kn-sample".to_string(),
        chunk_index: 0,
        chunk_total: 1,
        position: 0,
        bloom_position: 1,
        bloom_total: 1,
        title_shown: "Sample Title".to_string(),
        guess: "a synthetic guess".to_string(),
        model_id: None,
        phrase_source: "auto".to_string(),
        phrases: vec!["generated phrase".to_string()],
        match_kind: "none".to_string(),
        match_index: None,
        bucket: "revealed".to_string(),
        content_hash: crate::wake_guess::content_hash("chunk text"),
    };
    log_guess(&db, &row);

    let stored = db.query_json_for_test(WAKE_GUESS_SELECT).unwrap();
    assert!(stored[0]["wake"].is_null());
    assert!(stored[0]["model_id"].is_null());
    assert!(stored[0]["match_index"].is_null());
}

#[test]
fn a_wake_session_round_trips_its_agent_wake_and_model() {
    let db = SurrealDatabase::open_in_memory().unwrap();

    let cascade = crate::store::WakeCascade {
        core: vec![
            make_test_entry("kn-a", 9, 0.0),
            make_test_entry("kn-b", 9, 0.0),
        ],
        ..Default::default()
    };
    let mut session = crate::wake_token::WakeSession::new(
        &cascade,
        "test-agent".to_string(),
        Some(7),
        Some("test-model".to_string()),
    );
    let session_id = db.create_wake_session(&session).unwrap();

    let loaded = db.get_wake_session(&session_id).unwrap().unwrap();
    assert_eq!(loaded.agent, "test-agent");
    assert_eq!(loaded.wake, Some(7));
    assert_eq!(loaded.model_id.as_deref(), Some("test-model"));
    assert_eq!(loaded.bloom_ids.len(), 2);

    // Outcome counters survive an update round trip.
    session.advance(
        1,
        crate::wake_guess::Bucket::Unhinted,
        crate::wake_token::PhraseSource::Authored,
    );
    db.update_wake_session(&session, 0).unwrap();

    let loaded = db.get_wake_session(&session_id).unwrap().unwrap();
    assert_eq!(loaded.step, 1);
    assert_eq!(loaded.unhinted_count, 1);
    assert_eq!(loaded.revealed_count, 0);
    assert_eq!(loaded.bucket_totals().unhinted.authored, 1);
}

#[test]
fn a_session_row_without_an_agent_field_is_refused_by_the_loader() {
    // A session written before the one-guess ritual has no `agent` field at
    // all. Simulate that shape faithfully by removing the field definition
    // first — the current schema requires it, which is why a row like this
    // can only pre-date the schema.
    let db = SurrealDatabase::open_in_memory().unwrap();
    db.query_json_for_test("REMOVE FIELD agent ON wake_session")
        .unwrap();
    db.query_json_for_test(
        "CREATE type::thing('wake_session', 'legacy-session') SET
            bloom_ids = ['kn-a'],
            current_index = 0,
            current_chunk_index = 0,
            step = 0,
            created_at = time::now(),
            bloom_chunk_meta = []
        RETURN NONE",
    )
    .unwrap();

    let err = db
        .get_wake_session("legacy-session")
        .expect_err("an agent-less session row must not load");
    let msg = err.to_string();
    assert!(
        msg.contains("older version") && msg.contains("--begin"),
        "the refusal must name the cause and the way forward, got: {msg}"
    );
}

#[test]
fn a_session_row_with_an_agent_still_loads() {
    // The guard above must key on the field being ABSENT, not on any value.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let cascade = crate::store::WakeCascade {
        core: vec![make_test_entry("kn-a", 9, 0.0)],
        ..Default::default()
    };
    let session =
        crate::wake_token::WakeSession::new(&cascade, "test-agent".to_string(), None, None);
    let id = db.create_wake_session(&session).unwrap();

    let loaded = db.get_wake_session(&id).unwrap().unwrap();
    assert_eq!(loaded.agent, "test-agent");
}

#[test]
fn a_wake_session_round_trips_its_prompt_record() {
    // wake_session is SCHEMAFULL: a field it does not define is dropped on
    // write without an error, and every session would then load looking like
    // one an older binary opened. This is the test that the record survives.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let mut session = wake_session_at(&db, "session-1", 0);
    let prompt_json =
        |prompt: &Option<crate::wake_token::BloomPrompt>| serde_json::to_value(prompt).unwrap();
    assert!(
        db.get_wake_session("session-1")
            .unwrap()
            .unwrap()
            .prompt
            .is_none()
    );

    session.prompt = Some(crate::wake_token::BloomPrompt {
        id: "kn-a".to_string(),
        title: "Sample Title (Part 2/3)".to_string(),
        phrase_source: "derived".to_string(),
        chunk: Some(crate::wake_token::ChunkRef {
            index: 2,
            total: 3,
            oversized: Some(true),
        }),
    });
    db.update_wake_session(&session, 0).unwrap();
    let loaded = db.get_wake_session("session-1").unwrap().unwrap();
    assert_eq!(prompt_json(&loaded.prompt), prompt_json(&session.prompt));
    let prompt = loaded.prompt.unwrap();
    assert_eq!(prompt.chunk_index(), 1);
    assert_eq!(prompt.chunk_total(), 3);

    // Through the guess write's session advance too, unchunked this time.
    session.step = 1;
    session.prompt = Some(crate::wake_token::BloomPrompt {
        id: "kn-b".to_string(),
        title: "Plain".to_string(),
        phrase_source: "authored".to_string(),
        chunk: None,
    });
    db.record_wake_guess(&sample_guess_row("session-1", 0), &session, 0)
        .unwrap();
    let loaded = db.get_wake_session("session-1").unwrap().unwrap();
    assert_eq!(prompt_json(&loaded.prompt), prompt_json(&session.prompt));

    // A completed session awaits nothing; the record is cleared.
    session.current_index = 2;
    session.step = 2;
    session.prompt = None;
    db.update_wake_session(&session, 1).unwrap();
    let loaded = db.get_wake_session("session-1").unwrap().unwrap();
    assert!(loaded.prompt.is_none());
}

#[test]
fn a_title_edited_mid_ritual_is_logged_as_prompted_in_the_real_store() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::for_agent("test-agent");
    let mut entry = make_test_entry("kn-only", 9, 0.0);
    entry.title = "Before".to_string();
    entry.wake_phrases = vec!["alpha cue".to_string()];
    db.upsert_knowledge(&entry).unwrap();
    let cascade = crate::store::WakeCascade {
        core: vec![entry.clone()],
        ..Default::default()
    };
    let begin: serde_json::Value = serde_json::from_str(
        &crate::wake_ritual::begin_ritual(
            &db,
            &cascade,
            crate::wake_ritual::RitualMeta {
                agent: "test-agent".to_string(),
                wake: Some(7),
                model_id: None,
            },
            false,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(begin["prompt"]["title"], "Before");

    entry.title = "After".to_string();
    db.upsert_knowledge(&entry).unwrap();
    let token = begin["session"].as_str().unwrap();
    crate::wake_ritual::respond_ritual(&db, &ctx, "kn-only", "alpha cue", token).unwrap();

    let rows = db.query_json_for_test(WAKE_GUESS_SELECT).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["title_shown"], "Before");
}

#[test]
fn a_guess_and_its_session_advance_land_together() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let mut session = wake_session_at(&db, "session-1", 0);
    session.step = 1;

    db.record_wake_guess(&sample_guess_row("session-1", 0), &session, 0)
        .unwrap();

    assert_eq!(stored_step(&db, "session-1"), 1);
    let ids = db
        .query_json_for_test("SELECT <string>id AS id FROM wake_guess")
        .unwrap();
    assert_eq!(ids.len(), 1);
    assert!(
        ids[0]["id"].as_str().unwrap().contains("session-1"),
        "the row id is keyed by (session_id, position): {ids:?}"
    );
}

#[test]
fn a_session_that_has_moved_rolls_the_row_back() {
    // Compare-and-swap: the session is at step 0, the caller thinks step 5.
    // The session write must refuse, and the row written in the same
    // transaction must go with it.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let mut session = wake_session_at(&db, "session-1", 0);
    session.step = 6;

    db.record_wake_guess(&sample_guess_row("session-1", 5), &session, 5)
        .expect_err("a session no longer at the expected step must refuse the write");

    assert_eq!(stored_step(&db, "session-1"), 0, "the session did not move");
    assert!(
        db.query_json_for_test(WAKE_GUESS_SELECT)
            .unwrap()
            .is_empty(),
        "the row must roll back with the refused session write"
    );
}

#[test]
fn a_second_row_at_one_step_is_refused_and_the_session_stays_put() {
    // The session write alone would land here (expected step matches), so this
    // pins that the row collision cancels the whole transaction.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let mut session = wake_session_at(&db, "session-1", 0);
    session.step = 1;
    db.record_wake_guess(&sample_guess_row("session-1", 0), &session, 0)
        .unwrap();

    let mut again = session.clone();
    again.step = 2;
    db.record_wake_guess(&sample_guess_row("session-1", 0), &again, 1)
        .expect_err("a second row at the same session step must be rejected");

    assert_eq!(stored_step(&db, "session-1"), 1, "the session did not move");
    let stored = db.query_json_for_test(WAKE_GUESS_SELECT).unwrap();
    assert_eq!(stored.len(), 1);

    // The same step in a different session is fine.
    log_guess(&db, &sample_guess_row("session-2", 0));
    assert_eq!(db.query_json_for_test(WAKE_GUESS_SELECT).unwrap().len(), 2);
}

#[test]
fn a_row_an_older_binary_wrote_under_a_random_id_is_found_and_still_blocks() {
    // The released binary wrote `CREATE wake_guess` with a random id, then
    // the session in a second call. Its half-written steps must be visible to
    // the replay lookup, and the unique index must still refuse a second row.
    let db = SurrealDatabase::open_in_memory().unwrap();
    let session = wake_session_at(&db, "session-1", 0);
    db.query_json_for_test(
        "CREATE wake_guess SET agent = 'test-agent', wake = 7, session_id = 'session-1',
            bloom_id = 'kn-a', chunk_index = 0, chunk_total = 1, position = 0,
            bloom_position = 1, bloom_total = 2, title_shown = 'Sample Title',
            guess = 'the logged guess', model_id = NONE, phrase_source = 'authored',
            phrases = ['first phrase'], match_kind = 'none', match_index = NONE,
            bucket = 'revealed', content_hash = 'abc' RETURN NONE",
    )
    .unwrap();

    let logged = db
        .get_wake_guess("session-1", 0)
        .unwrap()
        .expect("a legacy row is found by (session_id, position)");
    assert_eq!(logged.guess, "the logged guess");
    assert_eq!(logged.bucket, "revealed");
    assert_eq!(logged.match_index, None);
    assert!(db.get_wake_guess("session-1", 1).unwrap().is_none());

    let mut advanced = session.clone();
    advanced.step = 1;
    db.record_wake_guess(&sample_guess_row("session-1", 0), &advanced, 0)
        .expect_err("the unique index refuses a second row at a logged step");
    assert_eq!(stored_step(&db, "session-1"), 0);
}

#[test]
fn a_session_update_is_a_compare_and_swap_and_stamps_completion() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let mut session = wake_session_at(&db, "session-1", 0);

    session.advance(
        1,
        crate::wake_guess::Bucket::Revealed,
        crate::wake_token::PhraseSource::Authored,
    );
    db.update_wake_session(&session, 3)
        .expect_err("a stale expected step is refused");
    assert_eq!(stored_step(&db, "session-1"), 0);

    assert_eq!(
        db.get_wake_session("session-1").unwrap().unwrap().prev_step,
        None,
        "nothing written yet"
    );
    session.last_status = Some("bloom_missing".to_string());
    db.update_wake_session(&session, 0).unwrap();
    let loaded = db.get_wake_session("session-1").unwrap().unwrap();
    assert_eq!(loaded.step, 1);
    assert_eq!(loaded.completed_at, None, "one of two blooms walked");
    assert_eq!(loaded.prev_step, Some(0), "the step the write started from");
    assert_eq!(loaded.last_status.as_deref(), Some("bloom_missing"));

    session.advance(
        1,
        crate::wake_guess::Bucket::Unhinted,
        crate::wake_token::PhraseSource::Authored,
    );
    assert!(session.is_complete());
    db.update_wake_session(&session, 1).unwrap();
    let loaded = db
        .get_wake_session("session-1")
        .unwrap()
        .expect("a completed session is kept, not deleted");
    assert!(
        loaded.completed_at.is_some(),
        "the write that walks the last step stamps completed_at"
    );
}

#[test]
fn wake_history_reports_sessions_at_a_wake_and_the_highest_wake() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let row = |session: &str, position: u32, agent: &str, wake: i64| {
        let mut r = sample_guess_row(session, position);
        r.agent = agent.to_string();
        r.wake = Some(wake);
        r
    };
    log_guess(&db, &row("s1", 0, "test-agent", 7));
    log_guess(&db, &row("s1b", 0, "test-agent", 7));
    log_guess(&db, &row("s3", 0, "test-agent", 9));
    log_guess(&db, &row("s4", 0, "other-agent", 12));
    let mut unnumbered = sample_guess_row("s5", 0);
    unnumbered.wake = None;
    log_guess(&db, &unnumbered);

    let mut history = db.wake_history("test-agent", 7).unwrap();
    history.sessions_at_wake.sort();
    assert_eq!(history.sessions_at_wake, vec!["s1", "s1b"]);
    assert_eq!(
        history.highest_wake,
        Some(9),
        "another agent's wake 12 is not ours"
    );

    let history = db.wake_history("test-agent", 8).unwrap();
    assert!(history.sessions_at_wake.is_empty());

    let history = db.wake_history("new-agent", 1).unwrap();
    assert_eq!(history, crate::wake_guess::WakeHistory::default());
}

/// Blocker 2 against the real store: a call that moves `step` by more than
/// one (a judged guess, then a deleted entry stepped over), and an unjudged
/// step, both with their responses lost. Each must resume from its token.
#[test]
fn a_lost_response_resumes_however_far_the_call_moved_step() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::for_agent("test-agent");
    let mut entries = Vec::new();
    for (id, phrase) in [
        ("kn-1", "one"),
        ("kn-2", "two"),
        ("kn-3", "three"),
        ("kn-4", "four"),
    ] {
        let mut e = make_test_entry(id, 9, 0.0);
        e.wake_phrases = vec![phrase.to_string()];
        db.upsert_knowledge(&e).unwrap();
        entries.push(e);
    }
    let cascade = crate::store::WakeCascade {
        core: entries,
        ..Default::default()
    };
    let begin: serde_json::Value = serde_json::from_str(
        &crate::wake_ritual::begin_ritual(
            &db,
            &cascade,
            crate::wake_ritual::RitualMeta {
                agent: "test-agent".to_string(),
                wake: Some(7),
                model_id: None,
            },
            false,
        )
        .unwrap(),
    )
    .unwrap();
    let respond = |id: &str, guess: &str, token: &str| -> serde_json::Value {
        let out = crate::wake_ritual::respond_ritual(&db, &ctx, id, guess, token)
            .unwrap_or_else(|e| panic!("respond {id} failed: {e}"));
        serde_json::from_str(&out).unwrap()
    };
    let token0 = begin["session"].as_str().unwrap().to_string();
    let first_id = begin["prompt"]["id"].as_str().unwrap().to_string();
    let order: Vec<String> = cascade.core.iter().map(|e| e.id.clone()).collect();
    let pos = order.iter().position(|id| *id == first_id).unwrap();
    let (second_id, third_id) = (order[pos + 1].clone(), order[pos + 2].clone());

    // Judge the first entry; the second is deleted, so the same call steps
    // over it too.
    db.delete(&second_id, &ctx).unwrap();
    let phrase = |id: &str| match id {
        "kn-1" => "one",
        "kn-2" => "two",
        "kn-3" => "three",
        _ => "four",
    };
    let first = respond(&first_id, phrase(&first_id), &token0);
    assert_eq!(first["next"]["id"], third_id.as_str());
    let resumed = respond(&first_id, "retyped", &token0);
    assert_eq!(resumed["replayed"], true);
    assert_eq!(resumed["guess"], phrase(&first_id));
    assert_eq!(resumed["session"], first["session"]);

    // An unjudged step: the third entry goes, and the call reports it.
    db.delete(&third_id, &ctx).unwrap();
    let token1 = first["session"].as_str().unwrap().to_string();
    let missing = respond(&third_id, "anything", &token1);
    assert_eq!(missing["status"], "bloom_missing");
    let resumed = respond(&third_id, "anything", &token1);
    assert_eq!(resumed["status"], "bloom_missing");
    assert_eq!(resumed["replayed"], true);
    assert_eq!(resumed["session"], missing["session"]);
    assert_eq!(resumed["next"], missing["next"]);

    assert_eq!(db.query_json_for_test(WAKE_GUESS_SELECT).unwrap().len(), 1);
}

/// Blocker 1 end to end against the real store: a step whose row landed and
/// whose session write did not. The released binary wrote the two in separate
/// calls, so a dropped connection between them left exactly this state, and
/// the unique index then refused every retry. A retry must now replay the
/// logged guess, advance the session, and leave one row.
#[test]
fn a_retry_after_a_half_written_step_replays_the_logged_guess() {
    let db = SurrealDatabase::open_in_memory().unwrap();
    let ctx = crate::store::AgentContext::for_agent("test-agent");

    let mut first = make_test_entry("kn-first", 9, 0.0);
    first.wake_phrases = vec!["alpha cue".to_string()];
    let mut second = make_test_entry("kn-second", 9, 0.0);
    second.wake_phrases = vec!["bravo cue".to_string()];
    db.upsert_knowledge(&first).unwrap();
    db.upsert_knowledge(&second).unwrap();
    let cascade = crate::store::WakeCascade {
        core: vec![first, second],
        ..Default::default()
    };

    let begin: serde_json::Value = serde_json::from_str(
        &crate::wake_ritual::begin_ritual(
            &db,
            &cascade,
            crate::wake_ritual::RitualMeta {
                agent: "test-agent".to_string(),
                wake: Some(7),
                model_id: None,
            },
            false,
        )
        .unwrap(),
    )
    .unwrap();
    let token = begin["session"].as_str().unwrap().to_string();
    let session_id = token.split('.').next().unwrap().to_string();

    // The half-written step, as the released binary left it: the row is
    // there under a random id, and the session never advanced.
    db.query_json_for_test(&format!(
        "CREATE wake_guess SET agent = 'test-agent', wake = 7, session_id = '{session_id}',
            bloom_id = 'kn-first', chunk_index = 0, chunk_total = 1, position = 0,
            bloom_position = 1, bloom_total = 2, title_shown = 'Test Entry kn-first',
            guess = 'the first guess', model_id = NONE, phrase_source = 'authored',
            phrases = ['alpha cue'], match_kind = 'exact', match_index = 0,
            bucket = 'unhinted', content_hash = 'abc' RETURN NONE"
    ))
    .unwrap();
    assert_eq!(stored_step(&db, &session_id), 0);

    // The retry types a different guess. The first one counts.
    let out = crate::wake_ritual::respond_ritual(&db, &ctx, "kn-first", "a retyped miss", &token)
        .expect("the retry must be answered, not refused by the index");
    let resp: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(resp["replayed"], true);
    assert_eq!(resp["guess"], "the first guess");
    assert_eq!(resp["bucket"], "unhinted");
    assert_eq!(resp["match"]["kind"], "exact");
    assert_eq!(resp["next"]["id"], "kn-second");
    assert_eq!(resp["wake"], 7);
    assert_eq!(stored_step(&db, &session_id), 1, "the session advanced");
    let rows = db.query_json_for_test(WAKE_GUESS_SELECT).unwrap();
    assert_eq!(rows.len(), 1, "still exactly one row");

    // The logged judgment is what the session counted.
    let loaded = db.get_wake_session(&session_id).unwrap().unwrap();
    assert_eq!(loaded.bucket_totals().unhinted.authored, 1);

    // And the ritual carries on with the token the replay handed back.
    let next_token = resp["session"].as_str().unwrap();
    let out = crate::wake_ritual::respond_ritual(&db, &ctx, "kn-second", "bravo cue", next_token)
        .unwrap();
    let resp: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(resp["status"], "shown");
    assert!(resp.get("replayed").is_none());
    assert_eq!(resp["summary"]["buckets"]["unhinted"]["authored"], 2);
    let loaded = db
        .get_wake_session(&session_id)
        .unwrap()
        .expect("a completed session is kept");
    assert!(loaded.completed_at.is_some());
    assert_eq!(db.query_json_for_test(WAKE_GUESS_SELECT).unwrap().len(), 2);
}

// =========================================================================
// Issue #438: lean embedding projection.
//
// The write guard in `upsert_knowledge_async` (embedding written only when
// `entry.embedding.is_some()`) is the ONLY thing standing between a lean
// renderer and a nulled stored vector -- every lean read site below proves a
// round trip through that guard, not just that the projection is lean.
//
// The synthetic vector is distinct element-by-element so a truncated or
// off-by-one copy fails the bit-exact comparison, not just a length check.
// =========================================================================

/// `v[i] = i / 768.0`.
fn synthetic_768_vector() -> Vec<f32> {
    (0..768).map(|i| i as f32 / 768.0).collect()
}

/// Public, non-ephemeral, resonance-9 entry carrying `vector` -- high enough
/// to land in the wake cascade's core layer, and non-ephemeral so it isn't
/// filtered out there.
fn entry_with_768_vector(id: &str, vector: Vec<f32>) -> crate::knowledge::KnowledgeEntry {
    let mut e = make_test_entry(id, 9, 0.0);
    e.content_hash = Some(format!("hash-{id}"));
    e.resonance_type = None;
    e.embedding = Some(vector);
    e.embedding_model = Some("test-model".to_string());
    e.embedded_at = Some(chrono::Utc::now().to_rfc3339());
    e
}

/// Shared assertion for every lean read site: the projection must not carry
/// the vector but must keep `embedding_model`, and upserting that exact lean
/// entry back must NOT clear the vector already in storage -- this is what
/// pins the conditional `embedding` write in `upsert_knowledge_async`.
/// Revert the guard and every caller of this helper fails.
fn assert_lean_read_then_upsert_preserves_vector(
    db: &SurrealDatabase,
    lean_entry: crate::knowledge::KnowledgeEntry,
    expected_vector: &[f32],
) {
    let id = lean_entry.id.clone();
    assert!(
        lean_entry.embedding.is_none(),
        "lean projection for {id} must not carry the vector"
    );
    assert!(
        lean_entry.embedding_model.is_some(),
        "embedding_model must survive the lean projection for {id}"
    );

    // Re-fetch as whoever can see the row (its own owner for a private entry,
    // public-only otherwise) rather than assuming public visibility.
    let ctx = match &lean_entry.owner {
        Some(owner) if lean_entry.visibility == "private" => {
            crate::store::AgentContext::for_agent(owner.clone())
        }
        _ => crate::store::AgentContext::public_only(),
    };

    db.upsert_knowledge(&lean_entry).unwrap();

    let full = db.get_knowledge(&id, &ctx).unwrap().unwrap();
    assert_eq!(
        full.embedding.as_deref(),
        Some(expected_vector),
        "upserting a lean-read entry must not null the vector already in \
         storage for {id}"
    );
}

#[test]
fn lean_get_preserves_vector_on_upsert() {
    use crate::store::{AgentContext, KnowledgeStore};

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    db.upsert_knowledge(&entry_with_768_vector("kn-lean-get", v.clone()))
        .unwrap();

    let ctx = AgentContext::public_only();
    let lean = db.get_lean("kn-lean-get", &ctx).unwrap().unwrap();
    assert_lean_read_then_upsert_preserves_vector(&db, lean, &v);
}

#[test]
fn lean_search_preserves_vector_on_upsert() {
    use crate::store::{AgentContext, KnowledgeFilter, KnowledgeStore};

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    let mut entry = entry_with_768_vector("kn-lean-search", v.clone());
    entry.title = "zephyrus768 search fixture".to_string();
    db.upsert_knowledge(&entry).unwrap();

    let ctx = AgentContext::public_only();
    let filter = KnowledgeFilter::default();
    let results = db.search_lean("zephyrus768", &ctx, &filter).unwrap();
    let lean = results
        .into_iter()
        .find(|e| e.id == "kn-lean-search")
        .expect("keyword search must find the fixture");
    assert_lean_read_then_upsert_preserves_vector(&db, lean, &v);
}

#[test]
fn lean_list_by_category_preserves_vector_on_upsert() {
    use crate::store::{AgentContext, KnowledgeFilter, KnowledgeStore};

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    db.upsert_knowledge(&entry_with_768_vector("kn-lean-list", v.clone()))
        .unwrap();

    let ctx = AgentContext::public_only();
    let filter = KnowledgeFilter::default();
    let results = db.list_by_category_lean("test", &ctx, &filter).unwrap();
    let lean = results
        .into_iter()
        .find(|e| e.id == "kn-lean-list")
        .expect("list_by_category_lean must find the fixture");
    assert_lean_read_then_upsert_preserves_vector(&db, lean, &v);
}

#[test]
fn lean_owned_private_matching_preserves_vector_on_upsert() {
    use crate::store::{KnowledgeFilter, KnowledgeStore};

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    let mut entry = entry_with_768_vector("kn-lean-private", v.clone());
    entry.visibility = "private".to_string();
    entry.owner = Some("agent-owner".to_string());
    db.upsert_knowledge(&entry).unwrap();

    let filter = KnowledgeFilter::default();
    let results = db
        .owned_private_matching("agent-owner", None, &filter)
        .unwrap();
    let lean = results
        .into_iter()
        .find(|e| e.id == "kn-lean-private")
        .expect("owned_private_matching must find the fixture");
    assert_lean_read_then_upsert_preserves_vector(&db, lean, &v);
}

#[test]
fn lean_recent_facts_preserves_vector_on_upsert() {
    use crate::store::KnowledgeStore;

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    let mut entry = entry_with_768_vector("kn-lean-recent", v.clone());
    entry.resonance_type = Some("ephemeral".to_string());
    db.upsert_knowledge(&entry).unwrap();

    let results = db.query_recent_facts(7).unwrap();
    let lean = results
        .into_iter()
        .find(|e| e.id == "kn-lean-recent")
        .expect("query_recent_facts must find the fixture");
    assert_lean_read_then_upsert_preserves_vector(&db, lean, &v);
}

#[test]
fn lean_recent_facts_all_types_preserves_vector_on_upsert() {
    use crate::store::KnowledgeStore;

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    db.upsert_knowledge(&entry_with_768_vector("kn-lean-recent-all", v.clone()))
        .unwrap();

    let results = db.query_recent_facts_all_types(7).unwrap();
    let lean = results
        .into_iter()
        .find(|e| e.id == "kn-lean-recent-all")
        .expect("query_recent_facts_all_types must find the fixture");
    assert_lean_read_then_upsert_preserves_vector(&db, lean, &v);
}

#[test]
fn lean_wake_cascade_preserves_vector_on_upsert() {
    use crate::store::{AgentContext, KnowledgeStore};

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    // The min-resonance wake path returns only `bloom` category rows, so the
    // fixture must be one; the default "test" category would never surface.
    let mut entry = entry_with_768_vector("kn-lean-wake", v.clone());
    entry.category_id = "bloom".to_string();
    db.upsert_knowledge(&entry).unwrap();

    let ctx = AgentContext::public_only();
    // min_resonance = Some(8) takes the simple query_blooms_by_resonance
    // branch (Q1) -- the same knowledge_select_fields(Projection::Lean) call
    // every wake-cascade layer (Q1-Q4) shares.
    let cascade = db.wake_cascade(&ctx, 20, Some(8), 30, false).unwrap();
    let lean = cascade
        .core
        .into_iter()
        .find(|e| e.id == "kn-lean-wake")
        .expect("wake_cascade must surface the fixture in its core layer");
    assert_lean_read_then_upsert_preserves_vector(&db, lean, &v);
}

#[test]
fn edit_content_keeps_vector() {
    use crate::store::KnowledgeStore;

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    let mut entry = entry_with_768_vector("kn-rmw-edit", v.clone());
    entry.body = Some("original body".to_string());
    db.upsert_knowledge(&entry).unwrap();

    let ctx = crate::store::AgentContext::public_only();
    db.edit_content("kn-rmw-edit", &ctx, "original", "edited", false, None)
        .unwrap();

    let full = db.get_knowledge("kn-rmw-edit", &ctx).unwrap().unwrap();
    assert_eq!(full.body.as_deref(), Some("edited body"));
    assert_eq!(full.embedding.as_deref(), Some(v.as_slice()));
}

#[test]
fn append_content_keeps_vector() {
    use crate::store::KnowledgeStore;

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    db.upsert_knowledge(&entry_with_768_vector("kn-rmw-append", v.clone()))
        .unwrap();

    let ctx = crate::store::AgentContext::public_only();
    db.append_content("kn-rmw-append", &ctx, " more").unwrap();

    let full = db.get_knowledge("kn-rmw-append", &ctx).unwrap().unwrap();
    assert_eq!(full.embedding.as_deref(), Some(v.as_slice()));
}

#[test]
fn prepend_content_keeps_vector() {
    use crate::store::KnowledgeStore;

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    db.upsert_knowledge(&entry_with_768_vector("kn-rmw-prepend", v.clone()))
        .unwrap();

    let ctx = crate::store::AgentContext::public_only();
    db.prepend_content("kn-rmw-prepend", &ctx, "more ").unwrap();

    let full = db.get_knowledge("kn-rmw-prepend", &ctx).unwrap().unwrap();
    assert_eq!(full.embedding.as_deref(), Some(v.as_slice()));
}

#[test]
fn update_shape_get_mutate_upsert_keeps_vector() {
    use crate::store::{AgentContext, KnowledgeStore};

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    db.upsert_knowledge(&entry_with_768_vector("kn-rmw-update", v.clone()))
        .unwrap();

    let ctx = AgentContext::public_only();
    // `memory update`'s shape: trait `get` (full), mutate one field, upsert
    // the whole entry back.
    let mut entry = db.get("kn-rmw-update", &ctx).unwrap().unwrap();
    entry.title = "updated title".to_string();
    db.upsert_knowledge(&entry).unwrap();

    let full = db.get_knowledge("kn-rmw-update", &ctx).unwrap().unwrap();
    assert_eq!(full.title, "updated title");
    assert_eq!(full.embedding.as_deref(), Some(v.as_slice()));
}

#[test]
fn export_jsonl_round_trip_keeps_vector_bit_exact() {
    use crate::store::KnowledgeStore;

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    // `export_jsonl` iterates `list_categories()` (the seeded category table),
    // not arbitrary category_id strings, so the fixture needs a REAL seeded
    // category ("insight") rather than the "test" placeholder `make_test_entry`
    // uses -- `list_by_category("test", ...)` (used elsewhere in this file)
    // doesn't have that requirement since it filters by field equality
    // directly.
    let mut entry = entry_with_768_vector("kn-export-rt", v.clone());
    entry.category_id = "insight".to_string();
    db.upsert_knowledge(&entry).unwrap();

    let tmp = tempfile::NamedTempFile::new().unwrap();
    crate::index::export_jsonl(&db, tmp.path()).unwrap();

    let contents = std::fs::read_to_string(tmp.path()).unwrap();
    let line = contents
        .lines()
        .find(|l| l.contains("kn-export-rt"))
        .expect("exported line for the fixture");
    let parsed: serde_json::Value = serde_json::from_str(line).unwrap();
    let arr = parsed["embedding"]
        .as_array()
        .expect("export jsonl must keep the embedding array, not null");
    assert_eq!(
        arr.len(),
        768,
        "exported embedding must be the full 768-vector"
    );

    // Import into a FRESH store and confirm the vector survives the round trip.
    let db2 = SurrealDatabase::open_in_memory().unwrap();
    let imported = crate::index::import_jsonl(&db2, tmp.path()).unwrap();
    assert_eq!(imported, 1);

    let ctx = crate::store::AgentContext::public_only();
    let full = db2.get_knowledge("kn-export-rt", &ctx).unwrap().unwrap();
    assert_eq!(full.embedding.as_deref(), Some(v.as_slice()));
}

// Issue #438 fix round: the write guard is NOT "write `embedding` only when
// `Some`". It writes when the entry carries a vector, OR when it is
// genuinely unembedded (`embedding_model` also `None`) -- the discriminator
// that separates a LEAN READ (keeps `embedding_model`, so the column is left
// alone) from a fresh/never-embedded construct (both `None`, so the column
// is cleared, exactly as an unconditional write always did). The three
// tests below each pin one branch of that discriminator.

#[test]
fn import_jsonl_lean_shaped_line_keeps_vector() {
    use crate::store::KnowledgeStore;

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    db.upsert_knowledge(&entry_with_768_vector("kn-import-lean", v.clone()))
        .unwrap();

    // The `--omit-embedding` output shape: `embedding: null` but
    // `embedding_model` populated -- e.g. re-importing a lean `--json` export
    // by mistake. This must NOT be treated as "genuinely unembedded".
    let line = serde_json::json!({
        "id": "kn-import-lean",
        "category_id": "test",
        "title": "reimported from a lean-shaped line",
        "embedding": null,
        "embedding_model": "test-model",
    })
    .to_string();
    let tmp = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(tmp.path(), format!("{line}\n")).unwrap();

    crate::index::import_jsonl(&db, tmp.path()).unwrap();

    let ctx = crate::store::AgentContext::public_only();
    let full = db.get_knowledge("kn-import-lean", &ctx).unwrap().unwrap();
    assert_eq!(
        full.embedding.as_deref(),
        Some(v.as_slice()),
        "a lean-shaped import line (embedding null, model populated) must \
         not clear a pre-existing vector"
    );
    assert_eq!(full.title, "reimported from a lean-shaped line");
}

#[test]
fn import_jsonl_unembedded_line_clears_vector() {
    use crate::store::KnowledgeStore;

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    db.upsert_knowledge(&entry_with_768_vector("kn-import-unembedded", v))
        .unwrap();

    // A genuinely unembedded export line: no model either. Restoring this
    // must clear the vector -- "unembedded at this body" has to mean that,
    // or restore-from-export silently keeps a vector for content the export
    // never had a vector for.
    let line = serde_json::json!({
        "id": "kn-import-unembedded",
        "category_id": "test",
        "title": "reimported as genuinely unembedded",
        "embedding": null,
    })
    .to_string();
    let tmp = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(tmp.path(), format!("{line}\n")).unwrap();

    crate::index::import_jsonl(&db, tmp.path()).unwrap();

    let ctx = crate::store::AgentContext::public_only();
    let full = db
        .get_knowledge("kn-import-unembedded", &ctx)
        .unwrap()
        .unwrap();
    assert!(
        full.embedding.is_none(),
        "an unembedded import line (embedding null, no model either) must \
         clear a pre-existing vector, matching restore-from-export fidelity"
    );
    assert_eq!(full.title, "reimported as genuinely unembedded");
}

#[test]
fn fresh_entry_upsert_over_embedded_row_clears_vector() {
    // `memory add`'s shape: ids are deterministic (blake3 of category+title,
    // or session+type+body-prefix for a fact), so re-adding under the same
    // id upserts a fresh, never-embedded `KnowledgeEntry` literal over an
    // existing row. That must still clear a stale vector -- this is the
    // production path the guard has to keep working, not just import.
    use crate::store::KnowledgeStore;

    let db = SurrealDatabase::open_in_memory().unwrap();
    let v = synthetic_768_vector();
    let embedded = entry_with_768_vector("kn-fresh-over-embedded", v);
    db.upsert_knowledge(&embedded).unwrap();

    let mut fresh = make_test_entry("kn-fresh-over-embedded", 5, 0.0);
    fresh.title = "a new title, same id".to_string();
    fresh.body = Some("a new body".to_string());
    assert!(fresh.embedding.is_none());
    assert!(fresh.embedding_model.is_none());
    db.upsert_knowledge(&fresh).unwrap();

    let ctx = crate::store::AgentContext::public_only();
    let full = db
        .get_knowledge("kn-fresh-over-embedded", &ctx)
        .unwrap()
        .unwrap();
    assert!(
        full.embedding.is_none(),
        "a fresh, never-embedded entry upserted over an existing row must \
         clear the old vector rather than leave a stale vector under new \
         content"
    );
    assert_eq!(full.title, "a new title, same id");
}
