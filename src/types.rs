use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The kind of change an account underwent between two slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// Account existed in both slots but some field changed.
    Modified,
    /// Account did not exist at from_slot, appeared at to_slot.
    Created,
    /// Account existed at from_slot, gone (zero lamports / closed) at to_slot.
    Deleted,
    /// Account exists in both slots and is identical.
    Unchanged,
}

impl std::fmt::Display for ChangeKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChangeKind::Modified  => write!(f, "modified"),
            ChangeKind::Created   => write!(f, "created"),
            ChangeKind::Deleted   => write!(f, "deleted"),
            ChangeKind::Unchanged => write!(f, "unchanged"),
        }
    }
}

/// Snapshot of a single account at a specific slot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSnapshot {
    pub pubkey:     String,
    pub slot:       u64,
    pub lamports:   u64,
    pub owner:      String,
    pub executable: bool,
    pub rent_epoch: u64,
    /// SHA-256 of the raw account data bytes.
    pub data_hash:  String,
    /// Raw data length in bytes.
    pub data_len:   usize,
}

impl AccountSnapshot {
    pub fn data_hash_from_bytes(data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        hex::encode(hasher.finalize())
    }
}

/// The diff between a single account at two slots.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountDiff {
    pub pubkey: String,
    pub kind:   ChangeKind,

    // before state (None if Created)
    pub before_lamports:   Option<u64>,
    pub before_owner:      Option<String>,
    pub before_executable: Option<bool>,
    pub before_data_hash:  Option<String>,
    pub before_data_len:   Option<usize>,

    // after state (None if Deleted)
    pub after_lamports:   Option<u64>,
    pub after_owner:      Option<String>,
    pub after_executable: Option<bool>,
    pub after_data_hash:  Option<String>,
    pub after_data_len:   Option<usize>,

    /// Lamport delta (positive = gained, negative = lost).
    pub lamport_delta: i128,
}

impl AccountDiff {
    pub fn from_snapshots(before: Option<&AccountSnapshot>, after: Option<&AccountSnapshot>) -> Self {
        let pubkey = before
            .map(|s| s.pubkey.clone())
            .or_else(|| after.map(|s| s.pubkey.clone()))
            .unwrap_or_default();

        let kind = match (before, after) {
            (None, Some(_))   => ChangeKind::Created,
            (Some(_), None)   => ChangeKind::Deleted,
            (Some(b), Some(a)) => {
                if b.lamports   == a.lamports
                    && b.owner      == a.owner
                    && b.executable == a.executable
                    && b.data_hash  == a.data_hash
                {
                    ChangeKind::Unchanged
                } else {
                    ChangeKind::Modified
                }
            }
            (None, None) => ChangeKind::Unchanged,
        };

        let before_lamports = before.map(|s| s.lamports);
        let after_lamports  = after.map(|s| s.lamports);
        let lamport_delta   = after_lamports.unwrap_or(0) as i128
            - before_lamports.unwrap_or(0) as i128;

        AccountDiff {
            pubkey,
            kind,
            before_lamports,
            before_owner:      before.map(|s| s.owner.clone()),
            before_executable: before.map(|s| s.executable),
            before_data_hash:  before.map(|s| s.data_hash.clone()),
            before_data_len:   before.map(|s| s.data_len),
            after_lamports,
            after_owner:       after.map(|s| s.owner.clone()),
            after_executable:  after.map(|s| s.executable),
            after_data_hash:   after.map(|s| s.data_hash.clone()),
            after_data_len:    after.map(|s| s.data_len),
            lamport_delta,
        }
    }

    pub fn is_changed(&self) -> bool {
        self.kind != ChangeKind::Unchanged
    }
}

/// Aggregated result of diffing all accounts between two slots.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotDiffResult {
    pub from_slot:  u64,
    pub to_slot:    u64,
    pub rpc_url:    String,
    pub diffs:      Vec<AccountDiff>,
    pub summary:    DiffSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffSummary {
    pub total_accounts: usize,
    pub modified:       usize,
    pub created:        usize,
    pub deleted:        usize,
    pub unchanged:      usize,
    pub total_lamport_delta: i128,
}

impl DiffSummary {
    pub fn from_diffs(diffs: &[AccountDiff]) -> Self {
        let mut summary = DiffSummary {
            total_accounts:      diffs.len(),
            modified:            0,
            created:             0,
            deleted:             0,
            unchanged:           0,
            total_lamport_delta: 0,
        };
        for d in diffs {
            match d.kind {
                ChangeKind::Modified  => summary.modified  += 1,
                ChangeKind::Created   => summary.created   += 1,
                ChangeKind::Deleted   => summary.deleted   += 1,
                ChangeKind::Unchanged => summary.unchanged += 1,
            }
            summary.total_lamport_delta += d.lamport_delta;
        }
        summary
    }
}