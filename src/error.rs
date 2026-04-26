use thiserror::Error;

#[derive(Debug, Error)]
pub enum DiffError {
    #[error("RPC error: {0}")]
    Rpc(#[from] solana_client::client_error::ClientError),

    #[error("slot {0} not found or not yet confirmed")]
    SlotNotFound(u64),

    #[error("from_slot ({from}) must be less than to_slot ({to})")]
    InvalidSlotRange { from: u64, to: u64 },

    #[error("account {0} not found at slot {1}")]
    AccountNotFound(String, u64),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub type Result<T> = std::result::Result<T, DiffError>;