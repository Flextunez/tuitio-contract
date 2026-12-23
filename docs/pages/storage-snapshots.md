# Storage snapshots

`storage-snapshots/` records the persistent and instance storage layout of each
contract: every `DataKey` variant, its storage class, its key payload type and
its value type, plus the ordered fields of every stored struct and the ordered
variants of every stored enum.

## Current snapshots

- `storage-snapshots/tuition-escrow.json`
- `storage-snapshots/institution-registry.json`
- `storage-snapshots/archive/` keeps the snapshot of each previous release.

## How it is enforced

1. `cargo test` runs `storage_layout_test` in both contracts. The test rebuilds
   the canonical snapshot from the live `DataKey`, struct and enum definitions
   and compares it byte-for-byte with the committed JSON. An exhaustive match
   on `DataKey` and compile-time struct construction mean a new key or field
   fails the build until the snapshot is updated.
2. CI runs `scripts/check_storage_layout.py` against the snapshot on the base
   branch. Removed keys or types, changed storage classes, changed payload or
   value types, reordered or removed struct fields and reordered or removed
   enum variants fail the check. Additions are printed and allowed only when
   the change is additive.

## Changing the layout

1. Make the contract change.
2. Update the snapshot JSON and run `cargo test` until the snapshot test passes.
3. Run the compatibility check locally against the upstream base snapshot:

   ```bash
   python3 scripts/check_storage_layout.py \
     storage-snapshots/archive/tuition-escrow-pre-rate-limit.json \
     storage-snapshots/tuition-escrow.json
   python3 scripts/check_storage_layout.py \
     storage-snapshots/archive/institution-registry-pre-rate-limit.json \
     storage-snapshots/institution-registry.json
   ```

4. If the check reports a breaking change, add a migration path and record it
   in the pull request. If the release changes the schema, copy the released
   snapshot into `storage-snapshots/archive/` with its release tag.

`archive/*-v0.2.0.json` keeps the released v0.2.0 layout. The
`archive/*-pre-rate-limit.json` files capture the upstream base schema just
before this change (including beneficiary indexing, evidence hashes, lifecycle
totals and institution contacts). Against that base, the rate-limit release
only adds `RateLimit` (instance) and `GrantRate(Address)` (persistent) to
`tuition-escrow`. `create_grant` treats a missing `RateLimit` key as the
default limit, so instances deployed before this change keep working without a
migration call.
