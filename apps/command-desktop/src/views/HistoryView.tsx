import { useEffect, useState } from "react";
import { RefreshCw, Search } from "lucide-react";
import type { AuditRecordDto, HistoryPageDto } from "../contracts";
import type { KernoApi } from "../ipc/client";
import { normalizeIpcError } from "../ipc/client";
import type { UiDictionary } from "../i18n/translations";
import { DecisionBadge, LtrCode, RiskBadge } from "../components/Primitives";

interface HistoryViewProps {
  api: KernoApi;
  t: UiDictionary;
  refreshSignal: number;
}

export function HistoryView({ api, t, refreshSignal }: HistoryViewProps) {
  const [search, setSearch] = useState("");
  const [decisionFilter, setDecisionFilter] = useState("all");
  const [tab, setTab] = useState<"records" | "events">("records");
  const [data, setData] = useState<HistoryPageDto | null>(null);
  const [selected, setSelected] = useState<AuditRecordDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadHistory = async () => {
    setLoading(true);
    setError(null);
    try {
      const page = await api.queryHistory({
        search_query: search.trim() || null,
        decision_filter: decisionFilter === "all" ? null : decisionFilter,
        limit: 150,
      });
      setData(page);
      setSelected((prev) =>
        prev ? page.records.find((r) => r.record_id === prev.record_id) ?? null : page.records[0] ?? null,
      );
    } catch (err) {
      setError(normalizeIpcError(err).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadHistory();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [decisionFilter, refreshSignal]);

  return (
    <div className="content-inner">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.history.title}</h1>
          <p className="page-subtitle">{t.history.subtitle}</p>
        </div>
        <button type="button" className="btn" onClick={() => void loadHistory()} disabled={loading}>
          <RefreshCw size={15} aria-hidden="true" />
          {t.history.refresh}
        </button>
      </div>

      <div className="card" style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "center" }}>
        <div style={{ flex: "1 1 240px", position: "relative" }}>
          <input
            type="search"
            className="input"
            dir="auto"
            aria-label={t.history.searchPlaceholder}
            placeholder={t.history.searchPlaceholder}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void loadHistory();
            }}
          />
        </div>
        <select
          className="select"
          style={{ width: 210 }}
          aria-label={t.history.decision}
          value={decisionFilter}
          onChange={(e) => setDecisionFilter(e.target.value)}
        >
          <option value="all">{t.history.filterAll}</option>
          <option value="auto_permitted">{t.decisions.auto_permitted}</option>
          <option value="explicitly_confirmed">{t.decisions.explicitly_confirmed}</option>
          <option value="confirmation_required">{t.decisions.confirmation_required}</option>
          <option value="clarification_required">{t.decisions.clarification_required}</option>
          <option value="denied">{t.decisions.denied}</option>
          <option value="blocked_by_policy">{t.decisions.blocked_by_policy}</option>
        </select>
        <button type="button" className="btn btn-primary" onClick={() => void loadHistory()}>
          <Search size={15} aria-hidden="true" />
          {t.history.refresh}
        </button>
      </div>

      <div style={{ display: "flex", gap: 8 }}>
        <button
          type="button"
          className={tab === "records" ? "btn btn-primary btn-sm" : "btn btn-sm"}
          onClick={() => setTab("records")}
        >
          {t.history.recordsTab} ({data?.records.length ?? 0})
        </button>
        <button
          type="button"
          className={tab === "events" ? "btn btn-primary btn-sm" : "btn btn-sm"}
          onClick={() => setTab("events")}
        >
          {t.history.eventsTab} ({data?.events.length ?? 0})
        </button>
      </div>

      {error && (
        <div className="banner banner-danger" role="alert">
          {error}
        </div>
      )}

      {loading && <div style={{ color: "var(--text-muted)" }}>{t.history.loading}</div>}

      {!loading && tab === "records" && (
        <div className="split-pane">
          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            {!data || data.records.length === 0 ? (
              <div className="card" style={{ color: "var(--text-muted)" }}>
                {t.history.empty}
              </div>
            ) : (
              data.records.map((rec) => (
                <button
                  key={rec.record_id}
                  type="button"
                  className={
                    selected?.record_id === rec.record_id
                      ? "list-item list-item-active"
                      : "list-item"
                  }
                  onClick={() => setSelected(rec)}
                >
                  <div style={{ display: "flex", justifyContent: "space-between", gap: 8, width: "100%" }}>
                    <span dir="auto" style={{ fontWeight: 600 }}>
                      {rec.request_redacted}
                    </span>
                    <DecisionBadge decision={rec.authorization_decision} t={t} />
                  </div>
                  <div style={{ fontSize: 12, color: "var(--text-muted)", display: "flex", gap: 10, flexWrap: "wrap" }}>
                    <span>{new Date(rec.timestamp).toLocaleString()}</span>
                    {rec.intent_id && <LtrCode>{rec.intent_id}</LtrCode>}
                    {rec.execution_status && <LtrCode>{rec.execution_status}</LtrCode>}
                  </div>
                </button>
              ))
            )}
          </div>

          <div className="card">
            <h2 style={{ margin: "0 0 12px", fontSize: 16 }}>{t.history.detailsTitle}</h2>
            {!selected ? (
              <p style={{ margin: 0, color: "var(--text-muted)" }}>{t.history.selectRecordHint}</p>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 10, fontSize: 13 }}>
                <div>
                  <strong>{t.history.request}:</strong>
                  <div className="card-muted" dir="auto" style={{ marginTop: 4 }}>
                    {selected.request_redacted}
                  </div>
                </div>
                <div>
                  <strong>{t.history.timestamp}:</strong>{" "}
                  <LtrCode>{new Date(selected.timestamp).toLocaleString()}</LtrCode>
                </div>
                <div>
                  <strong>{t.history.intent}:</strong>{" "}
                  {selected.intent_id ? <LtrCode>{selected.intent_id}</LtrCode> : "—"}
                </div>
                <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                  <strong>{t.history.decision}:</strong>
                  <DecisionBadge decision={selected.authorization_decision} t={t} />
                  {selected.overall_risk && <RiskBadge risk={selected.overall_risk} t={t} />}
                </div>
                <div>
                  <strong>{t.history.status}:</strong>{" "}
                  <LtrCode>{selected.execution_status ?? "preview_only"}</LtrCode>
                </div>
                <div>
                  <strong>{t.history.platform}:</strong> <LtrCode>{selected.platform}</LtrCode>
                </div>
                {selected.plan_digest && (
                  <div>
                    <strong>{t.history.digest}:</strong> <LtrCode>{selected.plan_digest}</LtrCode>
                  </div>
                )}
                {selected.error_code && (
                  <div className="banner banner-danger">
                    <strong>{t.history.error}:</strong> {selected.error_code}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {!loading && tab === "events" && (
        <div className="card" style={{ overflowX: "auto" }}>
          {!data || data.events.length === 0 ? (
            <p style={{ margin: 0, color: "var(--text-muted)" }}>{t.history.empty}</p>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>{t.history.timestamp}</th>
                  <th>Event</th>
                  <th>Action</th>
                  <th>Summary</th>
                </tr>
              </thead>
              <tbody>
                {data.events.map((ev) => (
                  <tr key={ev.event_id}>
                    <td>
                      <LtrCode>{new Date(ev.timestamp).toLocaleTimeString()}</LtrCode>
                    </td>
                    <td>
                      <LtrCode>{ev.kind}</LtrCode>
                    </td>
                    <td>{ev.action_id ? <LtrCode>{ev.action_id}</LtrCode> : "—"}</td>
                    <td>{ev.outcome_summary}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}
    </div>
  );
}
