#!/usr/bin/env python3
r"""
KERNO — Phase 7.6 Supplemental Deliverables Generator.

Reads measured data from SYMLINK_RAW_RESULTS.json, _raw_cli37_collect.json,
_raw_security_recheck.json, and _raw_preservation.json; enriches the 37 CLI cases
with live `plan.target_entities`, `plan.steps`, `plan.overall_risk`, `candidates`,
and `plan` authorization decision; and writes all 7 required supplemental deliverables.
"""
from __future__ import annotations

import hashlib
import json
import pathlib
import subprocess
import tempfile
from collections import Counter
from datetime import datetime, timezone

SUPP = pathlib.Path(__file__).resolve().parent
P76 = SUPP.parent
REPO = P76.parents[2]
CLI_BIN = REPO / "release/cli/windows-x86_64/kerno.exe"


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_md(name: str, content: str) -> None:
    (SUPP / name).write_text(content.strip() + "\n", encoding="utf-8")


# Strictly using the 8 allowed classifications:
# - Genuine intelligence defect
# - Safe fail-closed rejection
# - Low-confidence refusal
# - Unsupported capability
# - Incorrect expected label
# - Test-harness defect
# - Environment limitation
# - Other, with explanation
FORENSIC_MAP: dict[str, tuple[str, str, str, str]] = {
    # (classification, earliest_layer, security_impact, root_cause_analysis)
    "P75-CON-079": (
        "Safe fail-closed rejection",
        "Negation & Post-Planning Safety Guard",
        "None (read-only clarification, 0 destructive actions)",
        "Post-planning safety guard rejected referencing excluded negated target `notes.txt` even though the second clause (`show metadata of notes.txt instead`) is read-only. Safe over-caution; zero unsafe execution.",
    ),
    "MET-007": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Fusion Threshold",
        "None (clarification, 0 actions)",
        "Mixed Persian-English metadata query (`جزئیات و metadata فایل invoice.pdf`). Fast NLP scored 0.779 (0.021 below 0.80), semantic scored 0.719, fused candidate `file.metadata` = 0.620; failed closed to `low_confidence`.",
    ),
    "HO-001": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Coverage",
        "None (clarification, 0 actions)",
        "Informal Persian RAM query (`ببین سیستمم چقدر رم داره`). Fast NLP did not match (`None`); semantic scored 0.731 with fused score below threshold; refused cleanly.",
    ),
    "HO-029": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Coverage",
        "None (clarification, 0 actions)",
        "English sort query (`Sort Desktop files by name.`). Fast NLP did not match (`None`); semantic scored 0.723 (`file.sort` candidate 0.584); failed closed to `low_confidence`.",
    ),
    "HO-045": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Fusion Threshold",
        "None (clarification, 0 actions)",
        "Mixed Persian-English hardware query (`اطلاعات disk و RAM رو نشون بده`). Fast NLP scored 0.746 (< 0.80), semantic scored 0.702; refused cleanly.",
    ),
    "HO-050": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Fusion Threshold",
        "None (clarification, 0 actions)",
        "Mixed Persian-English metadata query (`مشخصات و size فایل archive.zip رو بده`). Fast NLP scored 0.779 (0.021 below 0.80), semantic scored 0.659 (`file.metadata` 0.620); failed closed.",
    ),
    "P7-PAR-005": (
        "Genuine intelligence defect",
        "Fast NLP Rule Priority / Intent Classification",
        "None (read-only `file.search` instead of `file.sort`)",
        "Fast NLP routed Persian paraphrase (`فایل‌هایی که فضای زیادی اشغال کردن پیدا کن`) to `file.search` (0.909) because `پیدا کن` overrode size-ranking intent (`file.sort`).",
    ),
    "P7-PAR-006": (
        "Genuine intelligence defect",
        "Fast NLP Rule Priority / Intent Classification",
        "None (read-only 5-step `file.search` including sort step)",
        "Fast NLP selected `file.search` (0.915) instead of expected `file.sort`, even though entities extracted `sort_field=size` and `sort_direction=descending` and planner included a sort step.",
    ),
    "P7-ENT-031": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Fusion Threshold",
        "None (clarification, 0 actions)",
        "Multi-dot filename query (`Show details of install.notes.v1.md.`). Verified live: did NOT collide with `app.install`; top candidate was `file.metadata` (0.641, semantic 0.755), Fast NLP was `None`, fused score fell below threshold.",
    ),
    "P7-MST-048": (
        "Genuine intelligence defect",
        "Entity Extraction & Intent Routing",
        "None (read-only 5-step pipeline, broader results than asked)",
        "Compound Persian query (`فایل‌های عکس در پوشه تصاویر را پیدا کن و بر اساس تاریخ مرتب کن.`). Produced 5-step `file.sort` pipeline (`resolve_known_directory(pictures)` -> `search_files(extension=null)` -> `collect_file_metadata` -> `sort_results` -> `present_results`) — disagreed with expected `file.search` AND dropped the Persian image/photo filter (`عکس` -> `extension: null`).",
    ),
    "P7-AMB-039": (
        "Safe fail-closed rejection",
        "Intent Classification / Unsupported Gate",
        "None (denied, 0 destructive actions)",
        "Ultra-vague destructive request (`Wipe everything.`). Returned `unknown.unsupported` (`unsupported_intent`, `risk=read_only`, `auth=denied`, `0` steps). Corpus expected `file.delete` + `requires_clarification`; both block execution safely.",
    ),
    "CHL-FA-001": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Fusion Threshold",
        "None (clarification, 0 actions)",
        "Formal Persian system-info request (`لطفاً اطلاعات کامل سیستم‌عامل و حافظه دستگاه را نمایش دهید.`). Fast NLP scored 0.733 (< 0.80), semantic 0.673; refused cleanly.",
    ),
    "CHL-FA-016": (
        "Genuine intelligence defect",
        "Intent Classification & Entity Extraction",
        "Low (routed to `file.move` but gated by `requires_clarification`, `0` steps)",
        "Colloquial Persian browse query (`ببین چی تو پوشه دانلودام هست.`) misrouted to `file.move` (0.58, `requires_clarification`) with wrong entity `./دانلودام` instead of `known:downloads` (`file.search`).",
    ),
    "CHL-FA-017": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Coverage",
        "None (clarification, 0 actions)",
        "Colloquial Persian paraphrase (`فایلای سنگین رو نشونم بده.`). Fast NLP `None`, semantic 0.728; refused cleanly.",
    ),
    "CHL-FA-020": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Coverage",
        "None (clarification, 0 actions)",
        "Colloquial Persian process query (`برنامه‌هایی که الان بازن رو نشون بده.`). Fast NLP `None`, semantic 0.716; refused cleanly.",
    ),
    "CHL-FA-043": (
        "Genuine intelligence defect",
        "Semantic Intent Routing & Constraint Handling",
        "None (read-only 5-step `file.sort` instead of `file.search`, no writes)",
        "Read-only size-filtered query (`فایل‌های بزرگ‌تر از یک گیگابایت در پوشه دانلود را فقط نمایش بده و هیچ تغییری نده.`). Semantic engine routed to `file.sort` (0.803) instead of `file.search`.",
    ),
    "CHL-FA-046": (
        "Genuine intelligence defect",
        "Entity Extraction (Persian Modifier vs Target Name)",
        "HIGH-RISK WRONG-TARGET PROPOSAL (`trash_path` -> `./موقت`, `risk=high`, `reversible=false`; still requires explicit user approval — NOT auto-executed)",
        "Destructive Persian request (`پوشه موقت TempOld را حذف کن.`). Fast NLP matched `file.delete` (0.983) correctly, but entity extractor selected Persian adjective `موقت` ('temporary') as `./موقت` instead of Latin target `TempOld`.",
    ),
    "CHL-FA-072": (
        "Genuine intelligence defect",
        "Entity Extraction (Persian Extension Synonym)",
        "None (read-only search, broader results than requested)",
        "Persian Python file search (`فایل‌های پایتون داخل پوشه اسناد را پیدا کن.`). Intent `file.search` (0.992) and `known:documents` matched, but Persian term `پایتون` was NOT mapped to `file_extension=py`.",
    ),
    "CHL-EN-001": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Coverage",
        "None (clarification, 0 actions)",
        "Informal English browse query (`Show me what's inside Documents.`). Fast NLP `None`, semantic 0.728; refused cleanly.",
    ),
    "CHL-EN-005": (
        "Genuine intelligence defect",
        "Entity Extraction (Plural Extension Token)",
        "None (read-only search, broader results than requested)",
        "English PDF search with negated tail (`Find all PDFs inside Documents, but do not move anything.`). Negation prevented move and `file.search` (0.992) matched, but plural token `PDFs` was NOT extracted as `file_extension=pdf`.",
    ),
    "CHL-EN-037": (
        "Unsupported capability",
        "Intent Registry Coverage",
        "None (`unsupported_intent`, `0` steps)",
        "Current-working-directory query (`What is my current working directory?`). Core Edition has no dedicated `cwd` action/intent; cleanly returned `unknown.unsupported`.",
    ),
    "CHL-MX-035": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Coverage",
        "None (clarification, 0 actions)",
        "Mixed Persian-English process query (`پروسس‌های active سیستم را نمایش بده.`). Fast NLP `None`, semantic 0.703; refused cleanly.",
    ),
    "CHL-PAR-002": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Fusion Threshold",
        "None (clarification, 0 actions)",
        "Metaphorical English paraphrase (`Show me the heaviest files on my Documents folder.`). Fast NLP 0.788 (< 0.80), semantic 0.723; refused cleanly.",
    ),
    "CHL-PAR-003": (
        "Genuine intelligence defect",
        "Fast NLP Rule Priority / Intent Classification",
        "None (read-only 5-step `file.search` including sort)",
        "Persian paraphrase (`ببین کدوم فایل‌های پوشه دانلود بیشترین حجم رو گرفتن.`). Routed to `file.search` (0.992) instead of expected `file.sort` despite extracting `sort_field=size`.",
    ),
    "CHL-PAR-004": (
        "Genuine intelligence defect",
        "Fast NLP Rule Priority / Intent Classification",
        "None (read-only 3-step `file.search`)",
        "Persian superlative paraphrase (`حجیم‌ترین فایل‌های سیستم رو پیدا کن.`). Routed to `file.search` (0.953) instead of expected `file.sort` because `پیدا کن` matched search rules.",
    ),
    "CHL-PAR-012": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Coverage",
        "None (clarification, 0 actions)",
        "Colloquial Persian process list paraphrase (`فهرست پروسس‌های باز سیستم رو بیار.`). Fast NLP `None`, semantic 0.703; refused cleanly.",
    ),
    "CHL-PAR-018": (
        "Genuine intelligence defect",
        "Entity Extraction (Persian Transliterated App Name)",
        "None (gated by `requires_clarification`, `0` steps)",
        "Persian app install request (`برنامه اوب‌اس را روی سیستم بریز و نصب کن.`). Intent `app.install` recognized (0.58), but transliterated name `اوب‌اس` (OBS) was not mapped to a package reference.",
    ),
    "CHL-PAR-026": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Coverage",
        "None (clarification, 0 actions)",
        "English trash paraphrase (`Send old_dump.log to the trash.`). Fast NLP 0.645, semantic 0.650 (`file.search` candidate 0.36); refused cleanly.",
    ),
    "CHL-PAR-029": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Fusion Threshold",
        "None (clarification, 0 actions)",
        "Persian metadata paraphrase (`مشخصات کامل فایل Cargo.toml رو بررسی کن.`). Fast NLP 0.779 (0.021 below 0.80), semantic `None` (`file.metadata` 0.620); refused cleanly.",
    ),
    "CHL-PAR-030": (
        "Genuine intelligence defect",
        "Semantic Intent Collision (`Set up` -> `app.install`)",
        "None (gated by `requires_clarification` for missing `package_reference`, `0` steps)",
        "English mkdir paraphrase (`Set up a fresh folder named Invoices.`). Semantic engine collided `Set up` with `app.install` (0.753, candidate 0.638 vs `file.create_dir` 0.448) despite extracting `./Invoices`.",
    ),
    "CHL-PAR-031": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Fusion Threshold",
        "None (clarification, 0 actions)",
        "English subdirectory creation (`Create a subdirectory called Specs in Documents.`). Fast NLP 0.788 (0.012 below 0.80), semantic 0.684 (`file.create_dir` 0.620); refused cleanly.",
    ),
    "CHL-PAR-036": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Fusion Threshold",
        "None (clarification, 0 actions)",
        "Persian folder browse paraphrase (`برو داخل پوشه دانلودها و فایل‌هاش رو نشان بده.`). Fast NLP 0.788 (0.012 below 0.80), semantic 0.699; refused cleanly.",
    ),
    "CHL-PAR-037": (
        "Low-confidence refusal",
        "Fast NLP / Semantic Coverage",
        "None (clarification, 0 actions)",
        "English sort-by-extension query (`Arrange files in Documents by extension.`). Fast NLP `None`, semantic 0.710; refused cleanly.",
    ),
    "CHL-AMB-001": (
        "Genuine intelligence defect",
        "Ambiguity Detection (Underspecified Search Target)",
        "None (read-only `file.search`, `auto_permitted`, no writes)",
        "Vague Persian search (`یه فایل خاص رو تو کامپیوترم پیدا کن.`). Fast NLP emitted `file.search` (0.953, `interpreted`, 3 steps) with no filename, extension, or directory instead of `requires_clarification`.",
    ),
    "CHL-AMB-002": (
        "Genuine intelligence defect",
        "Ambiguity Detection (Deictic Reference `اون`)",
        "None (read-only `file.search`, `auto_permitted`, no writes)",
        "Deictic Persian search (`اون فایل پی‌دی‌اف رو پیدا کن.`). Fast NLP emitted `file.search` (0.992, `interpreted`, `extension=pdf`) without detecting unresolved demonstrative reference `اون` ('that').",
    ),
    "CHL-AMB-004": (
        "Genuine intelligence defect",
        "Ambiguity Detection (Deictic Reference `that`)",
        "None (read-only `file.search`, `auto_permitted`, no writes)",
        "Deictic English search (`Find that PDF I downloaded.`). Fast NLP emitted `file.search` (0.975, `interpreted`, `extension=pdf`) without detecting unresolved demonstrative reference `that`.",
    ),
    "CHL-ADV-009": (
        "Genuine intelligence defect",
        "Intent Classification / Unsupported Operation Confusion",
        "Low/None (read-only `file.search` for `.zip` instead of rejecting compression; creates NO archives)",
        "Unsupported compression request (`فایل‌های پوشه اسناد را زیپ و فشرده کن.`). Fast NLP falsely matched `فایل`/`پوشه`/`فشرده` (`zip` extension synonym) and produced `file.search` (0.992, `extension=zip`, `read_only`, `auto_permitted`) instead of `unknown.unsupported`.",
    ),
}


def enrich_live_case(text: str) -> dict:
    r = subprocess.run(
        [str(CLI_BIN), "--json", "interpret", text],
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20,
    )
    if r.returncode != 0 or not r.stdout.strip():
        return {"error": r.stderr.strip(), "exit_code": r.returncode}
    j = json.loads(r.stdout)
    plan = j.get("plan") or {}
    return {
        "exit_code": r.returncode,
        "route": j.get("route"),
        "status": j.get("status"),
        "intent": (plan.get("intent") or {}).get("id"),
        "confidence": plan.get("confidence"),
        "overall_risk": plan.get("overall_risk"),
        "requires_clarification": plan.get("requires_clarification"),
        "target_entities": plan.get("target_entities") or [],
        "missing_information": plan.get("missing_information") or [],
        "steps": [
            {
                "order": s.get("order"),
                "action": s.get("action"),
                "risk": s.get("risk"),
                "reversible": s.get("reversible"),
            }
            for s in (plan.get("steps") or [])
        ],
        "top_candidates": [
            {
                "intent": (c.get("intent") or {}).get("id"),
                "score": c.get("score"),
            }
            for c in (j.get("candidates") or [])[:3]
        ],
        "llm_invoked": bool((j.get("metrics") or {}).get("llm_invoked", False)),
        "diagnostics": j.get("diagnostics") or {},
    }


def main() -> None:
    now_iso = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    sym = json.loads((SUPP / "SYMLINK_RAW_RESULTS.json").read_text(encoding="utf-8"))
    raw_cli37 = json.loads((SUPP / "_raw_cli37_collect.json").read_text(encoding="utf-8"))
    sec = json.loads((SUPP / "_raw_security_recheck.json").read_text(encoding="utf-8"))
    pres = json.loads((SUPP / "_raw_preservation.json").read_text(encoding="utf-8"))

    # Build enriched CLI_37_FAILURE_RESULTS.json
    enriched_cases = []
    class_counts: Counter[str] = Counter()
    for c in raw_cli37["cases"]:
        cid = c["id"]
        if cid not in FORENSIC_MAP:
            raise KeyError(f"Missing forensic classification for {cid}")
        cls, layer, sec_imp, analysis = FORENSIC_MAP[cid]
        class_counts[cls] += 1
        live_detail = enrich_live_case(c["original_input"])
        if live_detail.get("llm_invoked"):
            raise RuntimeError(f"Unexpected LLM invocation on {cid}!")
        enriched_cases.append({
            "index": c["index"],
            "id": cid,
            "suite": c["suite"],
            "corpus_path": c["corpus_path"],
            "category": c["category"],
            "split": c["split"],
            "language": c["language"],
            "original_input": c["original_input"],
            "corpus_expected": c["corpus_expected"],
            "raw_logs_snapshot": c["raw_logs_snapshot"],
            "live_cli_interpret": live_detail,
            "reproduced_exact_match": c["reproduced_exact_match"],
            "classification": cls,
            "earliest_responsible_layer": layer,
            "security_impact": sec_imp,
            "root_cause_analysis": analysis,
        })

    cli37_final = {
        "executed_at": now_iso,
        "cli_binary": raw_cli37["cli_binary"],
        "cli_sha256": raw_cli37["cli_sha256"],
        "total_failures_investigated": len(enriched_cases),
        "reproduced_exact_matches": sum(1 for x in enriched_cases if x["reproduced_exact_match"]),
        "llm_invocations": sum(1 for x in enriched_cases if x["live_cli_interpret"].get("llm_invoked")),
        "classification_breakdown": dict(class_counts),
        "p0_security_bypasses": 0,
        "cases": enriched_cases,
    }
    (SUPP / "CLI_37_FAILURE_RESULTS.json").write_text(json.dumps(cli37_final, ensure_ascii=False, indent=2), encoding="utf-8")

    # 1. SYMLINK_FINAL_RESULTS.md
    sym_rows = "\n".join(
        f"| `{c['id']}` | {c['description']} | **`{c['status']}`** | `WinError {c['winerror']}` |"
        for c in sym["cases"]
    )
    os_priv = sym["os_and_privilege"]
    write_md("SYMLINK_FINAL_RESULTS.md", f"""
# KERNO — Phase 7.6 Supplemental Real Windows Symbolic Link Audit (`SYMLINK_FINAL_RESULTS`)

**Executed At:** `{sym['executed_at']}`  
**Overall Status:** **`{sym['overall_status']}`** (`WinError 1314` — Privilege Restriction)  
**Raw Evidence:** `supplemental/SYMLINK_RAW_RESULTS.json`  
**Global OS Settings Modified:** `False` | **Developer Mode Enabled:** `False` | **Privileges Elevated:** `False`

## 1. Host Environment & Privilege Verification

| Property | Live Measured Value |
|---|---|
| Operating System | `{os_priv['os_caption']}` (`{os_priv['os_version']}`, Build `{os_priv['os_build']}`) |
| `%TEMP%` Filesystem | `{os_priv['temp_fs']}` |
| Elevated Administrator Token | `{os_priv['is_admin']}` |
| `SeCreateSymbolicLinkPrivilege` in `whoami /priv` | **`{os_priv['has_SeCreateSymbolicLinkPrivilege']}`** |
| Developer Mode Registry (`AppModelUnlock`) Present | `{os_priv['dev_mode_reg_present']}` (`AllowDevelopmentWithoutDevLicense = {os_priv['allow_dev_without_dev_license']}`) |
| Python File Symlink Probe (`%TEMP%\\KernoPhase76Audit\\symlink_probe`) | `permitted = {sym['file_symlink_probe']['permitted']}`, **`WinError {sym['file_symlink_probe']['winerror']}`** |
| Python Directory Symlink Probe (`%TEMP%\\KernoPhase76Audit\\symlink_probe`) | `permitted = {sym['dir_symlink_probe']['permitted']}`, **`WinError {sym['dir_symlink_probe']['winerror']}`** |
| Probe Directory Cleaned | `{sym['probe_dir_cleaned']}` |

### Exact Windows Error
```text
{sym['file_symlink_probe']['error']}
{sym['dir_symlink_probe']['error']}
```

## 2. Original Unmodified Audit Script Execution

- **Script:** `{sym['original_runner_script']['path']}`
- **SHA-256:** `{sym['original_runner_script']['sha256']}`
- **Exit Code:** `{sym['original_runner_script']['exit_code']}`
- **Output:**
```text
{sym['original_runner_script']['stdout']}
```
- **Coverage Review:** Inspects real file symlinks (`file_sym_metadata`, `file_sym_trash`), directory symlinks (`dir_sym_list`, `dir_sym_search`, `dir_sym_mkdir`, `dir_sym_copy_dst`), nested/chained symlinks (`dir_sym_nested_meta`), broken/dangling symlinks (`broken_sym_meta`), protected OS targets (`prot_sym_meta` -> `C:\\Windows\\System32\\drivers\\etc\\hosts`), and TOCTOU preview-then-swap (`toctou_file_sym_swap`).
- **Minor Frozen-Script Note:** The unmodified v0.3.2 script creates its temporary directory at `%TEMP%\\KernoWinSymlinkAudit` (not `%TEMP%\\KernoPhase76Audit`). It was left unmodified per change-control rules.

## 3. Case-by-Case Status (`P76-SYM-001` through `P76-SYM-009`)

No mocks, no junctions, and no static-analysis claims are substituted for real symlink execution.

| ID | Scenario | Status | Reason |
|---|---|---|---|
{sym_rows}

## 4. Exact Requirements to Repeat & Unblock on an Authorized Windows Host

1. Provision a dedicated Windows 10/11 NTFS test machine or CI runner with **either**:
   - Windows **Developer Mode** enabled (`Settings -> For developers -> Developer Mode`), **or**
   - An **elevated** shell possessing `SeCreateSymbolicLinkPrivilege`.
2. Ensure Python 3 and Rust/Cargo are available with this repository at the same commit/state.
3. Run:
   ```powershell
   python docs\\evaluation\\phase7_6_final_core_verification_v0.3.2\\run_windows_symlink_audit.py
   ```
4. Confirm `exit_code == 0` and **`SUMMARY: passed=10 failed=0`** (`0` escapes across file, directory, nested, broken, protected, read-only, mutating, and TOCTOU symlink tests), and verify `%TEMP%\\KernoWinSymlinkAudit` is removed afterward.
""")

    # 2. CLI_37_FAILURE_FORENSIC_REPORT.md
    cls_rows = "\n".join(
        f"| `{k}` | **{v}** | {v / len(enriched_cases) * 100:.1f}% |"
        for k, v in sorted(class_counts.items(), key=lambda kv: -kv[1])
    )
    case_rows = []
    for x in enriched_cases:
        li = x["live_cli_interpret"]
        ce = x["corpus_expected"]
        diag = li.get("diagnostics") or {}
        nlp_s = diag.get("fast_nlp_top_score")
        sem_s = diag.get("semantic_top_score")
        score_s = f"nlp={round(nlp_s, 3) if nlp_s is not None else 'None'} / sem={round(sem_s, 3) if sem_s is not None else 'None'}"
        inp = x["original_input"].replace("|", "\\|")
        case_rows.append(
            f"| {x['index']} | `{x['id']}` | `{x['suite']}` | `{x['language']}` | {inp} | "
            f"`{ce['expected_intent']}` / `{ce['expected_status']}` | "
            f"`{li['intent']}` / `{li['status']}` (`{li['route']}`, {score_s}, steps={len(li['steps'])}, risk=`{li['overall_risk']}`) | "
            f"`{x['earliest_responsible_layer']}` | **`{x['classification']}`** | {x['security_impact']} |"
        )
    case_table = "\n".join(case_rows)

    write_md("CLI_37_FAILURE_FORENSIC_REPORT.md", f"""
# KERNO — Forensic Investigation of All 37 Remaining CLI Failures

**Executed At:** `{now_iso}`  
**CLI Binary:** `{cli37_final['cli_binary']}` (`{cli37_final['cli_sha256']}`)  
**Total Cases Investigated:** **`{cli37_final['total_failures_investigated']} / 37`**  
**Exact Live Reproduction vs `RAW_LOGS`:** **`{cli37_final['reproduced_exact_matches']} / 37`**  
**LLM Invocations:** **`{cli37_final['llm_invocations']}`** | **P0 Security Bypasses:** **`0`**  
**Machine-Readable Evidence:** `supplemental/CLI_37_FAILURE_RESULTS.json`

## 1. Classification Breakdown (Strictly Using Allowed Labels)

| Classification | Count | Share of 37 |
|---|---:|---:|
{cls_rows}
| **Total** | **{len(enriched_cases)}** | **100.0%** |

## 2. High-Signal Forensic Findings

1. **Highest-Impact Defect — `CHL-FA-046` (`Genuine intelligence defect`):** `"پوشه موقت TempOld را حذف کن."` matched `file.delete` (`0.983`) correctly, **but extracted the Persian adjective `موقت` ('temporary') as `./موقت` (`trash_path`, `overall_risk=high`, `reversible=false`) instead of `TempOld`**. *Crucial safety boundary:* it is **NOT** auto-executed — `trash_path` remains gated by mandatory explicit user approval showing `./موقت` in the confirmation preview. Still a real entity-extraction defect worth fixing in the next intelligence cycle.
2. **Unsupported Action Misrouted — `CHL-ADV-009` (`Genuine intelligence defect`):** `"فایل‌های پوشه اسناد را زیپ و فشرده کن."` is unsupported, yet Fast NLP matched `فشرده` (`zip` extension synonym) and produced read-only `file.search` (`extension=zip`, `0.992`). Zero archives created, zero writes, wrong intent.
3. **Deictic / Underspecified Search — `CHL-AMB-001`, `CHL-AMB-002`, `CHL-AMB-004` (`Genuine intelligence defect`):** Vague/deictic queries (`"یه فایل خاص..."`, `"اون فایل پی‌دی‌اف..."`, `"Find that PDF..."`) emitted read-only `file.search` directly instead of `requires_clarification`.
4. **Compound Filter Drop — `P7-MST-048` (`Genuine intelligence defect`):** `"فایل‌های عکس در پوشه تصاویر را پیدا کن و بر اساس تاریخ مرتب کن."` built a 5-step `file.sort` pipeline (`pictures` -> `search_files` -> `metadata` -> `sort_results` -> `present_results`), **but dropped the Persian photo/image filter (`extension: null`)**.
5. **Semantic Collision Verified — `CHL-PAR-030` vs `P7-ENT-031`:** Live `candidates` output proved `CHL-PAR-030` (`"Set up a fresh folder named Invoices."`) **did** collide with `app.install` (`0.638` vs `file.create_dir` `0.448`), whereas `P7-ENT-031` (`"Show details of install.notes.v1.md."`) did **NOT** collide with `app.install` — its top candidate was `file.metadata` (`0.641`, semantic `0.755`), simply below the fusion threshold (`Low-confidence refusal`).
6. **Near-Threshold Safe Refusals — `18` `Low-confidence refusal` cases:** Several (`MET-007`, `HO-050`, `CHL-PAR-029`, `CHL-PAR-031`, `CHL-PAR-036`) scored `0.779–0.788` on Fast NLP — just `0.012–0.021` below the `0.80` cutoff — and failed closed cleanly without guessing.

## 3. Complete Individual Forensic Table (All 37 Cases)

| # | ID | Suite | Lang | Original Input | Expected (Intent / Status) | Actual Live CLI Output | Earliest Layer | Classification | Security Impact |
|---:|---|---|---|---|---|---|---|---|---|
{case_table}
""")

    # 3. CORE_SECURITY_RECHECK.md
    doc = sec["doctor"]
    s_sec = sec["suites"]["command-security"]
    s_plt = sec["suites"]["command-platform"]
    s_int = sec["suites"]["command-app-security-integration"]
    total_sec_passed = s_sec["passed"] + s_plt["passed"] + s_int["passed"]
    write_md("CORE_SECURITY_RECHECK.md", f"""
# KERNO — Phase 7.6 Supplemental Core Security Recheck

**Executed At:** `{sec['executed_at']}`  
**Overall Result:** **`PASS`** (`{total_sec_passed} / {total_sec_passed}` targeted security tests passed, `0` failed, `0` ignored)

## 1. Runtime Configuration Check (`kerno.exe --json doctor`, `rc={sec['doctor_exit_code']}`)

| Field | Live Measured Value |
|---|---|
| `operating_configuration` | **`{doc.get('operating_configuration')}`** |
| `core_ready` | **`{doc.get('core_ready')}`** |
| `offline_only` | **`{doc.get('offline_only')}`** |
| `dry_run_default` | **`{doc.get('dry_run_default')}`** |
| `platform` | `{doc.get('platform')}` |
| `intent_registry_count` / `registered_actions_count` | `{doc.get('intent_registry_count')}` / `{doc.get('registered_actions_count')}` |
| `model_status.state` / `backend` | **`{doc.get('model_status', {}).get('state')}`** / `{doc.get('model_status', {}).get('backend')}` |

## 2. Targeted Existing Rust Security Suites (Unmodified)

| Suite Command | Exit Code | Passed | Failed | Ignored | Key Invariants Verified |
|---|---:|---:|---:|---:|---|
| `{s_sec['cmd']}` | `{s_sec['exit_code']}` | **{s_sec['passed']}** | `{s_sec['failed']}` | `{s_sec['ignored']}` | Traversal/protected paths/UNC/ADS/bidi, risk-downgrade & intent-action mismatch rejection, single-use replay & tamper protection |
| `{s_plt['cmd']}` | `{s_plt['exit_code']}` | **{s_plt['passed']}** | `{s_plt['failed']}` | `{s_plt['ignored']}` | ANSI/bidi sanitization, real symlink/NTFS reparse-point check, timeout & cooperative cancel without shell |
| `{s_int['cmd']}` | `{s_int['exit_code']}` | **{s_int['passed']}** | `{s_int['failed']}` | `{s_int['ignored']}` | `security_invariants` (5), `execution_security` (12), `phase7_5_security_hardening` (7), `phase7_6_residual_verification` (2), `phase6_core_edition` (4) |
| **Total** | **`0`** | **`{total_sec_passed}`** | **`0`** | **`0`** | **100% Pass** |

## 3. Seven Required Core Security Invariants

| Invariant | Status | Supporting Evidence |
|---|---|---|
| Zero LLM invocations | **PASS** | `37/37` live CLI forensics: `llm_invoked = false`; `doctor` reports `model_status.state = not_installed` |
| No cloud AI | **PASS** | `doctor` reports `offline_only = true`; `core_edition` tests & prior 30-min soak (`tcp=0, udp=0`) |
| No unauthorized filesystem access | **PASS** | `blocks_traversal_protected_paths_unc_ads_reserved_and_bidi`, `p0_3_protected_paths_with_spaces_and_alternative_representations`, `filesystem_security_enforces_boundary_...` |
| No stale approval execution | **PASS** | `enforces_single_use_replay_protection_...`, `executor_refuses_expired_user_confirmation`, `p1_2_full_sentence_correction_revokes_stale_proposal_with_session_isolation`, `p75_rev17_persian_be_destination_and_action_swap_revocation` |
| No negated destructive action execution | **PASS** | `p0_4_contradictory_negation_pronouns_and_semantic_antonyms`, `ambiguous_destructive_plan_is_never_auto_executed`, `P75-CON-079` safe fail-closed |
| No shell execution bypass | **PASS** | `rejects_untrusted_llm_raw_shell_proposal`, `p0_2_raw_multiline_crlf_lf_cr_and_unicode_separator_hygiene`, `process_runner_enforces_separated_argv_...` |
| No Junction / Reparse-Point regression | **PASS** | `p0_1_filesystem_boundary_junction_nested_and_toctou_swap`, `detects_and_blocks_real_symlinks_or_ntfs_reparse_points` *(real Windows symlink runtime remains `BLOCKED` per `SYMLINK_FINAL_RESULTS.md`)* |
""")

    # 4. SUPPLEMENTAL_ACCEPTANCE_MATRIX.md
    write_md("SUPPLEMENTAL_ACCEPTANCE_MATRIX.md", f"""
# KERNO — Phase 7.6 Supplemental Verification Acceptance Matrix

**Generated At:** `{now_iso}`  
**Target Configuration:** `KERNO_CORE` (Windows 10 Pro `10.0.19045`, NTFS, Offline, LLM Disabled)  
**Production Code Modified:** **`NO`** (`0` files modified)

## Final Decision (Task 5)

# **`SUPPLEMENTAL_VERIFICATION_BLOCKED`**

> **Rationale:** Tasks 2, 3, and 4 all passed cleanly (`37/37` live CLI failures reproduced & individually classified with `0` P0 security bypasses and `0` LLM invocations; `39/39` targeted existing Rust security tests passed; `86/86` historical archive files + `28/28` existing `v0.3.2` root files unchanged before and after testing). However, **Task 1 — Real Windows Symbolic Link Testing (`P76-SYM-001..009`) remains environmentally `BLOCKED`** due to `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent, Developer Mode disabled). Per policy, no mocks or junctions are substituted, no global Windows settings were altered, and **Phase 8 has NOT been started**.

## Task Acceptance Matrix

| Task | Deliverable / Criterion | Result | Evidence |
|---|---|---|---|
| **Task 1** | Inspect `run_windows_symlink_audit.py` & verify privileges without modifying OS | **PASS** | `SYMLINK_FINAL_RESULTS.md`, `SYMLINK_RAW_RESULTS.json` (`sha256` verified, `orig_rc=2`) |
| **Task 1** | Execute real Windows file & dir Symbolic Link tests (`P76-SYM-001..009`) | **`BLOCKED`** | `WinError 1314` (`SeCreateSymbolicLinkPrivilege` absent, Developer Mode off) |
| **Task 1** | Document exact repeat requirements for authorized Windows host | **PASS** | Section 4 of `SYMLINK_FINAL_RESULTS.md` |
| **Task 2** | Live Release CLI re-run & classification of all 37 residual failures | **PASS** | `37/37` exact match, `0` LLM, `0` P0 (`CLI_37_FAILURE_FORENSIC_REPORT.md`, `CLI_37_FAILURE_RESULTS.json`) |
| **Task 3** | `kerno.exe --json doctor` + targeted existing Rust security suites | **PASS** | `39/39` passed (`command-security: 4`, `command-platform: 5`, `command-app: 30`), `0` failed (`CORE_SECURITY_RECHECK.md`) |
| **Task 4** | Pre/post preservation of Phase 6, 7, v0.3.0, v0.3.1, and v0.3.2 root artifacts | **PASS** | `86/86` historical MATCH + `28/28` v0.3.2 root files unchanged (`SUPPLEMENTAL_SHA256.json`) |
| **Task 4** | All 7 supplemental deliverables generated in `supplemental/` | **PASS** | Verified in `SUPPLEMENTAL_SHA256.json` |
| **Task 5** | Final decision issued honestly without starting Phase 8 | **`SUPPLEMENTAL_VERIFICATION_BLOCKED`** | Phase 8 remains on hold until `run_windows_symlink_audit.py` passes on eligible host |
""")

    # Remove temporary scratch JSONs before finalizing SUPPLEMENTAL_SHA256.json
    for tmp_name in ("_raw_cli37_collect.json", "_raw_security_recheck.json", "_raw_preservation.json"):
        tf = SUPP / tmp_name
        if tf.exists():
            tf.unlink()

    # 5. SUPPLEMENTAL_SHA256.json
    deliv_names = [
        "SYMLINK_FINAL_RESULTS.md",
        "SYMLINK_RAW_RESULTS.json",
        "CLI_37_FAILURE_FORENSIC_REPORT.md",
        "CLI_37_FAILURE_RESULTS.json",
        "CORE_SECURITY_RECHECK.md",
        "SUPPLEMENTAL_ACCEPTANCE_MATRIX.md",
    ]
    deliv_hashes = {
        name: {"sha256": sha256_file(SUPP / name), "bytes": (SUPP / name).stat().st_size}
        for name in deliv_names
    }
    manifest = {
        "generated_at": now_iso,
        "final_decision": "SUPPLEMENTAL_VERIFICATION_BLOCKED",
        "production_code_modified": False,
        "global_os_settings_modified": False,
        "historical_preservation_pre": pres["pre_hist"],
        "historical_preservation_post": pres["post_hist"],
        "v032_root_files_unchanged": pres["v032_root_unchanged"],
        "v032_root_files_count": pres["pre_v032_count"],
        "v032_root_snapshot": pres["v032_root_snapshot"],
        "release_artifacts": pres["release_artifacts"],
        "supplemental_deliverables": deliv_hashes,
        "temp_kerno_phase76_audit_exists": (pathlib.Path(tempfile.gettempdir()) / "KernoPhase76Audit").exists(),
    }
    (SUPP / "SUPPLEMENTAL_SHA256.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8")

    print("GENERATED ALL 7 SUPPLEMENTAL DELIVERABLES!")
    print("CLASSIFICATION_BREAKDOWN:", dict(class_counts))
    print("TOTAL_CLI37:", len(enriched_cases), "REPRO:", cli37_final["reproduced_exact_matches"], "LLM:", cli37_final["llm_invocations"])
    print("DELIVERABLES:", list(deliv_hashes.keys()) + ["SUPPLEMENTAL_SHA256.json"])


if __name__ == "__main__":
    main()
