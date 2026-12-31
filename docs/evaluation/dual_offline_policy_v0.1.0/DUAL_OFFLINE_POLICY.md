# Kerno Official Dual-Level Offline Policy (`Option C`)

**Document ID:** `DUAL_OFFLINE_POLICY`  
**Policy Version:** `0.1.0`  
**Effective Decision Status:** Formalized policy specification (`Option C: Core Offline + Strict Offline`) — awaiting project-owner ratification for release gate application (`P79-010`).  
**Scope:** Policy and architecture definition only. **No Strict Offline implementation and no Phase 8 work is performed by this document.**  
**Authoritative Governance:** the internal governance framework via [docs/internal-governance-matrix.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/internal-governance-matrix.md)

---

## 1. Policy Selection — Option C: Core Offline + Strict Offline

Kerno adopts **Option C**, a formal two-level offline architecture that cleanly separates **application-level network independence** from **OS-enforced process-tree network isolation**:

1. **Level 1 — Kerno Core Offline (Default Operating Level)**
2. **Level 2 — Kerno Strict Offline (Explicitly Enabled, Future Qualified Level)**

This distinction exists to prevent false security claims while preserving accurate, auditable offline guarantees:

> **Mandatory Anti-Conflation Rule:**  
> An application-level configuration flag (such as the current `GeneralConfig::offline_only: bool` in `crates/command-config/src/lib.rs`) **MUST NOT** be equated with, displayed as, or audited as OS-enforced process-tree network isolation.

---

## 2. Normative Requirements Comparison

| Dimension | Level 1 — Kerno Core Offline (Default) | Level 2 — Kerno Strict Offline (Explicit Opt-In, Future) |
|---|---|---|
| **Default state** | **Default** operating level for `KERNO_CORE` and CLI/Desktop startup | **Explicitly enabled** by user/admin policy; never silently defaulted or silently degraded |
| **Core NLP & preprocessing** | Local Rust (`command-nlp`, `command-i18n`) | Same (local Rust) |
| **Language detection & normalization** | Local Rust (Persian, English, mixed, RTL/LTR) | Same (local Rust) |
| **Semantic processing** | Local Rust (`command-semantic`) | Same (local Rust) |
| **Intent recognition & entity extraction** | Local Rust (`command-nlp`, `command-semantic`) | Same (local Rust) |
| **Action planning** | Local Rust (`command-planner`) | Same (local Rust) |
| **Security & permission enforcement** | Local Rust (`command-security`, default-deny, single-use SHA-256 digest binding) | Same, **plus** denies network-requiring registered actions (e.g., remote package install/fetch) while Strict Offline is active |
| **Trusted OS execution** | Local Rust (`command-executor`, `command-platform`) | Same, with child-process isolation inheritance and network-tool gating |
| **CLI cloud independence** | No cloud services required or called | Same + OS-enforced isolation where supported |
| **Desktop Core cloud independence** | No cloud services required or called | Same + OS-enforced isolation covering Desktop root + WebView2 + all children |
| **Account / subscription / API key / remote endpoint** | **Prohibited** (none required) | **Prohibited** |
| **Cloud AI fallback** | **Prohibited** | **Prohibited** |
| **Mandatory GGUF / llama.cpp dependency** | **None** (optional local AI remains separate) | **None** (if optional local AI is enabled, it must run strictly locally inside the isolated boundary with zero remote model downloads) |
| **Kerno-owned outbound network requests** | **Zero** for all core functionality | **Zero** across the entire application process tree |
| **Availability without host network** | Core functionality MUST remain available when network is disconnected | Core functionality MUST remain available when network is disconnected **and** when OS isolation blocks outbound traffic |
| **Third-party runtime network isolation (e.g., WebView2)** | **NOT guaranteed** at Level 1; MUST be explicitly disclosed | **REQUIRED & ENFORCED** at OS level across WebView2 and all child/utility processes |
| **Remote navigation & remote resources** | Blocked by Tauri CSP & local bundling (defense-in-depth) | Blocked by Tauri navigation handlers + WebView2 restrictions + CSP + OS-level network enforcement |
| **DNS, TCP, UDP, QUIC, and alternate egress** | Not OS-intercepted by Kerno at Level 1 | **Controlled and blocked** (including DNS/DoH/DoT, UDP/443 QUIC, and child processes) |
| **Runtime verification of isolation** | Not claimed as OS-isolated | **Mandatory programmatic verification** before claiming `STRICT_OFFLINE_ACTIVE` |
| **Failure mode when isolation unavailable** | Operates at Level 1 (`OFFLINE_CORE_ACTIVE`) with disclosure | **Fail closed** (`STRICT_OFFLINE_FAILED` / `STRICT_OFFLINE_UNAVAILABLE`); NEVER silently fall back to Level 1 while claiming Strict Offline |
| **UI truthfulness** | Shows Core Offline status + WebView2 disclosure; NEVER claims air-gapped or total process-tree isolation | NEVER claims `STRICT_OFFLINE_ACTIVE` unless OS isolation is verified active; clearly explains missing privileges or OS capabilities |

---

## 3. Explicit Non-Claims for Level 1 (Core Offline)

Under **Level 1 — Kerno Core Offline**, Kerno documentation, manifests, release notes, UI badges, and audit statements **MUST NOT** claim:

1. That every third-party OS-hosted runtime process (specifically Microsoft Edge WebView2 `msedgewebview2.exe`) is guaranteed to be network-isolated.
2. That the complete Desktop process tree is air-gapped or firewall-blocked by Kerno.
3. That OS-level DNS, UDP, QUIC, or certificate-revocation checks initiated by Windows or Chromium subsystems are prevented.
4. That `P79-010` ("Offline behavior verified under actual network isolation") has passed by virtue of Level 1 static or single-process checks.

---

## 4. Relationship to `OperatingConfiguration` and Existing Governance

Offline policy level is **orthogonal** to AI edition configuration (`crates/command-core/src/model.rs`):

| Axis | Existing / Proposed Values | Authority |
|---|---|---|
| **AI Configuration** (`OperatingConfiguration`) | `KernoCore` (default, no GGUF/llama.cpp), `KernoAiEnabled` (future Phase 8 local GGUF) | `command-core` + `command-app` |
| **Offline Policy Level** (proposed `OfflinePolicyLevel`) | `CoreOffline` (Level 1 default), `StrictOffline` (Level 2 opt-in, future) | `command-config` + `command-security` + `command-platform` |
| **Offline Verification State** (proposed `OfflineVerificationState`) | `OfflineCoreActive`, `StrictOfflinePending`, `StrictOfflineActive`, `StrictOfflineFailed`, `StrictOfflineUnavailable` | `command-security` + `command-platform` (read-only projection to CLI/UI) |

### Governance Alignment (`docs/internal-governance-matrix.md`)
- **`NFR-001` (Offline-first core operation):** Preserved and clarified into Level 1 (Core Offline) and Level 2 (Strict Offline).
- **Security Compliance Gate:** Rust (`command-security`) remains the sole authority for offline enforcement and action gating; frontend UI cannot grant network permissions.
- **No False Compliance Gate:** Every qualification status must distinguish `STATIC_VERIFIED`, `BUILD_VERIFIED`, `RUNTIME_VERIFIED`, `BLOCKED_ENVIRONMENT`, and `NOT_IMPLEMENTED`.
- **`P79-010` Integrity:** This policy **does not silently redefine or auto-pass `P79-010`**. Any release under Level 1 while `P79-010` remains `BLOCKED_ENVIRONMENT` requires explicit project-owner governance action as documented in [CURRENT_CORE_RELEASE_DECISION.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/CURRENT_CORE_RELEASE_DECISION.md) and [P79_010_WAIVER_PROPOSAL.md](file:///C:/Users/Farzad/Desktop/Kerno/docs/evaluation/dual_offline_policy_v0.1.0/P79_010_WAIVER_PROPOSAL.md).
- **Internal Governance Runtime Boundary:** internal governance remains strictly governance-only (`0` runtime dependencies in `Cargo.toml`, `crates/`, `apps/`).

---

## 5. Policy Effective Transition Rules

- **Current Status (v0.1.0):** Only **Level 1 (Core Offline)** is implemented in the shipped codebase and release binaries. **Level 2 (Strict Offline)** is **`NOT_IMPLEMENTED`** and **`NOT_QUALIFIED`**.
- **Phase 8 Boundary:** Optional Local AI (GGUF / llama.cpp) is **NOT started** and remains independent of this policy. When Phase 8 is later authorized, local inference MUST obey the active offline policy level (no remote downloads or cloud fallbacks under either level).
- **Amendment Rule:** Changes to Level 1 or Level 2 requirements require explicit project-owner approval and updated internal governance traceability documentation.
