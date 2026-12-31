import hashlib
import json
import os
import pathlib
from datetime import datetime, timezone

REPO = pathlib.Path(__file__).resolve().parents[3]
RAW = pathlib.Path(__file__).resolve().parent / "RAW_LOGS"
RAW.mkdir(parents=True, exist_ok=True)


def sha(p: pathlib.Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for ch in iter(lambda: f.read(1048576), b""):
            h.update(ch)
    return h.hexdigest()


authorized = [
    "release/RELEASE_MANIFEST.json",
    "release/README.md",
    "release/RELEASE_NOTES.md",
    "docs/INSTALLATION.md",
]
auth_snap = {r: {"size_bytes": (REPO / r).lstat().st_size, "sha256": sha(REPO / r)} for r in authorized}
binaries = [
    "release/cli/windows-x86_64/kerno.exe",
    "release/windows/kerno-desktop.exe",
    "release/windows/WebView2Loader.dll",
    "release/SHA256SUMS.txt",
]
bin_snap = {r: {"size_bytes": (REPO / r).lstat().st_size, "sha256": sha(REPO / r)} for r in binaries}

immutable = {}
for dp, dns, fns in os.walk(REPO):
    dpp = pathlib.Path(dp)
    parts = dpp.relative_to(REPO).parts
    if parts and parts[0] == "target":
        dns[:] = []
        continue
    if parts[:3] == ("apps", "command-desktop", "node_modules"):
        dns[:] = []
        continue
    if parts[:3] == ("docs", "evaluation", "phase_7_9_remediation_v0.1.0"):
        dns[:] = []
        continue
    for fn in fns:
        fp = dpp / fn
        rel = fp.relative_to(REPO).as_posix()
        if rel in authorized:
            continue
        immutable[rel] = {"size_bytes": fp.lstat().st_size, "sha256": sha(fp)}

p79_before = json.loads(
    (REPO / "docs/evaluation/phase_7_9_release_readiness_v0.1.0/RAW_LOGS/p79_preservation_before.json").read_text(encoding="utf-8")
)
p79_bad = [k for k, v in p79_before["files"].items() if not (REPO / k).exists() or sha(REPO / k) != v["sha256"]]
n_total = len(p79_before["files"])

out = RAW / "baseline_before.json"
out.write_text(json.dumps({
    "timestamp": datetime.now(timezone.utc).isoformat(),
    "authorized_targets_before": auth_snap,
    "release_binaries_before": bin_snap,
    "immutable_count": len(immutable),
    "immutable_files": dict(sorted(immutable.items())),
    "p79_501_check": {"total": n_total, "matched": n_total - len(p79_bad), "mismatches": p79_bad},
}, indent=2), encoding="utf-8")
print(f"AUTHORIZED={len(auth_snap)} IMMUTABLE={len(immutable)} P79_501={n_total - len(p79_bad)}/{n_total}")
