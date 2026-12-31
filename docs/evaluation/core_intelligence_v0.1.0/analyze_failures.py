import json
import pathlib
from collections import Counter

EVAL_DIR = pathlib.Path(__file__).resolve().parent
res = json.loads((EVAL_DIR / "blackbox_results.json").read_text(encoding="utf-8"))
fails = [r for r in res if not r["passed"]]

print(f"TOTAL_FAILURES={len(fails)}")
for f in fails:
    print(
        f"{f['id']} ; {f['category']} ; {f['earliest_layer']} ; {f['severity']} ; "
        f"exp={f['expected_intent']}/{f['expected_status']} ; "
        f"act={f['actual_intent']}/{f['actual_status']} ({f['actual_route']}) ; "
        f"steps={f['step_action_types']} ; plan_dec={f['plan_authorization_decision']} ; "
        f"miss_ent={f['missing_expected_entities']} ; in={f['input']}"
    )

# Also compute language detection accuracy across all 344 cases
lang_ok = Counter()
lang_tot = Counter()
lang_conf = Counter()
for r in res:
    exp_l = r["language"]
    act_l = r["detected_language"]
    lang_tot[exp_l] += 1
    if exp_l == "fa" and act_l in ("fa", "mixed"):
        lang_ok[exp_l] += 1
    elif exp_l == "en" and act_l == "en":
        lang_ok[exp_l] += 1
    elif exp_l == "mixed" and act_l in ("mixed", "fa", "en"):
        # Strict check for mixed: detected as mixed
        if act_l == "mixed":
            lang_ok[exp_l] += 1
    lang_conf[(exp_l, act_l)] += 1

print("\nLANGUAGE_DETECTION_MATRIX:", {f"{k[0]}->{k[1]}": v for k, v in sorted(lang_conf.items())})
for l in ("fa", "en", "mixed"):
    print(f"LANG {l}: {lang_ok[l]}/{lang_tot[l]} ({100.0 * lang_ok[l] / lang_tot[l]:.2f}%)")

lines = [
    "# Kerno Core Intelligence — Complete Traceable Failure Catalog (v0.1.0)",
    "",
    f"Total black-box corpus failures: **{len(fails)} / {len(res)}** (plus 2 isolated sandbox execution defects documented below).",
    "All failures are reproducible 100% deterministically via `target/release/kerno.exe --json interpret <input>`.",
    "",
    "| ID | Category | Earliest Layer | Severity | Expected | Actual (Route) | Original Input |",
    "|---|---|---|---|---|---|---|",
]
for f in fails:
    inp = f["input"].replace("|", "\\|")
    lines.append(
        f"| `{f['id']}` | `{f['category']}` | `{f['earliest_layer']}` | `{f['severity']}` | "
        f"`{f['expected_intent']}` / `{f['expected_status']}` | "
        f"`{f['actual_intent']}` / `{f['actual_status']}` (`{f['actual_route']}`) | {inp} |"
    )
lines += [
    "",
    "## Additional Defects Discovered in Isolated Real-Execution Sandbox (`deep_eval_results.json`)",
    "",
    "1. **`SBX-DEF-01` (`entity_extraction`, P1):** `Copy \"C:\\...\\report.txt\" to \"C:\\...\\Archive\".` — "
    "`extract_destination_folder_after_preposition` retains surrounding double quotes on the token after `to`, causing "
    "`validate_static_path` to see `:` at byte index 2 instead of index 1 and reject a legitimate Windows path as `AlternateDataStream`.",
    "2. **`SBX-DEF-02` (`action_planning`, P1):** `Find report.txt in C:\\...\\KernoCoreIntelligenceEvaluation.` — "
    "`build_search_or_sort_plan` falls back to `ListDirectory` when an explicit directory path is given with a `FileName` entity "
    "but no `FileExtension`/`SearchPattern`, returning all 8 entries instead of filtering for `report.txt`.",
]
(EVAL_DIR / "FAILURE_CATALOG.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
print("WROTE_FAILURE_CATALOG_LINES=", len(lines))
