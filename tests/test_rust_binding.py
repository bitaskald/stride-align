from __future__ import annotations

import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUST = ROOT / "bindings" / "rust"


def test_rust_version_matches_the_python_patch_release() -> None:
    cargo = (RUST / "Cargo.toml").read_text(encoding="utf-8")
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    rust_version = re.search(r'^version = "([^"]+)"$', cargo, flags=re.MULTILINE)
    python_patch = re.search(r"^## \[(0\.6\.1)\]", changelog, flags=re.MULTILINE)

    assert rust_version
    assert python_patch
    assert rust_version.group(1) == python_patch.group(1)


def test_rust_covers_the_exported_r_surface() -> None:
    completed = subprocess.run(
        ["python3", str(RUST / "check-r-api-parity.py")],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    assert completed.returncode == 0, completed.stdout + completed.stderr


def test_rust_package_excludes_workspace_state() -> None:
    manifest = (RUST / "Cargo.toml").read_text(encoding="utf-8")
    for name in (".agents/**", ".claude/**", ".codex/**"):
        assert f'"{name}"' in manifest


def test_rust_ci_covers_msrv_dispatch_parity_and_the_exact_package() -> None:
    workflow = (ROOT / ".github" / "workflows" / "rust.yml").read_text(
        encoding="utf-8"
    )
    assert "1.74.0" in workflow
    assert "STRIDE_ALIGN_RUST_BACKEND: generic" in workflow
    assert "check-r-api-parity.py" in workflow
    assert "bindings/rust/build-package.sh" in workflow
