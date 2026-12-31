import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type {
  DesktopPreferencesDto,
  DiagnosticsSnapshotDto,
  HistoryPageDto,
  ModelManagerSnapshotDto,
  ProposalExecutionOutcome,
  ProposalSessionResponse,
  SecurityOverviewDto,
} from "./contracts";
import type { KernoApi } from "./ipc/client";

function createTestApi(overrides: Partial<KernoApi> = {}): KernoApi {
  let prefs: DesktopPreferencesDto = {
    language: "en",
    theme: "light",
    density: "comfortable",
    configured_model_path: null,
    configured_llama_cli_path: null,
    dismissed_optional_ai_banner: false,
  };

  const optionalAi = {
    optional: true,
    state: "not_installed" as const,
    runtime_installed: false,
    runtime_path: null,
    runtime_version: null,
    model_configured: false,
    model_path: null,
    model_loaded: false,
    compatibility_status: "not_configured",
    inference_ready: false,
    diagnostic_message:
      "Optional local AI is not installed. Kerno Core Edition is fully operational offline.",
  };

  const diagnostics: DiagnosticsSnapshotDto = {
    doctor: {
      product_name: "Kerno",
      app_version: "0.1.0",
      contract_schema_version: "1.0.0",
      operating_configuration: "kerno_core",
      core_ready: true,
      platform: "windows",
      offline_only: true,
      dry_run_default: true,
      intent_registry_count: 13,
      registered_actions_count: 19,
      semantic_exemplar_count: 42,
      package_managers_detected: 1,
      model_status: {
        state: "not_installed",
        active_model: null,
        backend: "unconfigured",
        model_path: null,
        gguf_metadata: null,
        last_verified_at: null,
        diagnostic_message: "No local GGUF model installed.",
      },
      audit_records_count: 1,
    },
    core_readiness: {
      edition_mode: "kerno_core",
      nlp_status: "ready",
      semantic_status: "ready",
      planner_status: "ready",
      security_status: "enforced",
      storage_status: "healthy",
      offline_ready: true,
    },
    optional_ai: optionalAi,
    system_info: {
      os_name: "Windows",
      os_version: "11",
      arch: "x86_64",
      hostname: "TEST-HOST",
      total_memory_bytes: 8 * 1024 * 1024 * 1024,
      available_memory_bytes: 4 * 1024 * 1024 * 1024,
      disks: [],
      current_directory: "C:\\Workspace",
    },
    capabilities: [
      {
        action_id: "fs.search_files",
        windows: "implemented",
        linux: "not_tested",
        macos: "not_tested",
        notes: "Bounded symlink-safe search.",
      },
    ],
    package_managers: [
      {
        id: "winget",
        name: "Windows Package Manager",
        executable_path: "C:\\WindowsApps\\winget.exe",
        version: "v1.30.320",
        platform: "windows",
        supported_operations: ["install", "uninstall"],
        available: true,
        requires_network: true,
        notes: "Detected.",
      },
    ],
    audit_events_count: 2,
    database_status: "healthy",
    ipc_status: "connected",
    nlp_status: "ready",
    semantic_status: "ready",
    recent_errors: [],
  };

  const historyPage: HistoryPageDto = {
    total_returned: 1,
    records: [
      {
        record_id: "rec-1",
        timestamp: "2026-12-25T12:00:00Z",
        request_id: "req-1",
        detected_language: "en",
        request_redacted: "show system info",
        intent_id: "system.info",
        intelligence_layer: "fast_nlp",
        plan_id: "plan-1",
        plan_digest: "a".repeat(64),
        overall_risk: "read_only",
        authorization_decision: "auto_permitted",
        execution_status: "succeeded",
        error_code: null,
        platform: "windows",
      },
    ],
    events: [],
  };

  const securityOverview: SecurityOverviewDto = {
    policy_version: "1.0.0",
    default_policy: "deny",
    allow_privilege_escalation: false,
    require_sha256_verification: true,
    authorization_ttl_seconds: 120,
    allowed_roots: [],
    allowed_applications: [],
    execution_limits: {
      max_plan_steps: 12,
      max_concurrent_executions: 4,
      default_timeout_ms: 15000,
      max_output_bytes: 65536,
      max_search_results: 500,
      max_search_depth: 8,
      approved_app_dirs: [],
      allow_package_managers: true,
      audit_retention_days: 90,
    },
    registered_actions: [
      {
        action_id: "fs.trash_path",
        supported_intents: ["file.delete"],
        required_parameters: ["path"],
        optional_parameters: [],
        baseline_risk: "high",
        required_capabilities: ["filesystem_trash"],
        authorization_level: "explicit_confirmation",
        requires_network: false,
        requires_privileges: false,
        supported_platforms: ["windows", "linux", "macos"],
        timeout_ms: 15000,
        max_output_bytes: 8192,
        idempotent: false,
        reversible: true,
        audit_required: true,
        handler_owner: "command-platform::filesystem",
        executable_in_stage3: true,
      },
    ],
    recent_security_events: [],
  };

  const modelSnapshot: ModelManagerSnapshotDto = {
    runtime_status: diagnostics.doctor.model_status,
    optional_ai: optionalAi,
    llama_cli_detected: false,
    llama_cli_path: null,
    configured_model_path: null,
    configured_manifest_path: "models/manifest/models.manifest.json",
    configured_weights_dir: "models/weights",
    cpu_threads: 4,
    context_window: 2048,
    max_output_tokens: 512,
    inference_timeout_ms: 15000,
    catalog_models: [],
    non_llm_intelligence_ready: true,
  };

  const defaultProposal = (rawText: string, destructive: boolean): ProposalSessionResponse => ({
    proposal_id: "11111111-1111-4111-8111-111111111111",
    preview: {
      normalized_request: {
        request_id: "req-2",
        original_text: rawText,
        normalized_text: rawText,
        detected_language: {
          primary: /[\u0600-\u06FF]/.test(rawText) ? "fa" : "en",
          script_profile: "mixed",
          confidence: 0.95,
          contains_persian: /[\u0600-\u06FF]/.test(rawText),
          contains_latin: /[A-Za-z]/.test(rawText),
          direction: /[\u0600-\u06FF]/.test(rawText) ? "rtl" : "ltr",
        },
        tokens: rawText.split(/\s+/),
      },
      plan_envelope: {
        schema_version: "1.0.0",
        contract_kind: "action_plan",
        correlation_id: "corr-1",
        producer: "command-app",
        timestamp: "2026-12-25T12:00:00Z",
        payload: {
          schema_version: "1.0.0",
          plan_id: "plan-2",
          request_id: "req-2",
          detected_language: "en",
          status: "interpreted",
          intent: {
            id: destructive ? "file.delete" : "file.search",
            family: destructive ? "delete_file" : "search_files",
            category: "file_system",
            source_layer: "fast_nlp",
            summary_key: "test",
            matched_pattern: null,
          },
          confidence: {
            score: 0.96,
            band: "high",
            source_layer: "fast_nlp",
            rationale: "exact rule match",
          },
          target_entities: [],
          overall_risk: destructive ? "high" : "read_only",
          requires_clarification: false,
          clarification_prompt_key: null,
          human_summary: {
            en: destructive ? "Move report.pdf to Recycle Bin" : "Search for report.txt in D:\\",
            fa: destructive
              ? "انتقال فایل report.pdf به سطل زباله"
              : "جستجوی فایل report.txt در درایو D:\\",
          },
          steps: [],
          created_at: "2026-12-25T12:00:00Z",
        },
      },
      authorization: {
        authorization_id: "auth-1",
        plan_id: "plan-2",
        plan_digest: "b".repeat(64),
        decision: destructive ? "confirmation_required" : "auto_permitted",
        risk_at_evaluation: destructive ? "high" : "read_only",
        granted_by: "policy_engine",
        granted_at: "2026-12-25T12:00:00Z",
        expires_at: null,
        reason: "policy evaluated",
      },
      localized_notice: "Ready",
      intelligence: {
        request_id: "req-2",
        route: "fast_nlp",
        status: "interpreted",
        plan: null,
        explanation: { en: "Interpreted", fa: "تفسیر شد" },
        metrics: {
          preprocess_us: 10,
          language_detect_us: 10,
          normalize_us: 10,
          fast_nlp_us: 100,
          entity_extract_us: 40,
          semantic_us: 0,
          router_us: 5,
          llm_load_ms: null,
          llm_inference_ms: null,
          validation_us: 20,
          planner_us: 25,
          total_us: 220,
          llm_invoked: false,
        },
      },
    },
    dry_run: {
      plan_id: "plan-2",
      plan_digest: "b".repeat(64),
      overall_risk: destructive ? "high" : "read_only",
      policy_decision: destructive ? "confirmation_required" : "auto_permitted",
      requires_confirmation: destructive,
      requires_network: false,
      requires_privileges: false,
      steps: [
        {
          step_id: "step-1",
          order: 0,
          action_id: destructive ? "fs.trash_path" : "fs.search_files",
          trusted_description: {
            en: destructive ? "Move report.pdf to Trash" : "Search files in D:\\",
            fa: destructive ? "انتقال report.pdf به سطل زباله" : "جستجو در D:\\",
          },
          resolved_targets: [destructive ? "C:\\sandbox\\report.pdf" : "D:\\"],
          risk: destructive ? "high" : "read_only",
          confirmation_required: destructive,
          requires_network: false,
          requires_privileges: false,
          supported_on_host: true,
          expected_side_effects: {
            en: destructive ? "Reversible OS Trash move" : "Read-only inspection",
            fa: destructive ? "انتقال قابل بازگشت به سطل زباله" : "فقط‌خواندنی",
          },
        },
      ],
      unsupported_reasons: [],
    },
    approval_request: destructive
      ? {
          request_id: "req-app-1",
          plan_id: "plan-2",
          action_ids: ["fs.trash_path"],
          step_ids: ["step-1"],
          trusted_description: {
            en: "fs.trash_path: Move report.pdf to Trash",
            fa: "fs.trash_path: انتقال report.pdf به سطل زباله",
          },
          target_resources: ["C:\\sandbox\\report.pdf"],
          expected_side_effects: {
            en: "fs.trash_path (reversible)",
            fa: "fs.trash_path (قابل بازگشت)",
          },
          risk: "high",
          requires_network: false,
          requires_privileges: false,
          policy_version: "1.0.0",
          plan_digest: "b".repeat(64),
          binding_digest: "c".repeat(64),
          nonce: "22222222-2222-4222-8222-222222222222",
          session_id: "33333333-3333-4333-8333-333333333333",
          issued_at: "2026-12-25T12:00:00Z",
          expires_at: "2026-12-25T12:02:00Z",
        }
      : null,
    can_auto_execute: !destructive,
    requires_approval: destructive,
    requires_clarification: false,
  });

  const base: KernoApi = {
    submitProposal: vi.fn(async (req) =>
      defaultProposal(req.raw_text, req.raw_text.toLowerCase().includes("delete")),
    ),
    approveAndExecuteProposal: vi.fn(
      async (proposalId): Promise<ProposalExecutionOutcome> => ({
        proposal_id: proposalId,
        execution: {
          execution_id: "exec-1",
          plan_id: "plan-2",
          authorization_id: "auth-1",
          status: "succeeded",
          step_results: [
            {
              step_id: "step-1",
              order: 0,
              succeeded: true,
              summary: "Completed verified action",
              error_message: null,
            },
          ],
          started_at: "2026-12-25T12:00:00Z",
          finished_at: "2026-12-25T12:00:01Z",
          duration_ms: 14,
        },
        final_state: "completed",
      }),
    ),
    rejectProposal: vi.fn(async (proposalId, reason) => ({
      proposal_id: proposalId,
      rejected: true,
      reason: reason ?? "Rejected by user",
    })),
    cancelProposalExecution: vi.fn(async () => true),
    getDiagnostics: vi.fn(async () => diagnostics),
    getSecurityOverview: vi.fn(async () => securityOverview),
    getModelManagerSnapshot: vi.fn(async () => modelSnapshot),
    validateLocalGguf: vi.fn(),
    loadLocalModel: vi.fn(async () => {
      throw {
        code: "intelligence_error",
        category: "intelligence",
        message: "no verified local GGUF model installed",
      };
    }),
    unloadLocalModel: vi.fn(async () => diagnostics.doctor.model_status),
    removeConfiguredModel: vi.fn(async () => modelSnapshot),
    queryHistory: vi.fn(async () => historyPage),
    getPreferences: vi.fn(async () => prefs),
    updatePreferences: vi.fn(async (u) => {
      prefs = {
        ...prefs,
        language: u.language ?? prefs.language,
        theme: u.theme ?? prefs.theme,
        density: u.density ?? prefs.density,
        configured_model_path:
          u.configured_model_path !== undefined
            ? u.configured_model_path
            : prefs.configured_model_path,
        configured_llama_cli_path:
          u.configured_llama_cli_path !== undefined
            ? u.configured_llama_cli_path
            : prefs.configured_llama_cli_path,
        dismissed_optional_ai_banner:
          u.dismissed_optional_ai_banner !== undefined
            ? u.dismissed_optional_ai_banner
            : prefs.dismissed_optional_ai_banner,
      };
      return prefs;
    }),
    pickLocalFile: vi.fn(async () => null),
  };

  return { ...base, ...overrides };
}

describe("Kerno Desktop Application (Phase 6 Standalone Core & Optional AI)", () => {
  it("loads Home dashboard with separate Core Intelligence & Optional AI status and dismissible first-run notice", async () => {
    const user = userEvent.setup();
    const api = createTestApi();
    render(<App api={api} />);

    expect(
      await screen.findByText(/Local AI is optional and not installed/i),
    ).toBeInTheDocument();
    expect(screen.getByText("Core Intelligence (Standalone)")).toBeInTheDocument();
    expect(screen.getByText("Optional Local AI (GGUF / llama.cpp)")).toBeInTheDocument();
    expect(screen.getByText("KERNO_CORE")).toBeInTheDocument();
    expect(screen.getByText(/Windows 11/i)).toBeInTheDocument();
    expect(screen.getByText(/show system info/i)).toBeInTheDocument();

    // First-run notice dismissal persists via SQLite preferences
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(api.updatePreferences).toHaveBeenCalledWith({
      dismissed_optional_ai_banner: true,
    });
    await waitFor(() => {
      expect(
        screen.queryByText(/Local AI is optional and not installed/i),
      ).not.toBeInTheDocument();
    });
  });

  it("switches between English LTR and Persian RTL and persists preferences", async () => {
    const user = userEvent.setup();
    const api = createTestApi();
    render(<App api={api} />);

    await screen.findByText("Welcome to Kerno");
    expect(document.documentElement.dir).toBe("ltr");
    expect(document.documentElement.lang).toBe("en");

    await user.click(screen.getByRole("button", { name: /Interface Language/i }));

    await waitFor(() => {
      expect(document.documentElement.dir).toBe("rtl");
      expect(document.documentElement.lang).toBe("fa");
    });
    expect(api.updatePreferences).toHaveBeenCalledWith({ language: "fa" });
    expect(screen.getByText("خوش آمدید به کرنو (Kerno)")).toBeInTheDocument();
  });

  it("navigates across all 7 sections and renders real backend data", async () => {
    const user = userEvent.setup();
    const api = createTestApi();
    render(<App api={api} />);

    await screen.findByText("Welcome to Kerno");

    await user.click(screen.getByRole("button", { name: "History" }));
    expect(await screen.findByText("Execution History")).toBeInTheDocument();
    expect((await screen.findAllByText("show system info")).length).toBeGreaterThanOrEqual(2);

    await user.click(screen.getByRole("button", { name: "Model Manager" }));
    expect(await screen.findByText("Local Model Manager")).toBeInTheDocument();
    expect(screen.getByText(/never downloads models silently/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Security & Permissions" }));
    expect(await screen.findByText("Trusted Action Registry (19 Actions)")).toBeInTheDocument();
    expect(screen.getByText("fs.trash_path")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Settings" }));
    expect(await screen.findByLabelText("Color Theme")).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Color Theme"), "dark");
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("dark"));

    await user.click(screen.getByRole("button", { name: "Diagnostics" }));
    expect(await screen.findByText("System Diagnostics")).toBeInTheDocument();
    expect(screen.getByText("winget")).toBeInTheDocument();
  });

  it("handles Persian/English mixed chat, approval modal, rejection, and bound approval execution", async () => {
    const user = userEvent.setup({ delay: null });
    const api = createTestApi();
    render(<App api={api} />);

    await screen.findByText("Welcome to Kerno");
    await user.click(screen.getByRole("button", { name: "Assistant" }));

    const composer = screen.getByRole("textbox", { name: "Assistant" });
    const mixedCmd = "فایل report.txt را در درایو D پیدا کن";
    await user.type(composer, mixedCmd);
    await user.click(screen.getByRole("button", { name: "Send" }));

    // Preserves mixed Persian/English input verbatim and shows preview
    expect(await screen.findByText(mixedCmd)).toBeInTheDocument();
    expect(await screen.findByText("fs.search_files")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Run Read-Only Action" }));
    expect(await screen.findByText(/Completed verified action/i)).toBeInTheDocument();

    // Destructive request requires confirmation modal -> reject MUST NOT execute
    await user.type(composer, "Delete report.pdf");
    await user.click(screen.getByRole("button", { name: "Send" }));

    const reviewBtn = await screen.findByRole("button", { name: "Review & Approve..." });
    await user.click(reviewBtn);

    const dialog = await screen.findByRole("alertdialog");
    expect(within(dialog).getByText("Security Confirmation Required")).toBeInTheDocument();
    expect(within(dialog).getByText("C:\\sandbox\\report.pdf")).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Cancel" })).toHaveFocus();

    await user.click(within(dialog).getByRole("button", { name: "Reject Action" }));
    expect((await screen.findAllByText(/Action Rejected/i)).length).toBeGreaterThanOrEqual(1);
    expect(api.rejectProposal).toHaveBeenCalledTimes(1);

    // Second destructive request -> Approve passes exact SHA-256 binding_digest
    await user.type(composer, "Delete report.pdf");
    await user.click(screen.getByRole("button", { name: "Send" }));

    const reviewBtns = await screen.findAllByRole("button", { name: "Review & Approve..." });
    const latestReview = reviewBtns[reviewBtns.length - 1];
    expect(latestReview).toBeDefined();
    await user.click(latestReview!);

    const dialog2 = await screen.findByRole("alertdialog");
    await user.click(within(dialog2).getByRole("button", { name: "Approve & Execute" }));
    await waitFor(() => {
      expect(api.approveAndExecuteProposal).toHaveBeenCalledWith(
        "11111111-1111-4111-8111-111111111111",
        "c".repeat(64),
      );
    });
  }, 15_000);

  it("surfaces structured backend IPC errors cleanly", async () => {
    const user = userEvent.setup();
    const api = createTestApi({
      submitProposal: vi.fn(async () => {
        throw {
          code: "policy_violation",
          category: "security",
          message: "path traversal rejected by Rust policy engine",
        };
      }),
    });
    render(<App api={api} />);

    await screen.findByText("Welcome to Kerno");
    await user.click(screen.getByRole("button", { name: "Assistant" }));

    const composer = screen.getByRole("textbox", { name: "Assistant" });
    await user.type(composer, "list ../../etc");
    await user.click(screen.getByRole("button", { name: "Send" }));

    expect(await screen.findByText("policy_violation")).toBeInTheDocument();
    expect(
      screen.getByText("path traversal rejected by Rust policy engine"),
    ).toBeInTheDocument();
  });
});
