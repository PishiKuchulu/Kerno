import { useEffect, useRef } from "react";
import { AlertTriangle, Lock, Network, ShieldAlert, ShieldCheck } from "lucide-react";
import type { ProposalSessionResponse, UiLanguage } from "../contracts";
import type { UiDictionary } from "../i18n/translations";
import { LtrCode, RiskBadge } from "./Primitives";

interface ApprovalModalProps {
  proposal: ProposalSessionResponse;
  language: UiLanguage;
  t: UiDictionary;
  busy: boolean;
  onApprove: () => void;
  onReject: () => void;
  onCancel: () => void;
  onReturnToEdit: () => void;
}

export function ApprovalModal({
  proposal,
  language,
  t,
  busy,
  onApprove,
  onReject,
  onCancel,
  onReturnToEdit,
}: ApprovalModalProps) {
  const cancelBtnRef = useRef<HTMLButtonElement | null>(null);
  const approval = proposal.approval_request;
  const dryRun = proposal.dry_run;
  const plan = proposal.preview.plan_envelope.payload;

  // Accessibility & safety rule (UX_BIBLE.md): default focus on Cancel for confirmation dialogs.
  useEffect(() => {
    cancelBtnRef.current?.focus();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) {
        onCancel();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [busy, onCancel]);

  if (!approval) {
    return null;
  }

  const isHighRisk =
    approval.risk === "high" || approval.risk === "critical" || approval.risk === "forbidden";

  return (
    <div className="modal-backdrop" role="presentation">
      <div
        className="modal-panel"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="approval-modal-title"
        aria-describedby="approval-modal-desc"
      >
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
          <h2
            id="approval-modal-title"
            style={{ margin: 0, fontSize: 18, display: "flex", alignItems: "center", gap: 8 }}
          >
            <ShieldAlert size={20} color="var(--danger)" aria-hidden="true" />
            {t.approval.title}
          </h2>
          <RiskBadge risk={approval.risk} t={t} />
        </div>

        <div
          id="approval-modal-desc"
          className={isHighRisk ? "banner banner-danger" : "banner banner-warn"}
        >
          <AlertTriangle size={18} style={{ flexShrink: 0, marginTop: 2 }} aria-hidden="true" />
          <span>{t.approval.destructiveWarning}</span>
        </div>

        <div className="card-muted" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <div>
            <strong>{t.approval.requestLabel}:</strong>{" "}
            <span dir="auto">{proposal.preview.normalized_request.original_text}</span>
          </div>
          <div>
            <strong>{t.approval.intentLabel}:</strong> <LtrCode>{plan.intent.id}</LtrCode>
          </div>
          <div>
            <strong>{t.approval.actionsLabel}:</strong>{" "}
            <span style={{ display: "inline-flex", gap: 6, flexWrap: "wrap" }}>
              {approval.action_ids.map((id) => (
                <LtrCode key={id}>{id}</LtrCode>
              ))}
            </span>
          </div>
          {approval.target_resources.length > 0 && (
            <div>
              <strong>{t.approval.targetsLabel}:</strong>
              <ul style={{ margin: "6px 0 0", paddingInlineStart: 18 }}>
                {approval.target_resources.map((target) => (
                  <li key={target}>
                    <LtrCode>{target}</LtrCode>
                  </li>
                ))}
              </ul>
            </div>
          )}
          <div>
            <strong>{t.approval.effectsLabel}:</strong>{" "}
            <span>
              {language === "fa"
                ? approval.expected_side_effects.fa
                : approval.expected_side_effects.en}
            </span>
          </div>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: 8 }}>
          {approval.requires_network ? (
            <span className="pill pill-warn">
              <Network size={13} aria-hidden="true" />
              {t.approval.networkRequired}
            </span>
          ) : (
            <span className="pill pill-ok">
              <ShieldCheck size={13} aria-hidden="true" />
              {t.approval.offlineLocal}
            </span>
          )}
          {approval.requires_privileges && (
            <span className="pill pill-danger">
              <Lock size={13} aria-hidden="true" />
              {t.approval.privilegesRequired}
            </span>
          )}
        </div>

        {dryRun && dryRun.steps.length > 0 && (
          <div className="card-muted">
            <div style={{ fontWeight: 600, marginBottom: 6 }}>{t.assistant.stepsLabel}</div>
            <ol style={{ margin: 0, paddingInlineStart: 20, display: "flex", flexDirection: "column", gap: 4 }}>
              {dryRun.steps.map((step) => (
                <li key={step.step_id}>
                  <LtrCode>{step.action_id}</LtrCode>{" "}
                  <span>
                    {language === "fa"
                      ? step.trusted_description.fa
                      : step.trusted_description.en}
                  </span>
                </li>
              ))}
            </ol>
          </div>
        )}

        <div style={{ fontSize: 12, color: "var(--text-muted)", display: "flex", flexDirection: "column", gap: 4 }}>
          <div>
            <strong>{t.approval.bindingDigestLabel}:</strong>{" "}
            <LtrCode>{`${approval.binding_digest.slice(0, 24)}…`}</LtrCode>
          </div>
          <div>
            <strong>{t.approval.expiresLabel}:</strong>{" "}
            <LtrCode>{new Date(approval.expires_at).toLocaleTimeString()}</LtrCode>
          </div>
          <div>{t.approval.securityNote}</div>
        </div>

        <div className="modal-actions">
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={onReturnToEdit}
          >
            {t.approval.returnToEdit}
          </button>
          <button
            ref={cancelBtnRef}
            type="button"
            className="btn"
            disabled={busy}
            onClick={onCancel}
          >
            {t.approval.cancel}
          </button>
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={onReject}
          >
            {t.approval.reject}
          </button>
          <button
            type="button"
            className={isHighRisk ? "btn btn-danger" : "btn btn-primary"}
            disabled={busy}
            onClick={onApprove}
          >
            {busy ? t.approval.approving : t.approval.approveAndExecute}
          </button>
        </div>
      </div>
    </div>
  );
}
