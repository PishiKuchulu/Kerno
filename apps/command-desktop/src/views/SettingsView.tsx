import type {
  DesktopPreferencesDto,
  DesktopPreferencesUpdate,
  DiagnosticsSnapshotDto,
  UiDensity,
  UiLanguage,
  UiTheme,
} from "../contracts";
import type { UiDictionary } from "../i18n/translations";
import { LtrCode, ModelStateBadge } from "../components/Primitives";

interface SettingsViewProps {
  preferences: DesktopPreferencesDto;
  diagnostics: DiagnosticsSnapshotDto | null;
  t: UiDictionary;
  saving: boolean;
  onUpdate: (update: DesktopPreferencesUpdate) => void;
}

export function SettingsView({
  preferences,
  diagnostics,
  t,
  saving,
  onUpdate,
}: SettingsViewProps) {
  return (
    <div className="content-inner">
      <div className="page-header">
        <div>
          <h1 className="page-title">{t.settings.title}</h1>
          <p className="page-subtitle">{t.settings.subtitle}</p>
        </div>
      </div>

      <div className="grid-2">
        <div className="card" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <h2 style={{ margin: 0, fontSize: 16 }}>{t.settings.generalTitle}</h2>

          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <label htmlFor="pref-language" style={{ fontWeight: 600, fontSize: 13 }}>
              {t.settings.languageLabel}
            </label>
            <select
              id="pref-language"
              className="select"
              disabled={saving}
              value={preferences.language}
              onChange={(e) =>
                onUpdate({ language: e.target.value as UiLanguage })
              }
            >
              <option value="en">{t.settings.languageEnglish}</option>
              <option value="fa">{t.settings.languagePersian}</option>
            </select>
          </div>

          <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
            {t.settings.persistenceNote}
          </div>
        </div>

        <div className="card" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <h2 style={{ margin: 0, fontSize: 16 }}>{t.settings.appearanceTitle}</h2>

          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <label htmlFor="pref-theme" style={{ fontWeight: 600, fontSize: 13 }}>
              {t.settings.themeLabel}
            </label>
            <select
              id="pref-theme"
              className="select"
              disabled={saving}
              value={preferences.theme}
              onChange={(e) => onUpdate({ theme: e.target.value as UiTheme })}
            >
              <option value="light">{t.settings.themeLight}</option>
              <option value="dark">{t.settings.themeDark}</option>
              <option value="system">{t.settings.themeSystem}</option>
            </select>
          </div>

          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <label htmlFor="pref-density" style={{ fontWeight: 600, fontSize: 13 }}>
              {t.settings.densityLabel}
            </label>
            <select
              id="pref-density"
              className="select"
              disabled={saving}
              value={preferences.density}
              onChange={(e) => onUpdate({ density: e.target.value as UiDensity })}
            >
              <option value="comfortable">{t.settings.densityComfortable}</option>
              <option value="compact">{t.settings.densityCompact}</option>
            </select>
          </div>
        </div>
      </div>

      <div className="grid-2">
        <div className="card" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <h2 style={{ margin: 0, fontSize: 16 }}>{t.settings.intelligenceTitle}</h2>
          {diagnostics ? (
            <>
              <div>
                NLP: <span className="pill pill-ok">{diagnostics.nlp_status}</span> · Semantic:{" "}
                <span className="pill pill-ok">{diagnostics.semantic_status}</span>
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <span>Local LLM:</span>
                <ModelStateBadge state={diagnostics.doctor.model_status.state} t={t} />
              </div>
              <div>
                Intent Registry:{" "}
                <LtrCode>{`${diagnostics.doctor.intent_registry_count} families`}</LtrCode>
              </div>
            </>
          ) : (
            <span>—</span>
          )}
        </div>

        <div className="card" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <h2 style={{ margin: 0, fontSize: 16 }}>{t.settings.platformTitle}</h2>
          {diagnostics ? (
            <>
              <div>
                OS:{" "}
                <LtrCode>
                  {diagnostics.system_info
                    ? `${diagnostics.system_info.os_name} ${diagnostics.system_info.os_version} (${diagnostics.system_info.arch})`
                    : diagnostics.doctor.platform}
                </LtrCode>
              </div>
              <div>
                Registered Actions:{" "}
                <LtrCode>{String(diagnostics.doctor.registered_actions_count)}</LtrCode>
              </div>
              <div>
                Package Managers Detected:{" "}
                <LtrCode>{String(diagnostics.doctor.package_managers_detected)}</LtrCode>
              </div>
            </>
          ) : (
            <span>—</span>
          )}
        </div>
      </div>
    </div>
  );
}
