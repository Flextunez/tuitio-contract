# Storage access audit

This page documents the storage each `tuition-escrow` entrypoint reads and
writes. The rule is simple: an entrypoint reads only the keys it needs and
writes only the keys it changes. Reads do not refresh TTLs, so views and
skipped batch entries produce no storage writes. TTL extension happens only on
keys that a call writes.

Legend: **inst** = instance storage, **pers** = persistent storage, **R** =
read, **W** = write (set/remove together with TTL extension).

## `tuition-escrow`

| Entrypoint | Reads | Writes | Cross-contract | Notes |
|---|---|---|---|---|
| `initialize` | `inst:Config` (has check) | `inst:Config`, `inst:NextGrantId`, `inst:RateLimit`, instance TTL | — | Single-shot. Seeds the default rate limit. |
| `create_grant` | `inst:Config`, `inst:RateLimit`, `pers:GrantRate(sponsor)`, `inst:NextGrantId`, `pers:BeneficiaryGrants(beneficiary)` | `pers:Grant(id)`, `pers:BeneficiaryGrants(beneficiary)`, `inst:NextGrantId`, `pers:GrantRate(sponsor)`, instance TTL | `registry.is_verified`, token `transfer` | Rate limit is checked after reading and before any write or transfer. Rejected calls write nothing. |
| `attest_term` | `inst:Config`, `pers:Grant(id)`, `pers:Term(id, index)` | `pers:Term(id, index)` | — | The grant record is read only; only the term (including optional `evidence_hash`) changes. |
| `release_term` | `inst:Config`, `pers:Grant(id)`, `pers:Term(id, index)` | `pers:Term(id, index)`, `pers:Grant(id)` | `registry.payout_of`, token `transfer` | Writes only after the window and status checks pass. |
| `sweep` | `inst:Config`, `pers:Grant(id)`, `pers:Term(id, next)` per id | Only settled ids: `pers:Term`, `pers:Grant` | `registry.try_payout_of` per eligible id | Skipped ids cause no writes and no TTL extension. No instance write. |
| `dispute_term` | `inst:Config`, `pers:Grant(id)`, `pers:Term(id, index)` | `pers:Term(id, index)`, `pers:Grant(id)` | — | Writes the disputed term and updates `total_disputed` on the grant. |
| `resolve_dispute` | `inst:Config`, `pers:Grant(id)`, `pers:Term(id, index)` | `pers:Term(id, index)`, `pers:Grant(id)` | `registry.payout_of` on release path | Refund path only calls token `transfer`. |
| `cancel_grant` | `inst:Config`, `pers:Grant(id)`, `pers:Term(id, next)` (only while unsettled terms remain) | `pers:Grant(id)` | token `transfer` | Writes the grant once; terms are not rewritten. |
| `prune` | `inst:Config`, `pers:Grant(id)`, `pers:BeneficiaryGrants(beneficiary)` per removed id | `pers:Grant(id)` (remove), `pers:BeneficiaryGrants` (remove or filtered set), instance TTL only when something was removed | — | Cleanup is idempotent and does not touch terms. |
| `set_rate_limit` | `inst:Config` | `inst:RateLimit`, instance TTL | — | Admin only. |
| `get_grant` | `pers:Grant(id)` | — | — | Read-only view. No TTL write. |
| `get_term` | `pers:Grant(id)`, `pers:Term(id, index)` | — | — | Needs the grant to validate the index. |
| `get_terms` | `pers:Grant(id)`, `pers:Term(id, 0..terms_total)` | — | — | One grant read plus one read per term. |
| `settleable` | `inst:Config`, `pers:Grant(id)`, `pers:Term(id, next)` per id | — | `registry.try_payout_of` per eligible id | Pure preview; never extends TTLs. |
| `beneficiary_grants` | `pers:BeneficiaryGrants(beneficiary)` | — | — | Read-only view; no TTL write. |
| `locked_amount` | `pers:Grant(id)` | — | — | Read-only view. |
| `get_config` | `inst:Config` | — | — | Read-only view. |
| `get_rate_limit` | `inst:Config`, `inst:RateLimit` | — | — | Read-only view. Falls back to defaults if the key is absent. |
| `next_grant_id` | `inst:NextGrantId` | — | — | Read-only view. |

### Audit findings fixed

- `get_grant_or_err` used to extend the grant TTL on every read. That turned
  views (`get_grant`, `get_term`, `get_terms`, `locked_amount`, `settleable`)
  and skipped `sweep` entries into storage writers. It is now a plain read;
  `put_grant` refreshes the TTL only when the grant is actually updated.
- `prune` extended instance TTL even when no id was removed. The extension now
  runs only when at least one grant was pruned.
- `create_grant` checks the rate limit before the token transfer and before any
  grant, id, beneficiary-index or counter write, so a rejected call leaves no
  trace.
- `beneficiary_grants` no longer extends the index TTL on read; the index TTL
  is refreshed when `create_grant` or `prune` writes it.

## `institution-registry`

| Entrypoint | Reads | Writes |
|---|---|---|
| `initialize` | `inst:Admin` (has check) | `inst:Admin`, `inst:Count`, instance TTL |
| `register` | `inst:Admin` (has check), `inst:Count`, `pers:Institution(caller)` (has check) | `pers:Institution(caller)`, `pers:InstitutionAt(count)`, `inst:Count`, instance TTL |
| `verify` | `inst:Admin`, `pers:Institution` | `pers:Institution`, instance TTL |
| `suspend` | `inst:Admin`, `pers:Institution` | `pers:Institution`, instance TTL |
| `update_payout` | `pers:Institution` | `pers:Institution`, instance TTL |
| `propose_admin` | `inst:Admin` | `inst:PendingAdmin`, instance TTL |
| `cancel_admin_proposal` | `inst:Admin`, `inst:PendingAdmin` | `inst:PendingAdmin` (remove), instance TTL |
| `accept_admin` | `inst:PendingAdmin`, `inst:Admin` | `inst:Admin`, `inst:PendingAdmin` (remove), instance TTL |
| `update_contact` | `pers:Institution` | `pers:Institution`, instance TTL |
| `get_institution`, `payout_of`, `is_verified` | `pers:Institution` | — |
| `list` | `inst:Count`, `pers:InstitutionAt(start..end)` | — |
| `count`, `admin`, `pending_admin` | matching instance key | — |

Registry audit finding: `load` and `list` used to extend TTLs on read. Both
are now read-only; `store` refreshes the TTL when a mutation writes the record.
