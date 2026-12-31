import { AlertTriangle, CheckCircle2, Info, ShieldAlert, ShieldCheck, XCircle } from "lucide-react";
import type {
  ActionRisk,
  AuthorizationDecision,
  ModelRuntimeState,
} from "../contracts";
import type { UiDictionary } from "../i18n/translations";

export function LtrCode({ children }: { children: string }) {
  return (
    <bdi dir="ltr" className="ltr-code">
      {children}
    </bdi>
  );
}

export function RiskBadge({ risk, t }: { risk: ActionRisk; t: UiDictionary }) {
  const label = t.risks[risk];
  switch (risk) {
    case "read_only":
      return (
        <span className="pill pill-ok">
          <ShieldCheck size={13} aria-hidden="true" />
          {label}
        </span>
      );
    case "low":
      return (
        <span className="pill pill-info">
          <Info size={13} aria-hidden="true" />
          {label}
        </span>
      );
    case "medium":
      return (
        <span className="pill pill-warn">
          <AlertTriangle size={13} aria-hidden="true" />
          {label}
        </span>
      );
    case "high":
    case "critical":
    case "forbidden":
      return (
        <span className="pill pill-danger">
          <ShieldAlert size={13} aria-hidden="true" />
          {label}
        </span>
      );
  }
}

export function DecisionBadge({
  decision,
  t,
}: {
  decision: AuthorizationDecision;
  t: UiDictionary;
}) {
  const label = t.decisions[decision];
  switch (decision) {
    case "auto_permitted":
    case "explicitly_confirmed":
      return (
        <span className="pill pill-ok">
          <CheckCircle2 size={13} aria-hidden="true" />
          {label}
        </span>
      );
    case "confirmation_required":
    case "clarification_required":
      return (
        <span className="pill pill-warn">
          <AlertTriangle size={13} aria-hidden="true" />
          {label}
        </span>
      );
    case "denied":
    case "blocked_by_policy":
      return (
        <span className="pill pill-danger">
          <XCircle size={13} aria-hidden="true" />
          {label}
        </span>
      );
  }
}

export function ModelStateBadge({
  state,
  t,
}: {
  state: ModelRuntimeState;
  t: UiDictionary;
}) {
  const label = t.modelStates[state];
  if (state === "ready") {
    return <span className="pill pill-ok">{label}</span>;
  }
  if (
    state === "installed_not_loaded" ||
    state === "loading" ||
    state === "inference_in_progress"
  ) {
    return <span className="pill pill-info">{label}</span>;
  }
  if (
    state === "not_installed" ||
    state === "model_not_configured" ||
    state === "model_unloaded"
  ) {
    return <span className="pill pill-neutral">{label}</span>;
  }
  if (state === "runtime_unavailable" || state === "degraded") {
    return <span className="pill pill-warn">{label}</span>;
  }
  return <span className="pill pill-danger">{label}</span>;
}
