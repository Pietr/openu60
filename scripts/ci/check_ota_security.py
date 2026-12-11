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
import textwrap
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


def find_bash() -> str | None:
    if os.name == "nt":
        for candidate in (
            r"C:\Program Files\Git\bin\bash.exe",
            r"C:\Program Files\Git\usr\bin\bash.exe",
        ):
            if Path(candidate).is_file():
                return candidate
    return shutil.which("bash")


def validate_workflow_text(text: str) -> None:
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
    if re.search(r"UPSTREAM_SHA=.*(?:HEAD|--short|sync/upstream-main|\|\|)", text):
        raise SystemExit("FAIL: fork-release.yml must not fall back to HEAD, --short, or sync/upstream-main for UPSTREAM_SHA")
    if re.search(r"\|\s*python3\s+-\s*<<", text):
        raise SystemExit("FAIL: fork-release.yml must not combine a pipe with `python3 - <<'PY'` heredoc")
    if "github.event_name" in text or "EVENT_NAME" in text:
        raise SystemExit("FAIL: fork-release.yml must identify caller via github.workflow_ref, never github.event_name / EVENT_NAME")
    for required in (
        "workflow_dispatch:",
        "workflow_call:",
        "github.workflow_ref == 'Pietr/openu60/.github/workflows/dispatch-intl-release.yml@refs/heads/main' && 'refs/heads/feature/internationalization' || github.sha",
        "WORKFLOW_REF: ${{ github.workflow_ref }}",
        'case "${WORKFLOW_REF:-}" in',
        '"Pietr/openu60/.github/workflows/dispatch-intl-release.yml@refs/heads/main")',
        '"Pietr/openu60/.github/workflows/fork-release.yml@refs/heads/feature/internationalization")',
        "refs/heads/feature/internationalization",
        "CHECKED_OUT_SHA",
        "FEATURE_HEAD_SHA",
        "MAIN_HEAD_SHA",
        "https://github.com/Yakultt-t/openu60.git",
        'UPSTREAM_TAG="installer-v${UV}"',
        "refs/tags/${UPSTREAM_TAG}:refs/upstream-check/tag",
        "refs/heads/main:refs/upstream-check/main",
        "refs/upstream-check/tag^{commit}",
        "git merge-base --is-ancestor",
        'git show "${UPSTREAM_SHA}:desktop/openu60-installer/Cargo.toml" > "$RUNNER_TEMP/upstream-Cargo.toml"',
        'python3 - "$RUNNER_TEMP/upstream-Cargo.toml" <<\'PY\'',
        'with open(sys.argv[1], "rb") as f:',
        "tomllib.load(f)",
        "${RUNNER_TEMP:-/tmp}/upstream-Cargo.toml",
        "secrets.OPENU60_SIGNING_KEY",
        "vars.OPENU60_FORK_PUBLIC_KEY",
        "openssl pkeyutl -sign",
        "openssl pkeyutl -verify",
    ):
        if required not in text:
            raise SystemExit(f"FAIL: fork-release.yml missing mandatory check: {required}")

    for inp in ("upstream_version", "revision", "build_number", "notes_en", "notes_pl", "notes_zh"):
        # Must appear in both workflow_dispatch and workflow_call blocks.
        if text.count(f"      {inp}:") < 2:
            raise SystemExit(f"FAIL: fork-release.yml must declare input '{inp}' in both workflow_dispatch and workflow_call")


def validate_dispatcher_text(text: str) -> None:
    expected_uses = "Pietr/openu60/.github/workflows/fork-release.yml@feature/internationalization"
    if expected_uses not in text:
        raise SystemExit(f"FAIL: dispatcher must call {expected_uses}")
    if "workflow_dispatch:" not in text:
        raise SystemExit("FAIL: dispatcher must define workflow_dispatch")
    if "secrets: inherit" not in text:
        raise SystemExit("FAIL: dispatcher must set `secrets: inherit`")
    if "contents: write" not in text:
        raise SystemExit("FAIL: dispatcher must request `contents: write` permission")
    for inp in ("upstream_version", "revision", "build_number", "notes_en", "notes_pl", "notes_zh"):
        if f"{inp}:" not in text or f"${{{{ inputs.{inp} }}}}" not in text:
            raise SystemExit(f"FAIL: dispatcher missing input or forwarding for '{inp}'")
    if "openssl " in text or "cargo " in text or "fork-manifest.json" in text:
        raise SystemExit("FAIL: dispatcher on main must stay minimal and must not duplicate release logic")


def extract_workflow_cargo_parser() -> str:
    text = WORKFLOW.read_text(encoding="utf-8")
    m = re.search(
        r'python3\s+-\s+"\$RUNNER_TEMP/upstream-Cargo\.toml"\s+<<\'PY\'\n(.*?)\n\s*PY\n',
        text,
        re.DOTALL,
    )
    if not m:
        raise SystemExit("FAIL: could not extract Cargo.toml parser from fork-release.yml")
    return textwrap.dedent(m.group(1)) + "\n"


def check_workflow_policy() -> None:
    text = WORKFLOW.read_text(encoding="utf-8")
    validate_workflow_text(text)

    # Regression self-test: ensure fallback to HEAD, pipe+heredoc, and missing tag fetch are caught.
    for label, mutated in (
        (
            "HEAD fallback",
            re.sub(
                r"UPSTREAM_SHA=.*",
                "UPSTREAM_SHA=$(git rev-parse --short origin/sync/upstream-main || git rev-parse --short HEAD)",
                text,
            ),
        ),
        (
            "missing upstream tag fetch",
            text.replace("https://github.com/Yakultt-t/openu60.git", "https://example.invalid/repo.git"),
        ),
        (
            "git show pipe + python3 heredoc",
            text.replace(
                'python3 - "$RUNNER_TEMP/upstream-Cargo.toml" <<\'PY\'',
                'git show "${UPSTREAM_SHA}:desktop/openu60-installer/Cargo.toml" | python3 - <<\'PY\'',
            ),
        ),
        (
            "weakened branch guard",
            text.replace("refs/heads/feature/internationalization", "refs/heads/main"),
        ),
    ):
        try:
            validate_workflow_text(mutated)
        except SystemExit:
            pass
        else:
            raise SystemExit(f"FAIL: workflow validator failed to detect {label}")

    print("[ota-sec] workflow policy OK (including HEAD-fallback, pipe+heredoc, branch-guard & tag-fetch regression checks)")


def check_dispatcher_on_main() -> None:
    if shutil.which("git") is None:
        return
    ref_found = None
    for ref in ("main", "origin/main"):
        probe = subprocess.run(
            ["git", "rev-parse", "--verify", f"{ref}^{{commit}}"],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        if probe.returncode == 0:
            ref_found = ref
            break
    if ref_found is None:
        print("[ota-sec] main ref not fetched (shallow checkout); skipping git main dispatcher check")
        return

    blob = subprocess.run(
        ["git", "show", f"{ref_found}:.github/workflows/dispatch-intl-release.yml"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    if blob.returncode != 0:
        raise SystemExit(f"FAIL: .github/workflows/dispatch-intl-release.yml missing on {ref_found}")
    dispatcher_text = blob.stdout
    validate_dispatcher_text(dispatcher_text)

    upstream_probe = subprocess.run(
        ["git", "rev-parse", "--verify", "sync/upstream-main^{commit}"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if upstream_probe.returncode == 0:
        changed = subprocess.run(
            ["git", "diff", "--name-only", "sync/upstream-main", ref_found],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.splitlines()
        if changed != [".github/workflows/dispatch-intl-release.yml"]:
            raise SystemExit(f"FAIL: {ref_found} has unexpected changes relative to upstream: {changed}")

    for label, mutated in (
        ("missing secrets: inherit", dispatcher_text.replace("secrets: inherit", "")),
        ("wrong reusable ref", dispatcher_text.replace("@feature/internationalization", "@main")),
        ("missing input forwarding", dispatcher_text.replace("${{ inputs.build_number }}", "'1'")),
    ):
        try:
            validate_dispatcher_text(mutated)
        except SystemExit:
            pass
        else:
            raise SystemExit(f"FAIL: dispatcher validator failed to detect {label}")

    print(f"[ota-sec] dispatcher on {ref_found} OK (inputs, secrets: inherit, @feature/internationalization, minimal diff)")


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


def resolve_and_verify_upstream(repo_dir: Path, upstream_url: str, uv: str) -> str:
    tag = f"installer-v{uv}"
    subprocess.run(
        [
            "git",
            "fetch",
            "--no-tags",
            upstream_url,
            f"+refs/tags/{tag}:refs/upstream-check/tag",
            "+refs/heads/main:refs/upstream-check/main",
        ],
        cwd=repo_dir,
        check=True,
        capture_output=True,
        text=True,
    )
    sha = subprocess.run(
        ["git", "rev-parse", "--verify", "refs/upstream-check/tag^{commit}"],
        cwd=repo_dir,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    if not re.match(r"^[0-9a-f]{40}$", sha):
        raise RuntimeError(f"bad 40-char SHA: {sha!r}")
    subprocess.run(
        ["git", "merge-base", "--is-ancestor", sha, "refs/upstream-check/main"],
        cwd=repo_dir,
        check=True,
        capture_output=True,
    )
    cargo_bytes = subprocess.run(
        ["git", "show", f"{sha}:desktop/openu60-installer/Cargo.toml"],
        cwd=repo_dir,
        check=True,
        capture_output=True,
    ).stdout
    tmp_cargo = repo_dir / "upstream-Cargo.toml"
    tmp_cargo.write_bytes(cargo_bytes)
    parser_code = extract_workflow_cargo_parser()
    parsed_ver = subprocess.run(
        [sys.executable, "-", str(tmp_cargo)],
        input=parser_code,
        cwd=repo_dir,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    if parsed_ver != uv:
        raise RuntimeError(f"Cargo.toml version mismatch: {parsed_ver!r} != {uv!r}")
    return sha


def check_upstream_sha_selftest() -> None:
    if shutil.which("git") is None:
        print("[ota-sec] git not found; skipping upstream SHA resolution self-test")
        return

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        upstream = root / "upstream"
        downstream = root / "fork"
        upstream.mkdir()
        downstream.mkdir()
        env = os.environ.copy()
        env.update(
            {
                "GIT_AUTHOR_NAME": "Test",
                "GIT_AUTHOR_EMAIL": "test@example.invalid",
                "GIT_COMMITTER_NAME": "Test",
                "GIT_COMMITTER_EMAIL": "test@example.invalid",
            }
        )

        def git(cwd: Path, *args: str) -> str:
            return subprocess.run(
                ["git", *args], cwd=cwd, env=env, check=True, capture_output=True, text=True
            ).stdout.strip()

        git(upstream, "init", "-b", "main")
        (upstream / "desktop" / "openu60-installer").mkdir(parents=True)
        (upstream / "desktop" / "openu60-installer" / "Cargo.toml").write_text(
            '[package]\nname = "openu60-installer"\nversion = "0.2.18"\n', encoding="utf-8"
        )
        git(upstream, "add", ".")
        git(upstream, "commit", "-m", "release 0.2.18")
        sha_0_2_18 = git(upstream, "rev-parse", "HEAD")
        git(upstream, "tag", "installer-v0.2.18")

        # Advance main past the tag to prove full-history ancestor check still finds 0.2.18.
        (upstream / "README.md").write_text("later commit on main\n", encoding="utf-8")
        git(upstream, "add", "README.md")
        git(upstream, "commit", "-m", "later commit")

        # Side branch tag outside main history must be rejected.
        git(upstream, "checkout", "--orphan", "side")
        (upstream / "desktop" / "openu60-installer" / "Cargo.toml").write_text(
            '[package]\nname = "openu60-installer"\nversion = "0.9.9"\n', encoding="utf-8"
        )
        git(upstream, "add", ".")
        git(upstream, "commit", "-m", "side commit")
        git(upstream, "tag", "installer-v0.9.9")

        # Mismatched Cargo.toml version on main must be rejected.
        git(upstream, "checkout", "main")
        (upstream / "desktop" / "openu60-installer" / "Cargo.toml").write_text(
            '[package]\nname = "openu60-installer"\nversion = "0.2.17"\n', encoding="utf-8"
        )
        git(upstream, "add", ".")
        git(upstream, "commit", "-m", "wrong cargo version")
        git(upstream, "tag", "installer-v0.2.99")

        git(downstream, "init", "-b", "feature/internationalization")

        # 1. Valid tag in upstream/main resolves full 40-char SHA matching 0.2.18.
        resolved = resolve_and_verify_upstream(downstream, str(upstream), "0.2.18")
        assert resolved == sha_0_2_18 and len(resolved) == 40

        # 2. Missing tag, tag outside main history, and Cargo.toml mismatch all fail closed.
        for bad_uv in ("0.2.19", "0.9.9", "0.2.99"):
            try:
                resolve_and_verify_upstream(downstream, str(upstream), bad_uv)
            except (subprocess.CalledProcessError, RuntimeError):
                pass
            else:
                raise SystemExit(f"FAIL: upstream verifier accepted invalid version {bad_uv}")

    print("[ota-sec] upstream tag & 40-char SHA self-test OK")


def extract_workflow_caller_guard() -> str:
    text = WORKFLOW.read_text(encoding="utf-8")
    m = re.search(
        r'(          if \[\[ "\$GH_REPO" != "Pietr/openu60" \]\]; then\n.*?          esac)',
        text,
        re.DOTALL,
    )
    if not m:
        raise SystemExit("FAIL: could not extract caller/branch guard block from fork-release.yml")
    return "set -euo pipefail\n" + textwrap.dedent(m.group(1)) + "\n"


def check_workflow_caller_guard_selftest() -> None:
    bash = find_bash()
    if bash is None or shutil.which("git") is None:
        print("[ota-sec] bash or git not found; skipping caller guard self-test")
        return

    guard_script = extract_workflow_caller_guard()

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        remote = root / "remote.git"
        work = root / "work"
        remote.mkdir()
        work.mkdir()
        git_env = os.environ.copy()
        git_env.update(
            {
                "GIT_AUTHOR_NAME": "Test",
                "GIT_AUTHOR_EMAIL": "test@example.invalid",
                "GIT_COMMITTER_NAME": "Test",
                "GIT_COMMITTER_EMAIL": "test@example.invalid",
            }
        )

        def git(cwd: Path, *args: str) -> str:
            return subprocess.run(
                ["git", *args], cwd=cwd, env=git_env, check=True, capture_output=True, text=True
            ).stdout.strip()

        git(remote, "init", "--bare")
        git(work, "init", "-b", "main")
        (work / "README.md").write_text("main\n", encoding="utf-8")
        git(work, "add", "README.md")
        git(work, "commit", "-m", "main commit")
        main_sha = git(work, "rev-parse", "HEAD")

        git(work, "checkout", "-b", "feature/internationalization")
        (work / "intl.txt").write_text("intl\n", encoding="utf-8")
        git(work, "add", "intl.txt")
        git(work, "commit", "-m", "feature commit")
        feature_sha = git(work, "rev-parse", "HEAD")

        git(work, "remote", "add", "origin", str(remote))
        git(work, "push", "origin", "main", "feature/internationalization")

        def run_guard(checked_out_sha: str, workflow_ref: str, github_ref: str, event_name: str = "workflow_dispatch") -> subprocess.CompletedProcess[str]:
            git(work, "checkout", "--detach", checked_out_sha)
            env = git_env.copy()
            env["GH_REPO"] = "Pietr/openu60"
            env["EVENT_NAME"] = event_name
            env["WORKFLOW_REF"] = workflow_ref
            env["GITHUB_REF"] = github_ref
            return subprocess.run(
                [bash, "-c", guard_script],
                cwd=work,
                env=env,
                capture_output=True,
                text=True,
            )

        dispatcher_ref = "Pietr/openu60/.github/workflows/dispatch-intl-release.yml@refs/heads/main"
        direct_feature_ref = "Pietr/openu60/.github/workflows/fork-release.yml@refs/heads/feature/internationalization"

        # Scenario 1 (required acceptance): dispatcher on main triggers workflow_call where
        # github.event_name remains workflow_dispatch and GITHUB_REF=refs/heads/main,
        # while checkout resolves feature/internationalization HEAD.
        ok_disp = run_guard(feature_sha, dispatcher_ref, "refs/heads/main", event_name="workflow_dispatch")
        if ok_disp.returncode != 0:
            raise SystemExit(f"FAIL: dispatcher scenario rejected unexpectedly:\n{ok_disp.stderr}")

        # Scenario 2 (acceptance): direct dispatch on feature/internationalization.
        ok_direct = run_guard(feature_sha, direct_feature_ref, "refs/heads/feature/internationalization")
        if ok_direct.returncode != 0:
            raise SystemExit(f"FAIL: direct feature/internationalization dispatch rejected:\n{ok_direct.stderr}")

        # Scenarios that MUST fail closed:
        rejected = [
            ("dispatcher with wrong GITHUB_REF", feature_sha, dispatcher_ref, "refs/heads/other"),
            ("dispatcher with main checkout SHA", main_sha, dispatcher_ref, "refs/heads/main"),
            ("unknown caller workflow", feature_sha, "Pietr/openu60/.github/workflows/unknown.yml@refs/heads/main", "refs/heads/main"),
            ("direct fork-release run from main", main_sha, "Pietr/openu60/.github/workflows/fork-release.yml@refs/heads/main", "refs/heads/main"),
            ("direct fork-release spoofing GITHUB_REF on main SHA", main_sha, direct_feature_ref, "refs/heads/feature/internationalization"),
        ]
        for label, sha, wf_ref, gh_ref in rejected:
            res = run_guard(sha, wf_ref, gh_ref)
            if res.returncode == 0:
                raise SystemExit(f"FAIL: guard accepted invalid case '{label}'")

    print("[ota-sec] caller & branch guard live bash self-test OK (dispatcher+main ACCEPTED; spoofed/main/unknown REJECTED)")


def main() -> int:
    check_workflow_policy()
    check_workflow_caller_guard_selftest()
    check_dispatcher_on_main()
    check_build_rs_fail_closed()
    check_openssl_ed25519_flow()
    check_upstream_sha_selftest()
    print("\n[ota-sec] OK: all OTA fail-closed security checks passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
