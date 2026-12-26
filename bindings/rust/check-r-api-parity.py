#!/usr/bin/env python3
"""Fail when an exported R capability has no same-named Rust API item."""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
R_NAMESPACE = ROOT / "bindings/r/stridealign/NAMESPACE"
RUST_SOURCE = ROOT / "bindings/rust/src"


def r_exports() -> set[str]:
    return set(
        re.findall(
            r"^export\(([^)]+)\)$",
            R_NAMESPACE.read_text(encoding="utf-8"),
            flags=re.MULTILINE,
        )
    )


def rust_public_items() -> set[str]:
    source = "\n".join(
        path.read_text(encoding="utf-8") for path in sorted(RUST_SOURCE.glob("*.rs"))
    )
    items = set(
        re.findall(
            r"\bpub\s+(?:const\s+)?(?:fn|struct|enum|type)\s+([A-Za-z_][A-Za-z0-9_]*)",
            source,
        )
    )
    for macro in ("simple_scores", "plural_ratio", "builtin"):
        items.update(
            re.findall(rf"\b{macro}!\(\s*([A-Za-z_][A-Za-z0-9_]*)", source)
        )
    for first, second in re.findall(
        r"\bsimple_rankers!\(\s*([A-Za-z_][A-Za-z0-9_]*)\s*,\s*"
        r"([A-Za-z_][A-Za-z0-9_]*)",
        source,
    ):
        items.update((first, second))
    return items


def main() -> None:
    exports = r_exports()
    public = rust_public_items()
    missing = sorted(exports - public)
    if missing:
        raise SystemExit("R exports without same-named Rust items: " + ", ".join(missing))
    print(f"Rust covers all {len(exports)} exported R capabilities")


if __name__ == "__main__":
    main()
