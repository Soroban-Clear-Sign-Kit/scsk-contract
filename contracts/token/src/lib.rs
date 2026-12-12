#![no_std]

mod contract;
pub use contract::*;

#[cfg(test)]
mod test {
    extern crate std;
    use super::*;
    use soroban_sdk::{
        Address, Env, IntoVal, String, Symbol,
        testutils::{
            Address as _, Events, Ledger as _,
            storage::{Instance as _, Persistent as _},
        },
    };

    fn setup(env: &Env) -> (TokenClient<'_>, Address, Address, Address) {
        let admin = Address::generate(env);
        let user1 = Address::generate(env);
        let user2 = Address::generate(env);

        let contract_id = env.register(Token, ());
        let client = TokenClient::new(env, &contract_id);

        client.initialize(
            &admin,
            &7,
            &String::from_str(env, "Token"),
            &String::from_str(env, "TKN"),
        );

        (client, admin, user1, user2)
    }

    #[test]
    fn test_token_flow() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        let contract_id = client.address.clone();

        env.mock_all_auths();
        client.mint(&user1, &1000);

        let all_events = env.events().all();
        assert_eq!(
            all_events,
            soroban_sdk::vec![
                &env,
                (
                    contract_id.clone(),
                    (Symbol::new(&env, "mint"), user1.clone()).into_val(&env),
                    1000_i128.into_val(&env)
                )
            ]
        );

        assert_eq!(client.balance(&user1), 1000);

        // Transfer
        client.transfer(&user1, &user2, &200);

        assert_eq!(
            env.events().all(),
            soroban_sdk::vec![
                &env,
                (
                    contract_id.clone(),
                    (Symbol::new(&env, "transfer"), user1.clone(), user2.clone()).into_val(&env),
                    200_i128.into_val(&env)
                )
            ]
        );

        assert_eq!(client.balance(&user1), 800);
        assert_eq!(client.balance(&user2), 200);

        // Approve (SEP-41 specifies data = [amount, expiration_ledger] in vec format)
        client.approve(&user1, &user2, &500, &100);
        assert_eq!(
            env.events().all(),
            soroban_sdk::vec![
                &env,
                (
                    contract_id.clone(),
                    (Symbol::new(&env, "approve"), user1.clone(), user2.clone()).into_val(&env),
                    (500_i128, 100_u32).into_val(&env)
                )
            ]
        );
        assert_eq!(client.allowance(&user1, &user2), 500);

        // Transfer from
        client.transfer_from(&user2, &user1, &user2, &300);
        assert_eq!(client.balance(&user1), 500);
        assert_eq!(client.balance(&user2), 500);
        assert_eq!(client.allowance(&user1, &user2), 200);

        // Burn
        client.burn(&user1, &100);
        assert_eq!(
            env.events().all(),
            soroban_sdk::vec![
                &env,
                (
                    contract_id.clone(),
                    (Symbol::new(&env, "burn"), user1.clone()).into_val(&env),
                    100_i128.into_val(&env)
                )
            ]
        );
        assert_eq!(client.balance(&user1), 400);

        // Clawback
        client.clawback(&user2, &100);
        assert_eq!(
            env.events().all(),
            soroban_sdk::vec![
                &env,
                (
                    contract_id.clone(),
                    (Symbol::new(&env, "clawback"), user2.clone()).into_val(&env),
                    100_i128.into_val(&env)
                )
            ]
        );
        assert_eq!(client.balance(&user2), 400);

        // Burn from
        client.approve(&user2, &user1, &50, &100);
        env.events().all();
        client.burn_from(&user1, &user2, &50);

        assert_eq!(
            env.events().all(),
            soroban_sdk::vec![
                &env,
                (
                    contract_id.clone(),
                    (Symbol::new(&env, "burn"), user2.clone()).into_val(&env),
                    50_i128.into_val(&env)
                )
            ]
        );
        assert_eq!(client.balance(&user2), 350);
    }

    // --- Interface function tests ---

    #[test]
    fn test_allowance() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        assert_eq!(client.allowance(&user1, &user2), 0);
        client.approve(&user1, &user2, &300, &50);
        assert_eq!(client.allowance(&user1, &user2), 300);
    }

    #[test]
    fn test_approve() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        // Initial approve
        client.approve(&user1, &user2, &400, &100);
        assert_eq!(client.allowance(&user1, &user2), 400);

        // Overwrite approve
        client.approve(&user1, &user2, &250, &150);
        assert_eq!(client.allowance(&user1, &user2), 250);

        // Clear allowance with 0
        client.approve(&user1, &user2, &0, &200);
        assert_eq!(client.allowance(&user1, &user2), 0);
    }

    #[test]
    fn test_balance() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        assert_eq!(client.balance(&user1), 0);
        assert_eq!(client.balance(&user2), 0);
        client.mint(&user1, &750);
        assert_eq!(client.balance(&user1), 750);
        assert_eq!(client.balance(&user2), 0);
    }

    #[test]
    fn test_transfer() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &1000);
        client.transfer(&user1, &user2, &400);

        assert_eq!(client.balance(&user1), 600);
        assert_eq!(client.balance(&user2), 400);
    }

    #[test]
    fn test_transfer_from() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &1000);
        client.approve(&user1, &user2, &500, &100);
        client.transfer_from(&user2, &user1, &user2, &350);

        assert_eq!(client.balance(&user1), 650);
        assert_eq!(client.balance(&user2), 350);
        assert_eq!(client.allowance(&user1, &user2), 150);
    }

    #[test]
    fn test_burn() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &500);
        client.burn(&user1, &150);
        assert_eq!(client.balance(&user1), 350);
    }

    #[test]
    fn test_burn_from() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &500);
        client.approve(&user1, &user2, &200, &100);
        client.burn_from(&user2, &user1, &80);

        assert_eq!(client.balance(&user1), 420);
        assert_eq!(client.allowance(&user1, &user2), 120);
    }

    #[test]
    fn test_decimals() {
        let env = Env::default();
        let (client, _admin, _user1, _user2) = setup(&env);
        assert_eq!(client.decimals(), 7);
    }

    #[test]
    fn test_name() {
        let env = Env::default();
        let (client, _admin, _user1, _user2) = setup(&env);
        assert_eq!(client.name(), String::from_str(&env, "Token"));
    }

    #[test]
    fn test_symbol() {
        let env = Env::default();
        let (client, _admin, _user1, _user2) = setup(&env);
        assert_eq!(client.symbol(), String::from_str(&env, "TKN"));
    }

    // --- Edge Case Tests ---

    #[test]
    fn test_expired_allowance_read() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.approve(&user1, &user2, &500, &10);
        assert_eq!(client.allowance(&user1, &user2), 500);

        // Advance ledger past expiration
        env.ledger().with_mut(|l| {
            l.sequence_number = 11;
        });

        // Expired allowance returns 0
        assert_eq!(client.allowance(&user1, &user2), 0);
    }

    #[test]
    #[should_panic(expected = "expired allowance")]
    fn test_expired_allowance_transfer_from() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &1000);
        client.approve(&user1, &user2, &500, &10);

        // Advance ledger past expiration
        env.ledger().with_mut(|l| {
            l.sequence_number = 11;
        });

        client.transfer_from(&user2, &user1, &user2, &100);
    }

    #[test]
    #[should_panic(expected = "expired allowance")]
    fn test_expired_allowance_burn_from() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &1000);
        client.approve(&user1, &user2, &500, &10);

        // Advance ledger past expiration
        env.ledger().with_mut(|l| {
            l.sequence_number = 11;
        });

        client.burn_from(&user2, &user1, &100);
    }

    #[test]
    #[should_panic(expected = "expired allowance")]
    fn test_approve_expired_expiration_ledger() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        env.ledger().with_mut(|l| {
            l.sequence_number = 50;
        });

        // Attempting to approve with expiration_ledger less than current ledger must panic
        client.approve(&user1, &user2, &100, &49);
    }

    #[test]
    fn test_zero_amount_transfer() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &100);
        client.transfer(&user1, &user2, &0);
        assert_eq!(client.balance(&user1), 100);
        assert_eq!(client.balance(&user2), 0);
    }

    #[test]
    fn test_zero_amount_transfer_from() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &100);
        client.approve(&user1, &user2, &50, &100);
        client.transfer_from(&user2, &user1, &user2, &0);

        assert_eq!(client.balance(&user1), 100);
        assert_eq!(client.balance(&user2), 0);
        assert_eq!(client.allowance(&user1, &user2), 50);
    }

    #[test]
    fn test_zero_amount_approve() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.approve(&user1, &user2, &100, &50);
        assert_eq!(client.allowance(&user1, &user2), 100);

        client.approve(&user1, &user2, &0, &50);
        assert_eq!(client.allowance(&user1, &user2), 0);
    }

    #[test]
    fn test_zero_amount_burn() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &100);
        client.burn(&user1, &0);
        assert_eq!(client.balance(&user1), 100);
    }

    #[test]
    fn test_zero_amount_burn_from() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &100);
        client.approve(&user1, &user2, &50, &100);
        client.burn_from(&user2, &user1, &0);

        assert_eq!(client.balance(&user1), 100);
        assert_eq!(client.allowance(&user1, &user2), 50);
    }

    #[test]
    #[should_panic(expected = "insufficient balance")]
    fn test_transfer_above_balance() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &100);
        client.transfer(&user1, &user2, &101);
    }

    #[test]
    #[should_panic(expected = "insufficient balance")]
    fn test_transfer_from_above_balance() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &50);
        client.approve(&user1, &user2, &500, &100);
        // Allowance is sufficient (500 >= 100), but balance is only 50
        client.transfer_from(&user2, &user1, &user2, &100);
    }

    #[test]
    #[should_panic(expected = "insufficient allowance")]
    fn test_transfer_from_above_allowance() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &1000);
        client.approve(&user1, &user2, &100, &100);
        client.transfer_from(&user2, &user1, &user2, &101);
    }

    #[test]
    #[should_panic(expected = "insufficient balance")]
    fn test_burn_above_balance() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &50);
        client.burn(&user1, &51);
    }

    #[test]
    #[should_panic(expected = "insufficient balance")]
    fn test_burn_from_above_balance() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &50);
        client.approve(&user1, &user2, &200, &100);
        client.burn_from(&user2, &user1, &51);
    }

    #[test]
    fn test_self_transfer() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &300);
        client.transfer(&user1, &user1, &100);
        assert_eq!(client.balance(&user1), 300);
    }

    #[test]
    #[should_panic(expected = "insufficient balance")]
    fn test_self_transfer_insufficient_balance() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &50);
        client.transfer(&user1, &user1, &51);
    }

    #[test]
    fn test_self_transfer_from() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &500);
        client.approve(&user1, &user2, &200, &100);
        client.transfer_from(&user2, &user1, &user1, &150);

        assert_eq!(client.balance(&user1), 500);
        assert_eq!(client.allowance(&user1, &user2), 50);
    }

    #[test]
    #[should_panic(expected = "negative amount")]
    fn test_negative_amount_transfer() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();
        client.transfer(&user1, &user2, &-1);
    }

    #[test]
    #[should_panic(expected = "negative amount")]
    fn test_negative_amount_transfer_from() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();
        client.transfer_from(&user2, &user1, &user2, &-1);
    }

    #[test]
    #[should_panic(expected = "negative amount")]
    fn test_negative_amount_approve() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();
        client.approve(&user1, &user2, &-1, &100);
    }

    #[test]
    #[should_panic(expected = "negative amount")]
    fn test_negative_amount_burn() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();
        client.burn(&user1, &-1);
    }

    #[test]
    #[should_panic(expected = "negative amount")]
    fn test_negative_amount_burn_from() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();
        client.burn_from(&user2, &user1, &-1);
    }

    #[test]
    #[should_panic(expected = "negative amount")]
    fn test_negative_amount_mint() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();
        client.mint(&user1, &-1);
    }

    #[test]
    #[should_panic(expected = "negative amount")]
    fn test_negative_amount_clawback() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();
        client.clawback(&user1, &-1);
    }

    #[test]
    #[should_panic]
    fn test_mint_without_admin_auth() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        // No mock auths, must panic
        client.mint(&user1, &100);
    }

    #[test]
    #[should_panic(expected = "already initialized")]
    fn test_initialize_twice() {
        let env = Env::default();
        let (client, admin, _user1, _user2) = setup(&env);
        client.initialize(
            &admin,
            &7,
            &String::from_str(&env, "Token"),
            &String::from_str(&env, "TKN"),
        );
    }

    #[test]
    fn test_set_admin() {
        let env = Env::default();
        let (client, admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        assert_eq!(client.admin(), admin);
        client.set_admin(&user1);
        assert_eq!(client.admin(), user1);
        // user1 is now admin, can mint
        client.mint(&user2, &500);
        assert_eq!(client.balance(&user2), 500);
    }

    #[test]
    fn test_set_authorized() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();

        assert!(client.authorized(&user1));
        client.set_authorized(&user1, &false);
        assert!(!client.authorized(&user1));
        client.set_authorized(&user1, &true);
        assert!(client.authorized(&user1));
    }

    #[test]
    fn test_deauthorized_account_restrictions_and_clawback() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &1000);
        client.mint(&user2, &500);
        client.approve(&user1, &user2, &400, &1000);

        // Freeze user1
        client.set_authorized(&user1, &false);
        assert!(!client.authorized(&user1));

        // Deauthorized account cannot send, receive, mint, burn, transfer_from, or burn_from
        assert!(client.try_transfer(&user1, &user2, &100).is_err());
        assert!(client.try_transfer(&user2, &user1, &100).is_err());
        assert!(client.try_mint(&user1, &100).is_err());
        assert!(client.try_burn(&user1, &100).is_err());
        assert!(
            client
                .try_transfer_from(&user2, &user1, &user2, &100)
                .is_err()
        );
        assert!(client.try_burn_from(&user2, &user1, &100).is_err());

        // Balances and allowance unchanged after all rejected operations
        assert_eq!(client.balance(&user1), 1000);
        assert_eq!(client.balance(&user2), 500);
        assert_eq!(client.allowance(&user1, &user2), 400);

        // Admin clawback MUST still succeed on a deauthorized account
        client.clawback(&user1, &250);
        assert_eq!(client.balance(&user1), 750);

        // Re-authorizing restores normal operations
        client.set_authorized(&user1, &true);
        client.transfer(&user1, &user2, &150);
        assert_eq!(client.balance(&user1), 600);
        assert_eq!(client.balance(&user2), 650);
    }

    #[test]
    #[should_panic(expected = "decimals must be <= 18")]
    fn test_initialize_rejects_excessive_decimals() {
        let env = Env::default();
        let admin = Address::generate(&env);
        let contract_id = env.register(Token, ());
        let client = TokenClient::new(&env, &contract_id);
        client.initialize(
            &admin,
            &19,
            &String::from_str(&env, "Bad"),
            &String::from_str(&env, "BAD"),
        );
    }

    #[test]
    #[should_panic(expected = "insufficient allowance")]
    fn test_missing_allowance_on_nonzero_ledger_reports_insufficient() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &500);
        env.ledger().with_mut(|l| {
            l.sequence_number = 5_000_000;
        });

        // No prior allowance exists; must report insufficient allowance, not expired allowance
        client.transfer_from(&user2, &user1, &user2, &10);
    }

    #[test]
    fn test_zero_amount_transfer_from_without_prior_allowance_on_nonzero_ledger() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &500);
        env.ledger().with_mut(|l| {
            l.sequence_number = 5_000_000;
        });

        client.transfer_from(&user2, &user1, &user2, &0);
        assert_eq!(client.balance(&user1), 500);
        assert_eq!(client.balance(&user2), 0);
    }

    #[test]
    #[should_panic(expected = "balance overflow")]
    fn test_mint_overflow_panics() {
        let env = Env::default();
        let (client, _admin, user1, _user2) = setup(&env);
        env.mock_all_auths();

        client.mint(&user1, &i128::MAX);
        client.mint(&user1, &1);
    }

    #[test]
    fn test_ttl_extension_instance_and_persistent() {
        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        env.mock_all_auths();

        // Perform balance, allowance, and metadata calls
        client.mint(&user1, &1000);
        client.approve(&user1, &user2, &500, &1000);
        client.transfer(&user1, &user2, &100);

        assert_eq!(client.balance(&user1), 900);
        assert_eq!(client.balance(&user2), 100);
        assert_eq!(client.allowance(&user1, &user2), 500);
        assert_eq!(client.decimals(), 7);
        assert_eq!(client.name(), String::from_str(&env, "Token"));
        assert_eq!(client.symbol(), String::from_str(&env, "TKN"));
    }

    #[test]
    fn test_ttl_boundary_extensions_instance_balance_allowance_state() {
        const DAY_IN_LEDGERS: u32 = 17_280;
        const INSTANCE_BUMP: u32 = 7 * DAY_IN_LEDGERS; // 120_960
        const PERSISTENT_BUMP: u32 = 30 * DAY_IN_LEDGERS; // 518_400

        let env = Env::default();
        let (client, _admin, user1, user2) = setup(&env);
        let contract_id = client.address.clone();
        env.mock_all_auths();

        client.mint(&user1, &1_000);
        client.approve(&user1, &user2, &500, &200_000);
        client.set_authorized(&user1, &true);

        // 1. Above threshold (10_000 < 1 day = 17_280): remaining TTL is still above
        //    threshold (6d for instance, 29d for persistent), so reads MUST NOT bump.
        env.ledger().with_mut(|l| {
            l.sequence_number = 10_000;
        });

        assert_eq!(client.balance(&user1), 1_000);
        assert_eq!(client.allowance(&user1, &user2), 500);
        assert!(client.authorized(&user1));

        let (inst_ttl, bal_ttl, allow_ttl, state_ttl) = env.as_contract(&contract_id, || {
            (
                env.storage().instance().get_ttl(),
                env.storage()
                    .persistent()
                    .get_ttl(&DataKey::Balance(user1.clone())),
                env.storage()
                    .persistent()
                    .get_ttl(&DataKey::Allowance(AllowanceDataKey {
                        from: user1.clone(),
                        spender: user2.clone(),
                    })),
                env.storage()
                    .persistent()
                    .get_ttl(&DataKey::State(user1.clone())),
            )
        });

        assert_eq!(inst_ttl, INSTANCE_BUMP - 10_000);
        assert_eq!(bal_ttl, PERSISTENT_BUMP - 10_000);
        assert_eq!(allow_ttl, PERSISTENT_BUMP - 10_000);
        assert_eq!(state_ttl, PERSISTENT_BUMP - 10_000);

        // 2. Below threshold (20_000 > 1 day = 17_280): remaining TTL drops below
        //    threshold, so reads/writes MUST extend instance and persistent entries
        //    to their full bump amounts.
        env.ledger().with_mut(|l| {
            l.sequence_number = 20_000;
        });

        assert_eq!(client.balance(&user1), 1_000);
        assert_eq!(client.allowance(&user1, &user2), 500);
        client.set_authorized(&user1, &true);

        let (inst_ttl, bal_ttl, allow_ttl, state_ttl) = env.as_contract(&contract_id, || {
            (
                env.storage().instance().get_ttl(),
                env.storage()
                    .persistent()
                    .get_ttl(&DataKey::Balance(user1.clone())),
                env.storage()
                    .persistent()
                    .get_ttl(&DataKey::Allowance(AllowanceDataKey {
                        from: user1.clone(),
                        spender: user2.clone(),
                    })),
                env.storage()
                    .persistent()
                    .get_ttl(&DataKey::State(user1.clone())),
            )
        });

        assert_eq!(inst_ttl, INSTANCE_BUMP);
        assert_eq!(bal_ttl, PERSISTENT_BUMP);
        assert_eq!(allow_ttl, PERSISTENT_BUMP);
        assert_eq!(state_ttl, PERSISTENT_BUMP);

        // 3. Advance past allowance expiration_ledger (200_000): expired allowance
        //    returns 0 and MUST NOT bump its persistent TTL.
        env.ledger().with_mut(|l| {
            l.sequence_number = 200_001;
        });
        assert_eq!(client.allowance(&user1, &user2), 0);
        let expired_allow_ttl = env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::Allowance(AllowanceDataKey {
                    from: user1.clone(),
                    spender: user2.clone(),
                }))
        });
        assert_eq!(expired_allow_ttl, PERSISTENT_BUMP - (200_001 - 20_000));
    }
}

#[cfg(test)]
mod properties;

#[cfg(test)]
mod parity {
    extern crate std;
    use super::*;
    use soroban_sdk::{
        Address, Env, String,
        testutils::{Address as _, Ledger as _},
        token::{StellarAssetClient, TokenClient as SacTokenClient},
        xdr::AccountFlags,
    };

    /// Side-by-side parity test executing identical operation sequences against
    /// `contracts/token` (SEP-41 reference) and Stellar's native Stellar Asset Contract (SAC v2).
    #[test]
    fn test_sep41_vs_sac_state_and_error_parity() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|l| {
            l.sequence_number = 100;
        });

        let admin = Address::generate(&env);
        let alice = Address::generate(&env);
        let bob = Address::generate(&env);
        let spender = Address::generate(&env);

        // Deploy SEP-41 reference Token
        let sep41_id = env.register(Token, ());
        let sep41 = TokenClient::new(&env, &sep41_id);
        sep41.initialize(
            &admin,
            &7,
            &String::from_str(&env, "Parity Token"),
            &String::from_str(&env, "PAR"),
        );

        // Deploy native SAC v2 with revocable & clawback flags enabled
        let sac_reg = env.register_stellar_asset_contract_v2(admin.clone());
        sac_reg.issuer().set_flag(AccountFlags::RevocableFlag);
        sac_reg.issuer().set_flag(AccountFlags::ClawbackEnabledFlag);
        let sac_id = sac_reg.address();
        let sac_admin = StellarAssetClient::new(&env, &sac_id);
        let sac = SacTokenClient::new(&env, &sac_id);

        // 1. Mint parity
        sep41.mint(&alice, &1_000);
        sac_admin.mint(&alice, &1_000);
        assert_eq!(sep41.balance(&alice), sac.balance(&alice));
        assert_eq!(sep41.balance(&bob), sac.balance(&bob));

        // 2. Transfer + self-transfer parity
        sep41.transfer(&alice, &bob, &250);
        sac.transfer(&alice, &bob, &250);
        sep41.transfer(&alice, &alice, &50);
        sac.transfer(&alice, &alice, &50);
        assert_eq!(sep41.balance(&alice), sac.balance(&alice));
        assert_eq!(sep41.balance(&bob), sac.balance(&bob));

        // 3. Approve + transfer_from + burn_from parity
        sep41.approve(&alice, &spender, &300, &200);
        sac.approve(&alice, &spender, &300, &200);
        assert_eq!(
            sep41.allowance(&alice, &spender),
            sac.allowance(&alice, &spender)
        );

        sep41.transfer_from(&spender, &alice, &bob, &120);
        sac.transfer_from(&spender, &alice, &bob, &120);
        sep41.burn_from(&spender, &alice, &80);
        sac.burn_from(&spender, &alice, &80);
        assert_eq!(sep41.balance(&alice), sac.balance(&alice));
        assert_eq!(sep41.balance(&bob), sac.balance(&bob));
        assert_eq!(
            sep41.allowance(&alice, &spender),
            sac.allowance(&alice, &spender)
        );

        // 4. Burn parity
        sep41.burn(&bob, &70);
        sac.burn(&bob, &70);
        assert_eq!(sep41.balance(&bob), sac.balance(&bob));

        // 5. Expired allowance parity
        env.ledger().with_mut(|l| {
            l.sequence_number = 201;
        });
        assert_eq!(sep41.allowance(&alice, &spender), 0);
        assert_eq!(sac.allowance(&alice, &spender), 0);
        assert!(
            sep41
                .try_transfer_from(&spender, &alice, &bob, &10)
                .is_err()
        );
        assert!(sac.try_transfer_from(&spender, &alice, &bob, &10).is_err());

        // 6. Deauthorization + clawback parity
        sep41.set_authorized(&alice, &false);
        sac_admin.set_authorized(&alice, &false);
        assert_eq!(sep41.authorized(&alice), sac_admin.authorized(&alice));
        assert!(sep41.try_transfer(&alice, &bob, &10).is_err());
        assert!(sac.try_transfer(&alice, &bob, &10).is_err());

        sep41.clawback(&alice, &100);
        sac_admin.clawback(&alice, &100);
        assert_eq!(sep41.balance(&alice), sac.balance(&alice));

        // 7. Re-authorize parity
        sep41.set_authorized(&alice, &true);
        sac_admin.set_authorized(&alice, &true);
        sep41.transfer(&alice, &bob, &50);
        sac.transfer(&alice, &bob, &50);
        assert_eq!(sep41.balance(&alice), sac.balance(&alice));
        assert_eq!(sep41.balance(&bob), sac.balance(&bob));
    }
}
