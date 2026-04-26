use solana_slot_diff::types::{AccountDiff, AccountSnapshot, ChangeKind, DiffSummary};

fn make_snapshot(pubkey: &str, slot: u64, lamports: u64, data: &[u8], owner: &str) -> AccountSnapshot {
    AccountSnapshot {
        pubkey:     pubkey.to_string(),
        slot,
        lamports,
        owner:      owner.to_string(),
        executable: false,
        rent_epoch: 0,
        data_hash:  AccountSnapshot::data_hash_from_bytes(data),
        data_len:   data.len(),
    }
}

// ── ChangeKind detection ──────────────────────────────────────────────────────

#[test]
fn diff_unchanged_when_identical() {
    let before = make_snapshot("acc1", 100, 5_000_000, b"hello", "11111111111111111111111111111111");
    let after  = make_snapshot("acc1", 200, 5_000_000, b"hello", "11111111111111111111111111111111");
    let diff = AccountDiff::from_snapshots(Some(&before), Some(&after));
    assert_eq!(diff.kind, ChangeKind::Unchanged);
    assert_eq!(diff.lamport_delta, 0);
}

#[test]
fn diff_modified_on_lamport_change() {
    let before = make_snapshot("acc1", 100, 1_000_000, b"data", "11111111111111111111111111111111");
    let after  = make_snapshot("acc1", 200, 2_000_000, b"data", "11111111111111111111111111111111");
    let diff = AccountDiff::from_snapshots(Some(&before), Some(&after));
    assert_eq!(diff.kind, ChangeKind::Modified);
    assert_eq!(diff.lamport_delta, 1_000_000);
}

#[test]
fn diff_modified_on_data_change() {
    let before = make_snapshot("acc1", 100, 5_000, b"old data", "11111111111111111111111111111111");
    let after  = make_snapshot("acc1", 200, 5_000, b"new data", "11111111111111111111111111111111");
    let diff = AccountDiff::from_snapshots(Some(&before), Some(&after));
    assert_eq!(diff.kind, ChangeKind::Modified);
    assert_ne!(diff.before_data_hash, diff.after_data_hash);
}

#[test]
fn diff_created_when_no_before() {
    let after = make_snapshot("acc1", 200, 5_000, b"new", "11111111111111111111111111111111");
    let diff = AccountDiff::from_snapshots(None, Some(&after));
    assert_eq!(diff.kind, ChangeKind::Created);
    assert_eq!(diff.before_lamports, None);
    assert_eq!(diff.after_lamports, Some(5_000));
    assert_eq!(diff.lamport_delta, 5_000);
}

#[test]
fn diff_deleted_when_no_after() {
    let before = make_snapshot("acc1", 100, 3_000, b"old", "11111111111111111111111111111111");
    let diff = AccountDiff::from_snapshots(Some(&before), None);
    assert_eq!(diff.kind, ChangeKind::Deleted);
    assert_eq!(diff.lamport_delta, -(3_000_i128));
}

#[test]
fn diff_owner_change_is_modified() {
    let before = make_snapshot("acc1", 100, 5_000, b"data", "11111111111111111111111111111111");
    let mut after = make_snapshot("acc1", 200, 5_000, b"data", "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf8Ny8suSCEQ");
    after.data_hash = before.data_hash.clone(); // same data, different owner
    let diff = AccountDiff::from_snapshots(Some(&before), Some(&after));
    assert_eq!(diff.kind, ChangeKind::Modified);
    assert_ne!(diff.before_owner, diff.after_owner);
}

// ── DiffSummary ───────────────────────────────────────────────────────────────

#[test]
fn summary_counts_correctly() {
    let diffs = vec![
        AccountDiff::from_snapshots(
            Some(&make_snapshot("a", 1, 1000, b"x", "sys")),
            Some(&make_snapshot("a", 2, 2000, b"x", "sys")), // modified
        ),
        AccountDiff::from_snapshots(
            None,
            Some(&make_snapshot("b", 2, 500, b"y", "sys")), // created
        ),
        AccountDiff::from_snapshots(
            Some(&make_snapshot("c", 1, 300, b"z", "sys")),
            None, // deleted
        ),
        AccountDiff::from_snapshots(
            Some(&make_snapshot("d", 1, 100, b"w", "sys")),
            Some(&make_snapshot("d", 2, 100, b"w", "sys")), // unchanged
        ),
    ];

    let summary = DiffSummary::from_diffs(&diffs);
    assert_eq!(summary.total_accounts, 4);
    assert_eq!(summary.modified,  1);
    assert_eq!(summary.created,   1);
    assert_eq!(summary.deleted,   1);
    assert_eq!(summary.unchanged, 1);
    // delta: +1000 (modified) +500 (created) -300 (deleted) +0 (unchanged)
    assert_eq!(summary.total_lamport_delta, 1_000 + 500 - 300);
}

// ── Data hash ────────────────────────────────────────────────────────────────

#[test]
fn data_hash_deterministic() {
    let h1 = AccountSnapshot::data_hash_from_bytes(b"solana");
    let h2 = AccountSnapshot::data_hash_from_bytes(b"solana");
    assert_eq!(h1, h2);
}

#[test]
fn data_hash_differs_for_different_data() {
    let h1 = AccountSnapshot::data_hash_from_bytes(b"foo");
    let h2 = AccountSnapshot::data_hash_from_bytes(b"bar");
    assert_ne!(h1, h2);
}

#[test]
fn data_hash_is_64_hex_chars() {
    let h = AccountSnapshot::data_hash_from_bytes(b"test data");
    assert_eq!(h.len(), 64);
    assert!(h.chars().all(|c| c.is_ascii_hexdigit()));
}

// ── is_changed helper ─────────────────────────────────────────────────────────

#[test]
fn is_changed_false_for_unchanged() {
    let snap = make_snapshot("x", 1, 1000, b"data", "sys");
    let diff = AccountDiff::from_snapshots(Some(&snap), Some(&snap));
    assert!(!diff.is_changed());
}

#[test]
fn is_changed_true_for_all_other_kinds() {
    let snap = make_snapshot("x", 1, 1000, b"data", "sys");
    let modified = {
        let mut after = snap.clone();
        after.lamports = 2000;
        AccountDiff::from_snapshots(Some(&snap), Some(&after))
    };
    assert!(modified.is_changed());

    let created = AccountDiff::from_snapshots(None, Some(&snap));
    assert!(created.is_changed());

    let deleted = AccountDiff::from_snapshots(Some(&snap), None);
    assert!(deleted.is_changed());
}