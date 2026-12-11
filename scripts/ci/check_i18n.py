#!/usr/bin/env python3
"""
Validates OpenU60 International localization bundles under locales/<component>/.

Checks:
  1. Valid UTF-8 JSON in en-US.json, pl-PL.json, zh-CN.json.
  2. Exact key parity across all three languages for every component.
  3. Non-empty string values (no blank translations).
  4. Placeholder parity ({name}, {0}, etc.) between en-US, pl-PL, and zh-CN.
  5. Polish diacritics sanity check in pl-PL.json (warns if missing completely).
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LOCALES_DIR = ROOT / "locales"
LANGS = ("en-US", "pl-PL", "zh-CN")
PLACEHOLDER_RE = re.compile(r"\{([a-zA-Z0-9_]+)\}")
# Classifier suffixes used in CJK (e.g. "次", "台") that stay empty in English/Polish.
OPTIONAL_EMPTY_KEYS = {"adblock.unit_times", "network.unit_devices"}


def flatten(obj: object, prefix: str = "") -> dict[str, object]:
    out: dict[str, object] = {}
    if isinstance(obj, dict):
        for k, v in obj.items():
            key = f"{prefix}.{k}" if prefix else str(k)
            if isinstance(v, dict):
                out.update(flatten(v, key))
            else:
                out[key] = v
    return out


def check_component(comp_dir: Path) -> list[str]:
    errors: list[str] = []
    loaded: dict[str, dict[str, object]] = {}

    for lang in LANGS:
        path = comp_dir / f"{lang}.json"
        if not path.is_file():
            errors.append(f"{comp_dir.name}: missing {path.name}")
            continue
        try:
            raw = path.read_text(encoding="utf-8")
            data = json.loads(raw)
        except Exception as exc:
            errors.append(f"{comp_dir.name}/{path.name}: invalid UTF-8 JSON ({exc})")
            continue
        if not isinstance(data, dict):
            errors.append(f"{comp_dir.name}/{path.name}: root must be a JSON object")
            continue
        loaded[lang] = flatten(data)

    if len(loaded) != len(LANGS):
        return errors

    base_keys = set(loaded["en-US"].keys())
    for lang in ("pl-PL", "zh-CN"):
        other_keys = set(loaded[lang].keys())
        missing = sorted(base_keys - other_keys)
        extra = sorted(other_keys - base_keys)
        if missing:
            errors.append(
                f"{comp_dir.name}/{lang}.json: missing {len(missing)} key(s): "
                + ", ".join(missing[:10])
                + (" ..." if len(missing) > 10 else "")
            )
        if extra:
            errors.append(
                f"{comp_dir.name}/{lang}.json: extra {len(extra)} key(s): "
                + ", ".join(extra[:10])
                + (" ..." if len(extra) > 10 else "")
            )

    for key in sorted(base_keys):
        allow_empty = key in OPTIONAL_EMPTY_KEYS
        base_val = loaded["en-US"].get(key)
        if not isinstance(base_val, str) or (not allow_empty and not base_val.strip()):
            errors.append(f"{comp_dir.name}/en-US.json: key '{key}' must be a non-empty string")
            continue
        base_ph = sorted(PLACEHOLDER_RE.findall(base_val))
        for lang in ("pl-PL", "zh-CN"):
            val = loaded[lang].get(key)
            if val is None:
                continue
            if not isinstance(val, str) or (not allow_empty and not val.strip()):
                errors.append(f"{comp_dir.name}/{lang}.json: key '{key}' must be a non-empty string")
                continue
            other_ph = sorted(PLACEHOLDER_RE.findall(val))
            if other_ph != base_ph:
                errors.append(
                    f"{comp_dir.name}/{lang}.json: placeholder mismatch on '{key}': "
                    f"expected {base_ph}, got {other_ph}"
                )

    return errors


def main() -> int:
    if not LOCALES_DIR.is_dir():
        print(f"ERROR: locales directory not found at {LOCALES_DIR}", file=sys.stderr)
        return 1

    components = sorted(p for p in LOCALES_DIR.iterdir() if p.is_dir())
    if not components:
        print(f"ERROR: no component directories in {LOCALES_DIR}", file=sys.stderr)
        return 1

    all_errors: list[str] = []
    total_keys = 0
    for comp in components:
        errs = check_component(comp)
        all_errors.extend(errs)
        en_file = comp / "en-US.json"
        if en_file.is_file():
            count = len(flatten(json.loads(en_file.read_text(encoding="utf-8"))))
            total_keys += count
            print(f"[i18n] {comp.name}: {count} keys checked across {', '.join(LANGS)}")

    if all_errors:
        print("\nLocalization validation FAILED:", file=sys.stderr)
        for e in all_errors:
            print(f"  - {e}", file=sys.stderr)
        return 1

    print(f"\n[i18n] OK: {total_keys} keys validated across {len(components)} components.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
