#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::{
    Address, Bytes, BytesN, Duration, Env, I256, IntoVal, Map, String, Symbol, Timepoint, U256,
    Vec,
    testutils::{Address as _, Events},
    vec,
};

fn setup(env: &Env) -> (ValuesContractClient<'_>, Address) {
    let contract_id = env.register(ValuesContract, ());
    let client = ValuesContractClient::new(env, &contract_id);
    (client, contract_id)
}

#[test]
fn test_echo_nested_vec() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let inner1 = vec![
        &env,
        String::from_str(&env, "alpha"),
        String::from_str(&env, "beta"),
    ];
    let inner2 = vec![&env, String::from_str(&env, "gamma")];
    let val: Vec<Vec<String>> = vec![&env, inner1, inner2];

    let result = client.echo_nested_vec(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "nested_vec"),
                    tag,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_nested_map() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let mut inner = Map::new(&env);
    inner.set(String::from_str(&env, "item1"), 100_i128);
    inner.set(String::from_str(&env, "item2"), -50_i128);

    let mut val = Map::new(&env);
    val.set(Symbol::new(&env, "vault"), inner);

    let result = client.echo_nested_map(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "nested_map"),
                    tag,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_tuple() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");
    let addr = Address::generate(&env);

    let val = (addr, Symbol::new(&env, "TUPLE"), 123456789_i128, true);

    let result = client.echo_tuple(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "tuple"),
                    tag,
                    true,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_option_some() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let some_val = Some(String::from_str(&env, "hello_option"));
    let res_some = client.echo_option(&tag, &some_val);
    assert_eq!(res_some, some_val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "option"),
                    tag,
                )
                    .into_val(&env),
                some_val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_option_none() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let none_val: Option<String> = None;
    let res_none = client.echo_option(&tag, &none_val);
    assert_eq!(res_none, none_val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "option"),
                    tag,
                )
                    .into_val(&env),
                none_val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_enum() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");
    let addr = Address::generate(&env);

    // 1. Empty variant
    let v1 = CustomEnum::Empty;
    assert_eq!(client.echo_enum(&tag, &v1), v1);
    assert_eq!(
        env.events().all(),
        vec![
            &env,
            (
                contract_id.clone(),
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "enum"),
                    tag.clone()
                )
                    .into_val(&env),
                v1.into_val(&env),
            )
        ]
    );

    // 2. Value variant
    let v2 = CustomEnum::Value(999);
    assert_eq!(client.echo_enum(&tag, &v2), v2);
    assert_eq!(
        env.events().all(),
        vec![
            &env,
            (
                contract_id.clone(),
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "enum"),
                    tag.clone()
                )
                    .into_val(&env),
                v2.into_val(&env),
            )
        ]
    );

    // 3. Pair variant
    let v3 = CustomEnum::Pair(String::from_str(&env, "pair_str"), -777_i128);
    assert_eq!(client.echo_enum(&tag, &v3), v3);
    assert_eq!(
        env.events().all(),
        vec![
            &env,
            (
                contract_id.clone(),
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "enum"),
                    tag.clone()
                )
                    .into_val(&env),
                v3.into_val(&env),
            )
        ]
    );

    // 4. Record variant
    let v4 = CustomEnum::Record(Symbol::new(&env, "rec_key"), addr);
    assert_eq!(client.echo_enum(&tag, &v4), v4);
    assert_eq!(
        env.events().all(),
        vec![
            &env,
            (
                contract_id,
                (Symbol::new(&env, "values"), Symbol::new(&env, "enum"), tag).into_val(&env),
                v4.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_bytes() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = Bytes::from_slice(&env, b"soroban binary payload");
    let result = client.echo_bytes(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (Symbol::new(&env, "values"), Symbol::new(&env, "bytes"), tag,).into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_bytes_n() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let raw = [77u8; 32];
    let val = BytesN::from_array(&env, &raw);
    let result = client.echo_bytes_n(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "bytes_n"),
                    tag,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_string() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = String::from_str(&env, "Soroban Clear Sign Kit String");
    let result = client.echo_string(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "string"),
                    tag,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_symbol() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = Symbol::new(&env, "SYMBOL_VAL");
    let result = client.echo_symbol(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "symbol"),
                    tag,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_address() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = Address::generate(&env);
    let result = client.echo_address(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "address"),
                    tag,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_i128() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = -9876543210123456789_i128;
    let result = client.echo_i128(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (Symbol::new(&env, "values"), Symbol::new(&env, "i128"), tag).into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_u128() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = 12345678901234567890_u128;
    let result = client.echo_u128(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (Symbol::new(&env, "values"), Symbol::new(&env, "u128"), tag).into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_i256() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = I256::from_i128(&env, -8888888888888888888_i128);
    let result = client.echo_i256(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (Symbol::new(&env, "values"), Symbol::new(&env, "i256"), tag).into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_u256() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = U256::from_u128(&env, 7777777777777777777_u128);
    let result = client.echo_u256(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (Symbol::new(&env, "values"), Symbol::new(&env, "u256"), tag).into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_duration() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = Duration::from_seconds(&env, 86400);
    let result = client.echo_duration(&tag, &val);
    assert_eq!(result, val);
    assert_eq!(result.to_seconds(), 86400);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "duration"),
                    tag,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_timepoint() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = Timepoint::from_unix(&env, 1710000000);
    let result = client.echo_timepoint(&tag, &val);
    assert_eq!(result, val);
    assert_eq!(result.to_unix(), 1710000000);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "timepoint"),
                    tag,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_echo_struct() {
    let env = Env::default();
    let (client, contract_id) = setup(&env);
    let tag = Symbol::new(&env, "test_tag");

    let val = CustomStruct {
        id: 42,
        name: String::from_str(&env, "CustomStructName"),
        payload: Bytes::from_slice(&env, b"payload_bytes"),
    };

    let result = client.echo_struct(&tag, &val);
    assert_eq!(result, val);

    let events = env.events().all();
    assert_eq!(
        events,
        vec![
            &env,
            (
                contract_id,
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "struct"),
                    tag,
                    42u32,
                )
                    .into_val(&env),
                val.into_val(&env),
            )
        ]
    );
}

#[test]
fn test_check_value_ok_and_errors() {
    let env = Env::default();
    let (client, _contract_id) = setup(&env);

    assert_eq!(client.try_check_value(&0), Ok(Ok(0)));
    assert_eq!(client.try_check_value(&500), Ok(Ok(500)));
    assert_eq!(client.try_check_value(&1_000), Ok(Ok(1_000)));
    assert_eq!(
        client.try_check_value(&-1),
        Err(Ok(ValuesError::InvalidValue))
    );
    assert_eq!(
        client.try_check_value(&1_001),
        Err(Ok(ValuesError::ThresholdExceeded))
    );
}

#[test]
fn test_guarded_mutation_ok_emits_event_and_errors_emit_nothing() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, contract_id) = setup(&env);
    let caller = Address::generate(&env);

    assert_eq!(client.try_guarded_mutation(&caller, &250), Ok(Ok(250)));
    assert_eq!(
        env.events().all(),
        vec![
            &env,
            (
                contract_id.clone(),
                (
                    Symbol::new(&env, "values"),
                    Symbol::new(&env, "result_ok"),
                    caller.clone(),
                )
                    .into_val(&env),
                250_i128.into_val(&env),
            )
        ]
    );

    assert_eq!(
        client.try_guarded_mutation(&caller, &0),
        Err(Ok(ValuesError::OperationForbidden))
    );
    assert!(env.events().all().events().is_empty());

    assert_eq!(
        client.try_guarded_mutation(&caller, &-5),
        Err(Ok(ValuesError::InvalidValue))
    );
    assert!(env.events().all().events().is_empty());

    assert_eq!(
        client.try_guarded_mutation(&caller, &2_000),
        Err(Ok(ValuesError::ThresholdExceeded))
    );
    assert!(env.events().all().events().is_empty());
}

#[test]
#[should_panic]
fn test_guarded_mutation_requires_caller_auth() {
    let env = Env::default();
    let (client, _contract_id) = setup(&env);
    let caller = Address::generate(&env);
    let _ = client.guarded_mutation(&caller, &100);
}

// Real P-256 (secp256r1) test vector from the Soroban host crypto tests:
// SEC-1 uncompressed public key, SHA-256 message digest and `r || s` signature.
const SECP256R1_PUBLIC_KEY: &str = "04e424dc61d4bb3cb7ef4344a7f8957a0c5134e16f7a67c074f82e6e12f49abf3c970eed7aa2bc48651545949de1dddaf0127e5965ac85d1243d6f60e7dfaee927";
const SECP256R1_MSG_HASH: &str = "d1b8ef21eb4182ee270638061063a3f3c16c114e33937f69fb232cc833965a94";
const SECP256R1_SIGNATURE: &str = "bf96b99aa49c705c910be33142017c642ff540c76349b9dab72f981fd9347f4f17c55095819089c2e03b9cd415abdf12444e323075d98f31920b9e0f57ec871c";
// Same signature with the final `s` byte flipped.
const SECP256R1_CORRUPTED_SIGNATURE: &str = "bf96b99aa49c705c910be33142017c642ff540c76349b9dab72f981fd9347f4f17c55095819089c2e03b9cd415abdf12444e323075d98f31920b9e0f57ec871d";
// A different, valid P-256 point (the curve generator), so verification fails on the
// cryptographic check rather than on point decoding.
const SECP256R1_OTHER_PUBLIC_KEY: &str = "046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5";

fn bytes_n<const N: usize>(env: &Env, hex: &str) -> BytesN<N> {
    assert_eq!(hex.len(), N * 2);
    let mut out = [0u8; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    BytesN::from_array(env, &out)
}

#[test]
fn test_verify_secp256r1_valid_signature() {
    let env = Env::default();
    let (client, _contract_id) = setup(&env);
    let public_key = bytes_n::<65>(&env, SECP256R1_PUBLIC_KEY);
    let msg_hash = bytes_n::<32>(&env, SECP256R1_MSG_HASH);
    let signature = bytes_n::<64>(&env, SECP256R1_SIGNATURE);

    assert!(client.verify_secp256r1(&public_key, &msg_hash, &signature));
}

#[test]
fn test_verify_secp256r1_rejects_corrupted_signature() {
    let env = Env::default();
    let (client, _contract_id) = setup(&env);
    let public_key = bytes_n::<65>(&env, SECP256R1_PUBLIC_KEY);
    let msg_hash = bytes_n::<32>(&env, SECP256R1_MSG_HASH);
    let corrupted = bytes_n::<64>(&env, SECP256R1_CORRUPTED_SIGNATURE);

    assert!(
        client
            .try_verify_secp256r1(&public_key, &msg_hash, &corrupted)
            .is_err()
    );
}

#[test]
fn test_verify_secp256r1_rejects_mismatched_key() {
    let env = Env::default();
    let (client, _contract_id) = setup(&env);
    let other_key = bytes_n::<65>(&env, SECP256R1_OTHER_PUBLIC_KEY);
    let msg_hash = bytes_n::<32>(&env, SECP256R1_MSG_HASH);
    let signature = bytes_n::<64>(&env, SECP256R1_SIGNATURE);

    assert!(
        client
            .try_verify_secp256r1(&other_key, &msg_hash, &signature)
            .is_err()
    );
}

#[test]
fn test_verify_secp256r1_rejects_tampered_msg_hash() {
    let env = Env::default();
    let (client, _contract_id) = setup(&env);
    let public_key = bytes_n::<65>(&env, SECP256R1_PUBLIC_KEY);
    let mut raw = bytes_n::<32>(&env, SECP256R1_MSG_HASH).to_array();
    raw[31] ^= 0x01;
    let tampered = BytesN::from_array(&env, &raw);
    let signature = bytes_n::<64>(&env, SECP256R1_SIGNATURE);

    assert!(
        client
            .try_verify_secp256r1(&public_key, &tampered, &signature)
            .is_err()
    );
}
