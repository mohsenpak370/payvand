#!/usr/bin/env python3
"""Fail when the committed web IDL differs from the document just built.

`anchor idl build` writes `apps/contracts/target/idl/payvand.json`; the web app
reads the committed copy at `apps/web/app/assets/payvand.idl.json`. The
`metadata` block is stamped from the package, so it is ignored; every other part
— address, instructions, accounts, events, errors, types — must match.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BUILT = ROOT / "apps/contracts/target/idl/payvand.json"
COMMITTED = ROOT / "apps/web/app/assets/payvand.idl.json"
SECTIONS = ("address", "instructions", "accounts", "events", "errors", "types")


def load(path: Path) -> dict:
    with path.open(encoding="utf-8") as handle:
        document = json.load(handle)
    document.pop("metadata", None)
    return document


def main() -> int:
    if not BUILT.is_file():
        print(f"{BUILT} is missing; run `anchor idl build` first", file=sys.stderr)
        return 1

    built = load(BUILT)
    committed = load(COMMITTED)
    if built == committed:
        return 0

    changed = [name for name in SECTIONS if built.get(name) != committed.get(name)]
    print(
        f"{COMMITTED.relative_to(ROOT)} is stale: it differs from the built IDL"
        f" in {', '.join(changed) or 'other keys'}.",
        file=sys.stderr,
    )
    print("Run `pnpm anchor:build` and commit the copy.", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
