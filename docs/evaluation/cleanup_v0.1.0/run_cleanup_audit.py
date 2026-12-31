#!/usr/bin/env python3
"""
Kerno — Safe Disk Cleanup & Repository Optimization Runner (cleanup_v0.1.0).
Strictly deletes ONLY:
  - Batch 1: target/debug/ (SAFE_REGENERABLE)
  - Batch 2: target/release/ (SAFE_REGENERABLE / DUPLICATE_CONFIRMED — verified after release/ check)
  - Batch 3: target/flycheck0/, target/tmp/, target/.rustc_info.json, target/CACHEDIR.TAG,
             empty target/, and apps/command-desktop/node_modules/.vite/ (SAFE_TEMPORARY)

Captures exact before/after byte totals, top 100 largest files, duplicate SHA-256 analysis,
deleted files manifest, and verifies 100% of protected file SHA-256 hashes BEFORE and AFTER
every single batch!
"""
from __future__ import annotations

import collections
import hashlib
import json
import os
import pathlib
import shutil
import stat
import sys
from datetime import datetime, timezone

REPO = pathlib.Path(__file__).resolve().parents[3]
OUT = pathlib.Path(__file__).resolve().parent
OUT.mkdir(parents=True, exist_ok=True)


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def dir_stats(path: pathlib.Path) -> tuple[int, int]:
    total_bytes = 0
    total_files = 0
    if not path.exists():
        return 0, 0
    if path.is_file():
        return path.lstat().st_size, 1
    for dp, _, fns in os.walk(path):
        dpp = pathlib.Path(dp)
        for fn in fns:
            fp = dpp / fn
            try:
                total_bytes += fp.lstat().st_size
                total_files += 1
            except OSError:
                pass
    return total_bytes, total_files


def force_remove_readonly(func, path, _exc_info):
    try:
        os.chmod(path, stat.S_IWRITE | stat.S_IREAD)
        func(path)
    except OSError:
        pass


def scan_workspace(exclude_cleanup_dir: bool = False) -> dict:
    total_bytes = 0
    total_files = 0
    top_sizes = collections.defaultdict(int)
    top_counts = collections.defaultdict(int)
    depth2_sizes = collections.defaultdict(int)
    depth2_counts = collections.defaultdict(int)
    target_d3 = collections.defaultdict(int)
    large_files = []

    for dp, dns, fns in os.walk(REPO):
        dpp = pathlib.Path(dp)
        rel_d = dpp.relative_to(REPO)
        parts = rel_d.parts
        if exclude_cleanup_dir and parts[:3] == ("docs", "evaluation", "cleanup_v0.1.0"):
            dns[:] = []
            continue
        for fn in fns:
            fp = dpp / fn
            try:
                sz = fp.lstat().st_size
            except OSError:
                continue
            total_bytes += sz
            total_files += 1
            top = parts[0] if parts else fn
            top_sizes[top] += sz
            top_counts[top] += 1
            if len(parts) >= 2:
                d2 = "/".join(parts[:2])
                depth2_sizes[d2] += sz
                depth2_counts[d2] += 1
            if parts and parts[0] == "target":
                k = "/".join(parts[:3]) if len(parts) >= 3 else "/".join(parts)
                target_d3[k] += sz
            large_files.append((sz, (rel_d / fn).as_posix()))

    large_files.sort(reverse=True)
    return {
        "total_bytes": total_bytes,
        "total_gib": round(total_bytes / (1024**3), 4),
        "total_files": total_files,
        "top_level": [
            {"name": k, "bytes": v, "gib": round(v / (1024**3), 4), "files": top_counts[k]}
            for k, v in sorted(top_sizes.items(), key=lambda x: -x[1])
        ],
        "depth2": [
            {"path": k, "bytes": v, "gib": round(v / (1024**3), 4), "files": depth2_counts[k]}
            for k, v in sorted(depth2_sizes.items(), key=lambda x: -x[1])
        ],
        "target_depth3": [
            {"path": k, "bytes": v, "gib": round(v / (1024**3), 4)}
            for k, v in sorted(target_d3.items(), key=lambda x: -x[1])
        ],
        "largest_100_files": [
            {"bytes": sz, "mib": round(sz / (1024**2), 2), "path": p}
            for sz, p in large_files[:100]
        ],
    }


def collect_protected_files() -> dict:
    """Collects SHA-256 of EVERY protected source, governance, eval, release, and config file."""
    protected = {}
    for dp, dns, fns in os.walk(REPO):
        dpp = pathlib.Path(dp)
        rel_d = dpp.relative_to(REPO)
        parts = rel_d.parts
        # Skip only disposable target/ and node_modules/ and our own cleanup output folder
        if parts and parts[0] == "target":
            dns[:] = []
            continue
        if parts[:3] == ("apps", "command-desktop", "node_modules"):
            dns[:] = []
            continue
        if parts[:3] == ("docs", "evaluation", "cleanup_v0.1.0"):
            dns[:] = []
            continue
        for fn in fns:
            fp = dpp / fn
            rel = fp.relative_to(REPO).as_posix()
            protected[rel] = {
                "size_bytes": fp.lstat().st_size,
                "sha256": sha256_file(fp),
            }
    return dict(sorted(protected.items()))


def verify_protected(baseline: dict) -> dict:
    mismatches = []
    missing = []
    matched = 0
    for rel, meta in baseline.items():
        fp = REPO / rel
        if not fp.exists():
            missing.append(rel)
            continue
        actual_sz = fp.lstat().st_size
        actual_sha = sha256_file(fp)
        if actual_sz == meta["size_bytes"] and actual_sha == meta["sha256"]:
            matched += 1
        else:
            mismatches.append({
                "path": rel,
                "expected_size": meta["size_bytes"],
                "actual_size": actual_sz,
                "expected_sha256": meta["sha256"],
                "actual_sha256": actual_sha,
            })
    return {"total": len(baseline), "matched": matched, "missing": missing, "mismatches": mismatches}


def verify_release_checksums() -> dict:
    sums_path = REPO / "release" / "SHA256SUMS.txt"
    entries = []
    all_ok = True
    for raw_line in sums_path.read_text(encoding="utf-8-sig").splitlines():
        line = raw_line.strip()
        if not line:
            continue
        parts = line.split()
        expected_sha = parts[0].lower()
        rel_path = parts[-1]
        fp = REPO / "release" / rel_path
        if not fp.exists():
            entries.append({"path": f"release/{rel_path}", "exists": False, "match": False, "expected": expected_sha})
            all_ok = False
            continue
        actual_sha = sha256_file(fp)
        match = actual_sha == expected_sha
        if not match:
            all_ok = False
        entries.append({
            "path": f"release/{rel_path}",
            "exists": True,
            "size_bytes": fp.lstat().st_size,
            "expected": expected_sha,
            "actual": actual_sha,
            "match": match,
        })
    return {"all_ok": all_ok, "entries": entries}


def hash_target_top_executables(subdir: pathlib.Path) -> list[dict]:
    items = []
    if not subdir.exists():
        return items
    for fp in sorted(subdir.iterdir()):
        if fp.is_file() and fp.suffix.lower() in (".exe", ".dll"):
            items.append({
                "path": fp.relative_to(REPO).as_posix(),
                "size_bytes": fp.lstat().st_size,
                "sha256": sha256_file(fp),
            })
    return items


def find_duplicates_for_report(release_hashes: dict[str, str], target_rel_execs: list[dict], target_dbg_execs: list[dict]) -> dict:
    # 1. Exact duplicates between target/release/ and release/
    target_release_dups = []
    for item in target_rel_execs:
        for r_path, r_sha in release_hashes.items():
            if item["sha256"] == r_sha:
                target_release_dups.append({
                    "canonical": r_path,
                    "duplicate": item["path"],
                    "size_bytes": item["size_bytes"],
                    "sha256": item["sha256"],
                })
    # 2. Exact duplicates inside target/debug/ vs target/debug/build/**/out/ (sample top binaries)
    dbg_build_dups = []
    dbg_build = REPO / "target" / "debug" / "build"
    if dbg_build.exists():
        dbg_map = {x["sha256"]: x for x in target_dbg_execs}
        for fp in dbg_build.glob("*/out/*.exe"):
            sz = fp.lstat().st_size
            if any(x["size_bytes"] == sz for x in target_dbg_execs):
                h = sha256_file(fp)
                if h in dbg_map:
                    dbg_build_dups.append({
                        "canonical_or_top": dbg_map[h]["path"],
                        "duplicate": fp.relative_to(REPO).as_posix(),
                        "size_bytes": sz,
                        "sha256": h,
                    })
    # 3. Non-target, non-node_modules duplicates (>= 1 KiB)
    by_hash = collections.defaultdict(list)
    for dp, dns, fns in os.walk(REPO):
        p = pathlib.Path(dp)
        rel = p.relative_to(REPO).parts
        if rel and rel[0] == "target":
            dns[:] = []
            continue
        if "node_modules" in rel or rel[:3] == ("docs", "evaluation", "cleanup_v0.1.0"):
            dns[:] = []
            continue
        for fn in fns:
            fp = p / fn
            sz = fp.lstat().st_size
            if sz >= 1024:
                by_hash[(sz, sha256_file(fp))].append(fp.relative_to(REPO).as_posix())
    non_target_dups = [
        {"size_bytes": sz, "sha256": h, "paths": sorted(paths)}
        for (sz, h), paths in sorted(by_hash.items(), key=lambda x: -(x[0][0] * len(x[1])))
        if len(paths) > 1
    ]
    return {
        "target_release_vs_staged_release": target_release_dups,
        "target_debug_top_vs_build_out": dbg_build_dups,
        "non_target_non_node_modules": non_target_dups,
    }


def main() -> None:
    ts = datetime.now(timezone.utc).isoformat()
    print("== Step 1: Baseline Snapshot & Protected Inventory ==")
    baseline_scan = scan_workspace(exclude_cleanup_dir=True)
    protected = collect_protected_files()
    rel_check = verify_release_checksums()
    if not rel_check["all_ok"]:
        raise RuntimeError(f"ABORT: release/SHA256SUMS.txt check failed BEFORE cleanup: {rel_check}")

    target_dbg_execs = hash_target_top_executables(REPO / "target" / "debug")
    target_rel_execs = hash_target_top_executables(REPO / "target" / "release")
    release_hashes = {e["path"]: e["actual"] for e in rel_check["entries"] if e.get("exists")}
    duplicates = find_duplicates_for_report(release_hashes, target_rel_execs, target_dbg_execs)

    (OUT / "baseline_snapshot.json").write_text(json.dumps({
        "timestamp": ts,
        "workspace_root": str(REPO),
        "baseline": baseline_scan,
        "release_check_before": rel_check,
        "duplicates": duplicates,
    }, indent=2, ensure_ascii=False), encoding="utf-8")

    print(f"BASELINE: {baseline_scan['total_bytes']} B ({baseline_scan['total_gib']:.4f} GiB), {baseline_scan['total_files']} files")
    print(f"PROTECTED_FILES={len(protected)} | RELEASE_CHECKS_OK={rel_check['all_ok']}")

    # Step 2: Controlled Deletion Batches
    deleted_batches = []
    manifest_entries = []
    total_recovered = 0

    def delete_target(rel_path: str, classification: str, reason: str, extra: dict | None = None) -> dict:
        nonlocal total_recovered
        p = REPO / rel_path
        if not p.exists():
            return {"path": rel_path, "existed": False, "bytes_recovered": 0, "files_removed": 0}
        sz, fc = dir_stats(p)
        if p.is_dir():
            shutil.rmtree(p, onerror=force_remove_readonly)
        else:
            os.chmod(p, stat.S_IWRITE | stat.S_IREAD)
            p.unlink()
        still_exists = p.exists()
        if still_exists:
            raise RuntimeError(f"FAILED to remove {p}")
        total_recovered += sz
        entry = {
            "path": rel_path,
            "type": "directory" if extra and extra.get("is_dir") else ("file" if extra and not extra.get("is_dir") else "path"),
            "classification": classification,
            "original_size_bytes": sz,
            "original_size_gib": round(sz / (1024**3), 4),
            "files_removed": fc,
            "reason": reason,
            "removed": True,
        }
        if extra:
            for k, v in extra.items():
                if k != "is_dir":
                    entry[k] = v
        manifest_entries.append(entry)
        return entry

    # Batch 1: target/debug
    print("\n== Batch 1: Removing target/debug (SAFE_REGENERABLE) ==")
    b1 = delete_target(
        "target/debug",
        "SAFE_REGENERABLE",
        "Regenerable Rust debug build artifacts, incremental cache, stale test binaries, and obsolete command.exe/farman.exe/farman-desktop.exe",
        {"is_dir": True, "hashed_top_executables": target_dbg_execs},
    )
    v1 = verify_protected(protected)
    if v1["missing"] or v1["mismatches"]:
        raise RuntimeError(f"ABORT after Batch 1: protected integrity failure: {v1}")
    deleted_batches.append({"batch": 1, "target": "target/debug", "bytes_recovered": b1["original_size_bytes"], "files_removed": b1["files_removed"], "protected_verified": f"{v1['matched']}/{v1['total']}"})
    print(f"  Batch 1 recovered {b1['original_size_bytes']} B ({b1['original_size_gib']:.4f} GiB), {b1['files_removed']} files | Protected {v1['matched']}/{v1['total']} OK")

    # Batch 2: target/release (confirm release/ staged files intact first)
    print("\n== Batch 2: Removing target/release (SAFE_REGENERABLE / DUPLICATE_CONFIRMED) ==")
    pre_b2_rel = verify_release_checksums()
    if not pre_b2_rel["all_ok"]:
        raise RuntimeError(f"ABORT before Batch 2: release/ check failed: {pre_b2_rel}")
    b2 = delete_target(
        "target/release",
        "SAFE_REGENERABLE",
        "Regenerable Rust release build intermediates (build/), obsolete farman.exe, 8 disposable Phase 7-7.8 harness EXEs, and redundant copies already canonically staged in release/",
        {"is_dir": True, "hashed_top_executables": target_rel_execs, "canonical_copies_preserved_in": "release/"},
    )
    v2 = verify_protected(protected)
    if v2["missing"] or v2["mismatches"]:
        raise RuntimeError(f"ABORT after Batch 2: protected integrity failure: {v2}")
    deleted_batches.append({"batch": 2, "target": "target/release", "bytes_recovered": b2["original_size_bytes"], "files_removed": b2["files_removed"], "protected_verified": f"{v2['matched']}/{v2['total']}"})
    print(f"  Batch 2 recovered {b2['original_size_bytes']} B ({b2['original_size_gib']:.4f} GiB), {b2['files_removed']} files | Protected {v2['matched']}/{v2['total']} OK")

    # Batch 3: remaining target/ caches/metadata + apps/command-desktop/node_modules/.vite
    print("\n== Batch 3: Removing target metadata/temp caches & Vite cache (SAFE_TEMPORARY) ==")
    b3_bytes = 0
    b3_files = 0
    for rel_p, is_d, rsn in [
        ("target/flycheck0", True, "Disposable rust-analyzer flycheck cache"),
        ("target/tmp", True, "Empty Cargo temporary directory"),
        ("target/.rustc_info.json", False, "Regenerable Cargo rustc probe cache"),
        ("target/CACHEDIR.TAG", False, "Regenerable Cargo cache marker"),
        ("target", True, "Now-empty Cargo target root directory"),
        ("apps/command-desktop/node_modules/.vite", True, "Regenerable Vite dependency pre-bundle cache"),
    ]:
        p_check = REPO / rel_p
        if p_check.exists():
            res = delete_target(rel_p, "SAFE_TEMPORARY", rsn, {"is_dir": is_d})
            b3_bytes += res.get("original_size_bytes", 0)
            b3_files += res.get("files_removed", 0)
            print(f"  Removed {rel_p}: {res.get('original_size_bytes', 0)} B, {res.get('files_removed', 0)} files")
    v3 = verify_protected(protected)
    if v3["missing"] or v3["mismatches"]:
        raise RuntimeError(f"ABORT after Batch 3: protected integrity failure: {v3}")
    deleted_batches.append({"batch": 3, "target": "target_meta_and_vite_cache", "bytes_recovered": b3_bytes, "files_removed": b3_files, "protected_verified": f"{v3['matched']}/{v3['total']}"})
    print(f"  Batch 3 recovered {b3_bytes} B, {b3_files} files | Protected {v3['matched']}/{v3['total']} OK")

    # Measure workspace post-cleanup (excluding cleanup_v0.1.0 report folder for apples-to-apples comparison)
    post_scan = scan_workspace(exclude_cleanup_dir=True)
    post_rel = verify_release_checksums()

    (OUT / "DELETED_FILES_MANIFEST.json").write_text(json.dumps({
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "total_bytes_recovered": total_recovered,
        "total_gib_recovered": round(total_recovered / (1024**3), 4),
        "total_files_removed": sum(b["files_removed"] for b in deleted_batches),
        "batches": deleted_batches,
        "entries": manifest_entries,
    }, indent=2, ensure_ascii=False), encoding="utf-8")

    (OUT / "PROTECTED_FILES_INTEGRITY.json").write_text(json.dumps({
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "total_protected_files": len(protected),
        "post_cleanup_verification": v3,
        "release_checksums_after": post_rel,
        "all_intact": (len(v3["missing"]) == 0 and len(v3["mismatches"]) == 0 and post_rel["all_ok"]),
        "files": protected,
    }, indent=2, ensure_ascii=False), encoding="utf-8")

    (OUT / "post_cleanup_snapshot.json").write_text(json.dumps({
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "post_cleanup_excluding_cleanup_dir": post_scan,
        "total_bytes_recovered": total_recovered,
        "total_gib_recovered": round(total_recovered / (1024**3), 4),
    }, indent=2, ensure_ascii=False), encoding="utf-8")

    print(f"\nDONE! Recovered {total_recovered} B ({total_recovered / (1024**3):.4f} GiB) | Post-cleanup size (excl. cleanup_v0.1.0): {post_scan['total_bytes']} B ({post_scan['total_gib']:.4f} GiB), {post_scan['total_files']} files")


if __name__ == "__main__":
    main()

