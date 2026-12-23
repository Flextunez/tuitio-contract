#![cfg(test)]
//! Storage-layout snapshot tests.
//!
//! `storage-snapshots/tuition-escrow.json` is the committed schema contract.
//! This test rebuilds the canonical snapshot from the live `DataKey`, struct
//! and enum definitions and compares it byte-for-byte. Adding or changing a
//! stored key or type therefore fails here until the snapshot is updated and
//! reviewed for migration impact. CI then diffs the snapshot against the base
//! branch to flag breaking changes.

use super::*;
use institution_registry::{InstitutionRegistry, InstitutionRegistryClient};
use soroban_sdk::{testutils::Address as _, token, Address, Env, String as SdkString};
use std::format;
use std::string::ToString;

const SNAPSHOT: &str = include_str!("../../../storage-snapshots/tuition-escrow.json");
const PREVIOUS_SNAPSHOT: &str =
    include_str!("../../../storage-snapshots/archive/tuition-escrow-pre-rate-limit.json");

/// Exhaustive match: a new `DataKey` variant fails to compile until its
/// storage class and value type are recorded here and in the snapshot.
fn key_info(key: &DataKey) -> (&'static str, &'static str, &'static str, &'static str) {
    match key {
        DataKey::Config => ("Config", "instance", "none", "Config"),
        DataKey::NextGrantId => ("NextGrantId", "instance", "none", "u64"),
        DataKey::Grant(_) => ("Grant", "persistent", "u64", "Grant"),
        DataKey::Term(_, _) => ("Term", "persistent", "(u64, u32)", "Term"),
        DataKey::RateLimit => ("RateLimit", "instance", "none", "RateLimit"),
        DataKey::GrantRate(_) => ("GrantRate", "persistent", "Address", "GrantRate"),
        DataKey::BeneficiaryGrants(_) => ("BeneficiaryGrants", "persistent", "Address", "Vec<u64>"),
    }
}

fn grant_status_name(status: GrantStatus) -> &'static str {
    match status {
        GrantStatus::Active => "Active",
        GrantStatus::Completed => "Completed",
        GrantStatus::Cancelled => "Cancelled",
    }
}

fn term_status_name(status: TermStatus) -> &'static str {
    match status {
        TermStatus::Pending => "Pending",
        TermStatus::Attested => "Attested",
        TermStatus::Disputed => "Disputed",
        TermStatus::Released => "Released",
        TermStatus::Refunded => "Refunded",
    }
}

fn canonical_snapshot() -> std::string::String {
    let env = Env::default();
    let address = Address::generate(&env);

    // Compile-time field checks: constructing each stored type requires all
    // current fields, so adding or removing one fails the build until the
    // schema snapshot and its migration notes are updated.
    let config = Config {
        admin: address.clone(),
        registry: address.clone(),
        dispute_window: 0u64,
    };
    let _admin: &Address = &config.admin;
    let _registry: &Address = &config.registry;
    let _window: &u64 = &config.dispute_window;

    let rate_limit = RateLimit {
        max_grants: 0u32,
        window_ledgers: 0u32,
    };
    let _max: &u32 = &rate_limit.max_grants;
    let _ledgers: &u32 = &rate_limit.window_ledgers;

    let grant_rate = GrantRate {
        window_start: 0u32,
        count: 0u32,
    };
    let _start: &u32 = &grant_rate.window_start;
    let _count: &u32 = &grant_rate.count;

    let grant = Grant {
        sponsor: address.clone(),
        beneficiary: address.clone(),
        institution: address.clone(),
        token: address.clone(),
        term_amount: 0i128,
        terms_total: 0u32,
        next_term: 0u32,
        status: GrantStatus::Active,
        created_at: 0u64,
        total_released: 0i128,
        total_refunded: 0i128,
        total_disputed: 0i128,
    };
    let _amount: &i128 = &grant.term_amount;
    let _total: &u32 = &grant.terms_total;
    let _next: &u32 = &grant.next_term;
    let _status: &GrantStatus = &grant.status;
    let _created: &u64 = &grant.created_at;
    let _released: &i128 = &grant.total_released;
    let _refunded: &i128 = &grant.total_refunded;
    let _disputed: &i128 = &grant.total_disputed;

    let term = Term {
        status: TermStatus::Pending,
        attested_at: 0u64,
        release_after: 0u64,
        evidence_hash: None,
    };
    let _term_status: &TermStatus = &term.status;
    let _attested: &u64 = &term.attested_at;
    let _release: &u64 = &term.release_after;
    let _evidence: &Option<SdkString> = &term.evidence_hash;

    let keys = [
        DataKey::BeneficiaryGrants(address.clone()),
        DataKey::Config,
        DataKey::Grant(0),
        DataKey::GrantRate(address),
        DataKey::NextGrantId,
        DataKey::RateLimit,
        DataKey::Term(0, 0),
    ];
    let mut entries: std::vec::Vec<(&str, &str, &str, &str)> = keys.iter().map(key_info).collect();
    entries.sort_by_key(|entry| entry.0);
    let keys_json = entries
        .iter()
        .map(|(name, storage, key_type, value_type)| {
            format!(
                "{{\"name\":\"{name}\",\"storage\":\"{storage}\",\"key_type\":\"{key_type}\",\"value_type\":\"{value_type}\"}}"
            )
        })
        .collect::<std::vec::Vec<_>>()
        .join(",");

    // Variant coverage is exhaustive through the helper functions; adding a
    // variant requires updating the matching helper before this compiles.
    let grant_statuses = [
        grant_status_name(GrantStatus::Active),
        grant_status_name(GrantStatus::Completed),
        grant_status_name(GrantStatus::Cancelled),
    ];
    let term_statuses = [
        term_status_name(TermStatus::Pending),
        term_status_name(TermStatus::Attested),
        term_status_name(TermStatus::Disputed),
        term_status_name(TermStatus::Released),
        term_status_name(TermStatus::Refunded),
    ];

    let types = [
        (
            "Config",
            "{\"kind\":\"struct\",\"fields\":[[\"admin\",\"Address\"],[\"registry\",\"Address\"],[\"dispute_window\",\"u64\"]]}".to_string(),
        ),
        (
            "Grant",
            "{\"kind\":\"struct\",\"fields\":[[\"sponsor\",\"Address\"],[\"beneficiary\",\"Address\"],[\"institution\",\"Address\"],[\"token\",\"Address\"],[\"term_amount\",\"i128\"],[\"terms_total\",\"u32\"],[\"next_term\",\"u32\"],[\"status\",\"GrantStatus\"],[\"created_at\",\"u64\"],[\"total_released\",\"i128\"],[\"total_refunded\",\"i128\"],[\"total_disputed\",\"i128\"]]}".to_string(),
        ),
        (
            "GrantRate",
            "{\"kind\":\"struct\",\"fields\":[[\"window_start\",\"u32\"],[\"count\",\"u32\"]]}".to_string(),
        ),
        (
            "GrantStatus",
            format!(
                "{{\"kind\":\"enum\",\"variants\":[{}]}}",
                grant_statuses
                    .iter()
                    .map(|name| format!("\"{name}\""))
                    .collect::<std::vec::Vec<_>>()
                    .join(",")
            ),
        ),
        (
            "RateLimit",
            "{\"kind\":\"struct\",\"fields\":[[\"max_grants\",\"u32\"],[\"window_ledgers\",\"u32\"]]}".to_string(),
        ),
        (
            "Term",
            "{\"kind\":\"struct\",\"fields\":[[\"status\",\"TermStatus\"],[\"attested_at\",\"u64\"],[\"release_after\",\"u64\"],[\"evidence_hash\",\"Option<String>\"]]}".to_string(),
        ),
        (
            "TermStatus",
            format!(
                "{{\"kind\":\"enum\",\"variants\":[{}]}}",
                term_statuses
                    .iter()
                    .map(|name| format!("\"{name}\""))
                    .collect::<std::vec::Vec<_>>()
                    .join(",")
            ),
        ),
    ];
    let mut types: std::vec::Vec<_> = types.into_iter().collect();
    types.sort_by_key(|entry| entry.0);
    let types_json = types
        .iter()
        .map(|(name, definition)| format!("[\"{name}\",{definition}]"))
        .collect::<std::vec::Vec<_>>()
        .join(",");

    format!(
        "{{\"contract\":\"tuition-escrow\",\"schema_version\":1,\"keys\":[{keys_json}],\"types\":[{types_json}]}}"
    )
}

#[test]
fn storage_layout_snapshot_matches_committed_schema() {
    assert_eq!(
        canonical_snapshot(),
        SNAPSHOT.trim_end(),
        "storage schema drifted from storage-snapshots/tuition-escrow.json; update the snapshot and document any migration"
    );
}

#[test]
fn snapshot_only_extends_the_previous_release() {
    // Compared with the upstream base schema (with beneficiary indexing,
    // evidence hashes and lifecycle totals), this release only adds the
    // RateLimit and GrantRate keys and types.
    for old_key in [
        "\"name\":\"BeneficiaryGrants\"",
        "\"name\":\"Config\"",
        "\"name\":\"Grant\"",
        "\"name\":\"NextGrantId\"",
        "\"name\":\"Term\"",
    ] {
        assert!(PREVIOUS_SNAPSHOT.contains(old_key));
        assert!(SNAPSHOT.contains(old_key));
    }
    assert!(SNAPSHOT.contains("\"name\":\"RateLimit\""));
    assert!(SNAPSHOT.contains("\"name\":\"GrantRate\""));
    assert!(!PREVIOUS_SNAPSHOT.contains("\"name\":\"RateLimit\""));
    assert!(!PREVIOUS_SNAPSHOT.contains("\"name\":\"GrantRate\""));
}

/// An instance deployed before the rate-limit schema still reads its existing
/// grant and falls back to the default rate limit without a migration call.
#[test]
fn legacy_storage_without_rate_state_still_works() {
    let env = Env::default();
    env.mock_all_auths();

    let registry_admin = Address::generate(&env);
    let escrow_admin = Address::generate(&env);
    let sponsor = Address::generate(&env);
    let beneficiary = Address::generate(&env);
    let institution = Address::generate(&env);
    let payout = Address::generate(&env);

    let registry_id = env.register(InstitutionRegistry, ());
    let registry = InstitutionRegistryClient::new(&env, &registry_id);
    registry.initialize(&registry_admin);
    registry.register(
        &institution,
        &payout,
        &SdkString::from_str(&env, "Legacy College"),
        &SdkString::from_str(&env, "RW"),
    );
    registry.verify(&institution);

    let escrow_id = env.register(TuitionEscrow, ());
    let escrow = TuitionEscrowClient::new(&env, &escrow_id);
    escrow.initialize(&escrow_admin, &registry_id, &7u64);

    let token_admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin);
    token::StellarAssetClient::new(&env, &sac.address()).mint(&sponsor, &10_000_000_000);

    // Simulate a pre-upgrade instance: the new RateLimit key is absent and an
    // existing grant record was written under the previous layout.
    let legacy_grant = Grant {
        sponsor: sponsor.clone(),
        beneficiary: beneficiary.clone(),
        institution: institution.clone(),
        token: sac.address(),
        term_amount: 50_0000000,
        terms_total: 4,
        next_term: 0,
        status: GrantStatus::Active,
        created_at: 0,
        total_released: 0,
        total_refunded: 0,
        total_disputed: 0,
    };
    env.as_contract(&escrow_id, || {
        env.storage().instance().remove(&DataKey::RateLimit);
        env.storage().instance().set(&DataKey::NextGrantId, &1u64);
        env.storage()
            .persistent()
            .set(&DataKey::Grant(0), &legacy_grant);
    });

    let grant = escrow.get_grant(&0);
    assert_eq!(grant.terms_total, 4);
    assert_eq!(
        escrow.get_rate_limit(),
        RateLimit {
            max_grants: DEFAULT_MAX_GRANTS_PER_WINDOW,
            window_ledgers: DEFAULT_RATE_LIMIT_WINDOW_LEDGERS,
        }
    );

    let grant_id = escrow.create_grant(
        &sponsor,
        &beneficiary,
        &institution,
        &sac.address(),
        &50_0000000,
        &4u32,
    );
    assert_eq!(grant_id, 1);
}
