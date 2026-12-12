//! Versioned, reproducible test fixture generator for SCSK-Contracts.
//!
//! Generates deterministic transaction envelopes, authorization entries, expected events,
//! and human-readable summaries for each scenario, updating `fixtures/manifest.json`.

extern crate std;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::string::{String, ToString};
use std::vec::Vec;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use soroban_sdk::testutils::{
    Address as _, AuthorizedFunction, AuthorizedInvocation, EnvTestConfig, Events as _,
};
use soroban_sdk::token::{StellarAssetClient, TokenClient};
use soroban_sdk::xdr::{
    AccountId, AlphaNum4, Asset, AssetCode4, BytesM, ChangeTrustAsset, ChangeTrustOp,
    ContractEvent, ContractEventBody, ContractExecutable, ContractId, ContractIdPreimage,
    ContractIdPreimageFromAddress, CreateContractArgsV2, Duration as XdrDuration,
    FeeBumpTransaction, FeeBumpTransactionEnvelope, FeeBumpTransactionExt,
    FeeBumpTransactionInnerTx, Hash, HostFunction, Int128Parts, Int256Parts, InvokeContractArgs,
    InvokeHostFunctionOp, LedgerBounds, Limits, Memo, MuxedAccount, MuxedAccountMed25519,
    Operation, OperationBody, PaymentOp, Preconditions, PreconditionsV2, PublicKey, ReadXdr,
    ScAddress, ScBytes, ScString, ScSymbol, ScVal, ScVec, SequenceNumber,
    SorobanAddressCredentials, SorobanAuthorizationEntry, SorobanAuthorizedFunction,
    SorobanAuthorizedInvocation, SorobanCredentials, TimeBounds, TimePoint, Transaction,
    TransactionEnvelope, TransactionExt, TransactionV1Envelope, UInt128Parts, UInt256Parts,
    Uint256, VecM, WriteXdr,
};
use soroban_sdk::{
    Address, Bytes, BytesN, Env, I256, IntoVal, Map, String as SorobanString, Symbol, TryFromVal,
    Val, symbol_short, vec,
};

use crate::{CustomAccount, CustomAccountClient, Forwarder, ForwarderClient, Meta, Mode};

#[allow(dead_code)]
#[path = "../../risky/src/contract.rs"]
mod risky_contract;
#[allow(dead_code)]
#[path = "../../token/src/contract.rs"]
mod token_contract;
#[allow(dead_code)]
#[path = "../../values/src/contract.rs"]
mod values_contract;

use risky_contract::{RiskyContract, RiskyContractClient};
use token_contract::{Token, TokenClient as Sep41TokenClient};
use values_contract::{CustomStruct, ValuesContract, ValuesContractClient};

const DUMMY_UPGRADE_WASM: &[u8] = include_bytes!("../../risky/test_fixtures/dummy_upgrade.wasm");

fn dummy_upgrade_wasm_hash() -> [u8; 32] {
    let digest = Sha256::digest(DUMMY_UPGRADE_WASM);
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&digest);
    hash
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ScenarioFixture {
    pub scenario_id: String,
    pub name: String,
    pub description: String,
    pub tx_envelope_xdr: String,
    pub auth_entries: Vec<AuthEntryFixture>,
    pub expected_events: Vec<EventFixture>,
    pub expected_summary: ExpectedSummary,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct AuthEntryFixture {
    pub address: String,
    pub credentials_type: String,
    pub root_invocation: InvocationFixture,
    pub entry_xdr: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct InvocationFixture {
    pub contract: String,
    pub function: String,
    pub args: Vec<serde_json::Value>,
    pub sub_invocations: Vec<InvocationFixture>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct EventFixture {
    pub contract: String,
    pub topics: Vec<serde_json::Value>,
    pub data: serde_json::Value,
    pub event_xdr: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ExpectedSummary {
    pub intent: String,
    pub call_stack: Vec<String>,
    pub authorizers: Vec<AuthorizerSummary>,
    pub state_effects: Vec<String>,
    pub risk_level: String,
    pub warnings: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct AuthorizerSummary {
    pub address: String,
    pub scope: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub schema_version: String,
    pub files: BTreeMap<String, ManifestFileEntry>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ManifestFileEntry {
    pub sha256: String,
    pub scenario_id: String,
    pub description: String,
}

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .canonicalize()
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures"))
}

fn format_address(addr: &Address) -> String {
    let s = addr.to_string();
    let mut buf = [0u8; 128];
    let len = s.len() as usize;
    s.copy_into_slice(&mut buf[..len]);
    String::from_utf8(buf[..len].to_vec()).expect("valid utf8 address")
}

fn scval_to_json(val: &ScVal) -> serde_json::Value {
    match val {
        ScVal::Bool(b) => serde_json::json!(b),
        ScVal::Void => serde_json::json!(null),
        ScVal::U32(n) => serde_json::json!(n),
        ScVal::I32(n) => serde_json::json!(n),
        ScVal::U64(n) => serde_json::json!(n.to_string()),
        ScVal::I64(n) => serde_json::json!(n.to_string()),
        ScVal::Timepoint(t) => serde_json::json!(t.0.to_string()),
        ScVal::Duration(d) => serde_json::json!(d.0.to_string()),
        ScVal::U128(parts) => {
            let v = ((parts.hi as u128) << 64) | (parts.lo as u128);
            serde_json::json!(v.to_string())
        }
        ScVal::I128(parts) => {
            let v = ((parts.hi as i128) << 64) | (parts.lo as i128);
            serde_json::json!(v.to_string())
        }
        ScVal::U256(parts) => serde_json::json!(std::format!(
            "u256:0x{:016x}{:016x}{:016x}{:016x}",
            parts.hi_hi,
            parts.hi_lo,
            parts.lo_hi,
            parts.lo_lo
        )),
        ScVal::I256(parts) => serde_json::json!(std::format!(
            "i256:0x{:016x}{:016x}{:016x}{:016x}",
            parts.hi_hi as u64,
            parts.hi_lo,
            parts.lo_hi,
            parts.lo_lo
        )),
        ScVal::Bytes(b) => serde_json::json!(hex::encode(b.as_slice())),
        ScVal::String(s) => serde_json::json!(s.to_utf8_string_lossy()),
        ScVal::Symbol(s) => serde_json::json!(s.to_utf8_string_lossy()),
        ScVal::Vec(Some(v)) => {
            let items: Vec<serde_json::Value> = v.iter().map(scval_to_json).collect();
            serde_json::json!(items)
        }
        ScVal::Vec(None) => serde_json::json!([]),
        ScVal::Map(Some(m)) => {
            let entries: Vec<serde_json::Value> = m
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "key": scval_to_json(&e.key),
                        "val": scval_to_json(&e.val),
                    })
                })
                .collect();
            serde_json::json!(entries)
        }
        ScVal::Map(None) => serde_json::json!([]),
        ScVal::Error(err) => serde_json::json!({ "error": std::format!("{:?}", err) }),
        ScVal::Address(addr) => match addr {
            ScAddress::Account(acc) => {
                let bytes = match acc {
                    soroban_sdk::xdr::AccountId(
                        soroban_sdk::xdr::PublicKey::PublicKeyTypeEd25519(u),
                    ) => u.0,
                };
                serde_json::json!(std::format!("account:{}", hex::encode(bytes)))
            }
            ScAddress::Contract(ContractId(Hash(bytes))) => {
                serde_json::json!(std::format!("contract:{}", hex::encode(bytes)))
            }
            ScAddress::MuxedAccount(m) => serde_json::json!(std::format!("{:?}", m)),
            ScAddress::ClaimableBalance(c) => serde_json::json!(std::format!("{:?}", c)),
            _ => serde_json::json!(std::format!("{:?}", addr)),
        },
        _ => serde_json::json!(std::format!("{:?}", val)),
    }
}

fn to_scval<T: IntoVal<Env, Val>>(env: &Env, val: T) -> ScVal {
    let v: Val = val.into_val(env);
    ScVal::try_from_val(env, &v).expect("valid ScVal")
}

fn build_sc_address(env: &Env, addr: &Address) -> ScAddress {
    let sc_val = to_scval(env, addr.clone());
    match sc_val {
        ScVal::Address(sc_addr) => sc_addr,
        _ => panic!("expected ScVal::Address"),
    }
}

fn invocation_to_xdr(
    env: &Env,
    inv: &AuthorizedInvocation,
) -> (SorobanAuthorizedInvocation, InvocationFixture) {
    let AuthorizedFunction::Contract((contract_addr, fn_sym, args_val)) = &inv.function else {
        panic!("only contract invocations supported");
    };
    let contract_str = format_address(contract_addr);
    let fn_str = fn_sym.to_string();

    let sc_contract = build_sc_address(env, contract_addr);
    let val: Val = args_val.clone().into();
    let sc_args_val = ScVal::try_from_val(env, &val).expect("valid args ScVal");

    let sc_vec: ScVec = match sc_args_val {
        ScVal::Vec(Some(v)) => v,
        _ => soroban_sdk::xdr::ScVec(VecM::default()),
    };

    let args_json: Vec<serde_json::Value> = sc_vec.iter().map(scval_to_json).collect();

    let mut sub_xdrs = Vec::new();
    let mut sub_fixtures = Vec::new();
    for sub in &inv.sub_invocations {
        let (sub_xdr, sub_fix) = invocation_to_xdr(env, sub);
        sub_xdrs.push(sub_xdr);
        sub_fixtures.push(sub_fix);
    }

    let auth_inv = SorobanAuthorizedInvocation {
        function: SorobanAuthorizedFunction::ContractFn(InvokeContractArgs {
            contract_address: sc_contract,
            function_name: ScSymbol(fn_str.as_bytes().try_into().expect("valid symbol")),
            args: sc_vec.0,
        }),
        sub_invocations: sub_xdrs.try_into().expect("within sub_invocations limit"),
    };

    let fix = InvocationFixture {
        contract: contract_str,
        function: fn_str,
        args: args_json,
        sub_invocations: sub_fixtures,
    };

    (auth_inv, fix)
}

#[allow(clippy::too_many_arguments)]
fn build_fixture_with_host_function(
    scenario_id: &str,
    name: &str,
    description: &str,
    host_function: HostFunction,
    auth_entries_xdr: Vec<SorobanAuthorizationEntry>,
    auth_fixtures: Vec<AuthEntryFixture>,
    events: &[ContractEvent],
    summary: ExpectedSummary,
) -> ScenarioFixture {
    let op = Operation {
        source_account: None,
        body: OperationBody::InvokeHostFunction(InvokeHostFunctionOp {
            host_function,
            auth: auth_entries_xdr.try_into().expect("within auth limits"),
        }),
    };

    let tx = Transaction {
        source_account: MuxedAccount::Ed25519(Uint256([1u8; 32])),
        fee: 100,
        seq_num: SequenceNumber(1),
        cond: Preconditions::None,
        memo: Memo::None,
        operations: std::vec![op].try_into().expect("within ops limits"),
        ext: TransactionExt::V0,
    };

    let envelope = TransactionEnvelope::Tx(TransactionV1Envelope {
        tx,
        signatures: std::vec![].try_into().expect("empty signatures"),
    });

    let tx_envelope_xdr = envelope
        .to_xdr_base64(Limits::none())
        .expect("valid envelope XDR");

    let mut event_fixtures = Vec::new();
    for e in events {
        let contract_str = match &e.contract_id {
            Some(ContractId(Hash(bytes))) => hex::encode(bytes),
            None => "".to_string(),
        };

        let (topics_json, data_json) = match &e.body {
            ContractEventBody::V0(v0) => {
                let t: Vec<serde_json::Value> = v0.topics.iter().map(scval_to_json).collect();
                let d = scval_to_json(&v0.data);
                (t, d)
            }
        };

        let event_b64 = e.to_xdr_base64(Limits::none()).expect("valid event XDR");

        event_fixtures.push(EventFixture {
            contract: contract_str,
            topics: topics_json,
            data: data_json,
            event_xdr: event_b64,
        });
    }

    ScenarioFixture {
        scenario_id: scenario_id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        tx_envelope_xdr,
        auth_entries: auth_fixtures,
        expected_events: event_fixtures,
        expected_summary: summary,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_fixture(
    env: &Env,
    scenario_id: &str,
    name: &str,
    description: &str,
    contract_addr: &Address,
    fn_name: &str,
    args: Vec<ScVal>,
    auths: &[(Address, AuthorizedInvocation)],
    events: &[ContractEvent],
    summary: ExpectedSummary,
) -> ScenarioFixture {
    let mut auth_fixtures = Vec::new();
    let mut auth_entries_xdr: Vec<SorobanAuthorizationEntry> = Vec::new();

    for (addr, root_inv) in auths {
        let (root_xdr, root_fixture) = invocation_to_xdr(env, root_inv);
        let sc_addr = build_sc_address(env, addr);

        let entry = SorobanAuthorizationEntry {
            credentials: SorobanCredentials::Address(SorobanAddressCredentials {
                address: sc_addr,
                nonce: 0,
                signature_expiration_ledger: 1000,
                signature: ScVal::Void,
            }),
            root_invocation: root_xdr,
        };

        let entry_b64 = entry
            .to_xdr_base64(Limits::none())
            .expect("valid entry XDR");

        auth_entries_xdr.push(entry);
        auth_fixtures.push(AuthEntryFixture {
            address: format_address(addr),
            credentials_type: "address".to_string(),
            root_invocation: root_fixture,
            entry_xdr: entry_b64,
        });
    }

    let sc_contract = build_sc_address(env, contract_addr);
    let host_function = HostFunction::InvokeContract(InvokeContractArgs {
        contract_address: sc_contract,
        function_name: ScSymbol(fn_name.as_bytes().try_into().expect("valid symbol")),
        args: args.try_into().expect("within args limits"),
    });

    build_fixture_with_host_function(
        scenario_id,
        name,
        description,
        host_function,
        auth_entries_xdr,
        auth_fixtures,
        events,
        summary,
    )
}

fn create_env() -> Env {
    let mut env = Env::default();
    env.set_config(EnvTestConfig {
        capture_snapshot_at_drop: false,
    });
    env.mock_all_auths();
    env
}

struct TestContext {
    env: Env,
    contract_id: Address,
    client: ForwarderClient<'static>,
    token_addr: Address,
    _token_client: TokenClient<'static>,
    from: Address,
    to: Address,
}

fn setup_context() -> TestContext {
    let env = create_env();
    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin);
    let token_addr = sac.address();
    let token_client = TokenClient::new(&env, &token_addr);

    let from = Address::generate(&env);
    let to = Address::generate(&env);
    StellarAssetClient::new(&env, &token_addr).mint(&from, &10_000);

    let contract_id = env.register(Forwarder, ());
    let client = ForwarderClient::new(&env, &contract_id);

    TestContext {
        env,
        contract_id,
        client,
        token_addr,
        _token_client: token_client,
        from,
        to,
    }
}

pub fn generate_all_fixtures() -> (Vec<(String, ScenarioFixture)>, Manifest) {
    let mut scenarios = Vec::new();

    // 1. Standard require_auth
    {
        let ctx = setup_context();
        let amount = 250_i128;
        ctx.client
            .forward(&ctx.from, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent: std::format!(
                "Forward {} tokens from {} to {} via standard require_auth",
                amount,
                format_address(&ctx.from),
                format_address(&ctx.to)
            ),
            call_stack: std::vec![
                "Forwarder.forward(from, token, to, amount)".to_string(),
                "Token.transfer(from, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&ctx.from),
                scope: "Top-level invocation and downstream token transfer".to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Transfer {} tokens from sender balance to recipient balance",
                amount
            )],
            risk_level: "low".to_string(),
            warnings: std::vec![],
        };

        let fix = build_fixture(
            &ctx.env,
            "01_standard_require_auth",
            "Standard Authorization: require_auth",
            "Baseline Soroban authorization where caller authorizes top-level entry point and nested token transfer",
            &ctx.contract_id,
            "forward",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("01_standard_require_auth.json".to_string(), fix));
    }

    // 2. Custom args require_auth_for_args
    {
        let ctx = setup_context();
        let amount = 250_i128;
        ctx.client
            .forward_for_args(&ctx.from, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent: std::format!(
                "Forward {} tokens using decoupled require_auth_for_args authorization",
                amount
            ),
            call_stack: std::vec![
                "Forwarder.forward_for_args(from, token, to, amount)".to_string(),
                "Token.transfer(from, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&ctx.from),
                scope: "Custom parameters payload (forw_args, token, to, amount)".to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Transfer {} tokens from sender to recipient",
                amount
            )],
            risk_level: "low".to_string(),
            warnings: std::vec![],
        };

        let fix = build_fixture(
            &ctx.env,
            "02_custom_args_auth",
            "Custom Arguments Authorization: require_auth_for_args",
            "Decoupled authorization where checked authorization parameters differ from entry point parameters",
            &ctx.contract_id,
            "forward_for_args",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("02_custom_args_auth.json".to_string(), fix));
    }

    // 3. Three-level chain
    {
        let ctx = setup_context();
        let relay_id = ctx.env.register(Forwarder, ());
        let amount = 300_i128;
        ctx.client
            .chain_call(&ctx.from, &relay_id, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, relay_id.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent:
                "Cascading authorization through a 3-contract stack (Forwarder -> Relay -> Token)"
                    .to_string(),
            call_stack: std::vec![
                "Forwarder.chain_call(from, relay, token, to, amount)".to_string(),
                "Relay.chain_step(from, token, to, amount)".to_string(),
                "Token.transfer(from, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&ctx.from),
                scope: "Cascading authorization across depth 1, 2, and 3".to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Transfer {} tokens through intermediate relay contract",
                amount
            )],
            risk_level: "medium".to_string(),
            warnings: std::vec!["MULTI_CONTRACT_DELEGATION".to_string()],
        };

        let fix = build_fixture(
            &ctx.env,
            "03_three_level_chain",
            "3+ Level Sub-Invocation Chain",
            "Multi-contract call chain reaching depth 3 cascading authorization through intermediate contracts",
            &ctx.contract_id,
            "chain_call",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("03_three_level_chain.json".to_string(), fix));
    }

    // 4. Dual depth auth
    {
        let ctx = setup_context();
        let sub_id = ctx.env.register(Forwarder, ());
        let value = 500_i128;
        ctx.client.dual_depth_auth(&ctx.from, &sub_id, &value);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, sub_id.clone()),
            to_scval(&ctx.env, value),
        ];

        let summary = ExpectedSummary {
            intent: "Authorize distinct operations at Depth 1 and Depth 2 with identical address"
                .to_string(),
            call_stack: std::vec![
                "Forwarder.dual_depth_auth(user, sub_contract, value)".to_string(),
                "Forwarder.inner_action(user, value)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&ctx.from),
                scope: "Authorizes root call at Depth 1 and inner_action at Depth 2".to_string(),
            }],
            state_effects: std::vec![
                "Publish InnerEvent containing user address and value 500".to_string()
            ],
            risk_level: "low".to_string(),
            warnings: std::vec![],
        };

        let fix = build_fixture(
            &ctx.env,
            "04_dual_depth_auth",
            "Same Address at Multiple Depths",
            "The same address authorizing at two distinct levels of the invocation tree",
            &ctx.contract_id,
            "dual_depth_auth",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("04_dual_depth_auth.json".to_string(), fix));
    }

    // 5. Contract delegation (authorize_as_current_contract)
    {
        let ctx = setup_context();
        let relay_id = ctx.env.register(Forwarder, ());
        let amount = 150_i128;
        StellarAssetClient::new(&ctx.env, &ctx.token_addr).mint(&ctx.contract_id, &500);

        ctx.client
            .contract_transfer(&ctx.from, &relay_id, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, relay_id.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent: "Contract authorizes downstream operations on its own behalf via authorize_as_current_contract".to_string(),
            call_stack: std::vec![
                "Forwarder.contract_transfer(caller, relay, token, to, amount)".to_string(),
                "Relay.execute_transfer(spender, token, to, amount)".to_string(),
                "Token.transfer(spender, to, amount)".to_string(),
            ],
            authorizers: std::vec![
                AuthorizerSummary {
                    address: format_address(&ctx.from),
                    scope: "Caller authorizes root contract_transfer entry point only".to_string(),
                },
                AuthorizerSummary {
                    address: format_address(&ctx.contract_id),
                    scope: "Contract authorizes relay to spend contract tokens via authorize_as_current_contract".to_string(),
                },
            ],
            state_effects: std::vec![std::format!(
                "Debit {} tokens from Forwarder contract balance; credit recipient balance",
                amount
            )],
            risk_level: "review".to_string(),
            warnings: std::vec!["CONTRACT_AS_SPENDER".to_string()],
        };

        let fix = build_fixture(
            &ctx.env,
            "05_contract_delegation",
            "Contract-to-Contract Delegation",
            "Contract authorizes downstream calls on its own behalf using authorize_as_current_contract",
            &ctx.contract_id,
            "contract_transfer",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("05_contract_delegation.json".to_string(), fix));
    }

    // 6. Custom Smart Account Auth
    {
        let ctx = setup_context();
        let custom_acc = ctx.env.register(CustomAccount, ());
        let amount = 200_i128;
        StellarAssetClient::new(&ctx.env, &ctx.token_addr).mint(&custom_acc, &600);

        ctx.client
            .forward(&custom_acc, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, custom_acc.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent:
                "Forward tokens authorized by a custom smart account contract implementing __check_auth"
                    .to_string(),
            call_stack: std::vec![
                "CustomAccount.__check_auth(signature_payload, signatures, auth_contexts)"
                    .to_string(),
                "Forwarder.forward(custom_account, token, to, amount)".to_string(),
                "Token.transfer(custom_account, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&custom_acc),
                scope:
                    "Custom smart account contract validating signature payload via __check_auth"
                        .to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Debit {} tokens from custom account; credit {} to recipient",
                amount,
                amount
            )],
            risk_level: "low".to_string(),
            warnings: std::vec!["SMART_ACCOUNT_INVOCATION".to_string()],
        };

        let fix = build_fixture(
            &ctx.env,
            "06_custom_smart_account_auth",
            "Custom Smart Account Authorization",
            "Smart contract account implementing CustomAccountInterface (__check_auth) validating invocations",
            &ctx.contract_id,
            "forward",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("06_custom_smart_account_auth.json".to_string(), fix));
    }

    // 7. Forward with Meta and Mode
    {
        let ctx = setup_context();
        let meta = Meta {
            memo: SorobanString::from_str(&ctx.env, "invoice #42"),
            tags: vec![&ctx.env, symbol_short!("rent"), symbol_short!("monthly")],
        };
        let mode = Mode::Fast;
        let amount = 100_i128;

        ctx.client
            .forward_with_meta(&ctx.from, &ctx.token_addr, &ctx.to, &amount, &meta, &mode);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
            to_scval(&ctx.env, meta),
            to_scval(&ctx.env, mode),
        ];

        let summary = ExpectedSummary {
            intent: std::format!(
                "Forward {} tokens attaching rich metadata struct and execution mode enum",
                amount
            ),
            call_stack: std::vec![
                "Forwarder.forward_with_meta(from, token, to, amount, meta, mode)".to_string(),
                "Token.transfer(from, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&ctx.from),
                scope: "Top-level invocation with custom types and downstream transfer".to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Transfer {} tokens from sender to recipient with metadata memo and tags",
                amount
            )],
            risk_level: "low".to_string(),
            warnings: std::vec![],
        };

        let fix = build_fixture(
            &ctx.env,
            "07_forward_with_meta",
            "Forwarding with Custom Types (Struct & Enum)",
            "Forwards tokens carrying user-defined types (UDTs): a Meta struct and a Mode enum",
            &ctx.contract_id,
            "forward_with_meta",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("07_forward_with_meta.json".to_string(), fix));
    }

    // 8. SEP-41 Token: approve + transfer_from
    {
        let env = create_env();
        let admin = Address::generate(&env);
        let owner = Address::generate(&env);
        let spender = Address::generate(&env);
        let recipient = Address::generate(&env);

        let token_id = env.register(Token, ());
        let token_client = Sep41TokenClient::new(&env, &token_id);
        token_client.initialize(
            &admin,
            &7,
            &SorobanString::from_str(&env, "SCSK Token"),
            &SorobanString::from_str(&env, "SCSK"),
        );
        token_client.mint(&owner, &5_000);
        token_client.approve(&owner, &spender, &1_000, &500);

        let amount = 400_i128;
        token_client.transfer_from(&spender, &owner, &recipient, &amount);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![
            to_scval(&env, spender.clone()),
            to_scval(&env, owner.clone()),
            to_scval(&env, recipient.clone()),
            to_scval(&env, amount),
        ];

        let summary = ExpectedSummary {
            intent: std::format!(
                "Spender {} transfers {} SCSK from {} to {} using SEP-41 allowance",
                format_address(&spender),
                amount,
                format_address(&owner),
                format_address(&recipient)
            ),
            call_stack: std::vec!["Token.transfer_from(spender, from, to, amount)".to_string(),],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&spender),
                scope: "Spender authorizes delegated SEP-41 transfer_from".to_string(),
            }],
            state_effects: std::vec![
                std::format!(
                    "Debit {} tokens from owner balance; credit recipient balance",
                    amount
                ),
                std::format!("Reduce allowance by {} (1000 -> 600)", amount),
            ],
            risk_level: "low".to_string(),
            warnings: std::vec![],
        };

        let fix = build_fixture(
            &env,
            "08_sep41_transfer_from",
            "SEP-41 Token: Delegated transfer_from",
            "Reference SEP-41 token delegated transfer consuming prior allowance and emitting TransferWithAmountOnly event",
            &token_id,
            "transfer_from",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("08_sep41_transfer_from.json".to_string(), fix));
    }

    // 9. SEP-41 Token: Admin clawback on deauthorized account
    {
        let env = create_env();
        let admin = Address::generate(&env);
        let holder = Address::generate(&env);

        let token_id = env.register(Token, ());
        let token_client = Sep41TokenClient::new(&env, &token_id);
        token_client.initialize(
            &admin,
            &7,
            &SorobanString::from_str(&env, "SCSK Token"),
            &SorobanString::from_str(&env, "SCSK"),
        );
        token_client.mint(&holder, &2_000);
        token_client.set_authorized(&holder, &false);

        let amount = 750_i128;
        token_client.clawback(&holder, &amount);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![to_scval(&env, holder.clone()), to_scval(&env, amount)];

        let summary = ExpectedSummary {
            intent: std::format!(
                "Admin {} reclaims {} SCSK via clawback from deauthorized holder {}",
                format_address(&admin),
                amount,
                format_address(&holder)
            ),
            call_stack: std::vec!["Token.clawback(from, amount)".to_string()],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&admin),
                scope: "Token administrator authorizes forced clawback".to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Burn {} tokens directly from holder balance via admin clawback",
                amount
            )],
            risk_level: "review".to_string(),
            warnings: std::vec!["ADMIN_CLAWBACK".to_string()],
        };

        let fix = build_fixture(
            &env,
            "09_sep41_admin_clawback",
            "SEP-41 Token: Admin Clawback on Frozen Account",
            "Administrator executes SEP-41 clawback against a deauthorized account emitting a Clawback event",
            &token_id,
            "clawback",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("09_sep41_admin_clawback.json".to_string(), fix));
    }

    // 10. Risky Pattern: Unlimited Approval (i128::MAX)
    {
        let env = create_env();
        let admin = Address::generate(&env);
        let user = Address::generate(&env);
        let spender = Address::generate(&env);

        let token_id = env.register(Token, ());
        let token_client = Sep41TokenClient::new(&env, &token_id);
        token_client.initialize(
            &admin,
            &7,
            &SorobanString::from_str(&env, "SCSK Token"),
            &SorobanString::from_str(&env, "SCSK"),
        );

        let risky_id = env.register(RiskyContract, ());
        let risky_client = RiskyContractClient::new(&env, &risky_id);
        risky_client.init(&admin);

        let expiration_ledger = 10_000_u32;
        risky_client.unlimited_approve(&token_id, &user, &spender, &expiration_ledger);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![
            to_scval(&env, token_id.clone()),
            to_scval(&env, user.clone()),
            to_scval(&env, spender.clone()),
            to_scval(&env, expiration_ledger),
        ];

        let summary = ExpectedSummary {
            intent: "Grant unlimited (i128::MAX) token allowance via RiskyContract wrapper"
                .to_string(),
            call_stack: std::vec![
                "RiskyContract.unlimited_approve(token, from, spender, expiration_ledger)"
                    .to_string(),
                "Token.approve(from, spender, i128::MAX, expiration_ledger)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&user),
                scope: "Owner grants i128::MAX allowance to spender until ledger 10000".to_string(),
            }],
            state_effects: std::vec![
                "Set token allowance for spender to i128::MAX (unlimited drain risk)".to_string(),
            ],
            risk_level: "blocked".to_string(),
            warnings: std::vec!["UNLIMITED_APPROVAL".to_string()],
        };

        let fix = build_fixture(
            &env,
            "10_risky_unlimited_approve",
            "Risky Pattern: Unlimited Approval (i128::MAX)",
            "[TEST-ONLY] Grants i128::MAX allowance to trigger wallet UNLIMITED_APPROVAL warnings",
            &risky_id,
            "unlimited_approve",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("10_risky_unlimited_approve.json".to_string(), fix));
    }

    // 11. Risky Pattern: Single-Step Admin Transfer
    {
        let env = create_env();
        let admin = Address::generate(&env);
        let new_admin = Address::generate(&env);

        let risky_id = env.register(RiskyContract, ());
        let risky_client = RiskyContractClient::new(&env, &risky_id);
        risky_client.init(&admin);

        risky_client.set_admin(&new_admin);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![to_scval(&env, new_admin.clone())];

        let summary = ExpectedSummary {
            intent: "Transfer contract admin ownership in a single irreversible step".to_string(),
            call_stack: std::vec!["RiskyContract.set_admin(new_admin)".to_string()],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&admin),
                scope: "Current admin transfers control immediately without two-step acceptance"
                    .to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Overwrite contract admin to {}",
                format_address(&new_admin)
            )],
            risk_level: "blocked".to_string(),
            warnings: std::vec!["SINGLE_STEP_ADMIN_TRANSFER".to_string()],
        };

        let fix = build_fixture(
            &env,
            "11_risky_single_step_set_admin",
            "Risky Pattern: Single-Step Admin Transfer",
            "[TEST-ONLY] Immediate admin replacement without pending/accept confirmation",
            &risky_id,
            "set_admin",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("11_risky_single_step_set_admin.json".to_string(), fix));
    }

    // 12. Risky Pattern: In-Place WASM Bytecode Upgrade
    {
        let env = create_env();
        let admin = Address::generate(&env);

        let risky_id = env.register(RiskyContract, ());
        let risky_client = RiskyContractClient::new(&env, &risky_id);
        risky_client.init(&admin);

        let wasm = Bytes::from_slice(&env, DUMMY_UPGRADE_WASM);
        let wasm_hash: BytesN<32> = env.deployer().upload_contract_wasm(wasm);

        risky_client.upgrade(&wasm_hash);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![to_scval(&env, wasm_hash)];

        let summary = ExpectedSummary {
            intent: "Replace live contract WebAssembly bytecode in place".to_string(),
            call_stack: std::vec!["RiskyContract.upgrade(new_wasm_hash)".to_string()],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&admin),
                scope: "Admin authorizes in-place update_current_contract_wasm".to_string(),
            }],
            state_effects: std::vec![
                "Mutate contract instance executable bytecode to new Wasm hash".to_string(),
            ],
            risk_level: "blocked".to_string(),
            warnings: std::vec!["IN_PLACE_WASM_UPGRADE".to_string()],
        };

        let fix = build_fixture(
            &env,
            "12_risky_in_place_wasm_upgrade",
            "Risky Pattern: In-Place Bytecode Upgrade",
            "[TEST-ONLY] Replaces contract executable Wasm via update_current_contract_wasm",
            &risky_id,
            "upgrade",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("12_risky_in_place_wasm_upgrade.json".to_string(), fix));
    }

    // 13. Risky Pattern: Oversize Binary Payload Bounds Test
    {
        let env = create_env();
        let admin = Address::generate(&env);

        let risky_id = env.register(RiskyContract, ());
        let risky_client = RiskyContractClient::new(&env, &risky_id);
        risky_client.init(&admin);

        let raw = [0xabu8; 4096];
        let payload = Bytes::from_slice(&env, &raw);
        let len = risky_client.oversize_payload(&payload);
        assert_eq!(len, 4096);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![to_scval(&env, payload)];

        let summary = ExpectedSummary {
            intent: "Pass a 4096-byte binary argument payload to test decoder/UI bounds"
                .to_string(),
            call_stack: std::vec!["RiskyContract.oversize_payload(payload)".to_string()],
            authorizers: std::vec![],
            state_effects: std::vec![
                "Emit OversizePayloadProcessed event with payload_size = 4096".to_string(),
            ],
            risk_level: "medium".to_string(),
            warnings: std::vec!["OVERSIZE_PAYLOAD".to_string()],
        };

        let fix = build_fixture(
            &env,
            "13_risky_oversize_payload",
            "Risky Pattern: Oversize Argument Payload",
            "[TEST-ONLY] Exercises large binary ScVal payload decoding and hardware display bounds",
            &risky_id,
            "oversize_payload",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("13_risky_oversize_payload.json".to_string(), fix));
    }

    // 14. Values Contract: CustomStruct with 4-Topic Event
    {
        let env = create_env();
        let values_id = env.register(ValuesContract, ());
        let values_client = ValuesContractClient::new(&env, &values_id);

        let tag = Symbol::new(&env, "struct_fx");
        let val = CustomStruct {
            id: 42,
            name: SorobanString::from_str(&env, "ClearSignPayload"),
            payload: Bytes::from_slice(&env, b"scsk-v0.2"),
        };

        let echoed = values_client.echo_struct(&tag, &val);
        assert_eq!(echoed, val);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![to_scval(&env, tag), to_scval(&env, val)];

        let summary = ExpectedSummary {
            intent: "Echo a CustomStruct UDT and emit a 4-topic Soroban contract event".to_string(),
            call_stack: std::vec!["ValuesContract.echo_struct(tag, val)".to_string()],
            authorizers: std::vec![],
            state_effects: std::vec![
                "Publish 4-topic StructEvent (values, struct, struct_fx, 42)".to_string(),
            ],
            risk_level: "low".to_string(),
            warnings: std::vec![],
        };

        let fix = build_fixture(
            &env,
            "14_values_struct_four_topic_event",
            "Values & Events: Struct UDT and 4-Topic Event",
            "Exercises ScVal::Map struct encoding, dynamic Bytes, and 4-topic event indexing",
            &values_id,
            "echo_struct",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("14_values_struct_four_topic_event.json".to_string(), fix));
    }

    // 15. Values Contract: Nested Map and Negative i128
    {
        let env = create_env();
        let values_id = env.register(ValuesContract, ());
        let values_client = ValuesContractClient::new(&env, &values_id);

        let tag = Symbol::new(&env, "map_fx");
        let mut inner = Map::new(&env);
        inner.set(SorobanString::from_str(&env, "debit"), -500_i128);
        inner.set(SorobanString::from_str(&env, "credit"), 1_250_i128);

        let mut nested = Map::new(&env);
        nested.set(Symbol::new(&env, "vault"), inner);

        let echoed = values_client.echo_nested_map(&tag, &nested);
        assert_eq!(echoed, nested);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![to_scval(&env, tag), to_scval(&env, nested)];

        let summary = ExpectedSummary {
            intent: "Echo nested Map<Symbol, Map<String, i128>> with signed balances".to_string(),
            call_stack: std::vec!["ValuesContract.echo_nested_map(tag, val)".to_string()],
            authorizers: std::vec![],
            state_effects: std::vec![
                "Publish 3-topic NestedMapEvent carrying nested ScVal::Map payload".to_string(),
            ],
            risk_level: "low".to_string(),
            warnings: std::vec![],
        };

        let fix = build_fixture(
            &env,
            "15_values_nested_map",
            "Values & Events: Nested Map with Signed i128",
            "Exercises nested ScVal::Map canonical key ordering and signed 128-bit integer decoding",
            &values_id,
            "echo_nested_map",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("15_values_nested_map.json".to_string(), fix));
    }

    // 16. Values Contract: 256-Bit Signed Integer (I256)
    {
        let env = create_env();
        let values_id = env.register(ValuesContract, ());
        let values_client = ValuesContractClient::new(&env, &values_id);

        let tag = Symbol::new(&env, "i256_fx");
        let val = I256::from_i128(&env, -8_888_888_888_888_888_888_i128);

        let echoed = values_client.echo_i256(&tag, &val);
        assert_eq!(echoed, val);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![to_scval(&env, tag), to_scval(&env, val)];

        let summary = ExpectedSummary {
            intent: "Echo a signed 256-bit integer (ScVal::I256) and emit 3-topic event"
                .to_string(),
            call_stack: std::vec!["ValuesContract.echo_i256(tag, val)".to_string()],
            authorizers: std::vec![],
            state_effects: std::vec![
                "Publish 3-topic I256Event with negative 256-bit integer payload".to_string(),
            ],
            risk_level: "low".to_string(),
            warnings: std::vec![],
        };

        let fix = build_fixture(
            &env,
            "16_values_i256",
            "Values & Events: Signed 256-bit Integer (I256)",
            "Exercises Soroban ScVal::I256 four-word serialization and multi-topic event emission",
            &values_id,
            "echo_i256",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("16_values_i256.json".to_string(), fix));
    }

    // 17. TransactionEnvelope::TxFeeBump (Fee-Sponsored Soroban Invocation)
    {
        let ctx = setup_context();
        let amount = 250_i128;
        ctx.client
            .forward(&ctx.from, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent: "Fee-sponsored FeeBumpTransaction wrapping a Soroban token forward".to_string(),
            call_stack: std::vec![
                "FeeBumpTransaction(sponsor)".to_string(),
                "Forwarder.forward(from, token, to, amount)".to_string(),
                "Token.transfer(from, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&ctx.from),
                scope: "Inner transaction sender authorizes forward and nested transfer"
                    .to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Transfer {} tokens from sender to recipient with fee paid by sponsor",
                amount
            )],
            risk_level: "low".to_string(),
            warnings: std::vec!["FEE_BUMP_SPONSORED".to_string()],
        };

        let mut fix = build_fixture(
            &ctx.env,
            "17_envelope_fee_bump",
            "Envelope Shape: FeeBumpTransaction (Sponsored Fee)",
            "TransactionEnvelope::TxFeeBump wrapping an inner InvokeHostFunction Soroban transfer",
            &ctx.contract_id,
            "forward",
            args,
            &auths,
            events.events(),
            summary,
        );

        let inner_env = TransactionEnvelope::from_xdr_base64(&fix.tx_envelope_xdr, Limits::none())
            .expect("valid inner envelope");
        let TransactionEnvelope::Tx(inner_v1) = inner_env else {
            panic!("expected V1 inner envelope");
        };
        let fee_bump = TransactionEnvelope::TxFeeBump(FeeBumpTransactionEnvelope {
            tx: FeeBumpTransaction {
                fee_source: MuxedAccount::Ed25519(Uint256([9u8; 32])),
                fee: 500,
                inner_tx: FeeBumpTransactionInnerTx::Tx(inner_v1),
                ext: FeeBumpTransactionExt::V0,
            },
            signatures: std::vec![].try_into().expect("empty signatures"),
        });
        fix.tx_envelope_xdr = fee_bump
            .to_xdr_base64(Limits::none())
            .expect("valid fee bump XDR");
        scenarios.push(("17_envelope_fee_bump.json".to_string(), fix));
    }

    // 18. TransactionV1Envelope with Expired TimeBounds
    {
        let ctx = setup_context();
        let amount = 100_i128;
        ctx.client
            .forward(&ctx.from, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent: "Soroban token forward carrying expired TimeBounds (max_time = 1)".to_string(),
            call_stack: std::vec![
                "Forwarder.forward(from, token, to, amount)".to_string(),
                "Token.transfer(from, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&ctx.from),
                scope: "Sender authorizes forward; envelope preconditions already expired"
                    .to_string(),
            }],
            state_effects: std::vec![
                "Transaction rejected by Stellar network due to expired TimeBounds".to_string(),
            ],
            risk_level: "review".to_string(),
            warnings: std::vec!["EXPIRED_TIME_BOUNDS".to_string()],
        };

        let mut fix = build_fixture(
            &ctx.env,
            "18_envelope_expired_timebounds",
            "Envelope Shape: Expired TimeBounds Precondition",
            "TransactionV1Envelope with Preconditions::Time(min=0, max=1) to verify stale-tx warnings",
            &ctx.contract_id,
            "forward",
            args,
            &auths,
            events.events(),
            summary,
        );

        let env_xdr = TransactionEnvelope::from_xdr_base64(&fix.tx_envelope_xdr, Limits::none())
            .expect("valid envelope");
        let TransactionEnvelope::Tx(mut v1) = env_xdr else {
            panic!("expected V1 envelope");
        };
        v1.tx.cond = Preconditions::Time(TimeBounds {
            min_time: TimePoint(0),
            max_time: TimePoint(1),
        });
        fix.tx_envelope_xdr = TransactionEnvelope::Tx(v1)
            .to_xdr_base64(Limits::none())
            .expect("valid expired timebounds XDR");
        scenarios.push(("18_envelope_expired_timebounds.json".to_string(), fix));
    }

    // 19. TransactionV1Envelope with Muxed Source Account and Text Memo
    {
        let ctx = setup_context();
        let amount = 75_i128;
        ctx.client
            .forward(&ctx.from, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent: "Soroban token forward from a MuxedEd25519 source account with text memo"
                .to_string(),
            call_stack: std::vec![
                "Forwarder.forward(from, token, to, amount)".to_string(),
                "Token.transfer(from, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&ctx.from),
                scope: "Sender authorizes forward from muxed account id=123456789".to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Transfer {} tokens from sender to recipient with Memo::Text attached",
                amount
            )],
            risk_level: "low".to_string(),
            warnings: std::vec!["MUXED_SOURCE_ACCOUNT".to_string()],
        };

        let mut fix = build_fixture(
            &ctx.env,
            "19_envelope_muxed_source_and_memo",
            "Envelope Shape: Muxed Source Account & Text Memo",
            "TransactionV1Envelope with MuxedAccount::MuxedEd25519 source and Memo::Text payload",
            &ctx.contract_id,
            "forward",
            args,
            &auths,
            events.events(),
            summary,
        );

        let env_xdr = TransactionEnvelope::from_xdr_base64(&fix.tx_envelope_xdr, Limits::none())
            .expect("valid envelope");
        let TransactionEnvelope::Tx(mut v1) = env_xdr else {
            panic!("expected V1 envelope");
        };
        v1.tx.source_account = MuxedAccount::MuxedEd25519(MuxedAccountMed25519 {
            id: 123_456_789,
            ed25519: Uint256([2u8; 32]),
        });
        v1.tx.memo = Memo::Text(
            b"SCSK-clear-sign-memo"
                .as_slice()
                .try_into()
                .expect("valid memo text"),
        );
        fix.tx_envelope_xdr = TransactionEnvelope::Tx(v1)
            .to_xdr_base64(Limits::none())
            .expect("valid muxed envelope XDR");
        scenarios.push(("19_envelope_muxed_source_and_memo.json".to_string(), fix));
    }

    // 20. Values Contract: Authorized Fallible Entry Point (Result<i128, ValuesError>)
    {
        let env = create_env();
        let values_id = env.register(ValuesContract, ());
        let values_client = ValuesContractClient::new(&env, &values_id);
        let caller = Address::generate(&env);
        let amount = 250_i128;

        let res = values_client.guarded_mutation(&caller, &amount);
        assert_eq!(res, amount);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![to_scval(&env, caller.clone()), to_scval(&env, amount)];

        let summary = ExpectedSummary {
            intent: "Invoke fallible ValuesContract.guarded_mutation returning Result<i128, ValuesError>"
                .to_string(),
            call_stack: std::vec!["ValuesContract.guarded_mutation(caller, amount)".to_string()],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&caller),
                scope: "Caller authorizes fallible guarded_mutation entry point".to_string(),
            }],
            state_effects: std::vec![
                "Return Ok(250) and publish 3-topic ResultOkEvent (values, result_ok, caller)"
                    .to_string(),
            ],
            risk_level: "low".to_string(),
            warnings: std::vec![],
        };

        let fix = build_fixture(
            &env,
            "20_values_guarded_mutation_result",
            "Values & Errors: Fallible Result<i128, ValuesError> Entry Point",
            "Exercises authorized contract function returning Result<T, #[contracterror]> and emitting ResultOkEvent",
            &values_id,
            "guarded_mutation",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("20_values_guarded_mutation_result.json".to_string(), fix));
    }

    // 21. Multi-Party Atomic Token Swap (Two Independent Root Authorizers)
    {
        let env = create_env();
        let admin = Address::generate(&env);
        let sac_a = env.register_stellar_asset_contract_v2(admin.clone());
        let sac_b = env.register_stellar_asset_contract_v2(admin);
        let token_a = sac_a.address();
        let token_b = sac_b.address();

        let user_a = Address::generate(&env);
        let user_b = Address::generate(&env);
        StellarAssetClient::new(&env, &token_a).mint(&user_a, &2_000);
        StellarAssetClient::new(&env, &token_b).mint(&user_b, &1_000);

        let forwarder_id = env.register(Forwarder, ());
        let client = ForwarderClient::new(&env, &forwarder_id);

        let amount_a = 400_i128;
        let amount_b = 200_i128;
        client.swap(&user_a, &token_a, &amount_a, &user_b, &token_b, &amount_b);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![
            to_scval(&env, user_a.clone()),
            to_scval(&env, token_a.clone()),
            to_scval(&env, amount_a),
            to_scval(&env, user_b.clone()),
            to_scval(&env, token_b.clone()),
            to_scval(&env, amount_b),
        ];

        let summary = ExpectedSummary {
            intent: "Atomic two-party swap requiring independent authorizations from both user_a and user_b"
                .to_string(),
            call_stack: std::vec![
                "Forwarder.swap(user_a, token_a, amount_a, user_b, token_b, amount_b)".to_string(),
                "TokenA.transfer(user_a, user_b, 400)".to_string(),
                "TokenB.transfer(user_b, user_a, 200)".to_string(),
            ],
            authorizers: std::vec![
                AuthorizerSummary {
                    address: format_address(&user_a),
                    scope: "Authorizes swap and outgoing leg of 400 TokenA to user_b".to_string(),
                },
                AuthorizerSummary {
                    address: format_address(&user_b),
                    scope: "Authorizes swap and outgoing leg of 200 TokenB to user_a".to_string(),
                },
            ],
            state_effects: std::vec![
                "Swap 400 TokenA (user_a -> user_b) atomically for 200 TokenB (user_b -> user_a)"
                    .to_string(),
            ],
            risk_level: "low".to_string(),
            warnings: std::vec!["MULTI_PARTY_AUTH".to_string()],
        };

        let fix = build_fixture(
            &env,
            "21_multi_party_atomic_swap",
            "Multi-Party Atomic Token Swap",
            "Two independent principals authorize opposing token transfer legs inside one invocation",
            &forwarder_id,
            "swap",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("21_multi_party_atomic_swap.json".to_string(), fix));
    }

    // 22. M-of-N Multisig CustomAccount Authorization (2-of-3 Ed25519)
    {
        let ctx = setup_context();
        let custom_acc = ctx.env.register(CustomAccount, ());
        let acc_client = CustomAccountClient::new(&ctx.env, &custom_acc);
        let signers = vec![
            &ctx.env,
            BytesN::from_array(&ctx.env, &[1u8; 32]),
            BytesN::from_array(&ctx.env, &[2u8; 32]),
            BytesN::from_array(&ctx.env, &[3u8; 32]),
        ];
        acc_client.init_multisig(&signers, &2);

        let amount = 350_i128;
        StellarAssetClient::new(&ctx.env, &ctx.token_addr).mint(&custom_acc, &1_000);
        ctx.client
            .forward(&custom_acc, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, custom_acc.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent: "Forward tokens authorized by a 2-of-3 Ed25519 multisig CustomAccount"
                .to_string(),
            call_stack: std::vec![
                "CustomAccount.__check_auth(2-of-3 Ed25519 threshold)".to_string(),
                "Forwarder.forward(multisig_account, token, to, amount)".to_string(),
                "Token.transfer(multisig_account, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&custom_acc),
                scope:
                    "2-of-3 Ed25519 smart account validating threshold signatures via __check_auth"
                        .to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Debit {} tokens from 2-of-3 multisig smart account; credit recipient",
                amount
            )],
            risk_level: "low".to_string(),
            warnings: std::vec!["MULTISIG_SMART_ACCOUNT".to_string()],
        };

        let fix = build_fixture(
            &ctx.env,
            "22_multisig_custom_account_auth",
            "Multisig Smart Account Authorization (2-of-3 Ed25519)",
            "CustomAccount configured with 3 Ed25519 signers and threshold 2 authorizing a token forward",
            &ctx.contract_id,
            "forward",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("22_multisig_custom_account_auth.json".to_string(), fix));
    }

    // 23. Risky Pattern: Fee-on-Transfer Discrepancy (500 bps = 5%)
    {
        let env = create_env();
        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);

        let risky_id = env.register(RiskyContract, ());
        let risky_client = RiskyContractClient::new(&env, &risky_id);
        risky_client.init(&admin);

        let amount = 1_000_i128;
        let fee_bps = 500_u32;
        let (net, fee) = risky_client.fee_on_transfer(&sender, &recipient, &amount, &fee_bps);
        assert_eq!((net, fee), (950, 50));

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![
            to_scval(&env, sender.clone()),
            to_scval(&env, recipient.clone()),
            to_scval(&env, amount),
            to_scval(&env, fee_bps),
        ];

        let summary = ExpectedSummary {
            intent: "Fee-on-transfer deducting 5% (500 bps): sender authorizes 1000, recipient receives 950"
                .to_string(),
            call_stack: std::vec![
                "RiskyContract.fee_on_transfer(sender, recipient, 1000, 500)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&sender),
                scope: "Sender authorizes transfer with 500 bps fee deduction".to_string(),
            }],
            state_effects: std::vec![
                "Emit FeeOnTransferEvent(amount=1000, net_received=950, fee_deducted=50)"
                    .to_string(),
            ],
            risk_level: "review".to_string(),
            warnings: std::vec!["FEE_ON_TRANSFER_DISCREPANCY".to_string()],
        };

        let fix = build_fixture(
            &env,
            "23_risky_fee_on_transfer",
            "Risky Pattern: Fee-on-Transfer Discrepancy",
            "[TEST-ONLY] Demonstrates discrepancy between authorized transfer amount and net received",
            &risky_id,
            "fee_on_transfer",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("23_risky_fee_on_transfer.json".to_string(), fix));
    }

    // 24. Risky Pattern: Delegated Allowance Sweep
    {
        let env = create_env();
        let admin = Address::generate(&env);
        let owner = Address::generate(&env);
        let spender = Address::generate(&env);
        let collector = Address::generate(&env);

        let token_id = env.register(Token, ());
        let token_client = Sep41TokenClient::new(&env, &token_id);
        token_client.initialize(
            &admin,
            &7,
            &SorobanString::from_str(&env, "SCSK Token"),
            &SorobanString::from_str(&env, "SCSK"),
        );
        token_client.mint(&owner, &5_000);
        token_client.approve(&owner, &spender, &2_000, &1_000);

        let risky_id = env.register(RiskyContract, ());
        let risky_client = RiskyContractClient::new(&env, &risky_id);
        risky_client.init(&admin);

        let amount = 1_500_i128;
        risky_client.sweep_allowance(&token_id, &spender, &owner, &collector, &amount);

        let auths = env.auths();
        let events = env.events().all();
        let args = std::vec![
            to_scval(&env, token_id.clone()),
            to_scval(&env, spender.clone()),
            to_scval(&env, owner.clone()),
            to_scval(&env, collector.clone()),
            to_scval(&env, amount),
        ];

        let summary = ExpectedSummary {
            intent: "Spender sweeps 1500 tokens from owner to collector using prior allowance"
                .to_string(),
            call_stack: std::vec![
                "RiskyContract.sweep_allowance(token, spender, owner, collector, 1500)".to_string(),
                "Token.transfer_from(spender, owner, collector, 1500)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&spender),
                scope: "Spender authorizes delegated allowance sweep into collector account"
                    .to_string(),
            }],
            state_effects: std::vec![
                "Drain 1500 tokens from owner balance to collector via transfer_from".to_string(),
            ],
            risk_level: "review".to_string(),
            warnings: std::vec!["ALLOWANCE_SWEEP".to_string()],
        };

        let fix = build_fixture(
            &env,
            "24_risky_allowance_sweep",
            "Risky Pattern: Delegated Allowance Sweep",
            "[TEST-ONLY] Demonstrates spender pulling owner funds to a collector via transfer_from",
            &risky_id,
            "sweep_allowance",
            args,
            &auths,
            events.events(),
            summary,
        );
        scenarios.push(("24_risky_allowance_sweep.json".to_string(), fix));
    }

    // 25. Multi-Operation Classic Envelope (ChangeTrust + Payment)
    {
        let issuer = AccountId(PublicKey::PublicKeyTypeEd25519(Uint256([5u8; 32])));
        let asset_code = AssetCode4(*b"USDC");
        let usdc = Asset::CreditAlphanum4(AlphaNum4 {
            asset_code,
            issuer: issuer.clone(),
        });
        let op1 = Operation {
            source_account: None,
            body: OperationBody::ChangeTrust(ChangeTrustOp {
                line: ChangeTrustAsset::CreditAlphanum4(AlphaNum4 {
                    asset_code: AssetCode4(*b"USDC"),
                    issuer,
                }),
                limit: 1_000_000_000,
            }),
        };
        let op2 = Operation {
            source_account: None,
            body: OperationBody::Payment(PaymentOp {
                destination: MuxedAccount::Ed25519(Uint256([6u8; 32])),
                asset: usdc,
                amount: 250_000_000,
            }),
        };
        let tx = Transaction {
            source_account: MuxedAccount::Ed25519(Uint256([1u8; 32])),
            fee: 200,
            seq_num: SequenceNumber(42),
            cond: Preconditions::None,
            memo: Memo::None,
            operations: std::vec![op1, op2].try_into().expect("within ops limits"),
            ext: TransactionExt::V0,
        };
        let tx_envelope_xdr = TransactionEnvelope::Tx(TransactionV1Envelope {
            tx,
            signatures: std::vec![].try_into().expect("empty signatures"),
        })
        .to_xdr_base64(Limits::none())
        .expect("valid multi-op XDR");

        let fix = ScenarioFixture {
            scenario_id: "25_envelope_multi_op_classic".to_string(),
            name: "Envelope Shape: Multi-Operation Classic (ChangeTrust + Payment)".to_string(),
            description: "Two-operation classic Stellar transaction exercising multi-op clear-sign summaries"
                .to_string(),
            tx_envelope_xdr,
            auth_entries: std::vec![],
            expected_events: std::vec![],
            expected_summary: ExpectedSummary {
                intent: "Establish USDC trustline (limit 100.0) and send 25.0 USDC payment in one transaction"
                    .to_string(),
                call_stack: std::vec![
                    "Operation[0]: ChangeTrust(USDC, limit=1000000000)".to_string(),
                    "Operation[1]: Payment(USDC, amount=250000000)".to_string(),
                ],
                authorizers: std::vec![],
                state_effects: std::vec![
                    "Open or update USDC trustline on source account".to_string(),
                    "Transfer 250000000 stroops (25.0 USDC) to destination".to_string(),
                ],
                risk_level: "low".to_string(),
                warnings: std::vec!["MULTI_OPERATION_ENVELOPE".to_string()],
            },
        };
        scenarios.push(("25_envelope_multi_op_classic.json".to_string(), fix));
    }

    // 26. TransactionV1Envelope with Preconditions::V2 (TimeBounds + LedgerBounds + min_seq_num)
    {
        let ctx = setup_context();
        let amount = 125_i128;
        ctx.client
            .forward(&ctx.from, &ctx.token_addr, &ctx.to, &amount);

        let auths = ctx.env.auths();
        let events = ctx.env.events().all();
        let args = std::vec![
            to_scval(&ctx.env, ctx.from.clone()),
            to_scval(&ctx.env, ctx.token_addr.clone()),
            to_scval(&ctx.env, ctx.to.clone()),
            to_scval(&ctx.env, amount),
        ];

        let summary = ExpectedSummary {
            intent: "Soroban token forward guarded by Preconditions::V2 (TimeBounds, LedgerBounds, min_seq_num)"
                .to_string(),
            call_stack: std::vec![
                "Forwarder.forward(from, token, to, amount)".to_string(),
                "Token.transfer(from, to, amount)".to_string(),
            ],
            authorizers: std::vec![AuthorizerSummary {
                address: format_address(&ctx.from),
                scope: "Sender authorizes forward valid only within ledger window 100..2000"
                    .to_string(),
            }],
            state_effects: std::vec![std::format!(
                "Transfer {} tokens subject to V2 ledger and sequence preconditions",
                amount
            )],
            risk_level: "low".to_string(),
            warnings: std::vec!["PRECONDITIONS_V2".to_string()],
        };

        let mut fix = build_fixture(
            &ctx.env,
            "26_envelope_preconditions_v2",
            "Envelope Shape: Preconditions::V2 (LedgerBounds & MinSeqNum)",
            "TransactionV1Envelope with Preconditions::V2 carrying TimeBounds, LedgerBounds, and min_seq_num",
            &ctx.contract_id,
            "forward",
            args,
            &auths,
            events.events(),
            summary,
        );

        let env_xdr = TransactionEnvelope::from_xdr_base64(&fix.tx_envelope_xdr, Limits::none())
            .expect("valid envelope");
        let TransactionEnvelope::Tx(mut v1) = env_xdr else {
            panic!("expected V1 envelope");
        };
        v1.tx.cond = Preconditions::V2(PreconditionsV2 {
            time_bounds: Some(TimeBounds {
                min_time: TimePoint(1_700_000_000),
                max_time: TimePoint(1_900_000_000),
            }),
            ledger_bounds: Some(LedgerBounds {
                min_ledger: 100,
                max_ledger: 2_000,
            }),
            min_seq_num: Some(SequenceNumber(1)),
            min_seq_age: XdrDuration(0),
            min_seq_ledger_gap: 0,
            extra_signers: std::vec![].try_into().expect("empty extra signers"),
        });
        fix.tx_envelope_xdr = TransactionEnvelope::Tx(v1)
            .to_xdr_base64(Limits::none())
            .expect("valid V2 preconditions XDR");
        scenarios.push(("26_envelope_preconditions_v2.json".to_string(), fix));
    }

    // 27. HostFunction::UploadContractWasm
    {
        let wasm_hash = dummy_upgrade_wasm_hash();
        let wasm_hash_hex = hex::encode(wasm_hash);

        let summary = ExpectedSummary {
            intent: std::format!(
                "Upload {} bytes of executable Wasm bytecode to the ledger under hash {}",
                DUMMY_UPGRADE_WASM.len(),
                wasm_hash_hex
            ),
            call_stack: std::vec![std::format!(
                "HostFunction::UploadContractWasm(wasm_hash={}, wasm_size={})",
                wasm_hash_hex,
                DUMMY_UPGRADE_WASM.len()
            )],
            authorizers: std::vec![],
            state_effects: std::vec![std::format!(
                "Store new contract bytecode in the ledger under Wasm hash {}",
                wasm_hash_hex
            )],
            risk_level: "blocked".to_string(),
            warnings: std::vec!["UPLOAD_CONTRACT_WASM".to_string()],
        };

        let fix = build_fixture_with_host_function(
            "27_host_function_upload_wasm",
            "Host Function: UploadContractWasm",
            "Uploads executable Wasm bytecode to the ledger without instantiating a contract",
            HostFunction::UploadContractWasm(
                BytesM::try_from(DUMMY_UPGRADE_WASM.to_vec()).expect("within wasm limits"),
            ),
            std::vec![],
            std::vec![],
            &[],
            summary,
        );
        scenarios.push(("27_host_function_upload_wasm.json".to_string(), fix));
    }

    // 28. HostFunction::CreateContractV2 with constructor arguments and deterministic salt
    {
        let env = create_env();
        let deployer = Address::generate(&env);
        let admin = Address::generate(&env);

        let wasm_hash = dummy_upgrade_wasm_hash();
        let wasm_hash_hex = hex::encode(wasm_hash);
        let salt = Uint256([7u8; 32]);
        let salt_hex = hex::encode(salt.0);

        let constructor_args: VecM<ScVal> = std::vec![
            to_scval(&env, admin.clone()),
            to_scval(&env, 1_000_000_i128),
            to_scval(&env, Symbol::new(&env, "SCSK")),
        ]
        .try_into()
        .expect("within constructor args limits");

        let summary = ExpectedSummary {
            intent: std::format!(
                "Deploy a new contract from Wasm {} using deterministic salt {} and 3 constructor arguments",
                wasm_hash_hex,
                salt_hex
            ),
            call_stack: std::vec![std::format!(
                "HostFunction::CreateContractV2(wasm_hash={}, salt={}, constructor_args=[admin, 1000000, SCSK])",
                wasm_hash_hex,
                salt_hex
            )],
            authorizers: std::vec![],
            state_effects: std::vec![
                "Instantiate new contract at the address derived from deployer and salt"
                    .to_string(),
                "Execute contract constructor with admin, initial supply, and token symbol"
                    .to_string(),
            ],
            risk_level: "blocked".to_string(),
            warnings: std::vec!["CREATE_CONTRACT_DEPLOYMENT".to_string()],
        };

        let fix = build_fixture_with_host_function(
            "28_host_function_create_contract_v2",
            "Host Function: CreateContractV2 (Deterministic Deploy)",
            "Deploys a new contract from Wasm with constructor arguments and a deterministic salt",
            HostFunction::CreateContractV2(CreateContractArgsV2 {
                contract_id_preimage: ContractIdPreimage::Address(ContractIdPreimageFromAddress {
                    address: build_sc_address(&env, &deployer),
                    salt,
                }),
                executable: ContractExecutable::Wasm(Hash(wasm_hash)),
                constructor_args,
            }),
            std::vec![],
            std::vec![],
            &[],
            summary,
        );
        scenarios.push(("28_host_function_create_contract_v2.json".to_string(), fix));
    }

    // Build Manifest with SHA-256 for each file
    let mut manifest_files = BTreeMap::new();
    for (filename, fix) in &scenarios {
        let json_bytes = serde_json::to_string_pretty(fix).expect("serialization succeeds") + "\n";
        let hash = Sha256::digest(json_bytes.as_bytes());
        let sha256_hex = hex::encode(hash);

        manifest_files.insert(
            filename.clone(),
            ManifestFileEntry {
                sha256: sha256_hex,
                scenario_id: fix.scenario_id.clone(),
                description: fix.name.clone(),
            },
        );
    }

    let manifest = Manifest {
        schema_version: "1.0.0".to_string(),
        files: manifest_files,
    };

    (scenarios, manifest)
}

#[test]
fn generate_and_verify_reproducible_fixtures() {
    let out_dir = fixtures_dir();
    fs::create_dir_all(&out_dir).expect("fixtures dir created");

    // First generation run
    let (scenarios1, manifest1) = generate_all_fixtures();

    for (filename, fix) in &scenarios1 {
        let file_path = out_dir.join(filename);
        let json_str = serde_json::to_string_pretty(fix).expect("valid json") + "\n";
        fs::write(&file_path, json_str.as_bytes()).expect("write fixture file");
    }

    let manifest_path = out_dir.join("manifest.json");
    let manifest_str = serde_json::to_string_pretty(&manifest1).expect("valid manifest") + "\n";
    fs::write(&manifest_path, manifest_str.as_bytes()).expect("write manifest");

    // Second generation run to assert 100% reproducibility
    let (scenarios2, manifest2) = generate_all_fixtures();

    assert_eq!(
        manifest1, manifest2,
        "Manifest must be identical across multiple runs"
    );

    for (idx, (filename, fix2)) in scenarios2.iter().enumerate() {
        let (fn1, fix1) = &scenarios1[idx];
        assert_eq!(filename, fn1);
        assert_eq!(
            fix1, fix2,
            "Fixture {} must be byte-for-byte identical across runs",
            filename
        );

        let file_path = out_dir.join(filename);
        let disk_content = fs::read_to_string(&file_path).expect("read file");
        let expected_json = serde_json::to_string_pretty(fix2).expect("valid json") + "\n";
        assert_eq!(
            disk_content, expected_json,
            "Written file {} must match freshly generated fixture",
            filename
        );
    }
}

#[test]
fn verify_all_fixture_xdrs_roundtrip_and_match_json() {
    let (scenarios, manifest) = generate_all_fixtures();
    assert_eq!(scenarios.len(), 28);
    assert_eq!(manifest.files.len(), 28);

    for (filename, fix) in &scenarios {
        // 1. Decode TransactionEnvelope XDR and re-encode bit-for-bit
        let env_xdr = TransactionEnvelope::from_xdr_base64(&fix.tx_envelope_xdr, Limits::none())
            .unwrap_or_else(|e| panic!("invalid tx_envelope_xdr in {filename}: {e}"));
        let reencoded_env = env_xdr
            .to_xdr_base64(Limits::none())
            .expect("re-encode TransactionEnvelope");
        assert_eq!(
            reencoded_env, fix.tx_envelope_xdr,
            "TransactionEnvelope roundtrip mismatch in {filename}"
        );

        let inner_v1 = match env_xdr {
            TransactionEnvelope::Tx(v1) => v1,
            TransactionEnvelope::TxFeeBump(fb) => match fb.tx.inner_tx {
                FeeBumpTransactionInnerTx::Tx(v1) => v1,
            },
            other => panic!("unexpected envelope type in {filename}: {other:?}"),
        };
        assert!(!inner_v1.tx.operations.is_empty());

        if let OperationBody::InvokeHostFunction(invoke_op) = &inner_v1.tx.operations[0].body {
            assert_eq!(
                invoke_op.auth.len(),
                fix.auth_entries.len(),
                "auth count mismatch between XDR and JSON in {filename}"
            );

            // 2. Every host function must survive an isolated XDR encode/decode roundtrip
            let host_fn_xdr = invoke_op
                .host_function
                .to_xdr_base64(Limits::none())
                .expect("encode host function");
            let decoded_host_fn = HostFunction::from_xdr_base64(&host_fn_xdr, Limits::none())
                .unwrap_or_else(|e| panic!("invalid host function XDR in {filename}: {e}"));
            assert_eq!(
                decoded_host_fn, invoke_op.host_function,
                "host function roundtrip mismatch in {filename}"
            );
            assert_eq!(
                decoded_host_fn
                    .to_xdr_base64(Limits::none())
                    .expect("re-encode host function"),
                host_fn_xdr,
                "host function re-encoding mismatch in {filename}"
            );

            match &invoke_op.host_function {
                HostFunction::InvokeContract(_) => {
                    // Decode every SorobanAuthorizationEntry XDR and assert match with JSON
                    for (idx, auth_fix) in fix.auth_entries.iter().enumerate() {
                        let decoded_entry = SorobanAuthorizationEntry::from_xdr_base64(
                            &auth_fix.entry_xdr,
                            Limits::none(),
                        )
                        .unwrap_or_else(|e| panic!("invalid entry_xdr[{idx}] in {filename}: {e}"));
                        assert_eq!(
                            decoded_entry
                                .to_xdr_base64(Limits::none())
                                .expect("re-encode entry"),
                            auth_fix.entry_xdr
                        );
                        assert_eq!(
                            decoded_entry, invoke_op.auth[idx],
                            "auth entry {idx} in JSON must match TransactionEnvelope op.auth in {filename}"
                        );
                        let SorobanAuthorizedFunction::ContractFn(cf) =
                            &decoded_entry.root_invocation.function
                        else {
                            panic!("expected ContractFn in {filename}");
                        };
                        assert_eq!(
                            cf.function_name.to_utf8_string_lossy(),
                            auth_fix.root_invocation.function
                        );
                    }
                }
                HostFunction::UploadContractWasm(wasm) => {
                    assert!(
                        fix.auth_entries.is_empty(),
                        "UploadContractWasm fixture must not carry auth entries in {filename}"
                    );
                    assert_eq!(
                        wasm.as_slice(),
                        DUMMY_UPGRADE_WASM,
                        "uploaded Wasm must match dummy_upgrade.wasm in {filename}"
                    );
                    assert!(
                        fix.expected_summary
                            .warnings
                            .iter()
                            .any(|w| w == "UPLOAD_CONTRACT_WASM"),
                        "missing UPLOAD_CONTRACT_WASM warning in {filename}"
                    );
                }
                HostFunction::CreateContractV2(args) => {
                    assert!(
                        fix.auth_entries.is_empty(),
                        "CreateContractV2 fixture must not carry auth entries in {filename}"
                    );
                    assert_eq!(
                        args.constructor_args.len(),
                        3,
                        "expected 3 constructor arguments in {filename}"
                    );

                    let ContractIdPreimage::Address(preimage) = &args.contract_id_preimage else {
                        panic!("expected ContractIdPreimage::Address in {filename}");
                    };
                    assert_eq!(
                        preimage.salt,
                        Uint256([7u8; 32]),
                        "unexpected deterministic salt in {filename}"
                    );

                    let ContractExecutable::Wasm(wasm_hash) = &args.executable else {
                        panic!("expected ContractExecutable::Wasm in {filename}");
                    };
                    let expected_wasm_hash = dummy_upgrade_wasm_hash();
                    assert_eq!(
                        wasm_hash.0, expected_wasm_hash,
                        "CreateContractV2 executable must reference dummy_upgrade.wasm in {filename}"
                    );
                    assert!(
                        fix.expected_summary
                            .warnings
                            .iter()
                            .any(|w| w == "CREATE_CONTRACT_DEPLOYMENT"),
                        "missing CREATE_CONTRACT_DEPLOYMENT warning in {filename}"
                    );
                }
                other => panic!("unexpected host function in {filename}: {other:?}"),
            }
        } else {
            // Classic multi-op envelope has no Soroban auth entries
            assert!(fix.auth_entries.is_empty());
        }

        // 3. Decode every ContractEvent XDR and verify topic counts match JSON
        for (idx, ev_fix) in fix.expected_events.iter().enumerate() {
            let decoded_ev = ContractEvent::from_xdr_base64(&ev_fix.event_xdr, Limits::none())
                .unwrap_or_else(|e| panic!("invalid event_xdr[{idx}] in {filename}: {e}"));
            assert_eq!(
                decoded_ev
                    .to_xdr_base64(Limits::none())
                    .expect("re-encode event"),
                ev_fix.event_xdr
            );
            let ContractEventBody::V0(v0) = decoded_ev.body;
            assert_eq!(
                v0.topics.len(),
                ev_fix.topics.len(),
                "event[{idx}] topic count mismatch in {filename}"
            );
        }
    }
}

::proptest::proptest! {
    #![proptest_config(::proptest::test_runner::Config::with_cases(256))]

    /// Property test: Arbitrary ScVal payloads round-trip losslessly through Stellar XDR
    /// base64 encoding and produce deterministic JSON via `scval_to_json`.
    #[test]
    fn prop_scval_xdr_roundtrip_and_deterministic_json(
        b in ::proptest::prelude::any::<bool>(),
        i32_val in ::proptest::prelude::any::<i32>(),
        u64_val in ::proptest::prelude::any::<u64>(),
        i128_hi in ::proptest::prelude::any::<i64>(),
        i128_lo in ::proptest::prelude::any::<u64>(),
        u256_words in ::proptest::prelude::any::<[u64; 4]>(),
        i256_hi in ::proptest::prelude::any::<i64>(),
        raw_bytes in ::proptest::collection::vec(::proptest::prelude::any::<u8>(), 0..=64),
        ascii_str in "[a-zA-Z0-9_ -]{0,32}",
    ) {
        let vals = std::vec![
            ScVal::Bool(b),
            ScVal::I32(i32_val),
            ScVal::U64(u64_val),
            ScVal::I128(Int128Parts { hi: i128_hi, lo: i128_lo }),
            ScVal::U128(UInt128Parts { hi: u64_val, lo: i128_lo }),
            ScVal::U256(UInt256Parts {
                hi_hi: u256_words[0],
                hi_lo: u256_words[1],
                lo_hi: u256_words[2],
                lo_lo: u256_words[3],
            }),
            ScVal::I256(Int256Parts {
                hi_hi: i256_hi,
                hi_lo: u256_words[1],
                lo_hi: u256_words[2],
                lo_lo: u256_words[3],
            }),
            ScVal::Bytes(ScBytes(raw_bytes.try_into().expect("within bytes limit"))),
            ScVal::String(ScString(ascii_str.as_bytes().try_into().expect("within string limit"))),
        ];

        for val in vals {
            let encoded = val.to_xdr_base64(Limits::none()).expect("encode ScVal");
            let decoded = ScVal::from_xdr_base64(&encoded, Limits::none()).expect("decode ScVal");
            ::proptest::prop_assert_eq!(&val, &decoded);
            ::proptest::prop_assert_eq!(scval_to_json(&val), scval_to_json(&decoded));
        }
    }
}
