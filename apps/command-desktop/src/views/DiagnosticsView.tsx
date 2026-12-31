import { RefreshCw } from "lucide-react";
import type { DiagnosticsSnapshotDto } from "../contracts";
import type { UiDictionary } from "../i18n/translations";
import { LtrCode, ModelStateBadge } from "../components/Primitives";

interface DiagnosticsViewProps {
  diagnostics: DiagnosticsSnapshotDto | null;
  loading: boolean;
  error: string | null;
  t: UiDictionary;
  onRefresh: () => void;
}

export function DiagnosticsView({
  diagnostics,
  loading,
  error,
  t,
  onRefresh,
}: DiagnosticsViewProps) {
  return (
    <div className="content-inner">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.diagnostics.title}</h1>
          <p className="page-subtitle">{t.diagnostics.subtitle}</p>
        </div>
        <button type="button" className="btn btn-primary" onClick={onRefresh} disabled={loading}>
          <RefreshCw size={15} aria-hidden="true" />
          {t.diagnostics.refresh}
        </button>
      </div>

      {error && (
        <div className="banner banner-danger" role="alert">
          {error}
        </div>
      )}

      {diagnostics && (
        <>
          <div className="card">
            <h2 style={{ margin: "0 0 12px", fontSize: 16 }}>{t.diagnostics.coreServicesTitle}</h2>
            <div className="grid-4">
              <div className="card-muted">
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.diagnostics.appVersion}</div>
                <div style={{ fontWeight: 700, marginTop: 4 }}>
                  <LtrCode>{`v${diagnostics.doctor.app_version}`}</LtrCode>
                </div>
              </div>
              <div className="card-muted">
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.diagnostics.contractSchema}</div>
                <div style={{ fontWeight: 700, marginTop: 4 }}>
                  <LtrCode>{diagnostics.doctor.contract_schema_version}</LtrCode>
                </div>
              </div>
              <div className="card-muted">
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.diagnostics.database}</div>
                <div style={{ marginTop: 4 }}>
                  <span className="pill pill-ok">{diagnostics.database_status}</span>
                </div>
              </div>
              <div className="card-muted">
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.diagnostics.ipcBridge}</div>
                <div style={{ marginTop: 4 }}>
                  <span className="pill pill-ok">{diagnostics.ipc_status}</span>
                </div>
              </div>
              <div className="card-muted">
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.diagnostics.nlpEngine}</div>
                <div style={{ marginTop: 4 }}>
                  <span className="pill pill-ok">{diagnostics.nlp_status}</span>
                </div>
              </div>
              <div className="card-muted">
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.diagnostics.semanticEngine}</div>
                <div style={{ marginTop: 4 }}>
                  <span className="pill pill-ok">{diagnostics.semantic_status}</span>
                </div>
              </div>
              <div className="card-muted">
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.diagnostics.llmRuntime}</div>
                <div style={{ marginTop: 4, display: "flex", gap: 6, flexWrap: "wrap" }}>
                  <ModelStateBadge state={diagnostics.optional_ai.state} t={t} />
                  <LtrCode>{diagnostics.doctor.operating_configuration}</LtrCode>
                </div>
              </div>
              <div className="card-muted">
                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{t.diagnostics.registeredActions}</div>
                <div style={{ fontWeight: 700, marginTop: 4 }}>
                  {diagnostics.doctor.registered_actions_count} ({t.diagnostics.auditRecords}:{" "}
                  {diagnostics.doctor.audit_records_count}, {t.diagnostics.auditEvents}:{" "}
                  {diagnostics.audit_events_count})
                </div>
              </div>
            </div>
          </div>

          <div className="card" style={{ overflowX: "auto" }}>
            <h2 style={{ margin: "0 0 12px", fontSize: 16 }}>
              {t.diagnostics.packageManagersTitle}
            </h2>
            <table className="data-table">
              <thead>
                <tr>
                  <th>ID</th>
                  <th>Name</th>
                  <th>Available</th>
                  <th>Version</th>
                  <th>Notes</th>
                </tr>
              </thead>
              <tbody>
                {diagnostics.package_managers.map((pm) => (
                  <tr key={pm.id}>
                    <td>
                      <LtrCode>{pm.id}</LtrCode>
                    </td>
                    <td>{pm.name}</td>
                    <td>
                      <span className={pm.available ? "pill pill-ok" : "pill pill-neutral"}>
                        {String(pm.available)}
                      </span>
                    </td>
                    <td>{pm.version ? <LtrCode>{pm.version}</LtrCode> : "—"}</td>
                    <td>{pm.notes}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="card" style={{ overflowX: "auto" }}>
            <h2 style={{ margin: "0 0 12px", fontSize: 16 }}>
              {t.diagnostics.capabilityMatrixTitle}
            </h2>
            <table className="data-table">
              <thead>
                <tr>
                  <th>Action</th>
                  <th>Windows</th>
                  <th>Linux</th>
                  <th>macOS</th>
                  <th>Notes</th>
                </tr>
              </thead>
              <tbody>
                {diagnostics.capabilities.map((cap) => (
                  <tr key={cap.action_id}>
                    <td>
                      <LtrCode>{cap.action_id}</LtrCode>
                    </td>
                    <td>
                      <span
                        className={
                          cap.windows === "implemented"
                            ? "pill pill-ok"
                            : cap.windows === "partial"
                              ? "pill pill-warn"
                              : "pill pill-neutral"
                        }
                      >
                        {cap.windows}
                      </span>
                    </td>
                    <td>
                      <span className="pill pill-neutral">{cap.linux}</span>
                    </td>
                    <td>
                      <span className="pill pill-neutral">{cap.macos}</span>
                    </td>
                    <td style={{ fontSize: 12.5, color: "var(--text-secondary)" }}>{cap.notes}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {diagnostics.migration_report && (
            <div className="card">
              <h2 style={{ margin: "0 0 10px", fontSize: 16 }}>
                {t.diagnostics.migrationStatusTitle}
              </h2>
              <div style={{ display: "flex", flexDirection: "column", gap: 6, fontSize: 13 }}>
                <div>
                  <span className="pill pill-info">{diagnostics.migration_report.status}</span>{" "}
                  <span>{diagnostics.migration_report.note}</span>
                </div>
                {diagnostics.migration_report.source_path && (
                  <div>
                    Source: <LtrCode>{diagnostics.migration_report.source_path}</LtrCode>
                  </div>
                )}
                <div>
                  Target: <LtrCode>{diagnostics.migration_report.target_path}</LtrCode>
                </div>
              </div>
            </div>
          )}

          <div className="card">
            <h2 style={{ margin: "0 0 12px", fontSize: 16 }}>{t.diagnostics.recentErrorsTitle}</h2>
            {diagnostics.recent_errors.length === 0 ? (
              <p style={{ margin: 0, color: "var(--text-muted)" }}>{t.diagnostics.noErrors}</p>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {diagnostics.recent_errors.map((errEv) => (
                  <div key={errEv.event_id} className="banner banner-danger">
                    <LtrCode>{errEv.kind}</LtrCode>
                    <span>{errEv.error_category ?? errEv.outcome_summary}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </>
      )}
    </div>
  );
}
