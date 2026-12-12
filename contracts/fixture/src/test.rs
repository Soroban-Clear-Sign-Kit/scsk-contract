#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::{
    IntoVal, symbol_short,
    testutils::{Address as _, AuthorizedFunction, AuthorizedInvocation},
    token::{StellarAssetClient, TokenClient},
    vec,
};

struct Setup<'a> {
    env: Env,
    client: ForwarderClient<'a>,
    contract_id: Address,
    token: TokenClient<'a>,
    from: Address,
    to: Address,
}

fn setup(initial_balance: i128) -> Setup<'static> {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin);
    let token = TokenClient::new(&env, &sac.address());

    let from = Address::generate(&env);
    let to = Address::generate(&env);
    StellarAssetClient::new(&env, &sac.address()).mint(&from, &initial_balance);

    let contract_id = env.register(Forwarder, ());
    let client = ForwarderClient::new(&env, &contract_id);

    Setup {
        env,
        client,
        contract_id,
        token,
        from,
        to,
    }
}

#[test]
fn forward_moves_tokens_between_accounts() {
    let s = setup(1_000);

    s.client.forward(&s.from, &s.token.address, &s.to, &400);

    assert_eq!(s.token.balance(&s.from), 600);
    assert_eq!(s.token.balance(&s.to), 400);
}

#[test]
fn test_determinism_across_envs() {
    let env1 = Env::default();
    let a1 = Address::generate(&env1);
    let a2 = Address::generate(&env1);

    let env2 = Env::default();
    let b1 = Address::generate(&env2);
    let b2 = Address::generate(&env2);

    assert_eq!(a1, b1);
    assert_eq!(a2, b2);
}

#[test]
fn forward_requires_sender_auth_with_nested_token_transfer() {
    let s = setup(1_000);

    s.client.forward(&s.from, &s.token.address, &s.to, &250);

    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.from.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.contract_id.clone(),
                    symbol_short!("forward"),
                    (
                        s.from.clone(),
                        s.token.address.clone(),
                        s.to.clone(),
                        250_i128
                    )
                        .into_val(&s.env),
                )),
                sub_invocations: std::vec![AuthorizedInvocation {
                    function: AuthorizedFunction::Contract((
                        s.token.address.clone(),
                        symbol_short!("transfer"),
                        (s.from.clone(), s.to.clone(), 250_i128).into_val(&s.env),
                    )),
                    sub_invocations: std::vec![],
                }],
            }
        )]
    );
}

#[test]
fn forward_with_meta_moves_tokens_for_every_mode() {
    let s = setup(1_000);
    let meta = Meta {
        memo: String::from_str(&s.env, "invoice #42"),
        tags: vec![&s.env, symbol_short!("rent"), symbol_short!("monthly")],
    };

    s.client
        .forward_with_meta(&s.from, &s.token.address, &s.to, &100, &meta, &Mode::Fast);
    s.client.forward_with_meta(
        &s.from,
        &s.token.address,
        &s.to,
        &150,
        &meta,
        &Mode::Scheduled(1_700_000_000),
    );

    assert_eq!(s.token.balance(&s.from), 750);
    assert_eq!(s.token.balance(&s.to), 250);
}

#[test]
#[should_panic]
fn forward_fails_without_sender_auth() {
    let s = setup(1_000);
    s.env.set_auths(&[]);

    s.client.forward(&s.from, &s.token.address, &s.to, &1);
}

#[test]
fn forward_rejects_amount_above_balance() {
    let s = setup(100);

    let result = s.client.try_forward(&s.from, &s.token.address, &s.to, &101);

    assert!(result.is_err());
    assert_eq!(s.token.balance(&s.from), 100);
    assert_eq!(s.token.balance(&s.to), 0);
}

#[test]
fn forward_rejects_negative_amount() {
    let s = setup(100);

    let result = s.client.try_forward(&s.from, &s.token.address, &s.to, &-1);

    assert!(result.is_err());
    assert_eq!(s.token.balance(&s.from), 100);
}

#[test]
fn forward_for_args_requires_custom_args_with_nested_token_transfer() {
    let s = setup(1_000);

    s.client
        .forward_for_args(&s.from, &s.token.address, &s.to, &250);

    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.from.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.contract_id.clone(),
                    Symbol::new(&s.env, "forward_for_args"),
                    (
                        symbol_short!("forw_args"),
                        s.token.address.clone(),
                        s.to.clone(),
                        250_i128,
                    )
                        .into_val(&s.env),
                )),
                sub_invocations: std::vec![AuthorizedInvocation {
                    function: AuthorizedFunction::Contract((
                        s.token.address.clone(),
                        symbol_short!("transfer"),
                        (s.from.clone(), s.to.clone(), 250_i128).into_val(&s.env),
                    )),
                    sub_invocations: std::vec![],
                }],
            }
        )]
    );

    assert_eq!(s.token.balance(&s.from), 750);
    assert_eq!(s.token.balance(&s.to), 250);
}

#[test]
fn chain_call_creates_three_level_sub_invocation_tree() {
    let s = setup(1_000);
    let relay_id = s.env.register(Forwarder, ());

    s.client
        .chain_call(&s.from, &relay_id, &s.token.address, &s.to, &300);

    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.from.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.contract_id.clone(),
                    Symbol::new(&s.env, "chain_call"),
                    (
                        s.from.clone(),
                        relay_id.clone(),
                        s.token.address.clone(),
                        s.to.clone(),
                        300_i128,
                    )
                        .into_val(&s.env),
                )),
                sub_invocations: std::vec![AuthorizedInvocation {
                    function: AuthorizedFunction::Contract((
                        relay_id.clone(),
                        Symbol::new(&s.env, "chain_step"),
                        (
                            s.from.clone(),
                            s.token.address.clone(),
                            s.to.clone(),
                            300_i128,
                        )
                            .into_val(&s.env),
                    )),
                    sub_invocations: std::vec![AuthorizedInvocation {
                        function: AuthorizedFunction::Contract((
                            s.token.address.clone(),
                            symbol_short!("transfer"),
                            (s.from.clone(), s.to.clone(), 300_i128).into_val(&s.env),
                        )),
                        sub_invocations: std::vec![],
                    }],
                }],
            }
        )]
    );

    assert_eq!(s.token.balance(&s.from), 700);
    assert_eq!(s.token.balance(&s.to), 300);
}

#[test]
fn dual_depth_auth_records_same_address_at_two_depths() {
    let s = setup(1_000);
    let sub_id = s.env.register(Forwarder, ());

    s.client.dual_depth_auth(&s.from, &sub_id, &500);

    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.from.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.contract_id.clone(),
                    Symbol::new(&s.env, "dual_depth_auth"),
                    (s.from.clone(), sub_id.clone(), 500_i128).into_val(&s.env),
                )),
                sub_invocations: std::vec![AuthorizedInvocation {
                    function: AuthorizedFunction::Contract((
                        sub_id.clone(),
                        Symbol::new(&s.env, "inner_action"),
                        (s.from.clone(), 500_i128).into_val(&s.env),
                    )),
                    sub_invocations: std::vec![],
                }],
            }
        )]
    );
}

#[test]
fn authorize_as_current_contract_delegates_to_relay() {
    let s = setup(1_000);
    let relay_id = s.env.register(Forwarder, ());

    // Mint tokens directly to the calling contract (Forwarder)
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.contract_id, &500);

    s.client
        .contract_transfer(&s.from, &relay_id, &s.token.address, &s.to, &150);

    assert_eq!(
        s.env.auths(),
        std::vec![(
            s.from.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.contract_id.clone(),
                    Symbol::new(&s.env, "contract_transfer"),
                    (
                        s.from.clone(),
                        relay_id.clone(),
                        s.token.address.clone(),
                        s.to.clone(),
                        150_i128,
                    )
                        .into_val(&s.env),
                )),
                sub_invocations: std::vec![],
            }
        )]
    );

    assert_eq!(s.token.balance(&s.contract_id), 350);
    assert_eq!(s.token.balance(&s.to), 150);
}

#[test]
fn custom_account_authorizes_via_check_auth() {
    let s = setup(1_000);

    let custom_acc = s.env.register(CustomAccount, ());
    StellarAssetClient::new(&s.env, &s.token.address).mint(&custom_acc, &600);

    s.client.forward(&custom_acc, &s.token.address, &s.to, &200);

    assert_eq!(
        s.env.auths(),
        std::vec![(
            custom_acc.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    s.contract_id.clone(),
                    symbol_short!("forward"),
                    (
                        custom_acc.clone(),
                        s.token.address.clone(),
                        s.to.clone(),
                        200_i128,
                    )
                        .into_val(&s.env),
                )),
                sub_invocations: std::vec![AuthorizedInvocation {
                    function: AuthorizedFunction::Contract((
                        s.token.address.clone(),
                        symbol_short!("transfer"),
                        (custom_acc.clone(), s.to.clone(), 200_i128).into_val(&s.env),
                    )),
                    sub_invocations: std::vec![],
                }],
            }
        )]
    );

    assert_eq!(s.token.balance(&custom_acc), 400);
    assert_eq!(s.token.balance(&s.to), 200);
}

#[test]
fn custom_account_verifies_valid_ed25519_signature() {
    use ed25519_dalek::{Signer, SigningKey};

    let env = Env::default();
    let custom_acc = env.register(CustomAccount, ());
    let client = CustomAccountClient::new(&env, &custom_acc);

    let signing_key = SigningKey::from_bytes(&[7u8; 32]);
    let verifying_key = signing_key.verifying_key();
    let pubkey_bytes = BytesN::from_array(&env, verifying_key.as_bytes());
    client.init_account(&pubkey_bytes);
    assert_eq!(client.account_signer(), pubkey_bytes);

    let payload = [42u8; 32];
    let payload_hash = BytesN::from_array(&env, &payload);
    let sig = signing_key.sign(&payload);
    let sig_bytes = BytesN::from_array(&env, &sig.to_bytes());

    let ctx = Context::Contract(ContractContext {
        contract: custom_acc.clone(),
        fn_name: symbol_short!("forward"),
        args: vec![&env],
    });
    let contexts = vec![&env, ctx];

    let res = env.try_invoke_contract_check_auth::<AccountError>(
        &custom_acc,
        &payload_hash,
        AccountSignature::Single(sig_bytes).into_val(&env),
        &contexts,
    );
    assert!(
        res.is_ok(),
        "valid Ed25519 signature must pass __check_auth"
    );
}

#[test]
fn custom_account_rejects_uninitialized_and_empty_contexts() {
    let env = Env::default();
    let custom_acc = env.register(CustomAccount, ());
    let payload_hash = BytesN::from_array(&env, &[9u8; 32]);
    let dummy_sig = BytesN::from_array(&env, &[0u8; 64]);

    // Empty auth contexts must fail with EmptyAuthContexts
    let empty_contexts: Vec<Context> = vec![&env];
    let res_empty = env.try_invoke_contract_check_auth::<AccountError>(
        &custom_acc,
        &payload_hash,
        AccountSignature::Single(dummy_sig.clone()).into_val(&env),
        &empty_contexts,
    );
    assert_eq!(res_empty, Err(Ok(AccountError::EmptyAuthContexts)));

    // Uninitialized account with non-empty context must fail with NotInitialized
    let ctx = Context::Contract(ContractContext {
        contract: custom_acc.clone(),
        fn_name: symbol_short!("forward"),
        args: vec![&env],
    });
    let contexts = vec![&env, ctx];
    let res_uninit = env.try_invoke_contract_check_auth::<AccountError>(
        &custom_acc,
        &payload_hash,
        AccountSignature::Single(dummy_sig).into_val(&env),
        &contexts,
    );
    assert_eq!(res_uninit, Err(Ok(AccountError::NotInitialized)));
}

#[test]
fn custom_account_rejects_invalid_ed25519_signature() {
    use ed25519_dalek::{Signer, SigningKey};

    let env = Env::default();
    let custom_acc = env.register(CustomAccount, ());
    let client = CustomAccountClient::new(&env, &custom_acc);

    let owner_key = SigningKey::from_bytes(&[11u8; 32]);
    let wrong_key = SigningKey::from_bytes(&[99u8; 32]);
    client.init_account(&BytesN::from_array(
        &env,
        owner_key.verifying_key().as_bytes(),
    ));

    let payload = [55u8; 32];
    let payload_hash = BytesN::from_array(&env, &payload);
    let bad_sig = wrong_key.sign(&payload);
    let bad_sig_bytes = BytesN::from_array(&env, &bad_sig.to_bytes());

    let ctx = Context::Contract(ContractContext {
        contract: custom_acc.clone(),
        fn_name: symbol_short!("forward"),
        args: vec![&env],
    });
    let contexts = vec![&env, ctx];

    let res = env.try_invoke_contract_check_auth::<AccountError>(
        &custom_acc,
        &payload_hash,
        AccountSignature::Single(bad_sig_bytes).into_val(&env),
        &contexts,
    );
    assert!(res.is_err(), "signature from wrong key must be rejected");
}

#[test]
fn custom_account_multisig_2_of_3_verifies_and_rejects_adversarial_inputs() {
    use ed25519_dalek::{Signer, SigningKey};

    let env = Env::default();
    let custom_acc = env.register(CustomAccount, ());
    let client = CustomAccountClient::new(&env, &custom_acc);

    let k0 = SigningKey::from_bytes(&[1u8; 32]);
    let k1 = SigningKey::from_bytes(&[2u8; 32]);
    let k2 = SigningKey::from_bytes(&[3u8; 32]);
    let signers = vec![
        &env,
        BytesN::from_array(&env, k0.verifying_key().as_bytes()),
        BytesN::from_array(&env, k1.verifying_key().as_bytes()),
        BytesN::from_array(&env, k2.verifying_key().as_bytes()),
    ];
    client.init_multisig(&signers, &2);
    assert_eq!(client.account_threshold(), 2);
    assert_eq!(client.account_signers().len(), 3);

    let payload = [77u8; 32];
    let payload_hash = BytesN::from_array(&env, &payload);
    let sig0 = BytesN::from_array(&env, &k0.sign(&payload).to_bytes());
    let sig2 = BytesN::from_array(&env, &k2.sign(&payload).to_bytes());

    let contexts = vec![
        &env,
        Context::Contract(ContractContext {
            contract: custom_acc.clone(),
            fn_name: symbol_short!("forward"),
            args: vec![&env],
        }),
    ];

    // 1. Valid 2-of-3 passes
    let valid_sigs = AccountSignature::Multisig(vec![
        &env,
        SignerSignature {
            signer_index: 0,
            signature: sig0.clone(),
        },
        SignerSignature {
            signer_index: 2,
            signature: sig2,
        },
    ]);
    assert!(
        env.try_invoke_contract_check_auth::<AccountError>(
            &custom_acc,
            &payload_hash,
            valid_sigs.into_val(&env),
            &contexts,
        )
        .is_ok()
    );

    // 2. Below threshold (1-of-3) fails with InvalidThreshold
    let below_threshold = AccountSignature::Multisig(vec![
        &env,
        SignerSignature {
            signer_index: 0,
            signature: sig0.clone(),
        },
    ]);
    assert_eq!(
        env.try_invoke_contract_check_auth::<AccountError>(
            &custom_acc,
            &payload_hash,
            below_threshold.into_val(&env),
            &contexts,
        ),
        Err(Ok(AccountError::InvalidThreshold))
    );

    // 3. Duplicate signer index (0 twice) fails with DuplicateSigner
    let dup_sigs = AccountSignature::Multisig(vec![
        &env,
        SignerSignature {
            signer_index: 0,
            signature: sig0.clone(),
        },
        SignerSignature {
            signer_index: 0,
            signature: sig0.clone(),
        },
    ]);
    assert_eq!(
        env.try_invoke_contract_check_auth::<AccountError>(
            &custom_acc,
            &payload_hash,
            dup_sigs.into_val(&env),
            &contexts,
        ),
        Err(Ok(AccountError::DuplicateSigner))
    );

    // 4. Out-of-bounds signer index fails with InvalidSigner
    let bad_idx = AccountSignature::Multisig(vec![
        &env,
        SignerSignature {
            signer_index: 0,
            signature: sig0.clone(),
        },
        SignerSignature {
            signer_index: 9,
            signature: sig0,
        },
    ]);
    assert_eq!(
        env.try_invoke_contract_check_auth::<AccountError>(
            &custom_acc,
            &payload_hash,
            bad_idx.into_val(&env),
            &contexts,
        ),
        Err(Ok(AccountError::InvalidSigner))
    );
}

#[test]
fn swap_atomic_two_parties_records_dual_root_auth_trees() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let sac_a = env.register_stellar_asset_contract_v2(admin.clone());
    let sac_b = env.register_stellar_asset_contract_v2(admin);
    let token_a = TokenClient::new(&env, &sac_a.address());
    let token_b = TokenClient::new(&env, &sac_b.address());

    let user_a = Address::generate(&env);
    let user_b = Address::generate(&env);
    StellarAssetClient::new(&env, &sac_a.address()).mint(&user_a, &1_000);
    StellarAssetClient::new(&env, &sac_b.address()).mint(&user_b, &500);

    let contract_id = env.register(Forwarder, ());
    let client = ForwarderClient::new(&env, &contract_id);

    client.swap(
        &user_a,
        &sac_a.address(),
        &400,
        &user_b,
        &sac_b.address(),
        &200,
    );

    let auths = env.auths();
    assert_eq!(auths.len(), 2);
    assert_eq!(token_a.balance(&user_a), 600);
    assert_eq!(token_a.balance(&user_b), 400);
    assert_eq!(token_b.balance(&user_b), 300);
    assert_eq!(token_b.balance(&user_a), 200);
}

#[test]
#[should_panic]
fn swap_fails_without_second_party_auth() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let sac_a = env.register_stellar_asset_contract_v2(admin.clone());
    let sac_b = env.register_stellar_asset_contract_v2(admin);
    let user_a = Address::generate(&env);
    let user_b = Address::generate(&env);
    StellarAssetClient::new(&env, &sac_a.address()).mint(&user_a, &1_000);
    StellarAssetClient::new(&env, &sac_b.address()).mint(&user_b, &500);

    let contract_id = env.register(Forwarder, ());
    let client = ForwarderClient::new(&env, &contract_id);

    // Clear auths -> missing both parties' signatures must panic
    env.set_auths(&[]);
    client.swap(
        &user_a,
        &sac_a.address(),
        &400,
        &user_b,
        &sac_b.address(),
        &200,
    );
}
