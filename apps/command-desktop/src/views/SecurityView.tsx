import { useEffect, useState } from "react";
import { Lock, RefreshCw, ShieldCheck } from "lucide-react";
import type { SecurityOverviewDto } from "../contracts";
import type { KernoApi } from "../ipc/client";
import { normalizeIpcError } from "../ipc/client";
import type { UiDictionary } from "../i18n/translations";
import { LtrCode, RiskBadge } from "../components/Primitives";

interface SecurityViewProps {
  api: KernoApi;
  t: UiDictionary;
}

export function SecurityView({ api, t }: SecurityViewProps) {
  const [data, setData] = useState<SecurityOverviewDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = async () => {
    setLoading(true);
    setError(null);
    try {
      setData(await api.getSecurityOverview());
    } catch (err) {
      setError(normalizeIpcError(err).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="content-inner">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.security.title}</h1>
          <p className="page-subtitle">{t.security.subtitle}</p>
        </div>
        <button type="button" className="btn" onClick={() => void load()} disabled={loading}>
          <RefreshCw size={15} aria-hidden="true" />
          {t.home.refresh}
        </button>
      </div>

      <div className="banner banner-info">
        <Lock size={16} style={{ flexShrink: 0, marginTop: 2 }} aria-hidden="true" />
        <span>{t.security.readOnlyNotice}</span>
      </div>

      {error && (
        <div className="banner banner-danger" role="alert">
          {error}
        </div>
      )}

      {data && (
        <>
          <div className="grid-2">
            <div className="card" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <h2 style={{ margin: 0, fontSize: 16, display: "flex", alignItems: "center", gap: 8 }}>
                <ShieldCheck size={17} color="var(--ok)" aria-hidden="true" />
                {t.security.policySummaryTitle}
              </h2>
              <div>
                <strong>{t.security.defaultPolicy}:</strong>{" "}
                <span className="pill pill-danger">{data.default_policy.toUpperCase()}</span>{" "}
                <LtrCode>{`v${data.policy_version}`}</LtrCode>
              </div>
              <div>
                <strong>{t.security.privilegeEscalation}:</strong>{" "}
                <span className="pill pill-ok">
                  {data.allow_privilege_escalation ? "ENABLED" : t.security.blocked}
                </span>
              </div>
              <div>
                <strong>{t.security.sha256Required}:</strong>{" "}
                <span className="pill pill-ok">{t.security.enforced}</span>
              </div>
              <div>
                <strong>{t.security.approvalTtl}:</strong>{" "}
                <LtrCode>{`${data.authorization_ttl_seconds}s`}</LtrCode> ·{" "}
                <strong>{t.security.maxSteps}:</strong>{" "}
                <LtrCode>{String(data.execution_limits.max_plan_steps)}</LtrCode>
              </div>
            </div>

            <div className="card" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <div>
                <strong>{t.security.allowedRoots}:</strong>
                <div style={{ marginTop: 4 }}>
                  {data.allowed_roots.length === 0 ? (
                    <span style={{ color: "var(--text-muted)" }}>{t.security.noneConfigured}</span>
                  ) : (
                    data.allowed_roots.map((r) => (
                      <div key={r}>
                        <LtrCode>{r}</LtrCode>
                      </div>
                    ))
                  )}
                </div>
              </div>
              <div>
                <strong>{t.security.allowedApps}:</strong>
                <div style={{ marginTop: 4, display: "flex", gap: 6, flexWrap: "wrap" }}>
                  {data.allowed_applications.length === 0 ? (
                    <span style={{ color: "var(--text-muted)" }}>{t.security.noneConfigured}</span>
                  ) : (
                    data.allowed_applications.map((a) => <LtrCode key={a}>{a}</LtrCode>)
                  )}
                </div>
              </div>
            </div>
          </div>

          <div className="card" style={{ overflowX: "auto" }}>
            <h2 style={{ margin: "0 0 12px", fontSize: 16 }}>{t.security.registryTitle}</h2>
            <table className="data-table">
              <thead>
                <tr>
                  <th>{t.security.actionIdCol}</th>
                  <th>{t.security.riskCol}</th>
                  <th>{t.security.authCol}</th>
                  <th>{t.security.flagsCol}</th>
                </tr>
              </thead>
              <tbody>
                {data.registered_actions.map((act) => (
                  <tr key={act.action_id}>
                    <td>
                      <LtrCode>{act.action_id}</LtrCode>
                    </td>
                    <td>
                      <RiskBadge risk={act.baseline_risk} t={t} />
                    </td>
                    <td>
                      <span
                        className={
                          act.authorization_level === "denied_by_default"
                            ? "pill pill-danger"
                            : act.authorization_level === "explicit_confirmation"
                              ? "pill pill-warn"
                              : "pill pill-ok"
                        }
                      >
                        {act.authorization_level}
                      </span>
                    </td>
                    <td style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                      {act.reversible && <span className="pill pill-neutral">reversible</span>}
                      {act.requires_network && <span className="pill pill-warn">network</span>}
                      {act.requires_privileges && <span className="pill pill-danger">privileges</span>}
                      {!act.executable_in_stage3 && (
                        <span className="pill pill-danger">disabled</span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="card">
            <h2 style={{ margin: "0 0 12px", fontSize: 16 }}>{t.security.recentEventsTitle}</h2>
            {data.recent_security_events.length === 0 ? (
              <p style={{ margin: 0, color: "var(--text-muted)" }}>
                {t.security.noSecurityEvents}
              </p>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {data.recent_security_events.map((ev) => (
                  <div
                    key={ev.event_id}
                    className="card-muted"
                    style={{ display: "flex", justifyContent: "space-between", gap: 8, flexWrap: "wrap" }}
                  >
                    <span>
                      <LtrCode>{ev.kind}</LtrCode> — {ev.outcome_summary}
                    </span>
                    <LtrCode>{new Date(ev.timestamp).toLocaleTimeString()}</LtrCode>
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
