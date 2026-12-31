import { useCallback, useEffect, useRef, useState } from "react";
import {
  Activity,
  Cpu,
  History,
  Home,
  Languages,
  MessageSquare,
  Moon,
  Settings,
  Shield,
  Sun,
  WifiOff,
  X,
} from "lucide-react";
import {
  resolveUiDirection,
  type AuditRecordDto,
  type DesktopPreferencesDto,
  type DesktopPreferencesUpdate,
  type DiagnosticsSnapshotDto,
  type UiLanguage,
  type UiTheme,
} from "./contracts";
import { TRANSLATIONS } from "./i18n/translations";
import { normalizeIpcError, tauriKernoApi, type KernoApi } from "./ipc/client";
import { AssistantView, type ConversationEntry } from "./views/AssistantView";
import { DiagnosticsView } from "./views/DiagnosticsView";
import { HistoryView } from "./views/HistoryView";
import { HomeView } from "./views/HomeView";
import { ModelManagerView } from "./views/ModelManagerView";
import { SecurityView } from "./views/SecurityView";
import { SettingsView } from "./views/SettingsView";

export type NavSection =
  | "home"
  | "assistant"
  | "history"
  | "models"
  | "security"
  | "settings"
  | "diagnostics";

interface ToastItem {
  id: string;
  message: string;
}

interface AppProps {
  api?: KernoApi;
}

const DEFAULT_PREFERENCES: DesktopPreferencesDto = {
  language: "en",
  theme: "system",
  density: "comfortable",
  configured_model_path: null,
  configured_llama_cli_path: null,
  dismissed_optional_ai_banner: false,
};

function resolveEffectiveTheme(pref: UiTheme): "light" | "dark" {
  if (pref === "light" || pref === "dark") {
    return pref;
  }
  if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return "light";
}

export function App({ api = tauriKernoApi }: AppProps) {
  const [section, setSection] = useState<NavSection>("home");
  const [preferences, setPreferences] = useState<DesktopPreferencesDto>(DEFAULT_PREFERENCES);
  const [effectiveTheme, setEffectiveTheme] = useState<"light" | "dark">(() =>
    resolveEffectiveTheme("system"),
  );
  const [diagnostics, setDiagnostics] = useState<DiagnosticsSnapshotDto | null>(null);
  const [recentHistory, setRecentHistory] = useState<AuditRecordDto[]>([]);
  const [loadingDiag, setLoadingDiag] = useState(false);
  const [diagError, setDiagError] = useState<string | null>(null);
  const [savingPrefs, setSavingPrefs] = useState(false);
  const [historyRefreshSignal, setHistoryRefreshSignal] = useState(0);
  const [entries, setEntries] = useState<ConversationEntry[]>([]);
  const [pendingQuickPrompt, setPendingQuickPrompt] = useState<string | null>(null);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const assistantInputRef = useRef<HTMLTextAreaElement | null>(null);

  const language: UiLanguage = preferences.language;
  const direction = resolveUiDirection(language);
  const t = TRANSLATIONS[language];

  const notify = useCallback((message: string) => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
    setToasts((prev) => [...prev.slice(-3), { id, message }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item.id !== id));
    }, 3500);
  }, []);

  const refreshDiagnosticsAndHistory = useCallback(async () => {
    setLoadingDiag(true);
    setDiagError(null);
    try {
      const [diag, hist] = await Promise.all([
        api.getDiagnostics(),
        api.queryHistory({ limit: 20 }),
      ]);
      setDiagnostics(diag);
      setRecentHistory(hist.records);
    } catch (err) {
      setDiagError(normalizeIpcError(err).message);
    } finally {
      setLoadingDiag(false);
    }
  }, [api]);

  // Initial load of persisted preferences + live diagnostics from Rust SQLite/Core
  useEffect(() => {
    let active = true;
    const bootstrap = async () => {
      try {
        const prefs = await api.getPreferences();
        if (active) {
          setPreferences(prefs);
        }
      } catch {
        // Keep safe defaults if IPC not yet ready
      }
      if (active) {
        await refreshDiagnosticsAndHistory();
      }
    };
    void bootstrap();
    return () => {
      active = false;
    };
  }, [api, refreshDiagnosticsAndHistory]);

  // Sync document direction, language, theme, and density attributes
  useEffect(() => {
    const resolved = resolveEffectiveTheme(preferences.theme);
    setEffectiveTheme(resolved);
    document.documentElement.lang = language;
    document.documentElement.dir = direction;
    document.documentElement.dataset.theme = resolved;
    document.documentElement.dataset.density = preferences.density;
  }, [language, direction, preferences.theme, preferences.density]);

  // Global desktop keyboard shortcuts (Ctrl+1..7 navigation, Ctrl+K focus assistant input)
  useEffect(() => {
    const order: NavSection[] = [
      "home",
      "assistant",
      "history",
      "models",
      "security",
      "settings",
      "diagnostics",
    ];
    const onKeyDown = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey)) return;
      const lower = e.key.toLowerCase();
      if (lower === "k") {
        e.preventDefault();
        setSection("assistant");
        setTimeout(() => assistantInputRef.current?.focus(), 20);
        return;
      }
      const num = Number(e.key);
      if (num >= 1 && num <= order.length) {
        const target = order[num - 1];
        if (target) {
          e.preventDefault();
          setSection(target);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const handleUpdatePreferences = async (update: DesktopPreferencesUpdate) => {
    setSavingPrefs(true);
    try {
      const updated = await api.updatePreferences(update);
      setPreferences(updated);
      notify(TRANSLATIONS[updated.language].settings.savedToast);
    } catch (err) {
      notify(normalizeIpcError(err).message);
    } finally {
      setSavingPrefs(false);
    }
  };

  const handleQuickCommand = (text: string) => {
    setPendingQuickPrompt(text);
    setSection("assistant");
  };

  const handleHistoryChanged = () => {
    setHistoryRefreshSignal((s) => s + 1);
    void refreshDiagnosticsAndHistory();
  };

  const navItems: { id: NavSection; label: string; icon: typeof Home }[] = [
    { id: "home", label: t.nav.home, icon: Home },
    { id: "assistant", label: t.nav.assistant, icon: MessageSquare },
    { id: "history", label: t.nav.history, icon: History },
    { id: "models", label: t.nav.models, icon: Cpu },
    { id: "security", label: t.nav.security, icon: Shield },
    { id: "settings", label: t.nav.settings, icon: Settings },
    { id: "diagnostics", label: t.nav.diagnostics, icon: Activity },
  ];

  const modelReady = Boolean(diagnostics?.optional_ai?.inference_ready);

  return (
    <div
      className="app-shell"
      lang={language}
      dir={direction}
      data-theme={effectiveTheme}
      data-density={preferences.density}
    >
      <aside className="sidebar" aria-label="Primary Navigation">
        <div className="brand-header">
          <div className="brand-mark" aria-hidden="true">
            <img
              src="/kerno-icon.png"
              alt=""
              className="brand-mark-img"
              width={34}
              height={34}
            />
          </div>
          <div className="brand-text">
            <div className="brand-title">{t.brandName}</div>
            <p className="brand-sub">{t.brandTagline}</p>
          </div>
        </div>

        <nav className="nav-list">
          {navItems.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                className="nav-item"
                aria-current={section === item.id ? "page" : undefined}
                onClick={() => setSection(item.id)}
              >
                <Icon size={17} aria-hidden="true" />
                <span className="nav-label">{item.label}</span>
              </button>
            );
          })}
        </nav>

        <div className="sidebar-footer">
          <span className="pill pill-ok" style={{ justifyContent: "center" }}>
            <WifiOff size={13} aria-hidden="true" />
            <span className="nav-label">{t.statusBar.offlineFirst}</span>
          </span>
        </div>
      </aside>

      <div className="main-column">
        <header className="topbar">
          <div className="topbar-pills" role="status" aria-live="polite">
            <span className={diagError ? "pill pill-danger" : "pill pill-ok"}>
              {diagError ? t.statusBar.coreError : t.statusBar.coreReady}
            </span>
            <span className={modelReady ? "pill pill-ok" : "pill pill-neutral"}>
              {modelReady ? t.statusBar.modelReady : t.statusBar.modelNotInstalled}
            </span>
          </div>

          <div className="topbar-actions">
            <button
              type="button"
              className="btn btn-sm"
              aria-label={t.settings.languageLabel}
              onClick={() =>
                void handleUpdatePreferences({
                  language: language === "en" ? "fa" : "en",
                })
              }
            >
              <Languages size={14} aria-hidden="true" />
              {t.statusBar.switchLanguage}
            </button>
            <button
              type="button"
              className="btn btn-sm"
              aria-label={t.statusBar.toggleTheme}
              onClick={() =>
                void handleUpdatePreferences({
                  theme: effectiveTheme === "dark" ? "light" : "dark",
                })
              }
            >
              {effectiveTheme === "dark" ? (
                <Sun size={14} aria-hidden="true" />
              ) : (
                <Moon size={14} aria-hidden="true" />
              )}
            </button>
          </div>
        </header>

        <main className="content-scroll">
          {section === "home" && (
            <HomeView
              diagnostics={diagnostics}
              recentHistory={recentHistory}
              loading={loadingDiag}
              error={diagError}
              language={language}
              dismissedOptionalAiBanner={preferences.dismissed_optional_ai_banner}
              t={t}
              onRefresh={() => void refreshDiagnosticsAndHistory()}
              onDismissOptionalAiBanner={() =>
                void handleUpdatePreferences({ dismissed_optional_ai_banner: true })
              }
              onQuickCommand={handleQuickCommand}
              onNavigate={(target) => setSection(target)}
            />
          )}
          {section === "assistant" && (
            <AssistantView
              api={api}
              language={language}
              t={t}
              entries={entries}
              setEntries={setEntries}
              pendingQuickPrompt={pendingQuickPrompt}
              onConsumeQuickPrompt={() => setPendingQuickPrompt(null)}
              onHistoryChanged={handleHistoryChanged}
              onNotify={notify}
              focusInputRef={assistantInputRef}
            />
          )}
          {section === "history" && (
            <HistoryView api={api} t={t} refreshSignal={historyRefreshSignal} />
          )}
          {section === "models" && (
            <ModelManagerView
              api={api}
              t={t}
              onNotify={notify}
              onStatusChanged={() => void refreshDiagnosticsAndHistory()}
            />
          )}
          {section === "security" && <SecurityView api={api} t={t} />}
          {section === "settings" && (
            <SettingsView
              preferences={preferences}
              diagnostics={diagnostics}
              t={t}
              saving={savingPrefs}
              onUpdate={(u) => void handleUpdatePreferences(u)}
            />
          )}
          {section === "diagnostics" && (
            <DiagnosticsView
              diagnostics={diagnostics}
              loading={loadingDiag}
              error={diagError}
              t={t}
              onRefresh={() => void refreshDiagnosticsAndHistory()}
            />
          )}
        </main>
      </div>

      {toasts.length > 0 && (
        <div className="toast-stack" role="region" aria-live="polite" aria-label="Notifications">
          {toasts.map((toast) => (
            <div key={toast.id} className="toast">
              <span>{toast.message}</span>
              <button
                type="button"
                className="btn btn-sm"
                aria-label="Dismiss"
                onClick={() => setToasts((prev) => prev.filter((item) => item.id !== toast.id))}
              >
                <X size={13} aria-hidden="true" />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
