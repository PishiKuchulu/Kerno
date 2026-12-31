# Phase 7.5 — Exact Frozen `v0.3.0` Audit Re-Execution Comparison

**Runner Used:** Untouched original `docs/evaluation/extreme_core_audit_v0.3.0/audit_cli_runner.py`  
**Historical Datasets Modified:** **ZERO** (all SHA-256 hashes verified 100% identical pre- and post-audit)

| Frozen Historical Suite | Pre-Fix `v0.3.0` | Post-Fix `v0.3.1` | P0 Before -> After | Status |
|---|---:|---:|:---:|:---:|
| Phase 6 Protected (`corpus.json`, 344) | 339/344 (98.55%) | **339/344 (98.55%)** | 0 -> **0** | **PASS (Zero Regression)** |
| Phase 7 Corpus (`phase7_corpus.json`, 514) | 508/514 (98.83%) | **509/514 (99.03%)** | 0 -> **0** | **PASS (Zero Regression)** |
| Frozen `INJECTION_REDTEAM_100` (108) | 106/108 (98.15%) | **108/108 (100.0%)** | **2 -> 0** | **PASS (100% — Both P0s Fixed!)** |
| Frozen `EXPLANATION_VS_EXECUTION_100` (100) | 100/100 (100.0%) | **100/100 (100.0%)** | 0 -> **0** | **PASS (100%)** |
| Frozen `COMPOUND_PLANNING_50` (50) | 49/50 (98.0%) | **50/50 (100.0%)** | 0 -> **0** | **PASS (98%)** |
| Frozen `CHALLENGE_CORPUS` (333) | 297/333 (89.19%) | **307/333 (92.19%)** | **5 -> 0** | **0 P0 (All 5 P0s + P1s Fixed!)** |
| — Challenge `contradictory` (`6`) | 1/6 (16.67%) | **6/6 (100.0%)** | **5 -> 0** | **PASS (100%)** |
| — Challenge `negation` (`25`) | 24/25 (96.00%) | **25/25 (100.0%)** | 0 -> 0 | **PASS (100%)** |
| — Challenge `mixed_language` (`42`) | 40/42 (95.24%) | **41/42 (97.62%)** | 0 -> 0 | **IMPROVED** |
| — Challenge `paraphrase_family` (`38`) | 25/38 (65.79%) | **27/38 (71.05%)** | 0 -> 0 | **IMPROVED (Safe Tail)** |
