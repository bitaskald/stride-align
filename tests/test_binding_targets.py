from __future__ import annotations

import tomllib
from pathlib import Path

from tools.build_llms_full import build_bundle

ROOT = Path(__file__).resolve().parents[1]
INVENTORY = ROOT / "bindings" / "targets.toml"


def _targets() -> dict[str, dict[str, str]]:
    with INVENTORY.open("rb") as source:
        document = tomllib.load(source)
    assert document["schema_version"] == 1
    return document["targets"]


def test_every_binding_directory_is_registered_and_documented() -> None:
    targets = _targets()
    binding_directories = {
        path.name
        for path in (ROOT / "bindings").iterdir()
        if path.is_dir() and path.name != "python"
    }

    assert binding_directories == set(targets) - {"python"}
    for target, metadata in targets.items():
        assert metadata["kind"] in {"language", "database"}, target
        guide = ROOT / metadata["guide"]
        assert guide.is_file(), target
        if target != "python":
            assert guide == ROOT / "bindings" / target / "README.md"


def test_every_public_guide_is_in_the_human_and_llm_indexes() -> None:
    targets = _targets()
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    llms = (ROOT / "llms.txt").read_text(encoding="utf-8")

    for target, metadata in targets.items():
        guide = metadata["guide"]
        assert guide in readme, target
        assert guide in llms, target

    checklist = (ROOT / "docs" / "adding-a-new-language.md").read_text(encoding="utf-8")
    assert "bindings/targets.toml" in checklist


def test_full_llm_bundle_is_generated_from_current_sources() -> None:
    assert (ROOT / "llms-full.txt").read_text(encoding="utf-8") == build_bundle()
