#!/usr/bin/env python3
"""Compare two storage-layout snapshots and flag breaking changes.

Usage: check_storage_layout.py <previous.json> <current.json>

Exit code 0 when the change is compatible (additive only), 1 when the
current snapshot breaks the previous layout. Additive changes are printed so
reviewers can confirm they are intentional.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path


def load(path: str) -> dict:
    with Path(path).open(encoding="utf-8") as handle:
        return json.load(handle)


def compare(previous: dict, current: dict) -> tuple[list[str], list[str]]:
    breaking: list[str] = []
    additions: list[str] = []

    if previous.get("contract") != current.get("contract"):
        breaking.append(
            f"contract changed: {previous.get('contract')!r} -> {current.get('contract')!r}"
        )

    prev_keys = {entry["name"]: entry for entry in previous["keys"]}
    curr_keys = {entry["name"]: entry for entry in current["keys"]}

    for name, old in sorted(prev_keys.items()):
        new = curr_keys.get(name)
        if new is None:
            breaking.append(f"key removed: {name}")
            continue
        for field in ("storage", "key_type", "value_type"):
            if old.get(field) != new.get(field):
                breaking.append(
                    f"key {name}: {field} changed {old.get(field)!r} -> {new.get(field)!r}"
                )
    for name in sorted(set(curr_keys) - set(prev_keys)):
        additions.append(f"key added: {name}")

    prev_types = {name: definition for name, definition in previous["types"]}
    curr_types = {name: definition for name, definition in current["types"]}

    for name, old in sorted(prev_types.items()):
        new = curr_types.get(name)
        if new is None:
            breaking.append(f"type removed: {name}")
            continue
        if old.get("kind") != new.get("kind"):
            breaking.append(
                f"type {name}: kind changed {old.get('kind')!r} -> {new.get('kind')!r}"
            )
            continue
        if old.get("kind") == "struct":
            old_fields = [(field, kind) for field, kind in old.get("fields", [])]
            new_fields = [(field, kind) for field, kind in new.get("fields", [])]
            old_names = [field for field, _ in old_fields]
            new_names = [field for field, _ in new_fields]
            for index, (field, kind) in enumerate(old_fields):
                if field not in new_names:
                    breaking.append(f"type {name}: field removed: {field}")
                elif new_names.index(field) != index:
                    breaking.append(f"type {name}: field order changed for {field}")
                else:
                    new_kind = new_fields[new_names.index(field)][1]
                    if new_kind != kind:
                        breaking.append(
                            f"type {name}: field {field} type changed {kind!r} -> {new_kind!r}"
                        )
            for field in new_names:
                if field not in old_names:
                    # Adding a field changes the encoded struct layout, so
                    # existing stored values no longer decode without migration.
                    breaking.append(f"type {name}: field added: {field}")
        elif old.get("kind") == "enum":
            old_variants = old.get("variants", [])
            new_variants = new.get("variants", [])
            for index, variant in enumerate(old_variants):
                if variant not in new_variants:
                    breaking.append(f"type {name}: variant removed: {variant}")
                elif new_variants.index(variant) != index:
                    breaking.append(f"type {name}: variant order changed for {variant}")
            for variant in new_variants:
                if variant not in old_variants:
                    additions.append(f"type {name}: variant added: {variant}")
        else:
            breaking.append(f"type {name}: unsupported kind {old.get('kind')!r}")

    for name in sorted(set(curr_types) - set(prev_types)):
        additions.append(f"type added: {name}")

    return breaking, additions


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2

    previous = load(argv[1])
    current = load(argv[2])
    breaking, additions = compare(previous, current)

    for line in additions:
        print(f"  add: {line}")
    if breaking:
        print("BREAKING storage layout changes detected:")
        for line in breaking:
            print(f"  - {line}")
        print("Update the migration path and document it before merging.")
        return 1

    print(
        f"Storage layout compatible for {current.get('contract')} "
        f"(schema_version {previous.get('schema_version')} -> "
        f"{current.get('schema_version')})."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
