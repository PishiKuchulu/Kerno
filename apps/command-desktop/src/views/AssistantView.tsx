import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import {
  Check,
  CheckCircle2,
  Copy,
  Edit3,
  Play,
  Send,
  ShieldAlert,
  Trash2,
  XCircle,
} from "lucide-react";
import type {
  IpcErrorDto,
  ProposalExecutionOutcome,
  ProposalSessionResponse,
  UiLanguage,
} from "../contracts";
import type { KernoApi } from "../ipc/client";
import { normalizeIpcError } from "../ipc/client";
import type { UiDictionary } from "../i18n/translations";
import { ApprovalModal } from "../components/ApprovalModal";
import { DecisionBadge, LtrCode, RiskBadge } from "../components/Primitives";

export interface ConversationEntry {
  id: string;
  userText: string;
  timestamp: string;
  loading: boolean;
  proposal?: ProposalSessionResponse;
  error?: IpcErrorDto;
  executing?: boolean;
  execution?: ProposalExecutionOutcome;
  rejectedReason?: string;
}

interface AssistantViewProps {
  api: KernoApi;
  language: UiLanguage;
  t: UiDictionary;
  entries: ConversationEntry[];
  setEntries: React.Dispatch<React.SetStateAction<ConversationEntry[]>>;
  pendingQuickPrompt: string | null;
  onConsumeQuickPrompt: () => void;
  onHistoryChanged: () => void;
  onNotify: (message: string) => void;
  focusInputRef: React.RefObject<HTMLTextAreaElement | null>;
}

export function AssistantView({
  api,
  language,
  t,
  entries,
  setEntries,
  pendingQuickPrompt,
  onConsumeQuickPrompt,
  onHistoryChanged,
  onNotify,
  focusInputRef,
}: AssistantViewProps) {
  const [input, setInput] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [sessionId, setSessionId] = useState<string>(() =>
    typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
      ? crypto.randomUUID()
      : "00000000-0000-4000-8000-000000000001",
  );
  const [activeApprovalEntryId, setActiveApprovalEntryId] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const feedEndRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (typeof feedEndRef.current?.scrollIntoView === "function") {
      feedEndRef.current.scrollIntoView({ behavior: "smooth" });
    }
  }, [entries.length]);

  const submitCommand = async (rawText: string) => {
    const trimmed = rawText.trim();
    if (!trimmed || submitting) return;

    const entryId = `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
    setSubmitting(true);
    setEntries((prev) => [
      ...prev,
      {
        id: entryId,
        userText: rawText,
        timestamp: new Date().toISOString(),
        loading: true,
      },
    ]);

    try {
      const proposal = await api.submitProposal({
        raw_text: rawText,
        locale_hint: null,
        working_directory: null,
        session_id: sessionId,
      });
      setEntries((prev) =>
        prev.map((item) =>
          item.id === entryId ? { ...item, loading: false, proposal } : item,
        ),
      );
      onHistoryChanged();
    } catch (err) {
      const normalized = normalizeIpcError(err);
      setEntries((prev) =>
        prev.map((item) =>
          item.id === entryId ? { ...item, loading: false, error: normalized } : item,
        ),
      );
    } finally {
      setSubmitting(false);
    }
  };

  useEffect(() => {
    if (pendingQuickPrompt) {
      const prompt = pendingQuickPrompt;
      onConsumeQuickPrompt();
      void submitCommand(prompt);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pendingQuickPrompt]);

  const handleKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      const current = input;
      setInput("");
      void submitCommand(current);
    }
  };

  const handleExecuteProposal = async (entry: ConversationEntry) => {
    const proposal = entry.proposal;
    if (!proposal || entry.executing || entry.execution || entry.rejectedReason) {
      return;
    }

    setEntries((prev) =>
      prev.map((item) => (item.id === entry.id ? { ...item, executing: true, error: undefined } : item)),
    );

    try {
      const outcome = await api.approveAndExecuteProposal(
        proposal.proposal_id,
        proposal.approval_request?.binding_digest ?? null,
      );
      setEntries((prev) =>
        prev.map((item) =>
          item.id === entry.id ? { ...item, executing: false, execution: outcome } : item,
        ),
      );
      setActiveApprovalEntryId(null);
      onHistoryChanged();
      onNotify(
        outcome.execution.status === "succeeded"
          ? t.assistant.executionSucceeded
          : t.assistant.executionFailed,
      );
    } catch (err) {
      const normalized = normalizeIpcError(err);
      setEntries((prev) =>
        prev.map((item) =>
          item.id === entry.id ? { ...item, executing: false, error: normalized } : item,
        ),
      );
      setActiveApprovalEntryId(null);
      onHistoryChanged();
    }
  };

  const handleRejectProposal = async (entry: ConversationEntry) => {
    const proposal = entry.proposal;
    if (!proposal || entry.executing || entry.execution || entry.rejectedReason) {
      return;
    }

    try {
      const res = await api.rejectProposal(proposal.proposal_id, "Rejected by user");
      setEntries((prev) =>
        prev.map((item) =>
          item.id === entry.id ? { ...item, rejectedReason: res.reason } : item,
        ),
      );
      setActiveApprovalEntryId(null);
      onHistoryChanged();
      onNotify(t.assistant.executionRejected);
    } catch (err) {
      const normalized = normalizeIpcError(err);
      setEntries((prev) =>
        prev.map((item) => (item.id === entry.id ? { ...item, error: normalized } : item)),
      );
      setActiveApprovalEntryId(null);
    }
  };

  const handleCancelRunning = async (entry: ConversationEntry) => {
    if (!entry.proposal) return;
    try {
      await api.cancelProposalExecution(entry.proposal.proposal_id);
      onNotify(t.assistant.executionCancelled);
    } catch {
      // Best-effort cancellation signal
    }
  };

  const handleCopy = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(id);
      setTimeout(() => setCopiedId(null), 1600);
    } catch {
      // Clipboard unavailable in headless test runner
    }
  };

  const activeApprovalEntry = entries.find((e) => e.id === activeApprovalEntryId) ?? null;

  return (
    <div className="content-inner assistant-shell">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.assistant.title}</h1>
          <p className="page-subtitle">{t.assistant.subtitle}</p>
        </div>
        {entries.length > 0 && (
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => {
              void api.resetConversationSession?.(sessionId).catch(() => {});
              setSessionId(
                typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
                  ? crypto.randomUUID()
                  : `${Date.now()}-0000-4000-8000-000000000001`,
              );
              setEntries([]);
            }}
          >
            <Trash2 size={14} aria-hidden="true" />
            {t.assistant.clearSession}
          </button>
        )}
      </div>

      <div className="chat-feed" aria-live="polite">
        {entries.length === 0 ? (
          <div className="card" style={{ marginTop: 12, display: "flex", flexDirection: "column", gap: 12 }}>
            <h2 style={{ margin: 0, fontSize: 17 }}>{t.assistant.emptyTitle}</h2>
            <p style={{ margin: 0, color: "var(--text-secondary)" }}>{t.assistant.emptySubtitle}</p>
            <div style={{ fontSize: 12, fontWeight: 600, color: "var(--text-muted)" }}>
              {t.assistant.examplesLabel}
            </div>
            <div className="chip-row">
              {t.assistant.examples.map((ex) => (
                <button
                  key={ex}
                  type="button"
                  className="chip"
                  dir="auto"
                  onClick={() => void submitCommand(ex)}
                >
                  {ex}
                </button>
              ))}
            </div>
          </div>
        ) : (
          entries.map((entry) => {
            const plan = entry.proposal?.preview.plan_envelope.payload;
            const dryRun = entry.proposal?.dry_run;
            const auth = entry.proposal?.preview.authorization;

            return (
              <div key={entry.id} style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                {/* User message */}
                <div className="chat-msg chat-msg-user">
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 10 }}>
                    <strong style={{ fontSize: 12 }}>{t.assistant.userLabel}</strong>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => void handleCopy(`u-${entry.id}`, entry.userText)}
                    >
                      {copiedId === `u-${entry.id}` ? <Check size={12} /> : <Copy size={12} />}
                      {copiedId === `u-${entry.id}` ? t.assistant.copied : t.assistant.copy}
                    </button>
                  </div>
                  <div dir="auto" style={{ whiteSpace: "pre-wrap" }}>
                    {entry.userText}
                  </div>
                </div>

                {/* Kerno response / proposal / execution result */}
                <div className="chat-msg chat-msg-assistant">
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                    <strong style={{ fontSize: 12 }}>{t.assistant.assistantLabel}</strong>
                    {auth && (
                      <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                        <RiskBadge risk={auth.risk_at_evaluation} t={t} />
                        <DecisionBadge decision={auth.decision} t={t} />
                      </div>
                    )}
                  </div>

                  {entry.loading && (
                    <div style={{ color: "var(--text-secondary)", fontSize: 13 }}>
                      {t.assistant.sending}
                    </div>
                  )}

                  {entry.error && (
                    <div className="banner banner-danger" role="alert">
                      <XCircle size={16} style={{ flexShrink: 0, marginTop: 2 }} aria-hidden="true" />
                      <div>
                        <div style={{ fontWeight: 600 }}>
                          <LtrCode>{entry.error.code}</LtrCode>
                        </div>
                        <div>{entry.error.message}</div>
                      </div>
                    </div>
                  )}

                  {entry.proposal && plan && (
                    <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                      <div style={{ fontWeight: 500 }}>
                        {language === "fa" ? plan.human_summary.fa : plan.human_summary.en}
                      </div>

                      <div className="card-muted" style={{ display: "flex", flexWrap: "wrap", gap: 14, fontSize: 12.5 }}>
                        <span>
                          <strong>{t.assistant.intentLabel}:</strong> <LtrCode>{plan.intent.id}</LtrCode>
                        </span>
                        <span>
                          <strong>{t.assistant.routeLabel}:</strong>{" "}
                          <LtrCode>{entry.proposal.preview.intelligence.route}</LtrCode>
                        </span>
                        <span>
                          <strong>{t.assistant.confidenceLabel}:</strong>{" "}
                          <LtrCode>{`${Math.round(plan.confidence.score * 100)}%`}</LtrCode>
                        </span>
                        <span>
                          <strong>{t.assistant.languageLabel}:</strong>{" "}
                          <LtrCode>{entry.proposal.preview.normalized_request.detected_language.primary}</LtrCode>
                        </span>
                      </div>

                      {entry.proposal.requires_clarification && (
                        <div className="banner banner-warn">
                          <ShieldAlert size={16} style={{ flexShrink: 0, marginTop: 2 }} aria-hidden="true" />
                          <div>
                            <strong>{t.assistant.clarificationTitle}:</strong>{" "}
                            <span>{entry.proposal.preview.localized_notice}</span>
                          </div>
                        </div>
                      )}

                      {dryRun && dryRun.steps.length > 0 && (
                        <div className="card-muted">
                          <div style={{ fontWeight: 600, fontSize: 12.5, marginBottom: 6 }}>
                            {t.assistant.stepsLabel}
                          </div>
                          <ol style={{ margin: 0, paddingInlineStart: 20, display: "flex", flexDirection: "column", gap: 5 }}>
                            {dryRun.steps.map((step) => (
                              <li key={step.step_id}>
                                <LtrCode>{step.action_id}</LtrCode>{" "}
                                <span>
                                  {language === "fa"
                                    ? step.trusted_description.fa
                                    : step.trusted_description.en}
                                </span>
                                {step.resolved_targets.length > 0 && (
                                  <span style={{ marginInlineStart: 6 }}>
                                    {step.resolved_targets.map((tgt) => (
                                      <LtrCode key={tgt}>{tgt}</LtrCode>
                                    ))}
                                  </span>
                                )}
                              </li>
                            ))}
                          </ol>
                        </div>
                      )}

                      {/* Action bar while pending */}
                      {!entry.execution && !entry.rejectedReason && (
                        <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                          {entry.proposal.can_auto_execute && (
                            <button
                              type="button"
                              className="btn btn-primary btn-sm"
                              disabled={Boolean(entry.executing)}
                              onClick={() => void handleExecuteProposal(entry)}
                            >
                              <Play size={14} aria-hidden="true" />
                              {entry.executing ? t.approval.approving : t.assistant.executeReadOnly}
                            </button>
                          )}
                          {entry.proposal.requires_approval && (
                            <button
                              type="button"
                              className="btn btn-primary btn-sm"
                              disabled={Boolean(entry.executing)}
                              onClick={() => setActiveApprovalEntryId(entry.id)}
                            >
                              <ShieldAlert size={14} aria-hidden="true" />
                              {t.assistant.reviewAndApprove}
                            </button>
                          )}
                          {(entry.proposal.can_auto_execute || entry.proposal.requires_approval) && (
                            <button
                              type="button"
                              className="btn btn-sm"
                              disabled={Boolean(entry.executing)}
                              onClick={() => void handleRejectProposal(entry)}
                            >
                              <XCircle size={14} aria-hidden="true" />
                              {t.assistant.reject}
                            </button>
                          )}
                          {entry.executing && (
                            <button
                              type="button"
                              className="btn btn-danger btn-sm"
                              onClick={() => void handleCancelRunning(entry)}
                            >
                              {t.assistant.cancelRunning}
                            </button>
                          )}
                          <button
                            type="button"
                            className="btn btn-sm"
                            onClick={() => {
                              setInput(entry.userText);
                              focusInputRef.current?.focus();
                            }}
                          >
                            <Edit3 size={14} aria-hidden="true" />
                            {t.assistant.editRequest}
                          </button>
                        </div>
                      )}

                      {entry.rejectedReason && (
                        <div className="banner banner-warn">
                          <XCircle size={16} aria-hidden="true" />
                          <span>
                            {t.assistant.executionRejected} ({entry.rejectedReason})
                          </span>
                        </div>
                      )}

                      {entry.execution && (
                        <div
                          className={
                            entry.execution.execution.status === "succeeded"
                              ? "card-muted"
                              : "banner banner-danger"
                          }
                          style={{ display: "flex", flexDirection: "column", gap: 8 }}
                        >
                          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                            <span style={{ fontWeight: 600, display: "inline-flex", alignItems: "center", gap: 6 }}>
                              <CheckCircle2 size={15} color="var(--ok)" aria-hidden="true" />
                              {entry.execution.execution.status === "succeeded"
                                ? t.assistant.executionSucceeded
                                : t.assistant.executionFailed}{" "}
                              ({entry.execution.execution.duration_ms} {t.assistant.durationMs})
                            </span>
                            <button
                              type="button"
                              className="btn btn-sm"
                              onClick={() =>
                                void handleCopy(
                                  `r-${entry.id}`,
                                  entry.execution!.execution.step_results
                                    .map((s) => s.summary)
                                    .join("\n"),
                                )
                              }
                            >
                              {copiedId === `r-${entry.id}` ? <Check size={12} /> : <Copy size={12} />}
                              {copiedId === `r-${entry.id}` ? t.assistant.copied : t.assistant.copy}
                            </button>
                          </div>
                          {entry.execution.execution.step_results.map((sr) => (
                            <div
                              key={sr.step_id}
                              style={{
                                fontFamily: "var(--font-mono)",
                                fontSize: 12.5,
                                whiteSpace: "pre-wrap",
                                wordBreak: "break-word",
                              }}
                              dir="auto"
                            >
                              [{sr.order}] {sr.succeeded ? "OK" : "ERR"}: {sr.summary}
                              {sr.error_message ? `\n  -> ${sr.error_message}` : ""}
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              </div>
            );
          })
        )}
        <div ref={feedEndRef} />
      </div>

      <form
        className="composer-box"
        onSubmit={(e) => {
          e.preventDefault();
          const current = input;
          setInput("");
          void submitCommand(current);
        }}
      >
        <textarea
          ref={focusInputRef}
          className="textarea"
          dir="auto"
          aria-label={t.assistant.title}
          placeholder={t.assistant.inputPlaceholder}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={handleKeyDown}
          disabled={submitting}
        />
        <div className="composer-footer">
          <span style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.assistant.enterHint}</span>
          <button
            type="submit"
            className="btn btn-primary"
            disabled={submitting || !input.trim()}
          >
            <Send size={15} aria-hidden="true" />
            {submitting ? t.assistant.sending : t.assistant.send}
          </button>
        </div>
      </form>

      {activeApprovalEntry?.proposal && (
        <ApprovalModal
          proposal={activeApprovalEntry.proposal}
          language={language}
          t={t}
          busy={Boolean(activeApprovalEntry.executing)}
          onApprove={() => void handleExecuteProposal(activeApprovalEntry)}
          onReject={() => void handleRejectProposal(activeApprovalEntry)}
          onCancel={() => setActiveApprovalEntryId(null)}
          onReturnToEdit={() => {
            setInput(activeApprovalEntry.userText);
            setActiveApprovalEntryId(null);
            focusInputRef.current?.focus();
          }}
        />
      )}
    </div>
  );
}
