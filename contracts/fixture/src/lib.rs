#![no_std]
use soroban_sdk::auth::{
    Context, ContractContext, CustomAccountInterface, InvokerContractAuthEntry,
    SubContractInvocation,
};
use soroban_sdk::crypto::Hash;
use soroban_sdk::{
    Address, Bytes, BytesN, Env, IntoVal, String, Symbol, Vec, contract, contracterror,
    contractevent, contractimpl, contracttype, symbol_short, token,
};

#[contractevent(data_format = "single-value")]
pub struct InnerEvent {
    #[topic]
    pub user: Address,
    pub value: i128,
}

/// Optional metadata attached to a forwarding operation.
#[contracttype]
pub struct Meta {
    /// A human-readable memo describing the transaction.
    pub memo: String,
    /// A list of tags for categorizing or indexing the operation.
    pub tags: Vec<Symbol>,
}

/// The execution mode for the forwarding operation.
#[contracttype]
pub enum Mode {
    /// Execute the forwarding immediately.
    Fast,
    /// Schedule the forwarding for a future timestamp.
    Scheduled(u64),
}

#[contracttype]
#[derive(Clone)]
pub enum AccountDataKey {
    Owner,
    Signers,
    Threshold,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignerSignature {
    pub signer_index: u32,
    pub signature: BytesN<64>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AccountSignature {
    Single(BytesN<64>),
    Multisig(Vec<SignerSignature>),
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum AccountError {
    NotAuthorized = 1,
    NotInitialized = 2,
    EmptyAuthContexts = 3,
    InvalidThreshold = 4,
    DuplicateSigner = 5,
    InvalidSigner = 6,
}

/// A custom account contract implementing `CustomAccountInterface` (`__check_auth`)
/// supporting both single-key (1-of-1) and M-of-N Ed25519 multisig threshold verification.
#[contract]
pub struct CustomAccount;

#[contractimpl]
impl CustomAccount {
    /// Initializes the custom account with a single Ed25519 public key (1-of-1).
    pub fn init_account(env: Env, public_key: BytesN<32>) {
        if env.storage().instance().has(&AccountDataKey::Threshold) {
            panic!("account already initialized");
        }
        let mut signers = Vec::new(&env);
        signers.push_back(public_key.clone());
        env.storage()
            .instance()
            .set(&AccountDataKey::Owner, &public_key);
        env.storage()
            .instance()
            .set(&AccountDataKey::Signers, &signers);
        env.storage()
            .instance()
            .set(&AccountDataKey::Threshold, &1u32);
    }

    /// Initializes the custom account with M-of-N Ed25519 signers and threshold.
    pub fn init_multisig(env: Env, signers: Vec<BytesN<32>>, threshold: u32) {
        if env.storage().instance().has(&AccountDataKey::Threshold) {
            panic!("account already initialized");
        }
        let count = signers.len();
        if threshold == 0 || threshold > count {
            panic!("invalid multisig threshold");
        }
        for i in 0..count {
            let a = signers.get(i).unwrap();
            for j in (i + 1)..count {
                if a == signers.get(j).unwrap() {
                    panic!("duplicate signer");
                }
            }
        }
        env.storage()
            .instance()
            .set(&AccountDataKey::Owner, &signers.get(0).unwrap());
        env.storage()
            .instance()
            .set(&AccountDataKey::Signers, &signers);
        env.storage()
            .instance()
            .set(&AccountDataKey::Threshold, &threshold);
    }

    /// Returns the primary configured Ed25519 signer public key.
    pub fn account_signer(env: Env) -> BytesN<32> {
        env.storage()
            .instance()
            .get(&AccountDataKey::Owner)
            .expect("account not initialized")
    }

    /// Returns all configured Ed25519 signers.
    pub fn account_signers(env: Env) -> Vec<BytesN<32>> {
        env.storage()
            .instance()
            .get(&AccountDataKey::Signers)
            .expect("account not initialized")
    }

    /// Returns the required multisig signature threshold.
    pub fn account_threshold(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&AccountDataKey::Threshold)
            .expect("account not initialized")
    }
}

#[contractimpl]
impl CustomAccountInterface for CustomAccount {
    type Signature = AccountSignature;
    type Error = AccountError;

    fn __check_auth(
        env: Env,
        signature_payload: Hash<32>,
        signature: Self::Signature,
        auth_contexts: Vec<Context>,
    ) -> Result<(), Self::Error> {
        if auth_contexts.is_empty() {
            return Err(AccountError::EmptyAuthContexts);
        }
        let signers: Vec<BytesN<32>> = env
            .storage()
            .instance()
            .get(&AccountDataKey::Signers)
            .ok_or(AccountError::NotInitialized)?;
        let threshold: u32 = env
            .storage()
            .instance()
            .get(&AccountDataKey::Threshold)
            .ok_or(AccountError::NotInitialized)?;
        let payload_bytes = Bytes::from(signature_payload.to_bytes());

        match signature {
            AccountSignature::Single(sig) => {
                if threshold != 1 {
                    return Err(AccountError::InvalidThreshold);
                }
                let pk = signers.get(0).ok_or(AccountError::NotInitialized)?;
                env.crypto().ed25519_verify(&pk, &payload_bytes, &sig);
                Ok(())
            }
            AccountSignature::Multisig(sigs) => {
                let sig_len = sigs.len();
                if sig_len < threshold {
                    return Err(AccountError::InvalidThreshold);
                }
                for i in 0..sig_len {
                    let item = sigs.get(i).unwrap();
                    if item.signer_index >= signers.len() {
                        return Err(AccountError::InvalidSigner);
                    }
                    for j in (i + 1)..sig_len {
                        if sigs.get(j).unwrap().signer_index == item.signer_index {
                            return Err(AccountError::DuplicateSigner);
                        }
                    }
                    let pk = signers.get(item.signer_index).unwrap();
                    env.crypto()
                        .ed25519_verify(&pk, &payload_bytes, &item.signature);
                }
                Ok(())
            }
        }
    }
}

/// A fixture contract that forwards tokens and exercises authorization scenarios.
///
/// This contract is used for testing authorization flows, nested authorization trees,
/// contract-to-contract authorization, and custom user-defined types (UDTs).
#[contract]
pub struct Forwarder;

#[contractimpl]
impl Forwarder {
    /// Forwards tokens from one address to another using standard `require_auth`.
    pub fn forward(env: Env, from: Address, token: Address, to: Address, amount: i128) {
        do_transfer(&env, &from, &token, &to, &amount);
    }

    /// Forwards tokens attaching complex metadata and mode types.
    pub fn forward_with_meta(
        env: Env,
        from: Address,
        token: Address,
        to: Address,
        amount: i128,
        _meta: Meta,
        _mode: Mode,
    ) {
        do_transfer(&env, &from, &token, &to, &amount);
    }

    /// Forwards tokens using custom authorization arguments (`require_auth_for_args`).
    ///
    /// Demonstrates decoupling the top-level function arguments from the exact
    /// parameters authorized by the principal.
    pub fn forward_for_args(env: Env, from: Address, token: Address, to: Address, amount: i128) {
        from.require_auth_for_args(
            (
                symbol_short!("forw_args"),
                token.clone(),
                to.clone(),
                amount,
            )
                .into_val(&env),
        );
        token::Client::new(&env, &token).transfer(&from, &to, &amount);
    }

    /// Initiates a multi-contract call chain reaching depth 3+.
    ///
    /// Level 1: `chain_call` (requires `from` auth)
    /// Level 2: `chain_step` on `relay` (requires `from` auth)
    /// Level 3: `transfer` on `token` (requires `from` auth)
    pub fn chain_call(
        env: Env,
        from: Address,
        relay: Address,
        token: Address,
        to: Address,
        amount: i128,
    ) {
        from.require_auth();
        ForwarderClient::new(&env, &relay).chain_step(&from, &token, &to, &amount);
    }

    /// Intermediate step in a multi-contract call chain.
    pub fn chain_step(env: Env, from: Address, token: Address, to: Address, amount: i128) {
        from.require_auth();
        token::Client::new(&env, &token).transfer(&from, &to, &amount);
    }

    /// Exercises the same address authorizing at two distinct tree depths (Depth 1 and Depth 2).
    pub fn dual_depth_auth(env: Env, user: Address, sub_contract: Address, value: i128) {
        user.require_auth();
        ForwarderClient::new(&env, &sub_contract).inner_action(&user, &value);
    }

    /// Sub-invocation target that requires authorization from the same user at Depth 2.
    pub fn inner_action(env: Env, user: Address, value: i128) {
        user.require_auth();
        InnerEvent { user, value }.publish(&env);
    }

    /// Authorizes contract-to-contract calls on behalf of the current contract
    /// using `env.authorize_as_current_contract`.
    pub fn contract_transfer(
        env: Env,
        caller: Address,
        relay: Address,
        token: Address,
        to: Address,
        amount: i128,
    ) {
        caller.require_auth();
        let current = env.current_contract_address();
        env.authorize_as_current_contract(soroban_sdk::vec![
            &env,
            InvokerContractAuthEntry::Contract(SubContractInvocation {
                context: ContractContext {
                    contract: token.clone(),
                    fn_name: symbol_short!("transfer"),
                    args: (current.clone(), to.clone(), amount).into_val(&env),
                },
                sub_invocations: soroban_sdk::vec![&env],
            }),
        ]);
        ForwarderClient::new(&env, &relay).execute_transfer(&current, &token, &to, &amount);
    }

    /// Executes a delegated transfer requiring authorization from the `spender` contract.
    pub fn execute_transfer(env: Env, spender: Address, token: Address, to: Address, amount: i128) {
        spender.require_auth();
        token::Client::new(&env, &token).transfer(&spender, &to, &amount);
    }

    /// Executes a multi-party atomic swap requiring independent authorizations from both
    /// `user_a` and `user_b`, transferring opposing token legs atomically.
    pub fn swap(
        env: Env,
        user_a: Address,
        token_a: Address,
        amount_a: i128,
        user_b: Address,
        token_b: Address,
        amount_b: i128,
    ) {
        user_a.require_auth();
        user_b.require_auth();
        token::Client::new(&env, &token_a).transfer(&user_a, &user_b, &amount_a);
        token::Client::new(&env, &token_b).transfer(&user_b, &user_a, &amount_b);
    }
}

/// Helper function to perform token transfer with standard authorization.
fn do_transfer(env: &Env, from: &Address, token: &Address, to: &Address, amount: &i128) {
    from.require_auth();
    token::Client::new(env, token).transfer(from, to, amount);
}

#[cfg(test)]
mod generator;
mod test;
