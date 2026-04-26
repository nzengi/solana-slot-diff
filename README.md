# solana-slot-diff

When a transaction touches an account on Solana, there's no native way to ask "what exactly changed between slot A and slot B?" The only options are pulling full snapshots (hundreds of GB), writing a custom indexer, or querying the account repeatedly and hoping you didn't miss a slot. This tool fills that gap for the common case: you have a set of accounts you care about, and you want to know precisely how their state changed across a slot range.

## What it does

`solana-slot-diff` fetches account state at two slots via `getMultipleAccounts` with `minContextSlot`, computes field-level diffs (lamports, owner, executable flag, data hash), and outputs either a colored terminal report or structured JSON. Requests are batched in groups of 100 (the RPC limit) and the two slot fetches run concurrently.

```
$ solana-slot-diff diff \
    --from 280000000 \
    --to   280000500 \
    --account So11111111111111111111111111111111111111112 \
    --account TokenkegQfeZyiNwAJbNbGKPFXCWuBvf8Ny8suSCEQ

diff slot 280000000 → 280000500  (https://api.mainnet-beta.solana.com)
  2 accounts total  ·  1 modified  ·  0 created  ·  0 deleted  ·  1 unchanged

~ modified  So11111111111111111111111111111111111111112
    lamports  228.4820 SOL → 229.1033 SOL  (+0.6213 SOL)
    data hash a3f1c2d4e5b6  →  9f8e7d6c5b4a
```

## Installation

```bash
cargo install --git https://github.com/nzengi/solana-slot-diff
```

Or build from source:

```bash
git clone https://github.com/nzengi/solana-slot-diff
cd solana-slot-diff
cargo build --release
# binary at ./target/release/solana-slot-diff
```

## Usage

**Diff one or more accounts:**

```bash
solana-slot-diff diff \
  --from 280000000 \
  --to   280000500 \
  --account <PUBKEY1> \
  --account <PUBKEY2>
```

**Shorthand for a single account:**

```bash
solana-slot-diff account <PUBKEY> --from 280000000 --to 280000500
```

**JSON output (for piping into jq or saving):**

```bash
solana-slot-diff diff --from 280000000 --to 280000500 \
  --account <PUBKEY> --json | jq '.diffs[] | select(.kind == "modified")'
```

**Get the current slot:**

```bash
solana-slot-diff slot
```

**Custom RPC / commitment:**

```bash
solana-slot-diff --rpc https://your-rpc.com --commitment finalized diff ...
# or via env var:
SOLANA_RPC_URL=https://your-rpc.com solana-slot-diff diff ...
```

**Show unchanged accounts too:**

```bash
solana-slot-diff diff --from 280000000 --to 280000500 --account <PUBKEY> --all
```

## JSON output schema

```json
{
  "from_slot": 280000000,
  "to_slot": 280000500,
  "rpc_url": "https://api.mainnet-beta.solana.com",
  "summary": {
    "total_accounts": 3,
    "modified": 1,
    "created": 0,
    "deleted": 0,
    "unchanged": 2,
    "total_lamport_delta": 621300000
  },
  "diffs": [
    {
      "pubkey": "So11111111111111111111111111111111111111112",
      "kind": "modified",
      "before_lamports": 228482000000,
      "after_lamports": 229103300000,
      "before_data_hash": "a3f1c2d4e5b6...",
      "after_data_hash": "9f8e7d6c5b4a...",
      "lamport_delta": 621300000,
      ...
    }
  ]
}
```

## Library usage

The diff engine is also available as a library:

```toml
[dependencies]
solana-slot-diff = { git = "https://github.com/nzengi/solana-slot-diff" }
```

```rust
use solana_slot_diff::{DiffEngine, display};
use solana_sdk::commitment_config::CommitmentLevel;

let engine = DiffEngine::new("https://api.mainnet-beta.solana.com", CommitmentLevel::Confirmed);
let result = engine.diff_accounts(&pubkeys, from_slot, to_slot).await?;

// human-readable:
display::print_result(&result, false);

// or work with the data directly:
for diff in result.diffs.iter().filter(|d| d.is_changed()) {
    println!("{}: {:+} lamports", diff.pubkey, diff.lamport_delta);
}
```

## Caveats

**Historical slot pinning.** `getMultipleAccounts` with `minContextSlot` asks the RPC node to respond with state at *at least* that slot — it doesn't guarantee exactly that slot. For precise historical queries you need a node with full ledger history (e.g. a Triton or Helius archive node). On standard public RPC, the "from" slot fetch will return state close to but not necessarily exactly at the requested slot.

**Account set.** This tool diffs a caller-specified set of accounts, not every account that touched during the slot range. Finding all accounts that changed in a range requires ledger-level access that isn't available over RPC.

**Slot gap.** Very large gaps between from and to may be slow if the RPC is rate-limited. For production use, point at a private node or an RPC provider with high rate limits.

## Running tests

```bash
cargo test
```

All 12 tests run without network access (pure unit tests on the diff logic and data structures).

## License

MIT