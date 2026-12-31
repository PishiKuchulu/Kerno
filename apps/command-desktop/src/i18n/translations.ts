import type { ActionRisk, AuthorizationDecision, ModelRuntimeState, UiLanguage } from "../contracts";

export interface UiDictionary {
  brandName: string;
  brandTagline: string;
  nav: {
    home: string;
    assistant: string;
    history: string;
    models: string;
    security: string;
    settings: string;
    diagnostics: string;
  };
  statusBar: {
    offlineFirst: string;
    coreReady: string;
    coreError: string;
    modelReady: string;
    modelNotInstalled: string;
    switchLanguage: string;
    toggleTheme: string;
  };
  home: {
    title: string;
    subtitle: string;
    quickCommandTitle: string;
    quickCommandPlaceholder: string;
    quickSend: string;
    appStatus: string;
    osCard: string;
    nlpSemanticCard: string;
    coreIntelligenceTitle: string;
    plannerLabel: string;
    securityLabel: string;
    localLlmCard: string;
    optionalAiTitle: string;
    modelMissingNotice: string;
    dismissNotice: string;
    configureLaterBtn: string;
    runtimeLabel: string;
    modelConfiguredLabel: string;
    inferenceReadyLabel: string;
    editionCoreBadge: string;
    editionAiBadge: string;
    capabilitiesCard: string;
    recentHistoryTitle: string;
    noRecentHistory: string;
    openAssistant: string;
    viewAllHistory: string;
    warningsTitle: string;
    refresh: string;
  };
  assistant: {
    title: string;
    subtitle: string;
    inputPlaceholder: string;
    send: string;
    sending: string;
    enterHint: string;
    emptyTitle: string;
    emptySubtitle: string;
    examplesLabel: string;
    examples: string[];
    userLabel: string;
    assistantLabel: string;
    intentLabel: string;
    routeLabel: string;
    confidenceLabel: string;
    languageLabel: string;
    entitiesLabel: string;
    stepsLabel: string;
    riskLabel: string;
    digestLabel: string;
    executeReadOnly: string;
    reviewAndApprove: string;
    reject: string;
    cancelRunning: string;
    editRequest: string;
    copy: string;
    copied: string;
    clarificationTitle: string;
    executionSucceeded: string;
    executionFailed: string;
    executionRejected: string;
    executionCancelled: string;
    durationMs: string;
    clearSession: string;
  };
  approval: {
    title: string;
    destructiveWarning: string;
    requestLabel: string;
    intentLabel: string;
    actionsLabel: string;
    targetsLabel: string;
    effectsLabel: string;
    riskLabel: string;
    requirementsLabel: string;
    networkRequired: string;
    privilegesRequired: string;
    offlineLocal: string;
    bindingDigestLabel: string;
    expiresLabel: string;
    approveAndExecute: string;
    approving: string;
    reject: string;
    cancel: string;
    returnToEdit: string;
    securityNote: string;
  };
  history: {
    title: string;
    subtitle: string;
    searchPlaceholder: string;
    filterAll: string;
    refresh: string;
    empty: string;
    loading: string;
    recordsTab: string;
    eventsTab: string;
    detailsTitle: string;
    selectRecordHint: string;
    timestamp: string;
    request: string;
    intent: string;
    decision: string;
    status: string;
    risk: string;
    platform: string;
    digest: string;
    error: string;
  };
  models: {
    title: string;
    subtitle: string;
    runtimeStatus: string;
    llamaCliStatus: string;
    detected: string;
    notDetected: string;
    nonLlmActiveNotice: string;
    noSilentDownloadNotice: string;
    configureTitle: string;
    modelPathLabel: string;
    llamaCliPathLabel: string;
    browseGguf: string;
    browseLlamaCli: string;
    validateGguf: string;
    loadRuntime: string;
    unloadRuntime: string;
    removeFromConfig: string;
    removeFromConfigHint: string;
    optionalAiBadge: string;
    runtimeVersionLabel: string;
    compatibilityLabel: string;
    setupGuideTitle: string;
    setupGuideBody: string;
    savePaths: string;
    clearPaths: string;
    validationResultTitle: string;
    sha256Label: string;
    architectureLabel: string;
    tensorsLabel: string;
    fileSizeLabel: string;
    manifestMatchLabel: string;
    catalogTitle: string;
    noCatalogModels: string;
    cpuConfigTitle: string;
  };
  security: {
    title: string;
    subtitle: string;
    readOnlyNotice: string;
    policySummaryTitle: string;
    defaultPolicy: string;
    privilegeEscalation: string;
    sha256Required: string;
    approvalTtl: string;
    maxSteps: string;
    allowedRoots: string;
    allowedApps: string;
    noneConfigured: string;
    blocked: string;
    enforced: string;
    registryTitle: string;
    actionIdCol: string;
    riskCol: string;
    authCol: string;
    flagsCol: string;
    recentEventsTitle: string;
    noSecurityEvents: string;
  };
  settings: {
    title: string;
    subtitle: string;
    savedToast: string;
    generalTitle: string;
    appearanceTitle: string;
    languageLabel: string;
    languageEnglish: string;
    languagePersian: string;
    themeLabel: string;
    themeLight: string;
    themeDark: string;
    themeSystem: string;
    densityLabel: string;
    densityComfortable: string;
    densityCompact: string;
    intelligenceTitle: string;
    platformTitle: string;
    persistenceNote: string;
  };
  diagnostics: {
    title: string;
    subtitle: string;
    refresh: string;
    coreServicesTitle: string;
    appVersion: string;
    contractSchema: string;
    rustCore: string;
    database: string;
    ipcBridge: string;
    nlpEngine: string;
    semanticEngine: string;
    llmRuntime: string;
    registeredActions: string;
    auditRecords: string;
    auditEvents: string;
    capabilityMatrixTitle: string;
    packageManagersTitle: string;
    recentErrorsTitle: string;
    migrationStatusTitle: string;
    noErrors: string;
  };
  risks: Record<ActionRisk, string>;
  decisions: Record<AuthorizationDecision, string>;
  modelStates: Record<ModelRuntimeState, string>;
}

export const TRANSLATIONS: Record<UiLanguage, UiDictionary> = {
  en: {
    brandName: "Kerno",
    brandTagline: "Offline Bilingual Command Intelligence",
    nav: {
      home: "Home",
      assistant: "Assistant",
      history: "History",
      models: "Model Manager",
      security: "Security & Permissions",
      settings: "Settings",
      diagnostics: "Diagnostics",
    },
    statusBar: {
      offlineFirst: "Offline-First",
      coreReady: "Kerno Core Ready",
      coreError: "Core Unavailable",
      modelReady: "Optional AI: Ready",
      modelNotInstalled: "Optional AI: Not Installed",
      switchLanguage: "فارسی",
      toggleTheme: "Toggle theme",
    },
    home: {
      title: "Welcome to Kerno",
      subtitle: "Talk naturally in Persian or English. Review every action before your system acts.",
      quickCommandTitle: "Quick Command",
      quickCommandPlaceholder: "e.g. Show system info, or Find report.txt in drive D...",
      quickSend: "Open in Assistant",
      appStatus: "Application Status",
      osCard: "Operating System",
      nlpSemanticCard: "Core Intelligence (Offline)",
      coreIntelligenceTitle: "Core Intelligence (Standalone)",
      plannerLabel: "Action Planner",
      securityLabel: "Security Engine",
      localLlmCard: "Optional Local AI",
      optionalAiTitle: "Optional Local AI (GGUF / llama.cpp)",
      modelMissingNotice:
        "Local AI is optional and not installed. Kerno Core Edition is fully operational offline — you can configure a GGUF model anytime in Model Manager.",
      dismissNotice: "Dismiss",
      configureLaterBtn: "Configure Optional AI",
      runtimeLabel: "Runtime",
      modelConfiguredLabel: "Model",
      inferenceReadyLabel: "Inference",
      editionCoreBadge: "KERNO_CORE",
      editionAiBadge: "KERNO_AI_ENABLED",
      capabilitiesCard: "Registered Action Categories",
      recentHistoryTitle: "Recent Activity",
      noRecentHistory: "No commands executed yet. Try a safe read-only command in Assistant.",
      openAssistant: "Open Assistant",
      viewAllHistory: "View All History",
      warningsTitle: "Actionable Notices",
      refresh: "Refresh",
    },
    assistant: {
      title: "Assistant",
      subtitle: "Natural-language requests are interpreted, security-assessed, and previewed before execution.",
      inputPlaceholder: "Type a command in English or Persian... (Enter to send, Shift+Enter for new line)",
      send: "Send",
      sending: "Analyzing...",
      enterHint: "Enter to send · Shift+Enter for newline · Ctrl+K to focus",
      emptyTitle: "Ask Kerno to inspect or assist your system",
      emptySubtitle:
        "Every command passes through the Rust NLP/Semantic engine, Trusted Action Registry, and Security Policy before anything runs.",
      examplesLabel: "Try an example",
      examples: [
        "Show system info",
        "List running processes",
        "Find report.txt in drive D",
        "فایل‌های PDF پوشه دانلود را پیدا کن و بر اساس حجم مرتب کن.",
        "فایل report.txt را در درایو D پیدا کن",
      ],
      userLabel: "You",
      assistantLabel: "Kerno",
      intentLabel: "Intent",
      routeLabel: "Route",
      confidenceLabel: "Confidence",
      languageLabel: "Language",
      entitiesLabel: "Entities",
      stepsLabel: "Proposed Action Steps",
      riskLabel: "Risk",
      digestLabel: "Plan Digest",
      executeReadOnly: "Run Read-Only Action",
      reviewAndApprove: "Review & Approve...",
      reject: "Reject",
      cancelRunning: "Cancel Execution",
      editRequest: "Edit Request",
      copy: "Copy",
      copied: "Copied",
      clarificationTitle: "Clarification Required",
      executionSucceeded: "Execution Succeeded",
      executionFailed: "Execution Failed",
      executionRejected: "Action Rejected — Not Executed",
      executionCancelled: "Execution Cancelled",
      durationMs: "ms",
      clearSession: "Clear Session",
    },
    approval: {
      title: "Security Confirmation Required",
      destructiveWarning:
        "This operation modifies or moves system resources. Verify every target carefully before approving.",
      requestLabel: "Interpreted Request",
      intentLabel: "Detected Intent",
      actionsLabel: "Registered Action(s)",
      targetsLabel: "Target Resources",
      effectsLabel: "Expected Side Effects",
      riskLabel: "Authoritative Risk Level",
      requirementsLabel: "Requirements",
      networkRequired: "Network Access Required",
      privilegesRequired: "May Require Elevated Privileges (No Auto-Elevation)",
      offlineLocal: "Local / Offline Operation",
      bindingDigestLabel: "Single-Use SHA-256 Approval Binding",
      expiresLabel: "Approval Expires",
      approveAndExecute: "Approve & Execute",
      approving: "Executing...",
      reject: "Reject Action",
      cancel: "Cancel",
      returnToEdit: "Return to Editing",
      securityNote:
        "Verified authoritatively by the Rust Security Engine. Approval is single-use and bound to this exact plan.",
    },
    history: {
      title: "Execution History",
      subtitle: "Offline SQLite audit records and execution lifecycle events (sensitive tokens redacted).",
      searchPlaceholder: "Search requests, intents, or errors...",
      filterAll: "All Decisions",
      refresh: "Refresh",
      empty: "No matching history records found.",
      loading: "Loading SQLite history...",
      recordsTab: "Command Records",
      eventsTab: "Lifecycle Events",
      detailsTitle: "Record Details",
      selectRecordHint: "Select a record from the list to inspect full metadata, digest, and status.",
      timestamp: "Timestamp",
      request: "Redacted Request",
      intent: "Intent",
      decision: "Authorization",
      status: "Execution Status",
      risk: "Risk",
      platform: "Platform",
      digest: "Plan Digest",
      error: "Error / Notice",
    },
    models: {
      title: "Local Model Manager",
      subtitle: "Inspect, locate, and SHA-256-verify offline GGUF models and local llama.cpp runtime.",
      runtimeStatus: "Runtime State",
      llamaCliStatus: "llama.cpp CLI Binary",
      detected: "Detected",
      notDetected: "Not Installed",
      nonLlmActiveNotice:
        "Deterministic Persian/English NLP and Semantic Intent matching remain 100% available offline even without a local GGUF model.",
      noSilentDownloadNotice:
        "Kerno never bundles weights in the executable and never downloads models silently. Select and verify local GGUF artifacts explicitly.",
      configureTitle: "Local Artifact Paths",
      modelPathLabel: "Local GGUF Model File",
      llamaCliPathLabel: "Local llama-cli Executable",
      browseGguf: "Browse .gguf...",
      browseLlamaCli: "Browse Binary...",
      validateGguf: "Inspect & SHA-256 Verify",
      loadRuntime: "Load / Verify Runtime",
      unloadRuntime: "Unload Model",
      removeFromConfig: "Remove from Config (Keep File)",
      removeFromConfigHint: "Clears Kerno's configured model path without deleting your .gguf file on disk.",
      optionalAiBadge: "Optional Enhancement",
      runtimeVersionLabel: "Runtime Version",
      compatibilityLabel: "Compatibility",
      setupGuideTitle: "Adding Optional Local AI (Not Required for Core)",
      setupGuideBody:
        "Kerno Core Edition works without GGUF or llama.cpp. To enable optional local LLM reasoning for complex requests, install a compatible llama.cpp CPU binary and import a licensed Q4_K_M GGUF model (0.5B–1.7B recommended for 8 GB RAM).",
      savePaths: "Save Paths",
      clearPaths: "Clear",
      validationResultTitle: "Rust-Side GGUF Inspection Result",
      sha256Label: "SHA-256 Digest",
      architectureLabel: "Architecture",
      tensorsLabel: "Tensors",
      fileSizeLabel: "File Size",
      manifestMatchLabel: "Manifest Entry",
      catalogTitle: "Candidate Model Catalog (models.manifest.json)",
      noCatalogModels: "No manifest entries found.",
      cpuConfigTitle: "CPU Runtime Limits",
    },
    security: {
      title: "Security & Permissions",
      subtitle: "Live read-only view of the Rust Trusted Action Registry, policy limits, and security events.",
      readOnlyNotice:
        "Security policies are enforced exclusively by the Rust backend and cannot be weakened or toggled off from the UI.",
      policySummaryTitle: "Active Security Invariants",
      defaultPolicy: "Default Policy",
      privilegeEscalation: "Automatic Privilege Escalation",
      sha256Required: "Mandatory Model SHA-256 Check",
      approvalTtl: "Approval Token TTL",
      maxSteps: "Max Plan Steps",
      allowedRoots: "Configured Allowed Roots",
      allowedApps: "Allowlisted Applications",
      noneConfigured: "None configured (strict fail-closed default)",
      blocked: "Permanently Blocked",
      enforced: "Enforced",
      registryTitle: "Trusted Action Registry (19 Actions)",
      actionIdCol: "Action ID",
      riskCol: "Baseline Risk",
      authCol: "Authorization",
      flagsCol: "Flags",
      recentEventsTitle: "Recent Security Events",
      noSecurityEvents: "No security events recorded yet.",
    },
    settings: {
      title: "Settings",
      subtitle: "Preferences are validated and persisted offline in local SQLite storage.",
      savedToast: "Settings saved to local SQLite.",
      generalTitle: "General & Language",
      appearanceTitle: "Appearance",
      languageLabel: "Interface Language",
      languageEnglish: "English (LTR)",
      languagePersian: "فارسی — Persian (RTL)",
      themeLabel: "Color Theme",
      themeLight: "Light",
      themeDark: "Dark",
      themeSystem: "Follow System",
      densityLabel: "Interface Density",
      densityComfortable: "Comfortable",
      densityCompact: "Compact",
      intelligenceTitle: "Intelligence Capabilities",
      platformTitle: "Platform Summary",
      persistenceNote:
        "Only UI preferences and local model paths are stored here. Security rules are governed by validated TOML config and Rust policy.",
    },
    diagnostics: {
      title: "System Diagnostics",
      subtitle: "Live health checks from the Kerno Rust core, SQLite database, IPC bridge, and OS adapters.",
      refresh: "Refresh Diagnostics",
      coreServicesTitle: "Core Subsystem Status",
      appVersion: "Application Version",
      contractSchema: "Contract Schema",
      rustCore: "Rust Application Core",
      database: "SQLite Audit Store",
      ipcBridge: "Tauri 2 IPC Bridge",
      nlpEngine: "Bilingual NLP Engine",
      semanticEngine: "Offline Semantic Engine",
      llmRuntime: "Local LLM Runtime",
      registeredActions: "Registered Actions",
      auditRecords: "Audit Records",
      auditEvents: "Lifecycle Events",
      capabilityMatrixTitle: "Cross-Platform Capability Matrix",
      packageManagersTitle: "Detected Package Managers",
      recentErrorsTitle: "Recent Redacted Errors",
      migrationStatusTitle: "Legacy Data Migration Status",
      noErrors: "No recent execution or policy errors recorded.",
    },
    risks: {
      read_only: "Read-Only",
      low: "Low Risk",
      medium: "Medium Risk",
      high: "High Risk",
      critical: "Critical",
      forbidden: "Blocked",
    },
    decisions: {
      auto_permitted: "Auto-Permitted",
      explicitly_confirmed: "Explicitly Confirmed",
      confirmation_required: "Confirmation Required",
      clarification_required: "Clarification Required",
      denied: "Denied",
      blocked_by_policy: "Blocked by Policy",
    },
    modelStates: {
      not_installed: "Not Installed (Optional)",
      runtime_unavailable: "Runtime Unavailable",
      model_not_configured: "Model Not Configured",
      model_invalid: "Model Invalid",
      manifest_invalid: "Manifest Invalid",
      checksum_mismatch: "Checksum Mismatch",
      incompatible_version: "Incompatible Version",
      installed_not_loaded: "Verified (Not Loaded)",
      model_unloaded: "Model Unloaded",
      loading: "Loading...",
      ready: "Model Ready",
      inference_in_progress: "Inference In Progress",
      inference_failed: "Inference Failed",
      degraded: "Degraded",
      unavailable: "Unavailable",
    },
  },
  fa: {
    brandName: "کرنو",
    brandTagline: "هوش فرمان‌دهی دوزبانه و آفلاین",
    nav: {
      home: "خانه",
      assistant: "دستیار",
      history: "تاریخچه",
      models: "مدیریت مدل",
      security: "امنیت و دسترسی‌ها",
      settings: "تنظیمات",
      diagnostics: "عیب‌یابی و وضعیت",
    },
    statusBar: {
      offlineFirst: "آفلاین‌محور",
      coreReady: "هسته کرنو آماده",
      coreError: "هسته در دسترس نیست",
      modelReady: "هوش محلی اختیاری: آماده",
      modelNotInstalled: "هوش محلی اختیاری: نصب نیست",
      switchLanguage: "English",
      toggleTheme: "تغییر پوسته",
    },
    home: {
      title: "خوش آمدید به کرنو (Kerno)",
      subtitle: "به فارسی یا انگلیسی طبیعی بنویسید؛ پیش از هر اقدام سیستم، جزئیات و امنیت را بررسی کنید.",
      quickCommandTitle: "دستور سریع",
      quickCommandPlaceholder: "مثلاً: اطلاعات سیستم را نشان بده، یا فایل report.txt را در درایو D پیدا کن...",
      quickSend: "ارسال به دستیار",
      appStatus: "وضعیت برنامه",
      osCard: "سیستم‌عامل",
      nlpSemanticCard: "هوش هسته (آفلاین)",
      coreIntelligenceTitle: "هوش هسته (مستقل بدون مدل)",
      plannerLabel: "برنامه‌ریز عملیات",
      securityLabel: "موتور امنیتی",
      localLlmCard: "هوش محلی اختیاری",
      optionalAiTitle: "هوش محلی اختیاری (GGUF / llama.cpp)",
      modelMissingNotice:
        "هوش مصنوعی محلی اختیاری است و نصب نشده است. نسخه هسته کرنو به‌صورت کامل و آفلاین آماده کار است و هر زمان بخواهید می‌توانید مدل GGUF اضافه کنید.",
      dismissNotice: "بستن اعلان",
      configureLaterBtn: "تنظیم هوش محلی اختیاری",
      runtimeLabel: "موتور اجرا",
      modelConfiguredLabel: "مدل",
      inferenceReadyLabel: "استنتاج",
      editionCoreBadge: "KERNO_CORE",
      editionAiBadge: "KERNO_AI_ENABLED",
      capabilitiesCard: "اکشن‌های ثبت‌شده",
      recentHistoryTitle: "فعالیت‌های اخیر",
      noRecentHistory: "هنوز دستوری اجرا نشده است. یک دستور امن فقط‌خواندنی را در دستیار امتحان کنید.",
      openAssistant: "باز کردن دستیار",
      viewAllHistory: "مشاهده کل تاریخچه",
      warningsTitle: "اعلان‌ها و وضعیت‌های مهم",
      refresh: "بروزرسانی",
    },
    assistant: {
      title: "دستیار کرنو",
      subtitle: "درخواست‌های زبان طبیعی ابتدا تحلیل، ارزیابی امنیتی و پیش‌نمایش می‌شوند و سپس با تأیید شما اجرا می‌گردند.",
      inputPlaceholder: "دستور خود را به فارسی یا انگلیسی بنویسید... (Enter برای ارسال، Shift+Enter برای خط جدید)",
      send: "ارسال",
      sending: "در حال تحلیل...",
      enterHint: "Enter ارسال · Shift+Enter خط جدید · Ctrl+K فوکوس ورودی",
      emptyTitle: "از کرنو بخواهید سیستم شما را بررسی یا مدیریت کند",
      emptySubtitle:
        "تمامی درخواست‌ها پیش از اجرا از موتور NLP/معنایی Rust، رجیستری اکشن‌های مجاز و موتور سیاست امنیتی عبور می‌کنند.",
      examplesLabel: "نمونه دستورات",
      examples: [
        "اطلاعات سیستم را نشان بده",
        "برنامه‌هایی که الان در حال اجرا هستند را نمایش بده",
        "فایل report.txt را در درایو D پیدا کن",
        "فایل‌های PDF پوشه دانلود را پیدا کن و بر اساس حجم مرتب کن.",
        "Show system info",
      ],
      userLabel: "شما",
      assistantLabel: "کرنو",
      intentLabel: "نیت تشخیص‌داده‌شده",
      routeLabel: "مسیر پردازش",
      confidenceLabel: "اطمینان",
      languageLabel: "زبان",
      entitiesLabel: "موجودیت‌ها",
      stepsLabel: "مراحل پیشنهادی اقدام",
      riskLabel: "سطح ریسک",
      digestLabel: "هش برنامه (Plan Digest)",
      executeReadOnly: "اجرای اقدام فقط‌خواندنی",
      reviewAndApprove: "بررسی و تأیید...",
      reject: "رد کردن",
      cancelRunning: "لغو اجرا",
      editRequest: "ویرایش درخواست",
      copy: "کپی",
      copied: "کپی شد",
      clarificationTitle: "نیاز به شفاف‌سازی",
      executionSucceeded: "اجرا با موفقیت انجام شد",
      executionFailed: "اجرا با خطا مواجه شد",
      executionRejected: "اقدام رد شد — هیچ اجرایی انجام نشد",
      executionCancelled: "اجرا لغو شد",
      durationMs: "میلی‌ثانیه",
      clearSession: "پاک‌سازی گفتگو",
    },
    approval: {
      title: "نیاز به تأیید امنیتی",
      destructiveWarning:
        "این عملیات باعث تغییر یا جابه‌جایی منابع سیستم می‌شود. پیش از تأیید، تمامی مسیرها و اهداف را به‌دقت بررسی کنید.",
      requestLabel: "درخواست تفسیرشده",
      intentLabel: "نیت تشخیص‌داده‌شده",
      actionsLabel: "اکشن(های) ثبت‌شده",
      targetsLabel: "منابع هدف",
      effectsLabel: "اثرات جانبی مورد انتظار",
      riskLabel: "سطح ریسک معتبر",
      requirementsLabel: "نیازمندی‌ها",
      networkRequired: "نیازمند دسترسی شبکه",
      privilegesRequired: "ممکن است نیازمند دسترسی مدیر باشد (بدون ارتقای خودکار)",
      offlineLocal: "عملیات محلی / آفلاین",
      bindingDigestLabel: "هش یک‌بارمصرف تأییدیه (SHA-256)",
      expiresLabel: "انقضای تأییدیه",
      approveAndExecute: "تأیید و اجرا",
      approving: "در حال اجرا...",
      reject: "رد اقدام",
      cancel: "انصراف",
      returnToEdit: "بازگشت به ویرایش",
      securityNote:
        "تأییدیه منحصراً توسط موتور امنیتی Rust راستی‌آزمایی می‌شود؛ یک‌بارمصرف است و دقیقاً به همین برنامه مقید است.",
    },
    history: {
      title: "تاریخچه اجراها",
      subtitle: "رکوردهای ممیزی SQLite آفلاین و رویدادهای چرخهٔ اجرا (توکن‌های حساس سانسور شده‌اند).",
      searchPlaceholder: "جستجو در دستورات، نیت‌ها یا خطاها...",
      filterAll: "همه تصمیم‌ها",
      refresh: "بروزرسانی",
      empty: "رکوردی مطابق با فیلتر شما یافت نشد.",
      loading: "در حال بارگذاری تاریخچه SQLite...",
      recordsTab: "رکورد دستورات",
      eventsTab: "رویدادهای ممیزی",
      detailsTitle: "جزئیات رکورد",
      selectRecordHint: "یک رکورد را از فهرست انتخاب کنید تا جزئیات کامل، هش و وضعیت آن نمایش داده شود.",
      timestamp: "زمان",
      request: "درخواست (سانسور شده)",
      intent: "نیت",
      decision: "تصمیم امنیتی",
      status: "وضعیت اجرا",
      risk: "ریسک",
      platform: "پلتفرم",
      digest: "هش برنامه",
      error: "خطا / توضیح",
    },
    models: {
      title: "مدیریت مدل محلی",
      subtitle: "بررسی وضعیت، انتخاب فایل GGUF محلی و راستی‌آزمایی SHA-256 برای اجرای آفلاین llama.cpp.",
      runtimeStatus: "وضعیت موتور مدل",
      llamaCliStatus: "فایل اجرایی llama.cpp",
      detected: "یافت شد",
      notDetected: "نصب نیست",
      nonLlmActiveNotice:
        "موتور NLP قطعی فارسی/انگلیسی و موتور معنایی آفلاین حتی بدون نصب مدل محلی به‌طور کامل فعال هستند.",
      noSilentDownloadNotice:
        "کرنو هرگز فایل وزن مدل را درون برنامه بسته‌بندی یا به‌صورت پنهانی دانلود نمی‌کند. فایل GGUF محلی را صریحاً انتخاب و راستی‌آزمایی کنید.",
      configureTitle: "مسیرهای محلی مدل",
      modelPathLabel: "مسیر فایل مدل GGUF محلی",
      llamaCliPathLabel: "مسیر فایل اجرایی llama-cli",
      browseGguf: "انتخاب فایل .gguf...",
      browseLlamaCli: "انتخاب فایل اجرایی...",
      validateGguf: "بررسی هدر و SHA-256",
      loadRuntime: "بارگذاری و راستی‌آزمایی موتور",
      unloadRuntime: "تخلیه مدل",
      removeFromConfig: "حذف از تنظیمات (حفظ فایل)",
      removeFromConfigHint: "مسیر مدل را از تنظیمات کرنو پاک می‌کند بدون آنکه فایل .gguf شما از دیسک حذف شود.",
      optionalAiBadge: "قابلیت اختیاری",
      runtimeVersionLabel: "نسخه موتور اجرا",
      compatibilityLabel: "وضعیت سازگاری",
      setupGuideTitle: "افزودن هوش محلی اختیاری (برای هسته الزامی نیست)",
      setupGuideBody:
        "نسخه هسته کرنو بدون نیاز به GGUF یا llama.cpp کار می‌کند. برای فعال‌سازی استدلال محلی جهت درخواست‌های پیچیده‌تر، فایل اجرایی سازگار llama.cpp و یک مدل GGUF معتبر (مثلاً Q4_K_M با ۰.۵ تا ۱.۷ میلیارد پارامتر برای رم ۸ گیگابایت) انتخاب کنید.",
      savePaths: "ذخیره مسیرها",
      clearPaths: "پاک کردن",
      validationResultTitle: "نتیجه بررسی فایل GGUF در هسته Rust",
      sha256Label: "هش SHA-256",
      architectureLabel: "معماری",
      tensorsLabel: "تعداد تنسورها",
      fileSizeLabel: "حجم فایل",
      manifestMatchLabel: "تطابق با مانیفست",
      catalogTitle: "فهرست مدل‌های کاندید (models.manifest.json)",
      noCatalogModels: "مدلی در مانیفست ثبت نشده است.",
      cpuConfigTitle: "محدودیت‌های پردازش CPU",
    },
    security: {
      title: "امنیت و دسترسی‌ها",
      subtitle: "نمای فقط‌خواندنی از رجیستری اکشن‌های مجاز Rust، محدودیت‌های سیاست و رویدادهای امنیتی.",
      readOnlyNotice:
        "سیاست‌های امنیتی منحصراً در هسته Rust اعمال می‌شوند و از رابط کاربری قابل تضعیف یا غیرفعال‌سازی نیستند.",
      policySummaryTitle: "اصول امنیتی فعال",
      defaultPolicy: "سیاست پیش‌فرض",
      privilegeEscalation: "ارتقای خودکار دسترسی مدیر",
      sha256Required: "راستی‌آزمایی اجباری SHA-256 مدل",
      approvalTtl: "مدت اعتبار تأییدیه",
      maxSteps: "حداکثر مراحل برنامه",
      allowedRoots: "مسیرهای مجاز پیکربندی‌شده",
      allowedApps: "برنامه‌های مجاز (Allowlist)",
      noneConfigured: "موردی تنظیم نشده (پیش‌فرض سخت‌گیرانه)",
      blocked: "به‌طور دائمی مسدود",
      enforced: "اجباری و فعال",
      registryTitle: "رجیستری اکشن‌های مجاز (۱۹ اکشن)",
      actionIdCol: "شناسه اکشن",
      riskCol: "ریسک پایه",
      authCol: "سطح مجوز",
      flagsCol: "ویژگی‌ها",
      recentEventsTitle: "رویدادهای امنیتی اخیر",
      noSecurityEvents: "هنوز رویداد امنیتی ثبت نشده است.",
    },
    settings: {
      title: "تنظیمات",
      subtitle: "ترجیحات کاربری اعتبارسنجی شده و به‌صورت آفلاین در پایگاه‌داده محلی SQLite ذخیره می‌شوند.",
      savedToast: "تنظیمات در SQLite محلی ذخیره شد.",
      generalTitle: "عمومی و زبان",
      appearanceTitle: "ظاهر برنامه",
      languageLabel: "زبان رابط کاربری",
      languageEnglish: "English (چپ‌به‌راست)",
      languagePersian: "فارسی (راست‌به‌چپ)",
      themeLabel: "پوسته رنگی",
      themeLight: "روشن",
      themeDark: "تیره",
      themeSystem: "هماهنگ با سیستم",
      densityLabel: "تراکم چیدمان",
      densityComfortable: "راحت",
      densityCompact: "فشرده",
      intelligenceTitle: "قابلیت‌های هوشمند",
      platformTitle: "خلاصه پلتفرم",
      persistenceNote:
        "تنها ترجیحات رابط کاربری و مسیرهای مدل محلی در اینجا ذخیره می‌شوند. قوانین امنیتی تابع پیکربندی TOML و هسته Rust هستند.",
    },
    diagnostics: {
      title: "عیب‌یابی و وضعیت سیستم",
      subtitle: "گزارش زنده از هسته Rust کرنو، پایگاه‌داده SQLite، پل IPC و آداپتورهای سیستم‌عامل.",
      refresh: "بروزرسانی گزارش",
      coreServicesTitle: "وضعیت زیرسیستم‌های اصلی",
      appVersion: "نسخه برنامه",
      contractSchema: "نسخه قرارداد",
      rustCore: "هسته Rust برنامه",
      database: "پایگاه‌داده SQLite",
      ipcBridge: "پل IPC تیوری ۲",
      nlpEngine: "موتور NLP دوزبانه",
      semanticEngine: "موتور معنایی آفلاین",
      llmRuntime: "موتور مدل محلی",
      registeredActions: "اکشن‌های ثبت‌شده",
      auditRecords: "رکوردهای تاریخچه",
      auditEvents: "رویدادهای ممیزی",
      capabilityMatrixTitle: "ماتریس قابلیت‌های چندپلتفرمی",
      packageManagersTitle: "مدیر بسته‌های شناسایی‌شده",
      recentErrorsTitle: "خطاهای اخیر (سانسور شده)",
      migrationStatusTitle: "وضعیت مهاجرت داده‌های نسخه قبلی",
      noErrors: "خطای اجرایی یا امنیتی اخیری ثبت نشده است.",
    },
    risks: {
      read_only: "فقط‌خواندنی",
      low: "ریسک پایین",
      medium: "ریسک متوسط",
      high: "ریسک بالا",
      critical: "بحرانی",
      forbidden: "مسدود",
    },
    decisions: {
      auto_permitted: "مجاز خودکار",
      explicitly_confirmed: "تأیید صریح کاربر",
      confirmation_required: "نیازمند تأیید",
      clarification_required: "نیازمند شفاف‌سازی",
      denied: "رد شده",
      blocked_by_policy: "مسدود توسط سیاست",
    },
    modelStates: {
      not_installed: "نصب نشده (اختیاری)",
      runtime_unavailable: "موتور اجرا یافت نشد",
      model_not_configured: "مدل تنظیم نشده",
      model_invalid: "مدل نامعتبر",
      manifest_invalid: "مانیفست نامعتبر",
      checksum_mismatch: "عدم تطابق هش",
      incompatible_version: "نسخه ناسازگار",
      installed_not_loaded: "تأیید شده (بارگذاری نشده)",
      model_unloaded: "مدل تخلیه شده",
      loading: "در حال بارگذاری...",
      ready: "مدل آماده",
      inference_in_progress: "در حال استنتاج...",
      inference_failed: "خطا در استنتاج",
      degraded: "محدود",
      unavailable: "در دسترس نیست",
    },
  },
};

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0 B";
  }
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  return `${value.toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
}
