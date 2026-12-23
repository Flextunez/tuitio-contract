#![cfg(test)]
//! Systematic privilege-escalation tests.
//!
//! These tests complement the per-entrypoint auth tests. Their question is
//! not "does this one call require a signature" but "can an unprivileged
//! address reach an admin-only operation through any call sequence". Every
//! state-changing entrypoint is attempted with only the attacker's signature
//! present in the auth mock, so the host rejects any `require_auth` on the
//! real admin address with an auth error. State is then checked to confirm
//! the failed calls did not move any admin power.

use super::*;
use institution_registry::{InstitutionRegistry, InstitutionRegistryClient};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _, MockAuth, MockAuthInvoke},
    token, vec, Address, Env, IntoVal, String, Val, Vec,
};
use std::string::ToString;

const TERM_AMOUNT: i128 = 50_0000000;
const TERMS: u32 = 4;
const WINDOW: u64 = 7 * 24 * 60 * 60;

struct World {
    env: Env,
    escrow: TuitionEscrowClient<'static>,
    registry: InstitutionRegistryClient<'static>,
    token: token::TokenClient<'static>,
    escrow_admin: Address,
    registry_admin: Address,
    sponsor: Address,
    beneficiary: Address,
    institution: Address,
    registry_id: Address,
    escrow_id: Address,
}

fn world() -> World {
    let env = Env::default();
    env.mock_all_auths();

    let registry_admin = Address::generate(&env);
    let escrow_admin = Address::generate(&env);
    let sponsor = Address::generate(&env);
    let beneficiary = Address::generate(&env);
    let institution = Address::generate(&env);
    let school_payout = Address::generate(&env);
    let token_admin = Address::generate(&env);

    let registry_id = env.register(InstitutionRegistry, ());
    let registry = InstitutionRegistryClient::new(&env, &registry_id);
    registry.initialize(&registry_admin);

    let escrow_id = env.register(TuitionEscrow, ());
    let escrow = TuitionEscrowClient::new(&env, &escrow_id);
    escrow.initialize(&escrow_admin, &registry_id, &WINDOW);

    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token_id = sac.address();
    token::StellarAssetClient::new(&env, &token_id).mint(&sponsor, &10_000_000_000);

    registry.register(
        &institution,
        &school_payout,
        &String::from_str(&env, "Privilege College"),
        &String::from_str(&env, "RW"),
    );
    registry.verify(&institution);

    World {
        env: env.clone(),
        escrow,
        registry,
        token: token::TokenClient::new(&env, &token_id),
        escrow_admin,
        registry_admin,
        sponsor,
        beneficiary,
        institution,
        registry_id,
        escrow_id,
    }
}

fn one(env: &Env, value: Val) -> Vec<Val> {
    vec![env, value]
}

/// Installs an auth mock containing only `signer`'s signature for the named
/// contract function.
fn mock_only_signer(
    env: &Env,
    signer: &Address,
    contract: &Address,
    fn_name: &str,
    args: Vec<Val>,
) {
    env.mock_auths(&[MockAuth {
        address: signer,
        invoke: &MockAuthInvoke {
            contract,
            fn_name,
            args,
            sub_invokes: &[],
        },
    }]);
}

fn panic_message(payload: &(dyn core::any::Any + Send)) -> std::string::String {
    if let Some(message) = payload.downcast_ref::<std::string::String>() {
        message.clone()
    } else if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else {
        "unknown panic".to_string()
    }
}

/// Runs a direct contract call (not `try_*`, which hides the host error) with
/// only `signer` authorised, and asserts the host rejects it with an auth
/// error rather than a business-logic error.
fn assert_auth_failure(
    env: &Env,
    signer: &Address,
    contract: &Address,
    fn_name: &str,
    args: Vec<Val>,
    call: impl FnOnce(),
) {
    mock_only_signer(env, signer, contract, fn_name, args);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(call));
    let payload = outcome.expect_err("expected the call to be rejected, but it succeeded");
    let message = panic_message(payload.as_ref());
    assert!(
        message.to_lowercase().contains("auth"),
        "expected an auth error, got {message}"
    );
}

fn create_grant(w: &World) -> u64 {
    w.escrow.create_grant(
        &w.sponsor,
        &w.beneficiary,
        &w.institution,
        &w.token.address,
        &TERM_AMOUNT,
        &TERMS,
    )
}

#[test]
fn unprivileged_callers_cannot_call_escrow_admin_entrypoints() {
    let w = world();
    let grant_id = create_grant(&w);
    w.escrow.attest_term(&grant_id, &0, &None);
    w.escrow.dispute_term(&grant_id, &0);

    let rate_before = w.escrow.get_rate_limit();
    let stranger = Address::generate(&w.env);
    let actors = [&w.sponsor, &w.institution, &w.beneficiary, &stranger];

    for actor in actors {
        // The disputed term can only be resolved by the escrow admin.
        assert_auth_failure(
            &w.env,
            actor,
            &w.escrow_id,
            "resolve_dispute",
            one(&w.env, (grant_id, 0u32, true).into_val(&w.env)),
            || {
                w.escrow.resolve_dispute(&grant_id, &0, &true);
            },
        );

        // Rate-limit changes are admin-only too.
        assert_auth_failure(
            &w.env,
            actor,
            &w.escrow_id,
            "set_rate_limit",
            one(&w.env, (1u32, 10u32).into_val(&w.env)),
            || {
                w.escrow.set_rate_limit(&1u32, &10u32);
            },
        );
    }

    // No state moved after the failed escalation attempts.
    assert_eq!(w.escrow.get_config().admin, w.escrow_admin);
    assert_eq!(w.escrow.get_rate_limit(), rate_before);
    w.env.mock_all_auths();
    assert_eq!(
        w.escrow.get_term(&grant_id, &0).status,
        TermStatus::Disputed
    );
}

#[test]
fn unprivileged_callers_cannot_call_registry_admin_entrypoints() {
    let w = world();
    let pending = Address::generate(&w.env);
    w.registry.register(
        &pending,
        &Address::generate(&w.env),
        &String::from_str(&w.env, "Pending Academy"),
        &String::from_str(&w.env, "KE"),
    );
    let invited = Address::generate(&w.env);
    w.registry.propose_admin(&invited);

    let stranger = Address::generate(&w.env);
    let actors = [&w.sponsor, &w.institution, &w.beneficiary, &stranger];

    for actor in actors {
        assert_auth_failure(
            &w.env,
            actor,
            &w.registry_id,
            "verify",
            one(&w.env, pending.clone().into_val(&w.env)),
            || {
                w.registry.verify(&pending);
            },
        );

        assert_auth_failure(
            &w.env,
            actor,
            &w.registry_id,
            "suspend",
            one(&w.env, w.institution.clone().into_val(&w.env)),
            || {
                w.registry.suspend(&w.institution);
            },
        );

        assert_auth_failure(
            &w.env,
            actor,
            &w.registry_id,
            "propose_admin",
            one(&w.env, actor.clone().into_val(&w.env)),
            || {
                w.registry.propose_admin(actor);
            },
        );

        assert_auth_failure(
            &w.env,
            actor,
            &w.registry_id,
            "cancel_admin_proposal",
            Vec::new(&w.env),
            || {
                w.registry.cancel_admin_proposal();
            },
        );

        // The attacker was not invited, so accepting the handover fails auth
        // for the invited address.
        assert_auth_failure(
            &w.env,
            actor,
            &w.registry_id,
            "accept_admin",
            Vec::new(&w.env),
            || {
                w.registry.accept_admin();
            },
        );
    }

    w.env.mock_all_auths();
    assert_eq!(w.registry.admin(), w.registry_admin);
    assert_eq!(w.registry.pending_admin(), Some(invited));
    assert!(!w.registry.is_verified(&pending));
    assert!(w.registry.is_verified(&w.institution));
}

#[test]
fn initialize_cannot_be_replayed_to_take_over_admin() {
    let w = world();
    let stranger = Address::generate(&w.env);

    mock_only_signer(
        &w.env,
        &stranger,
        &w.escrow_id,
        "initialize",
        one(
            &w.env,
            (stranger.clone(), w.registry_id.clone(), WINDOW).into_val(&w.env),
        ),
    );
    let escrow_result = w.escrow.try_initialize(&stranger, &w.registry_id, &WINDOW);
    assert_eq!(
        escrow_result.err().unwrap().unwrap(),
        EscrowError::AlreadyInitialized
    );

    mock_only_signer(
        &w.env,
        &stranger,
        &w.registry_id,
        "initialize",
        one(&w.env, stranger.clone().into_val(&w.env)),
    );
    let registry_result = w.registry.try_initialize(&stranger);
    assert_eq!(
        registry_result.err().unwrap().unwrap(),
        institution_registry::RegistryError::AlreadyInitialized
    );

    w.env.mock_all_auths();
    assert_eq!(w.escrow.get_config().admin, w.escrow_admin);
    assert_eq!(w.registry.admin(), w.registry_admin);
}

#[test]
fn sequences_of_unprivileged_calls_cannot_reach_admin_operations() {
    // Every actor tries permissionless or own-role operations first, then
    // attempts each admin entrypoint. None of the prefixes can grant a role.
    let prefixes = [
        "none",
        "attest",
        "dispute",
        "release",
        "cancel",
        "sweep",
        "prune",
        "create_grant",
    ];

    for prefix in prefixes {
        let w = world();
        let grant_id = create_grant(&w);
        let stranger = Address::generate(&w.env);
        let actors = [&w.sponsor, &w.institution, &w.beneficiary, &stranger];

        match prefix {
            "attest" => {
                w.escrow.attest_term(&grant_id, &0, &None);
            }
            "dispute" => {
                w.escrow.attest_term(&grant_id, &0, &None);
                w.escrow.dispute_term(&grant_id, &0);
            }
            "release" => {
                w.escrow.attest_term(&grant_id, &0, &None);
                w.env.ledger().with_mut(|l| l.timestamp += WINDOW + 1);
                w.escrow.release_term(&grant_id, &0);
            }
            "cancel" => {
                w.escrow.cancel_grant(&grant_id);
            }
            "sweep" => {
                w.escrow.attest_term(&grant_id, &0, &None);
                w.env.ledger().with_mut(|l| l.timestamp += WINDOW + 1);
                w.escrow.sweep(&vec![&w.env, grant_id]);
            }
            "prune" => {
                w.escrow.cancel_grant(&grant_id);
                w.escrow.prune(&vec![&w.env, grant_id]);
            }
            "create_grant" => {
                let _ = create_grant(&w);
            }
            _ => {}
        }

        // The prefix executed under normal permissive mocks. Now every
        // unprivileged actor attempts the admin entrypoints with only its own
        // signature, after the prefix, and must be rejected.
        for actor in actors {
            assert_auth_failure(
                &w.env,
                actor,
                &w.escrow_id,
                "resolve_dispute",
                one(&w.env, (grant_id, 0u32, true).into_val(&w.env)),
                || {
                    w.escrow.resolve_dispute(&grant_id, &0, &true);
                },
            );

            assert_auth_failure(
                &w.env,
                actor,
                &w.escrow_id,
                "set_rate_limit",
                one(&w.env, (7u32, 50u32).into_val(&w.env)),
                || {
                    w.escrow.set_rate_limit(&7u32, &50u32);
                },
            );

            assert_auth_failure(
                &w.env,
                actor,
                &w.registry_id,
                "verify",
                one(&w.env, actor.clone().into_val(&w.env)),
                || {
                    w.registry.verify(actor);
                },
            );
        }

        w.env.mock_all_auths();
        assert_eq!(w.escrow.get_config().admin, w.escrow_admin);
        assert_eq!(w.registry.admin(), w.registry_admin);
    }
}

#[test]
fn admin_powers_still_work_after_failed_escalation() {
    let w = world();
    let grant_id = create_grant(&w);
    w.escrow.attest_term(&grant_id, &0, &None);
    w.escrow.dispute_term(&grant_id, &0);

    let stranger = Address::generate(&w.env);
    assert_auth_failure(
        &w.env,
        &stranger,
        &w.escrow_id,
        "set_rate_limit",
        one(&w.env, (1u32, 10u32).into_val(&w.env)),
        || {
            w.escrow.set_rate_limit(&1u32, &10u32);
        },
    );

    // The real admin is unaffected and can still resolve the dispute.
    w.env.mock_all_auths();
    w.escrow.resolve_dispute(&grant_id, &0, &true);
    assert_eq!(w.escrow.get_config().admin, w.escrow_admin);
    assert_eq!(
        w.escrow.get_term(&grant_id, &0).status,
        TermStatus::Released
    );
}
