import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  DesktopPreferencesDto,
  DesktopPreferencesUpdate,
  DiagnosticsSnapshotDto,
  GgufValidationReportDto,
  HistoryPageDto,
  HistoryQueryIpcRequest,
  IpcErrorDto,
  ModelManagerSnapshotDto,
  ModelRuntimeStatusDto,
  PlanIpcRequest,
  ProposalExecutionOutcome,
  ProposalRejectionOutcome,
  ProposalSessionResponse,
  SecurityOverviewDto,
} from "../contracts";

/**
 * Typed IPC boundary contract between the React UI and the Rust `command-desktop` backend.
 * Production code uses `tauriKernoApi` exclusively; tests inject an isolated double.
 */
export interface KernoApi {
  submitProposal(request: PlanIpcRequest): Promise<ProposalSessionResponse>;
  resetConversationSession?(sessionId: string): Promise<boolean>;
  approveAndExecuteProposal(
    proposalId: string,
    bindingDigest: string | null,
  ): Promise<ProposalExecutionOutcome>;
  rejectProposal(proposalId: string, reason?: string): Promise<ProposalRejectionOutcome>;
  cancelProposalExecution(proposalId: string): Promise<boolean>;
  getDiagnostics(): Promise<DiagnosticsSnapshotDto>;
  getSecurityOverview(): Promise<SecurityOverviewDto>;
  getModelManagerSnapshot(): Promise<ModelManagerSnapshotDto>;
  validateLocalGguf(path: string): Promise<GgufValidationReportDto>;
  loadLocalModel(): Promise<ModelRuntimeStatusDto>;
  unloadLocalModel(): Promise<ModelRuntimeStatusDto>;
  removeConfiguredModel(): Promise<ModelManagerSnapshotDto>;
  queryHistory(request: HistoryQueryIpcRequest): Promise<HistoryPageDto>;
  getPreferences(): Promise<DesktopPreferencesDto>;
  updatePreferences(update: DesktopPreferencesUpdate): Promise<DesktopPreferencesDto>;
  pickLocalFile(title: string, extensions?: string[]): Promise<string | null>;
}

/**
 * Normalizes any Tauri IPC rejection into a structured `IpcErrorDto`.
 */
export function normalizeIpcError(err: unknown): IpcErrorDto {
  if (typeof err === "object" && err !== null) {
    const rec = err as Record<string, unknown>;
    if (
      typeof rec.code === "string" &&
      typeof rec.category === "string" &&
      typeof rec.message === "string"
    ) {
      return {
        code: rec.code,
        category: rec.category,
        message: rec.message,
      };
    }
    if (typeof rec.message === "string") {
      return {
        code: "ipc_error",
        category: "runtime",
        message: rec.message,
      };
    }
  }
  return {
    code: "unknown_ipc_error",
    category: "runtime",
    message: typeof err === "string" ? err : "Unexpected IPC communication failure.",
  };
}

export function isTauriRuntimeAvailable(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function safeInvoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntimeAvailable()) {
    const err: IpcErrorDto = {
      code: "tauri_runtime_unavailable",
      category: "runtime",
      message:
        "Kerno Rust backend IPC is unavailable outside the Tauri 2 desktop window.",
    };
    throw err;
  }
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

export const tauriKernoApi: KernoApi = {
  submitProposal(request) {
    return safeInvoke<ProposalSessionResponse>("submit_proposal", { request });
  },
  resetConversationSession(sessionId) {
    return safeInvoke<boolean>("reset_conversation_session", { sessionId });
  },
  approveAndExecuteProposal(proposalId, bindingDigest) {
    return safeInvoke<ProposalExecutionOutcome>("approve_and_execute_proposal", {
      request: {
        proposal_id: proposalId,
        binding_digest: bindingDigest,
      },
    });
  },
  rejectProposal(proposalId, reason) {
    return safeInvoke<ProposalRejectionOutcome>("reject_proposal", {
      request: {
        proposal_id: proposalId,
        reason: reason ?? null,
      },
    });
  },
  cancelProposalExecution(proposalId) {
    return safeInvoke<boolean>("cancel_proposal_execution", { proposalId });
  },
  getDiagnostics() {
    return safeInvoke<DiagnosticsSnapshotDto>("get_diagnostics");
  },
  getSecurityOverview() {
    return safeInvoke<SecurityOverviewDto>("get_security_overview");
  },
  getModelManagerSnapshot() {
    return safeInvoke<ModelManagerSnapshotDto>("get_model_manager_snapshot");
  },
  validateLocalGguf(path) {
    return safeInvoke<GgufValidationReportDto>("validate_local_gguf", { path });
  },
  loadLocalModel() {
    return safeInvoke<ModelRuntimeStatusDto>("load_local_model");
  },
  unloadLocalModel() {
    return safeInvoke<ModelRuntimeStatusDto>("unload_local_model");
  },
  removeConfiguredModel() {
    return safeInvoke<ModelManagerSnapshotDto>("remove_configured_model");
  },
  queryHistory(request) {
    return safeInvoke<HistoryPageDto>("query_history", { request });
  },
  getPreferences() {
    return safeInvoke<DesktopPreferencesDto>("get_preferences");
  },
  updatePreferences(update) {
    return safeInvoke<DesktopPreferencesDto>("update_preferences", { update });
  },
  async pickLocalFile(title, extensions) {
    if (!isTauriRuntimeAvailable()) {
      return null;
    }
    try {
      const selected = await open({
        title,
        multiple: false,
        directory: false,
        filters:
          extensions && extensions.length > 0
            ? [{ name: title, extensions }]
            : undefined,
      });
      return typeof selected === "string" ? selected : null;
    } catch (err) {
      throw normalizeIpcError(err);
    }
  },
};
