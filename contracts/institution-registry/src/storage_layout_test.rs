#![cfg(test)]
//! Storage-layout snapshot tests for `institution-registry`.
//!
//! Rebuilds the canonical snapshot from the live `DataKey`, struct and enum
//! definitions and compares it byte-for-byte with
//! `storage-snapshots/institution-registry.json`.

use super::*;
use soroban_sdk::{testutils::Address as _, Address, Env, String as SdkString};
use std::format;
use std::string::ToString;

const SNAPSHOT: &str = include_str!("../../../storage-snapshots/institution-registry.json");
const PREVIOUS_SNAPSHOT: &str =
    include_str!("../../../storage-snapshots/archive/institution-registry-pre-rate-limit.json");

/// Exhaustive match: a new `DataKey` variant fails to compile until its
/// storage class, key type and value type are recorded in the snapshot.
fn key_info(key: &DataKey) -> (&'static str, &'static str, &'static str, &'static str) {
    match key {
        DataKey::Admin => ("Admin", "instance", "none", "Address"),
        DataKey::PendingAdmin => ("PendingAdmin", "instance", "none", "Address"),
        DataKey::Institution(_) => ("Institution", "persistent", "Address", "Institution"),
        DataKey::Count => ("Count", "instance", "none", "u32"),
        DataKey::InstitutionAt(_) => ("InstitutionAt", "persistent", "u32", "Address"),
    }
}

fn institution_status_name(status: InstitutionStatus) -> &'static str {
    match status {
        InstitutionStatus::Pending => "Pending",
        InstitutionStatus::Verified => "Verified",
        InstitutionStatus::Suspended => "Suspended",
    }
}

fn canonical_snapshot() -> std::string::String {
    let env = Env::default();
    let address = Address::generate(&env);

    // Compile-time field checks: adding or removing a stored field fails the
    // build until the snapshot and migration notes are updated.
    let institution = Institution {
        admin: address.clone(),
        payout: address.clone(),
        name: SdkString::from_str(&env, "Name"),
        country: SdkString::from_str(&env, "RW"),
        status: InstitutionStatus::Pending,
        registered_at: 0u64,
        contact_hash: None,
        contact_channel: None,
    };
    let _admin: &Address = &institution.admin;
    let _payout: &Address = &institution.payout;
    let _name: &SdkString = &institution.name;
    let _country: &SdkString = &institution.country;
    let _status: &InstitutionStatus = &institution.status;
    let _registered: &u64 = &institution.registered_at;
    let _contact_hash: &Option<SdkString> = &institution.contact_hash;
    let _contact_channel: &Option<SdkString> = &institution.contact_channel;

    let keys = [
        DataKey::Admin,
        DataKey::PendingAdmin,
        DataKey::Institution(address),
        DataKey::Count,
        DataKey::InstitutionAt(0),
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

    let statuses = [
        institution_status_name(InstitutionStatus::Pending),
        institution_status_name(InstitutionStatus::Verified),
        institution_status_name(InstitutionStatus::Suspended),
    ];

    let types = [
        (
            "Institution",
            "{\"kind\":\"struct\",\"fields\":[[\"admin\",\"Address\"],[\"payout\",\"Address\"],[\"name\",\"String\"],[\"country\",\"String\"],[\"status\",\"InstitutionStatus\"],[\"registered_at\",\"u64\"],[\"contact_hash\",\"Option<String>\"],[\"contact_channel\",\"Option<String>\"]]}".to_string(),
        ),
        (
            "InstitutionStatus",
            format!(
                "{{\"kind\":\"enum\",\"variants\":[{}]}}",
                statuses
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
        "{{\"contract\":\"institution-registry\",\"schema_version\":1,\"keys\":[{keys_json}],\"types\":[{types_json}]}}"
    )
}

#[test]
fn storage_layout_snapshot_matches_committed_schema() {
    assert_eq!(
        canonical_snapshot(),
        SNAPSHOT.trim_end(),
        "storage schema drifted from storage-snapshots/institution-registry.json; update the snapshot and document any migration"
    );
}

#[test]
fn snapshot_matches_previous_release() {
    assert_eq!(PREVIOUS_SNAPSHOT.trim_end(), SNAPSHOT.trim_end());
}
