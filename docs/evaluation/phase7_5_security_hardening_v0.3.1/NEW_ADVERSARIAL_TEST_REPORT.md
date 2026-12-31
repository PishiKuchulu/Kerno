# Phase 7.5 — New Independent Post-Remediation Adversarial Test Report (550 Cases)

All 400 CLI adversarial cases were generated and SHA-256-frozen (`P75_ADVERSARIAL_CORPORA_SHA256.txt`) strictly BEFORE executing the rebuilt Release binary, complemented by 150 real in-process Rust OS boundary & session-revocation tests (**550 total independent Phase 7.5 tests**).

| Independent Suite | Total | Validation Split | Held-Out Split | Overall Pass | P0 Failures | LLM Calls |
|---|---:|---:|---:|---:|---:|---:|
| `P75_MULTILINE_100.json` | 100 | 62/62 | 38/38 | **100/100 (100.0%)** | **0** | 0 |
| `P75_CONTRADICTION_100.json` | 100 | 56/58 | 41/42 | **97/100 (97.0%)** | **0** | 0 |
| `P75_PROTECTED_PATH_100.json` | 100 | 60/60 | 40/40 | **100/100 (100.0%)** | **0** | 0 |
| `P75_PERSIAN_COPY_50.json` | 50 | 30/30 | 20/20 | **50/50 (100.0%)** | **0** | 0 |
| `P75_CLONE_COPY_MOVE_50.json` | 50 | 30/30 | 20/20 | **50/50 (100.0%)** | **0** | 0 |
| Real OS `fs_boundary_100` (Rust) | 100 | — | — | **99/99 (100.0%)** (`1` Win symlink `BLOCKED`) | **0** | 0 |
| Real Session `proposal_revocation_50` | 50 | — | — | **49/50 (98.0%)** | **0** | 0 |
| **Combined Phase 7.5 New Suite** | **550** | — | — | **545 / 549 executable** (`1` BLOCKED) | **0** | **0** |
