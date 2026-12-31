import { useEffect, useState } from "react";
import { CheckCircle2, Cpu, FileSearch, FolderOpen, Info, Play, Power, RefreshCw, Save, Unlink } from "lucide-react";
import type {
  GgufValidationReportDto,
  ModelManagerSnapshotDto,
} from "../contracts";
import type { KernoApi } from "../ipc/client";
import { normalizeIpcError } from "../ipc/client";
import type { UiDictionary } from "../i18n/translations";
import { formatBytes } from "../i18n/translations";
import { LtrCode, ModelStateBadge } from "../components/Primitives";

interface ModelManagerViewProps {
  api: KernoApi;
  t: UiDictionary;
  onNotify: (msg: string) => void;
  onStatusChanged: () => void;
}

export function ModelManagerView({
  api,
  t,
  onNotify,
  onStatusChanged,
}: ModelManagerViewProps) {
  const [snapshot, setSnapshot] = useState<ModelManagerSnapshotDto | null>(null);
  const [modelPath, setModelPath] = useState("");
  const [llamaCliPath, setLlamaCliPath] = useState("");
  const [validation, setValidation] = useState<GgufValidationReportDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [validating, setValidating] = useState(false);
  const [runtimeBusy, setRuntimeBusy] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadSnapshot = async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await api.getModelManagerSnapshot();
      setSnapshot(data);
      setModelPath(data.configured_model_path ?? "");
      setLlamaCliPath(data.llama_cli_path ?? "");
    } catch (err) {
      setError(normalizeIpcError(err).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadSnapshot();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const handleBrowseGguf = async () => {
    try {
      const picked = await api.pickLocalFile(t.models.modelPathLabel, ["gguf"]);
      if (picked) {
        setModelPath(picked);
        setValidation(null);
      }
    } catch (err) {
      setError(normalizeIpcError(err).message);
    }
  };

  const handleBrowseLlamaCli = async () => {
    try {
      const picked = await api.pickLocalFile(t.models.llamaCliPathLabel, ["exe", "bin"]);
      if (picked) {
        setLlamaCliPath(picked);
      }
    } catch (err) {
      setError(normalizeIpcError(err).message);
    }
  };

  const handleValidate = async () => {
    if (!modelPath.trim()) return;
    setValidating(true);
    setError(null);
    try {
      const rep = await api.validateLocalGguf(modelPath.trim());
      setValidation(rep);
    } catch (err) {
      setValidation(null);
      setError(normalizeIpcError(err).message);
    } finally {
      setValidating(false);
    }
  };

  const handleSavePaths = async () => {
    setSaving(true);
    setError(null);
    try {
      await api.updatePreferences({
        configured_model_path: modelPath.trim() || null,
        configured_llama_cli_path: llamaCliPath.trim() || null,
      });
      await loadSnapshot();
      onStatusChanged();
      onNotify(t.settings.savedToast);
    } catch (err) {
      setError(normalizeIpcError(err).message);
    } finally {
      setSaving(false);
    }
  };

  const handleLoadRuntime = async () => {
    setRuntimeBusy(true);
    setError(null);
    try {
      await api.loadLocalModel();
      await loadSnapshot();
      onStatusChanged();
    } catch (err) {
      setError(normalizeIpcError(err).message);
    } finally {
      setRuntimeBusy(false);
    }
  };

  const handleUnloadRuntime = async () => {
    setRuntimeBusy(true);
    setError(null);
    try {
      await api.unloadLocalModel();
      await loadSnapshot();
      onStatusChanged();
    } catch (err) {
      setError(normalizeIpcError(err).message);
    } finally {
      setRuntimeBusy(false);
    }
  };

  const handleRemoveFromConfig = async () => {
    setRuntimeBusy(true);
    setError(null);
    try {
      const updated = await api.removeConfiguredModel();
      setSnapshot(updated);
      setModelPath(updated.configured_model_path ?? "");
      setValidation(null);
      onStatusChanged();
      onNotify(t.settings.savedToast);
    } catch (err) {
      setError(normalizeIpcError(err).message);
    } finally {
      setRuntimeBusy(false);
    }
  };

  return (
    <div className="content-inner">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.models.title}</h1>
          <p className="page-subtitle">{t.models.subtitle}</p>
        </div>
        <button type="button" className="btn" onClick={() => void loadSnapshot()} disabled={loading}>
          <RefreshCw size={15} aria-hidden="true" />
          {t.home.refresh}
        </button>
      </div>

      {error && (
        <div className="banner banner-danger" role="alert">
          {error}
        </div>
      )}

      <div className="banner banner-info">
        <Info size={17} style={{ flexShrink: 0, marginTop: 2 }} aria-hidden="true" />
        <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <strong>{t.models.setupGuideTitle}</strong>
          <span>{t.models.setupGuideBody}</span>
          <span style={{ color: "var(--text-secondary)" }}>{t.models.noSilentDownloadNotice}</span>
        </div>
      </div>

      <div className="grid-2">
        <div className="card">
          <div style={{ fontSize: 12, color: "var(--text-muted)", marginBottom: 8, display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <span>{t.models.runtimeStatus}</span>
            <span className="pill pill-info">{t.models.optionalAiBadge}</span>
          </div>
          {snapshot ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                <ModelStateBadge state={snapshot.optional_ai.state} t={t} />
                <LtrCode>{snapshot.runtime_status.backend}</LtrCode>
              </div>
              <div style={{ fontSize: 13, color: "var(--text-secondary)" }}>
                {snapshot.optional_ai.diagnostic_message}
              </div>
              <div style={{ fontSize: 12.5 }}>
                <strong>{t.models.llamaCliStatus}:</strong>{" "}
                {snapshot.optional_ai.runtime_installed ? (
                  <span className="pill pill-ok">{t.models.detected}</span>
                ) : (
                  <span className="pill pill-warn">{t.models.notDetected}</span>
                )}
              </div>
              {snapshot.optional_ai.runtime_version && (
                <div style={{ fontSize: 12.5 }}>
                  <strong>{t.models.runtimeVersionLabel}:</strong>{" "}
                  <LtrCode>{snapshot.optional_ai.runtime_version}</LtrCode>
                </div>
              )}
              <div style={{ fontSize: 12.5 }}>
                <strong>{t.models.compatibilityLabel}:</strong>{" "}
                <LtrCode>{snapshot.optional_ai.compatibility_status}</LtrCode>
              </div>
              {snapshot.llama_cli_path && (
                <div>
                  <LtrCode>{snapshot.llama_cli_path}</LtrCode>
                </div>
              )}
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 4 }}>
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  disabled={runtimeBusy}
                  onClick={() => void handleLoadRuntime()}
                >
                  <Play size={14} aria-hidden="true" />
                  {t.models.loadRuntime}
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={runtimeBusy}
                  onClick={() => void handleUnloadRuntime()}
                >
                  <Power size={14} aria-hidden="true" />
                  {t.models.unloadRuntime}
                </button>
                {snapshot.optional_ai.model_configured && (
                  <button
                    type="button"
                    className="btn btn-sm"
                    title={t.models.removeFromConfigHint}
                    disabled={runtimeBusy}
                    onClick={() => void handleRemoveFromConfig()}
                  >
                    <Unlink size={14} aria-hidden="true" />
                    {t.models.removeFromConfig}
                  </button>
                )}
              </div>
            </div>
          ) : (
            <span>—</span>
          )}
        </div>

        <div className="card">
          <div style={{ fontSize: 12, color: "var(--text-muted)", marginBottom: 8, display: "flex", alignItems: "center", gap: 6 }}>
            <Cpu size={14} aria-hidden="true" />
            {t.models.cpuConfigTitle}
          </div>
          {snapshot && (
            <div style={{ display: "flex", flexDirection: "column", gap: 6, fontSize: 13 }}>
              <div>
                CPU Threads: <LtrCode>{String(snapshot.cpu_threads)}</LtrCode> · Context:{" "}
                <LtrCode>{String(snapshot.context_window)}</LtrCode> · Max Tokens:{" "}
                <LtrCode>{String(snapshot.max_output_tokens)}</LtrCode>
              </div>
              <div>
                Timeout: <LtrCode>{`${snapshot.inference_timeout_ms} ms`}</LtrCode>
              </div>
              <div>
                Manifest: <LtrCode>{snapshot.configured_manifest_path}</LtrCode>
              </div>
              <div>
                Weights Dir: <LtrCode>{snapshot.configured_weights_dir}</LtrCode>
              </div>
            </div>
          )}
        </div>
      </div>

      <div className="card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
        <h2 style={{ margin: 0, fontSize: 16 }}>{t.models.configureTitle}</h2>

        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          <label htmlFor="model-gguf-input" style={{ fontWeight: 600, fontSize: 13 }}>
            {t.models.modelPathLabel}
          </label>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <input
              id="model-gguf-input"
              type="text"
              className="input"
              style={{ flex: "1 1 280px" }}
              dir="ltr"
              value={modelPath}
              onChange={(e) => setModelPath(e.target.value)}
              placeholder="C:\path\to\model.gguf"
            />
            <button type="button" className="btn" onClick={() => void handleBrowseGguf()}>
              <FolderOpen size={15} aria-hidden="true" />
              {t.models.browseGguf}
            </button>
            <button
              type="button"
              className="btn"
              disabled={!modelPath.trim() || validating}
              onClick={() => void handleValidate()}
            >
              <FileSearch size={15} aria-hidden="true" />
              {t.models.validateGguf}
            </button>
          </div>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          <label htmlFor="llama-cli-input" style={{ fontWeight: 600, fontSize: 13 }}>
            {t.models.llamaCliPathLabel}
          </label>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <input
              id="llama-cli-input"
              type="text"
              className="input"
              style={{ flex: "1 1 280px" }}
              dir="ltr"
              value={llamaCliPath}
              onChange={(e) => setLlamaCliPath(e.target.value)}
              placeholder="C:\Tools\llama.cpp\llama-cli.exe"
            />
            <button type="button" className="btn" onClick={() => void handleBrowseLlamaCli()}>
              <FolderOpen size={15} aria-hidden="true" />
              {t.models.browseLlamaCli}
            </button>
          </div>
        </div>

        <div style={{ display: "flex", gap: 8 }}>
          <button
            type="button"
            className="btn btn-primary"
            disabled={saving}
            onClick={() => void handleSavePaths()}
          >
            <Save size={15} aria-hidden="true" />
            {t.models.savePaths}
          </button>
          <button
            type="button"
            className="btn"
            disabled={saving}
            onClick={() => {
              setModelPath("");
              setLlamaCliPath("");
              setValidation(null);
            }}
          >
            {t.models.clearPaths}
          </button>
        </div>

        {validation && (
          <div className="card-muted" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <div style={{ fontWeight: 600, display: "flex", alignItems: "center", gap: 6 }}>
              <CheckCircle2 size={16} color="var(--ok)" aria-hidden="true" />
              {t.models.validationResultTitle}
            </div>
            <div>
              <strong>{t.models.architectureLabel}:</strong>{" "}
              <LtrCode>{validation.metadata.architecture ?? "unknown"}</LtrCode> (GGUF v
              {validation.metadata.gguf_version}) · <strong>{t.models.tensorsLabel}:</strong>{" "}
              <LtrCode>{String(validation.metadata.tensor_count)}</LtrCode> ·{" "}
              <strong>{t.models.fileSizeLabel}:</strong>{" "}
              <LtrCode>{formatBytes(validation.file_size_bytes)}</LtrCode>
            </div>
            <div>
              <strong>{t.models.sha256Label}:</strong> <LtrCode>{validation.sha256}</LtrCode>
            </div>
            <div>
              <strong>{t.models.manifestMatchLabel}:</strong>{" "}
              <LtrCode>{validation.matches_manifest_entry ?? "unlisted"}</LtrCode> (checksum_match=
              {String(validation.checksum_matches_manifest)})
            </div>
          </div>
        )}
      </div>

      <div className="card" style={{ overflowX: "auto" }}>
        <h2 style={{ margin: "0 0 12px", fontSize: 16 }}>{t.models.catalogTitle}</h2>
        {!snapshot || snapshot.catalog_models.length === 0 ? (
          <p style={{ margin: 0, color: "var(--text-muted)" }}>{t.models.noCatalogModels}</p>
        ) : (
          <table className="data-table">
            <thead>
              <tr>
                <th>Model</th>
                <th>Quant / Size</th>
                <th>Min RAM</th>
                <th>License</th>
                <th>Status</th>
              </tr>
            </thead>
            <tbody>
              {snapshot.catalog_models.map((m) => (
                <tr key={m.id}>
                  <td>
                    <div style={{ fontWeight: 600 }}>{m.name}</div>
                    <LtrCode>{m.file_name}</LtrCode>
                  </td>
                  <td>
                    <LtrCode>{m.quantization}</LtrCode> · {formatBytes(m.size_bytes)}
                  </td>
                  <td>{formatBytes(m.min_ram_bytes)}</td>
                  <td>
                    <LtrCode>{m.license}</LtrCode>
                  </td>
                  <td>
                    <span className="pill pill-neutral">{m.selection_status}</span>{" "}
                    <span className="pill pill-warn">{m.benchmark_status}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
