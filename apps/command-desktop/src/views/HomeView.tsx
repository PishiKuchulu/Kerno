import { useState, type FormEvent } from "react";
import {
  Activity,
  Cpu,
  HardDrive,
  History,
  MessageSquare,
  RefreshCw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import type {
  AuditRecordDto,
  DiagnosticsSnapshotDto,
  UiLanguage,
} from "../contracts";
import type { UiDictionary } from "../i18n/translations";
import { formatBytes } from "../i18n/translations";
import { DecisionBadge, LtrCode, ModelStateBadge } from "../components/Primitives";

interface HomeViewProps {
  diagnostics: DiagnosticsSnapshotDto | null;
  recentHistory: AuditRecordDto[];
  loading: boolean;
  error: string | null;
  language: UiLanguage;
  dismissedOptionalAiBanner: boolean;
  t: UiDictionary;
  onRefresh: () => void;
  onDismissOptionalAiBanner: () => void;
  onQuickCommand: (text: string) => void;
  onNavigate: (tab: "assistant" | "history" | "models" | "diagnostics") => void;
}

export function HomeView({
  diagnostics,
  recentHistory,
  loading,
  error,
  dismissedOptionalAiBanner,
  t,
  onRefresh,
  onDismissOptionalAiBanner,
  onQuickCommand,
  onNavigate,
}: HomeViewProps) {
  const [quickInput, setQuickInput] = useState("");

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    const trimmed = quickInput.trim();
    if (!trimmed) return;
    onQuickCommand(trimmed);
    setQuickInput("");
  };

  const optionalAiState =
    diagnostics?.optional_ai?.state ?? diagnostics?.doctor.model_status.state ?? "not_installed";
  const isModelReady = Boolean(diagnostics?.optional_ai?.inference_ready);
  const editionBadge =
    diagnostics?.doctor.operating_configuration === "kerno_ai_enabled"
      ? t.home.editionAiBadge
      : t.home.editionCoreBadge;

  return (
    <div className="content-inner">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.home.title}</h1>
          <p className="page-subtitle">{t.home.subtitle}</p>
        </div>
        <button
          type="button"
          className="btn"
          onClick={onRefresh}
          disabled={loading}
        >
          <RefreshCw size={15} aria-hidden="true" />
          {t.home.refresh}
        </button>
      </div>

      {error && (
        <div className="banner banner-danger" role="alert">
          <span>{error}</span>
        </div>
      )}

      {!isModelReady && !dismissedOptionalAiBanner && (
        <div className="banner banner-info" role="status">
          <Sparkles size={17} style={{ flexShrink: 0, marginTop: 2 }} aria-hidden="true" />
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <span>{t.home.modelMissingNotice}</span>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => onNavigate("models")}
              >
                {t.home.configureLaterBtn}
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={onDismissOptionalAiBanner}
              >
                {t.home.dismissNotice}
              </button>
            </div>
          </div>
        </div>
      )}

      <form className="card" onSubmit={handleSubmit}>
        <label
          htmlFor="quick-command-input"
          style={{ display: "block", fontWeight: 600, marginBottom: 8 }}
        >
          {t.home.quickCommandTitle}
        </label>
        <div style={{ display: "flex", gap: 8 }}>
          <input
            id="quick-command-input"
            type="text"
            className="input"
            dir="auto"
            value={quickInput}
            onChange={(e) => setQuickInput(e.target.value)}
            placeholder={t.home.quickCommandPlaceholder}
          />
          <button type="submit" className="btn btn-primary" disabled={!quickInput.trim()}>
            <MessageSquare size={15} aria-hidden="true" />
            {t.home.quickSend}
          </button>
        </div>
      </form>

      <div className="grid-4">
        <div className="card">
          <div style={{ display: "flex", alignItems: "center", gap: 8, color: "var(--text-muted)", fontSize: 12 }}>
            <Activity size={15} aria-hidden="true" />
            {t.home.appStatus}
          </div>
          <div style={{ marginTop: 8, fontSize: 16, fontWeight: 700 }}>
            {diagnostics
              ? `${diagnostics.doctor.product_name} v${diagnostics.doctor.app_version}`
              : "—"}
          </div>
          <div style={{ marginTop: 6, display: "flex", gap: 6, flexWrap: "wrap" }}>
            <span className="pill pill-info">{editionBadge}</span>
            <span className="pill pill-ok">{t.statusBar.offlineFirst}</span>
            <span className="pill pill-ok">{diagnostics?.database_status ?? "—"}</span>
          </div>
        </div>

        <div className="card">
          <div style={{ display: "flex", alignItems: "center", gap: 8, color: "var(--text-muted)", fontSize: 12 }}>
            <HardDrive size={15} aria-hidden="true" />
            {t.home.osCard}
          </div>
          <div style={{ marginTop: 8, fontSize: 15, fontWeight: 700 }}>
            {diagnostics?.system_info
              ? `${diagnostics.system_info.os_name} ${diagnostics.system_info.os_version}`
              : diagnostics?.doctor.platform ?? "—"}
          </div>
          <div style={{ marginTop: 4, fontSize: 12, color: "var(--text-secondary)" }}>
            {diagnostics?.system_info
              ? `${diagnostics.system_info.arch} · RAM ${formatBytes(diagnostics.system_info.available_memory_bytes)} / ${formatBytes(diagnostics.system_info.total_memory_bytes)}`
              : "—"}
          </div>
        </div>

        <div className="card">
          <div style={{ display: "flex", alignItems: "center", gap: 8, color: "var(--text-muted)", fontSize: 12 }}>
            <Cpu size={15} aria-hidden="true" />
            {t.home.coreIntelligenceTitle}
          </div>
          <div style={{ marginTop: 8, fontSize: 14, fontWeight: 700 }}>
            {diagnostics
              ? `${diagnostics.doctor.intent_registry_count} Intents · ${diagnostics.doctor.registered_actions_count} Actions`
              : "—"}
          </div>
          <div style={{ marginTop: 6, display: "flex", gap: 6, flexWrap: "wrap" }}>
            <span className="pill pill-ok">NLP: {diagnostics?.core_readiness.nlp_status ?? "—"}</span>
            <span className="pill pill-ok">
              Semantic: {diagnostics?.core_readiness.semantic_status ?? "—"}
            </span>
            <span className="pill pill-ok">
              {t.home.plannerLabel}: {diagnostics?.core_readiness.planner_status ?? "—"}
            </span>
            <span className="pill pill-ok">
              {t.home.securityLabel}: {diagnostics?.core_readiness.security_status ?? "—"}
            </span>
          </div>
        </div>

        <div className="card">
          <div style={{ display: "flex", alignItems: "center", gap: 8, color: "var(--text-muted)", fontSize: 12 }}>
            <ShieldCheck size={15} aria-hidden="true" />
            {t.home.optionalAiTitle}
          </div>
          <div style={{ marginTop: 8 }}>
            <ModelStateBadge state={optionalAiState} t={t} />
          </div>
          <div style={{ marginTop: 6, fontSize: 12, color: "var(--text-secondary)", display: "flex", flexDirection: "column", gap: 2 }}>
            <span>
              {t.home.runtimeLabel}:{" "}
              <LtrCode>{diagnostics?.optional_ai.runtime_installed ? "detected" : "absent"}</LtrCode>{" "}
              · {t.home.modelConfiguredLabel}:{" "}
              <LtrCode>{diagnostics?.optional_ai.model_configured ? "configured" : "none"}</LtrCode>
            </span>
            <span>
              {t.home.inferenceReadyLabel}:{" "}
              <LtrCode>{diagnostics?.optional_ai.inference_ready ? "ready" : "off (core mode)"}</LtrCode>
            </span>
          </div>
        </div>
      </div>

      <div className="card">
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            marginBottom: 12,
          }}
        >
          <h2 style={{ margin: 0, fontSize: 16, display: "flex", alignItems: "center", gap: 8 }}>
            <History size={16} aria-hidden="true" />
            {t.home.recentHistoryTitle}
          </h2>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => onNavigate("history")}
          >
            {t.home.viewAllHistory}
          </button>
        </div>

        {recentHistory.length === 0 ? (
          <p style={{ margin: 0, color: "var(--text-muted)" }}>{t.home.noRecentHistory}</p>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            {recentHistory.slice(0, 5).map((item) => (
              <div
                key={item.record_id}
                className="card-muted"
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 10,
                  flexWrap: "wrap",
                }}
              >
                <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                  <span dir="auto" style={{ fontWeight: 500 }}>
                    {item.request_redacted}
                  </span>
                  <span style={{ fontSize: 12, color: "var(--text-muted)" }}>
                    {item.intent_id ? <LtrCode>{item.intent_id}</LtrCode> : "—"} ·{" "}
                    {new Date(item.timestamp).toLocaleString()}
                  </span>
                </div>
                <DecisionBadge decision={item.authorization_decision} t={t} />
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
