#!/usr/bin/env python3
"""
Validates OpenU60 International OTA security invariants:
  1. .github/workflows/fork-release.yml builds unified source_sha (never ref: main),
     requires both OPENU60_SIGNING_KEY and OPENU60_FORK_PUBLIC_KEY, validates
     keypair consistency before building, enforces Ed25519 signing + verification,
     and forbids draft / pre-release releases.
  2. zte-agent/build.rs rejects OPENU60_CHANNEL=intl builds when
     OPENU60_FORK_PUBLIC_KEY is missing or malformed.
  3. OpenSSL Ed25519 sign/verify checks accept valid signatures and reject
     mismatched keypairs, tampered manifests, and missing/invalid signatures.
"""

from __future__ import annotations

import base64
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / ".github" / "workflows" / "fork-release.yml"
SPKI_ED25519_PREFIX = bytes.fromhex("302a300506032b6570032100")


def find_openssl() -> str | None:
    found = shutil.which("openssl")
    if found:
        return found
    for candidate in (
        r"C:\Program Files\Git\usr\bin\openssl.exe",
        r"C:\Program Files\Git\mingw64\bin\openssl.exe",
    ):
        if Path(candidate).is_file():
            return candidate
    return None


def check_workflow_policy() -> None:
    text = WORKFLOW.read_text(encoding="utf-8")
    if re.search(r"^\s*ref:\s*main\s*$", text, re.MULTILINE):
        raise SystemExit("FAIL: fork-release.yml must not hardcode `ref: main`")
    if "source_sha" not in text or "target_commitish:" not in text:
        raise SystemExit("FAIL: fork-release.yml must unify jobs and release tag on source_sha")
    if re.search(r"^\s*prerelease:\s*true\b", text, re.MULTILINE) or re.search(
        r"^\s*draft:\s*true\b", text, re.MULTILINE
    ):
        raise SystemExit("FAIL: fork-release.yml must not enable draft or prerelease")
    if "prerelease: false" not in text or "draft: false" not in text:
        raise SystemExit("FAIL: fork-release.yml must explicitly set draft: false and prerelease: false")
    if 'if [ -n "${SIGNING_KEY' in text or "optional signature" in text.lower():
        raise SystemExit("FAIL: fork-release.yml must not allow optional/unsigned manifests")
    for required in (
        "refs/heads/feature/internationalization",
        "secrets.OPENU60_SIGNING_KEY",
        "vars.OPENU60_FORK_PUBLIC_KEY",
        "openssl pkeyutl -sign",
        "openssl pkeyutl -verify",
    ):
        if required not in text:
            raise SystemExit(f"FAIL: fork-release.yml missing mandatory check: {required}")
    print("[ota-sec] workflow policy OK")


def check_build_rs_fail_closed() -> None:
    if shutil.which("cargo") is None:
        print("[ota-sec] cargo not found; skipping build.rs fail-closed check")
        return
    for bad_key in ("", "deadbeef", "g" * 64):
        env = os.environ.copy()
        env["OPENU60_CHANNEL"] = "intl"
        env["OPENU60_FORK_PUBLIC_KEY"] = bad_key
        proc = subprocess.run(
            ["cargo", "check", "--locked", "-p", "zte-agent"],
            cwd=ROOT,
            env=env,
            capture_output=True,
            text=True,
        )
        if proc.returncode == 0:
            raise SystemExit(
                f"FAIL: build.rs allowed OPENU60_CHANNEL=intl with invalid OPENU60_FORK_PUBLIC_KEY={bad_key!r}"
            )
        combined = proc.stdout + "\n" + proc.stderr
        if "OPENU60_CHANNEL=intl requires a valid 64-hex-char OPENU60_FORK_PUBLIC_KEY" not in combined:
            raise SystemExit(
                f"FAIL: unexpected cargo failure when checking missing/bad key ({bad_key!r}):\n{combined}"
            )
    print("[ota-sec] build.rs fail-closed key check OK (missing & malformed keys rejected)")


def check_openssl_ed25519_flow() -> None:
    openssl = find_openssl()
    if openssl is None:
        print("[ota-sec] openssl not found; skipping OpenSSL Ed25519 self-test")
        return

    with tempfile.TemporaryDirectory() as tmp:
        tdir = Path(tmp)
        key_a = tdir / "key_a.pem"
        key_b = tdir / "key_b.pem"
        pub_a_der = tdir / "pub_a.der"
        pub_b_der = tdir / "pub_b.der"
        pub_from_hex_der = tdir / "pub_hex.der"
        pub_from_hex_pem = tdir / "pub_hex.pem"
        manifest = tdir / "fork-manifest.json"
        tampered = tdir / "tampered-manifest.json"
        sig_bin = tdir / "manifest.sig.bin"
        sig_b64 = tdir / "fork-manifest.json.sig"
        empty_sig = tdir / "empty.sig.bin"

        subprocess.run([openssl, "genpkey", "-algorithm", "Ed25519", "-out", str(key_a)], check=True)
        subprocess.run([openssl, "genpkey", "-algorithm", "Ed25519", "-out", str(key_b)], check=True)
        subprocess.run(
            [openssl, "pkey", "-in", str(key_a), "-pubout", "-outform", "DER", "-out", str(pub_a_der)],
            check=True,
        )
        subprocess.run(
            [openssl, "pkey", "-in", str(key_b), "-pubout", "-outform", "DER", "-out", str(pub_b_der)],
            check=True,
        )

        der_a = pub_a_der.read_bytes()
        der_b = pub_b_der.read_bytes()
        assert len(der_a) == 44 and der_a[:12] == SPKI_ED25519_PREFIX
        assert len(der_b) == 44 and der_b[:12] == SPKI_ED25519_PREFIX
        hex_a = der_a[12:].hex()
        hex_b = der_b[12:].hex()
        assert hex_a != hex_b

        pub_from_hex_der.write_bytes(SPKI_ED25519_PREFIX + bytes.fromhex(hex_a))
        subprocess.run(
            [openssl, "pkey", "-pubin", "-inform", "DER", "-in", str(pub_from_hex_der), "-out", str(pub_from_hex_pem)],
            check=True,
        )

        manifest.write_bytes(b'{"build":1,"version":"0.2.22-r1","channel":"intl"}')
        subprocess.run(
            [openssl, "pkeyutl", "-sign", "-inkey", str(key_a), "-rawin", "-in", str(manifest), "-out", str(sig_bin)],
            check=True,
        )
        sig_b64.write_text(base64.b64encode(sig_bin.read_bytes()).decode("ascii"), encoding="ascii")

        # 1. Valid signature succeeds.
        decoded_sig = tdir / "decoded.sig.bin"
        decoded_sig.write_bytes(base64.b64decode(sig_b64.read_text(encoding="ascii").strip(), validate=True))
        ok = subprocess.run(
            [
                openssl,
                "pkeyutl",
                "-verify",
                "-pubin",
                "-inkey",
                str(pub_from_hex_pem),
                "-rawin",
                "-in",
                str(manifest),
                "-sigfile",
                str(decoded_sig),
            ],
            capture_output=True,
        )
        if ok.returncode != 0:
            raise SystemExit(f"FAIL: valid Ed25519 signature failed verification: {ok.stderr.decode()}")

        # 2. Tampered manifest fails.
        tampered.write_bytes(b'{"build":2,"version":"0.2.22-r1","channel":"intl"}')
        bad_tamper = subprocess.run(
            [
                openssl,
                "pkeyutl",
                "-verify",
                "-pubin",
                "-inkey",
                str(pub_from_hex_pem),
                "-rawin",
                "-in",
                str(tampered),
                "-sigfile",
                str(decoded_sig),
            ],
            capture_output=True,
        )
        if bad_tamper.returncode == 0:
            raise SystemExit("FAIL: tampered manifest passed signature verification")

        # 3. Mismatched keypair fails.
        sig_b = tdir / "sig_b.bin"
        subprocess.run(
            [openssl, "pkeyutl", "-sign", "-inkey", str(key_b), "-rawin", "-in", str(manifest), "-out", str(sig_b)],
            check=True,
        )
        bad_pair = subprocess.run(
            [
                openssl,
                "pkeyutl",
                "-verify",
                "-pubin",
                "-inkey",
                str(pub_from_hex_pem),
                "-rawin",
                "-in",
                str(manifest),
                "-sigfile",
                str(sig_b),
            ],
            capture_output=True,
        )
        if bad_pair.returncode == 0:
            raise SystemExit("FAIL: mismatched keypair signature passed verification")

        # 4. Empty/invalid signature fails.
        empty_sig.write_bytes(b"\x00" * 64)
        bad_sig = subprocess.run(
            [
                openssl,
                "pkeyutl",
                "-verify",
                "-pubin",
                "-inkey",
                str(pub_from_hex_pem),
                "-rawin",
                "-in",
                str(manifest),
                "-sigfile",
                str(empty_sig),
            ],
            capture_output=True,
        )
        if bad_sig.returncode == 0:
            raise SystemExit("FAIL: zero signature passed verification")

    print("[ota-sec] OpenSSL Ed25519 self-test OK (valid passes; tampered, mismatched & invalid rejected)")


def main() -> int:
    check_workflow_policy()
    check_build_rs_fail_closed()
    check_openssl_ed25519_flow()
    print("\n[ota-sec] OK: all OTA fail-closed security checks passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
