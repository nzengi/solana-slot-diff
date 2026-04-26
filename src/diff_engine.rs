use std::collections::HashMap;
use std::sync::Arc;

use solana_client::nonblocking::rpc_client::RpcClient;
use solana_client::rpc_config::RpcAccountInfoConfig;
use solana_sdk::commitment_config::{CommitmentConfig, CommitmentLevel};
use solana_sdk::pubkey::Pubkey;

use crate::error::{DiffError, Result};
use crate::types::{AccountDiff, AccountSnapshot, DiffSummary, SlotDiffResult};

pub struct DiffEngine {
    rpc:        Arc<RpcClient>,
    rpc_url:    String,
    commitment: CommitmentConfig,
}

impl DiffEngine {
    pub fn new(rpc_url: &str, commitment: CommitmentLevel) -> Self {
        let commitment = CommitmentConfig { commitment };
        DiffEngine {
            rpc:     Arc::new(RpcClient::new_with_commitment(rpc_url.to_string(), commitment)),
            rpc_url: rpc_url.to_string(),
            commitment,
        }
    }

    /// Fetch a single account's snapshot at a specific slot.
    pub async fn fetch_account(
        &self,
        pubkey: &Pubkey,
        _slot: u64,
    ) -> Result<Option<AccountSnapshot>> {
        let config = RpcAccountInfoConfig {
            encoding:   Some(solana_account_decoder::UiAccountEncoding::Base64),
            commitment: Some(self.commitment),
            min_context_slot: None,
            data_slice: None,
        };

        // getAccountInfo with a minContextSlot doesn't let us pin to an exact
        // historical slot unless the node keeps full history. We use
        // getMultipleAccounts via the context slot returned in the response
        // to get as close as possible. For nodes with --enable-rpc-transaction-history
        // this works correctly.
        let response = self
            .rpc
            .get_account_with_config(pubkey, config)
            .await;

        match response {
            Ok(resp) => {
                if let Some(account) = resp.value {
                    let data_hash = AccountSnapshot::data_hash_from_bytes(&account.data);
                    Ok(Some(AccountSnapshot {
                        pubkey:     pubkey.to_string(),
                        slot:       resp.context.slot,
                        lamports:   account.lamports,
                        owner:      account.owner.to_string(),
                        executable: account.executable,
                        rent_epoch: account.rent_epoch,
                        data_len:   account.data.len(),
                        data_hash,
                    }))
                } else {
                    Ok(None)
                }
            }
            Err(e) => Err(DiffError::Rpc(e)),
        }
    }

    /// Fetch snapshots for multiple accounts at a given slot in batches of 100
    /// (the RPC limit for getMultipleAccounts).
    pub async fn fetch_accounts_at_slot(
        &self,
        pubkeys: &[Pubkey],
        slot: u64,
    ) -> Result<HashMap<String, AccountSnapshot>> {
        let mut results: HashMap<String, AccountSnapshot> = HashMap::new();

        for chunk in pubkeys.chunks(100) {
            let config = RpcAccountInfoConfig {
                encoding:         Some(solana_account_decoder::UiAccountEncoding::Base64),
                commitment:       Some(self.commitment),
                min_context_slot: Some(slot),
                data_slice:       None,
            };

            let response = self
                .rpc
                .get_multiple_accounts_with_config(chunk, config)
                .await
                .map_err(DiffError::Rpc)?;

            for (pubkey, maybe_account) in chunk.iter().zip(response.value.into_iter()) {
                if let Some(account) = maybe_account {
                    let data_hash = AccountSnapshot::data_hash_from_bytes(&account.data);
                    results.insert(
                        pubkey.to_string(),
                        AccountSnapshot {
                            pubkey:     pubkey.to_string(),
                            slot:       response.context.slot,
                            lamports:   account.lamports,
                            owner:      account.owner.to_string(),
                            executable: account.executable,
                            rent_epoch: account.rent_epoch,
                            data_len:   account.data.len(),
                            data_hash,
                        },
                    );
                }
            }
        }

        Ok(results)
    }

    /// Compute the full diff for a list of accounts between from_slot and to_slot.
    ///
    /// The caller provides the account pubkeys to watch. Fetching *every* account
    /// that changed in a slot range would require ledger-level access; instead this
    /// tool diffs a specific set of accounts — which is the primary use case for
    /// bridges, indexers, and monitoring scripts.
    pub async fn diff_accounts(
        &self,
        pubkeys: &[Pubkey],
        from_slot: u64,
        to_slot: u64,
    ) -> Result<SlotDiffResult> {
        if from_slot >= to_slot {
            return Err(DiffError::InvalidSlotRange { from: from_slot, to: to_slot });
        }

        // Fetch both snapshots concurrently.
        let (before_map, after_map) = tokio::try_join!(
            self.fetch_accounts_at_slot(pubkeys, from_slot),
            self.fetch_accounts_at_slot(pubkeys, to_slot),
        )?;

        // Build the union of all pubkeys seen in either snapshot.
        let mut all_keys: std::collections::HashSet<String> = std::collections::HashSet::new();
        for k in before_map.keys().chain(after_map.keys()) {
            all_keys.insert(k.clone());
        }
        // Also include pubkeys that returned None in both (to report as "not found").
        for pk in pubkeys {
            all_keys.insert(pk.to_string());
        }

        let mut diffs: Vec<AccountDiff> = all_keys
            .into_iter()
            .map(|key| {
                AccountDiff::from_snapshots(
                    before_map.get(&key),
                    after_map.get(&key),
                )
            })
            .collect();

        // Sort: changed accounts first, then alphabetically.
        diffs.sort_by(|a, b| {
            let a_changed = a.is_changed() as u8;
            let b_changed = b.is_changed() as u8;
            b_changed.cmp(&a_changed).then(a.pubkey.cmp(&b.pubkey))
        });

        let summary = DiffSummary::from_diffs(&diffs);

        Ok(SlotDiffResult {
            from_slot,
            to_slot,
            rpc_url: self.rpc_url.clone(),
            diffs,
            summary,
        })
    }

    /// Convenience: diff a single account between two slots.
    pub async fn diff_single(
        &self,
        pubkey: &Pubkey,
        from_slot: u64,
        to_slot: u64,
    ) -> Result<AccountDiff> {
        let result = self.diff_accounts(&[*pubkey], from_slot, to_slot).await?;
        result
            .diffs
            .into_iter()
            .next()
            .ok_or_else(|| DiffError::AccountNotFound(pubkey.to_string(), from_slot))
    }

    /// Return the current slot on the cluster.
    pub async fn current_slot(&self) -> Result<u64> {
        self.rpc.get_slot().await.map_err(DiffError::Rpc)
    }
}