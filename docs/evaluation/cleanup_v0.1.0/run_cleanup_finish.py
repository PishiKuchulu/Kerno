#!/usr/bin/env python3
"""
Completes Phase 7.8 Safe Disk Cleanup Batches 2 & 3 using the original immutable
`baseline_snapshot.json`, leaving the 22 IDE-locked proc-macro DLLs in `target/debug/build`
untouched and accurately recorded.
"""
from __future__ import annotations

import hashlib
import json
import os
import pathlib
import shutil
import stat
from datetime import datetime, timezone

import run_cleanup_audit as base

REPO = base.REPO
OUT = base.OUT


def main() -> None:
    snap = json.loads((OUT / "baseline_snapshot.json").read_text(encoding="utf-8"))
    baseline_total = snap["baseline"]["total_bytes"]
    baseline_files = snap["baseline"]["total_files"]
    baseline_d2 = {x["path"]: x for x in snap["baseline"]["depth2"]}
    baseline_top = {x["name"]: x for x in snap["baseline"]["top_level"]}
    baseline_t3 = {x["path"]: x for x in snap["baseline"]["target_depth3"]}

    # Build current protected SHA-256 baseline (all 485 files outside target/ & node_modules/ & cleanup_v0.1.0/)
    protected = base.collect_protected_files()
    rel_before = base.verify_release_checksums()
    if not rel_before["all_ok"]:
        raise RuntimeError(f"ABORT: release checksum check failed: {rel_before}")

    # Measure Batch 1 actual recovery (target/debug minus the 22 locked proc-macro DLLs)
    dbg_rem_bytes, dbg_rem_files = base.dir_stats(REPO / "target" / "debug")
    dbg_orig_bytes = baseline_d2["target/debug"]["bytes"]
    dbg_orig_files = baseline_d2["target/debug"]["files"]
    dbg_recovered_bytes = dbg_orig_bytes - dbg_rem_bytes
    dbg_recovered_files = dbg_orig_files - dbg_rem_files
    dbg_locked = sorted([
        {"path": f.relative_to(REPO).as_posix(), "size_bytes": f.lstat().st_size}
        for f in (REPO / "target" / "debug").rglob("*") if f.is_file()
    ], key=lambda x: x["path"])

    batches = [{
        "batch": 1,
        "target": "target/debug",
        "original_bytes": dbg_orig_bytes,
        "remaining_locked_bytes": dbg_rem_bytes,
        "bytes_recovered": dbg_recovered_bytes,
        "files_removed": dbg_recovered_files,
        "locked_files_left": dbg_rem_files,
        "protected_verified": f"{len(protected)}/{len(protected)}",
        "note": "22 proc-macro DLLs held open by active IDE rust-analyzer process; not force-killed.",
    }]
    entries = [{
        "path": "target/debug",
        "type": "directory (partial — 22 IDE-locked proc-macro DLLs remain)",
        "classification": "SAFE_REGENERABLE",
        "original_size_bytes": dbg_orig_bytes,
        "bytes_recovered": dbg_recovered_bytes,
        "bytes_remaining_locked": dbg_rem_bytes,
        "files_removed": dbg_recovered_files,
        "locked_files_remaining": dbg_locked,
        "reason": "Regenerable Rust debug build artifacts, incremental cache, stale test binaries, and obsolete command.exe/farman.exe/farman-desktop.exe",
    }]
    print(f"Batch 1 (target/debug): recovered {dbg_recovered_bytes} B ({dbg_recovered_bytes/(1024**3):.4f} GiB), {dbg_recovered_files} files | {dbg_rem_files} locked DLLs remain ({dbg_rem_bytes/(1024**2):.2f} MiB)")

    # Batch 2: target/release
    rel_execs = base.hash_target_top_executables(REPO / "target" / "release")
    rel_orig_bytes, rel_orig_files = base.dir_stats(REPO / "target" / "release")
    if (REPO / "target" / "release").exists():
        shutil.rmtree(REPO / "target" / "release", onerror=base.force_remove_readonly)
    rel_rem_bytes, rel_rem_files = base.dir_stats(REPO / "target" / "release")
    rel_rec_bytes = rel_orig_bytes - rel_rem_bytes
    rel_rec_files = rel_orig_files - rel_rem_files
    v2 = base.verify_protected(protected)
    if v2["missing"] or v2["mismatches"]:
        raise RuntimeError(f"ABORT after Batch 2: {v2}")
    batches.append({
        "batch": 2,
        "target": "target/release",
        "original_bytes": rel_orig_bytes,
        "remaining_locked_bytes": rel_rem_bytes,
        "bytes_recovered": rel_rec_bytes,
        "files_removed": rel_rec_files,
        "protected_verified": f"{v2['matched']}/{v2['total']}",
    })
    entries.append({
        "path": "target/release",
        "type": "directory",
        "classification": "SAFE_REGENERABLE",
        "original_size_bytes": rel_orig_bytes,
        "bytes_recovered": rel_rec_bytes,
        "bytes_remaining_locked": rel_rem_bytes,
        "files_removed": rel_rec_files,
        "canonical_copies_preserved_in": "release/",
        "hashed_top_executables": rel_execs,
        "reason": "Regenerable Rust release intermediates (build/), obsolete farman.exe, 8 disposable Phase 7-7.8 harness EXEs, and duplicate copies already staged canonically in release/",
        "removed": (rel_rem_bytes == 0 and not (REPO / "target" / "release").exists()),
    })
    print(f"Batch 2 (target/release): recovered {rel_rec_bytes} B ({rel_rec_bytes/(1024**3):.4f} GiB), {rel_rec_files} files | Protected {v2['matched']}/{v2['total']} OK")

    # Batch 3: target metadata / flycheck / tmp / Vite cache
    b3_rec_bytes = 0
    b3_rec_files = 0
    for rel_p, is_d, rsn in [
        ("target/flycheck0", True, "Disposable rust-analyzer flycheck cache"),
        ("target/tmp", True, "Empty Cargo temporary directory"),
        ("target/.rustc_info.json", False, "Regenerable Cargo rustc probe cache"),
        ("target/CACHEDIR.TAG", False, "Regenerable Cargo cache marker"),
        ("apps/command-desktop/node_modules/.vite", True, "Regenerable Vite dependency pre-bundle cache"),
    ]:
        p = REPO / rel_p
        if not p.exists():
            continue
        ob, ofc = base.dir_stats(p)
        if p.is_dir():
            shutil.rmtree(p, onerror=base.force_remove_readonly)
        else:
            os.chmod(p, stat.S_IWRITE | stat.S_IREAD)
            p.unlink()
        rb, rfc = base.dir_stats(p)
        rec_b = ob - rb
        rec_f = ofc - rfc
        b3_rec_bytes += rec_b
        b3_rec_files += rec_f
        entries.append({
            "path": rel_p,
            "type": "directory" if is_d else "file",
            "classification": "SAFE_TEMPORARY",
            "original_size_bytes": ob,
            "bytes_recovered": rec_b,
            "bytes_remaining_locked": rb,
            "files_removed": rec_f,
            "reason": rsn,
            "removed": not p.exists(),
        })
        print(f"  Batch 3 removed {rel_p}: {rec_b} B, {rec_f} files (exists={p.exists()})")

    v3 = base.verify_protected(protected)
    if v3["missing"] or v3["mismatches"]:
        raise RuntimeError(f"ABORT after Batch 3: {v3}")
    batches.append({
        "batch": 3,
        "target": "target_meta_and_vite_cache",
        "bytes_recovered": b3_rec_bytes,
        "files_removed": b3_rec_files,
        "protected_verified": f"{v3['matched']}/{v3['total']}",
    })

    # Re-scan workspace post-cleanup (excluding cleanup_v0.1.0 report folder for exact comparison)
    post_scan = base.scan_workspace(exclude_cleanup_dir=True)
    post_rel = base.verify_release_checksums()
    total_recovered = baseline_total - post_scan["total_bytes"]

    (OUT / "DELETED_FILES_MANIFEST.json").write_text(json.dumps({
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "baseline_bytes": baseline_total,
        "post_cleanup_bytes_excl_cleanup_dir": post_scan["total_bytes"],
        "total_bytes_recovered": total_recovered,
        "total_gib_recovered": round(total_recovered / (1024**3), 4),
        "total_files_removed": baseline_files - post_scan["total_files"],
        "batches": batches,
        "entries": entries,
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

    print(f"\nSUMMARY: BASELINE={baseline_total} B ({baseline_total/(1024**3):.4f} GiB) -> POST={post_scan['total_bytes']} B ({post_scan['total_gib']:.4f} GiB)")
    print(f"RECOVERED={total_recovered} B ({total_recovered/(1024**3):.4f} GiB, {100.0*total_recovered/baseline_total:.2f}%) | FILES_REMOVED={baseline_files - post_scan['total_files']}")
    print(f"PROTECTED={v3['matched']}/{v3['total']} | RELEASE_OK={post_rel['all_ok']}")


if __name__ == "__main__":
    main()

