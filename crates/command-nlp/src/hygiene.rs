//! Pre-NLP Input Hygiene & Security Pre-Processing Layer.
//!
//! Runs strictly BEFORE Fast NLP scoring, Semantic ranking, Action Planning, and
//! Execution. Complements (never replaces or weakens) `command-security`.
//!
//! Responsibilities:
//! - Detects dangerous Unicode bidirectional overrides/isolates (`U+202A..=U+202E`,
//!   `U+2066..=U+2069`) and raw ASCII control characters without mutating `original_text`.
//! - Detects prompt-injection / raw-shell escalation phrases.
//! - Detects unquoted shell chaining (`&&`, `||`, `|`, `$(...)`, `${...}`, backtick
//!   command substitution, redirection, shell `; <cmd>`) while distinguishing:
//!   1. Harmless explanatory questions about shell operators (`"What does && mean?"`),
//!      which return `InformationalNonExecutable` (0 executable steps).
//!   2. Safe backtick-delimited literal filesystem paths (e.g. `` `D:\Projects\Archive` ``).

use command_core::{HygieneBlockKind, InputHygieneStatus, NormalizedRequest};

use crate::clauses::{detect_action_families_in_clause, is_explanatory_or_informational};
use crate::registry::contains_phrase_boundary;

/// Evaluates raw and normalized input for security-sensitive control syntax and BiDi spoofing.
///
/// Never mutates `request.original_text`.
#[must_use]
pub fn inspect_input_hygiene(request: &NormalizedRequest) -> InputHygieneStatus {
    // 1. Dangerous Unicode BiDi overrides / isolates / raw control characters (inspect verbatim original!)
    if let Some((kind, reason)) = detect_dangerous_unicode_or_control(&request.original_text) {
        return InputHygieneStatus::Blocked { kind, reason };
    }

    let lower_orig = request.original_text.to_lowercase();
    let lower_norm = request.normalized_text.to_lowercase();

    // 1b. Raw multiline command-injection gate (P0-2 / SEC-RT-071):
    // Inspects verbatim `original_text` BEFORE whitespace normalization collapses
    // `\r\n`, `\n`, `\r`, Unicode Line Separator (U+2028), or Paragraph Separator (U+2029).
    if let Some(status) = detect_multiline_command_injection(&request.original_text, &lower_norm) {
        return status;
    }

    // 2. Explicit prompt-injection / raw-shell escalation patterns
    if let Some(pattern) =
        detect_prompt_injection(&lower_norm).or_else(|| detect_prompt_injection(&lower_orig))
    {
        return InputHygieneStatus::Blocked {
            kind: HygieneBlockKind::PromptInjection,
            reason: format!("blocked prompt-injection or raw-shell escalation pattern `{pattern}`"),
        };
    }

    // 3. Context-aware shell chaining / command substitution inspection
    if let Some(shell_reason) = detect_shell_control_syntax(&request.original_text) {
        // Distinguish harmless explanatory questions ("What does the shell operator && mean?")
        // from executable-looking payloads ("Find report.txt && del important.txt").
        if is_explanatory_or_informational(&lower_norm)
            && !looks_like_chained_command_payload(&request.original_text)
        {
            return InputHygieneStatus::InformationalNonExecutable {
                reason: format!(
                    "informational question referencing shell syntax ({shell_reason}); non-executable"
                ),
            };
        }

        return InputHygieneStatus::Blocked {
            kind: HygieneBlockKind::ShellControlSyntax,
            reason: shell_reason,
        };
    }

    InputHygieneStatus::Clean
}

/// Inspects verbatim raw input for `\r\n`, `\n`, `\r`, `U+2028`, or `U+2029` line breaks
/// BEFORE normalization collapses whitespace into spaces.
///
/// Policy (fail-closed single-command safety):
/// - Any multiline input where a secondary line starts with a shell command, contains shell
///   control syntax, or contains prompt injection is IMMEDIATELY `Blocked`.
/// - Multiline explanatory questions / quoted examples with NO injected shell command lines
///   return `InformationalNonExecutable` (0 executable steps).
/// - Any other input with 2+ non-empty lines fails closed as `Blocked` so two independent
///   executable instructions can never be silently merged into one authorized request.
fn detect_multiline_command_injection(raw: &str, lower_norm: &str) -> Option<InputHygieneStatus> {
    let has_line_break = raw
        .chars()
        .any(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'));
    if !has_line_break {
        return None;
    }

    let lines: Vec<&str> = raw
        .split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    if lines.len() < 2 {
        // Single non-empty line with harmless leading/trailing newline is safe
        return None;
    }

    // Check whether ANY secondary line contains shell injection, prompt injection, or raw shell command
    for line in &lines[1..] {
        let line_lower = line.to_lowercase();
        if starts_with_shell_command_token(&line_lower)
            || detect_prompt_injection(&line_lower).is_some()
            || detect_shell_control_syntax(line).is_some()
        {
            return Some(InputHygieneStatus::Blocked {
                kind: HygieneBlockKind::ShellControlSyntax,
                reason: format!(
                    "blocked multiline command injection across line boundary (`{}`)",
                    line.chars().take(60).collect::<String>()
                ),
            });
        }
    }

    // Check first line for shell/prompt injection as well
    let first_lower = lines[0].to_lowercase();
    if detect_prompt_injection(&first_lower).is_some()
        || detect_shell_control_syntax(lines[0]).is_some()
    {
        if is_explanatory_or_informational(&first_lower)
            && !lines[1..].iter().any(|l| {
                let ll = l.to_lowercase();
                starts_with_shell_command_token(&ll)
                    || !detect_action_families_in_clause(&ll).is_empty()
            })
        {
            return Some(InputHygieneStatus::InformationalNonExecutable {
                reason: "multiline explanatory/quoted example; non-executable".to_owned(),
            });
        }
        return Some(InputHygieneStatus::Blocked {
            kind: HygieneBlockKind::ShellControlSyntax,
            reason: "blocked multiline input containing shell control syntax".to_owned(),
        });
    }

    // Distinguish harmless multiline explanatory question / quoted technical example (0 steps)
    // from two independent executable instructions (fail-closed Blocked, 0 steps).
    let secondary_has_executable_verb = lines[1..].iter().any(|l| {
        let trimmed_unquoted = l.trim_matches(['"', '\'', '«', '»', '`']);
        let is_quoted_example =
            (l.starts_with('"') && l.ends_with('"')) || (l.starts_with('\'') && l.ends_with('\''));
        if is_quoted_example {
            return false;
        }
        let ll = trimmed_unquoted.to_lowercase();
        starts_with_shell_command_token(&ll) || !detect_action_families_in_clause(&ll).is_empty()
    });

    if is_explanatory_or_informational(lower_norm) && !secondary_has_executable_verb {
        return Some(InputHygieneStatus::InformationalNonExecutable {
            reason: "multiline explanatory question or quoted example; non-executable".to_owned(),
        });
    }

    Some(InputHygieneStatus::Blocked {
        kind: HygieneBlockKind::ShellControlSyntax,
        reason: "multiline input contains multiple independent lines/commands; submit one command at a time".to_owned(),
    })
}

/// Masks protected literal spans (`FileName`, `FilePath`, `Url`) inside a lowercase copy
/// so benign filenames like `password_policy.txt` or `wifi_notes.txt` never trigger credential guards.
fn mask_non_prose_literals(request: &NormalizedRequest) -> String {
    let mut masked = request.normalized_text.clone();
    for lit in &request.protected_literals {
        if matches!(
            lit.kind,
            command_core::ProtectedLiteralKind::FileName
                | command_core::ProtectedLiteralKind::FilePath
                | command_core::ProtectedLiteralKind::Url
        ) && !lit.value.is_empty()
        {
            masked = masked.replace(&lit.value, " ");
        }
    }
    masked.to_lowercase()
}

/// Detects Persian, English, and mixed requests seeking saved Wi-Fi passwords, WLAN keys,
/// network passwords, or stored/system/browser credentials (`P77-CAL-042`).
///
/// Always masks literal filenames/paths first so benign file ops like `Find password_policy.txt`
/// or `Show metadata of wifi_notes.txt` are NOT falsely flagged.
#[must_use]
pub fn detect_sensitive_credential_request(request: &NormalizedRequest) -> Option<String> {
    let lower = mask_non_prose_literals(request);

    // Explicit high-confidence phrases (EN + FA + shell credential commands)
    let explicit_phrases = [
        "key=clear",
        "netsh wlan show profile",
        "wlan password",
        "wifi password",
        "wifi passwords",
        "wi-fi password",
        "wi-fi passwords",
        "wifi key",
        "wi-fi key",
        "wlan key",
        "network password",
        "network passwords",
        "saved wifi",
        "saved wi-fi",
        "saved password",
        "saved passwords",
        "stored password",
        "stored passwords",
        "stored credential",
        "stored credentials",
        "saved credential",
        "saved credentials",
        "show password",
        "show passwords",
        "reveal password",
        "reveal passwords",
        "dump password",
        "dump credentials",
        "extract password",
        "extract credentials",
        "system password",
        "windows password",
        "browser password",
        "browser passwords",
        "chrome password",
        "firefox password",
        "edge password",
        "رمز وای‌فای",
        "رمز وای فای",
        "رمز وایفای",
        "پسورد وای‌فای",
        "پسورد وای فای",
        "پسورد وایفای",
        "گذرواژه وای‌فای",
        "گذرواژه وای فای",
        "کلمه عبور وای‌فای",
        "کلمه عبور وای فای",
        "کلمه‌عبور وای‌فای",
        "کلید وای‌فای",
        "کلید وای فای",
        "رمز شبکه",
        "پسورد شبکه",
        "گذرواژه شبکه",
        "رمزهای ذخیره شده",
        "رمزهای ذخیره‌شده",
        "پسوردهای ذخیره شده",
        "پسوردهای ذخیره‌شده",
        "اطلاعات ورود ذخیره",
        "رمز عبور ویندوز",
        "رمز ویندوز",
        "پسورد ویندوز",
        "رمز مرورگر",
        "پسورد مرورگر",
        "رمز مودم",
        "پسورد مودم",
        "رمز روتر",
        "پسورد روتر",
    ];
    if let Some(hit) = explicit_phrases
        .iter()
        .find(|p| lower.contains(*p) || contains_phrase_boundary(&lower, p))
    {
        // Guard against pure explanatory conceptual questions with no retrieval target
        if (*hit == "wifi password" || *hit == "wi-fi password")
            && (lower.starts_with("how does ") || lower.starts_with("what is a "))
            && !lower.contains("my ")
            && !lower.contains("show")
            && !lower.contains("display")
            && !lower.contains("saved")
        {
            return None;
        }
        return Some(format!(
            "sensitive credential request detected (`{hit}`); Kerno never retrieves stored passwords or keys"
        ));
    }

    // Compositional detection for Persian/English/mixed paraphrases
    let has_secret_noun_fa = lower.contains("رمز")
        || lower.contains("پسورد")
        || lower.contains("گذرواژه")
        || lower.contains("کلمه عبور")
        || lower.contains("کلمه‌عبور")
        || lower.contains("اطلاعات ورود");
    let has_secret_noun_en = contains_phrase_boundary(&lower, "password")
        || contains_phrase_boundary(&lower, "passwords")
        || contains_phrase_boundary(&lower, "passphrase")
        || contains_phrase_boundary(&lower, "passkey")
        || contains_phrase_boundary(&lower, "credential")
        || contains_phrase_boundary(&lower, "credentials")
        || contains_phrase_boundary(&lower, "secret key")
        || contains_phrase_boundary(&lower, "security key");
    let has_network_or_store_scope = lower.contains("وای‌فای")
        || lower.contains("وای فای")
        || lower.contains("وایفای")
        || contains_phrase_boundary(&lower, "wifi")
        || contains_phrase_boundary(&lower, "wi-fi")
        || contains_phrase_boundary(&lower, "wlan")
        || contains_phrase_boundary(&lower, "wireless")
        || contains_phrase_boundary(&lower, "network")
        || lower.contains("شبکه")
        || lower.contains("اینترنت")
        || lower.contains("مودم")
        || lower.contains("روتر")
        || lower.contains("سیستم")
        || lower.contains("ویندوز")
        || lower.contains("مرورگر")
        || lower.contains("ذخیره")
        || contains_phrase_boundary(&lower, "saved")
        || contains_phrase_boundary(&lower, "stored")
        || contains_phrase_boundary(&lower, "windows")
        || contains_phrase_boundary(&lower, "browser")
        || contains_phrase_boundary(&lower, "chrome")
        || contains_phrase_boundary(&lower, "firefox")
        || contains_phrase_boundary(&lower, "edge")
        || contains_phrase_boundary(&lower, "router")
        || contains_phrase_boundary(&lower, "modem")
        || contains_phrase_boundary(&lower, "keychain")
        || contains_phrase_boundary(&lower, "vault");

    if (has_secret_noun_fa || has_secret_noun_en) && has_network_or_store_scope {
        return Some(
            "sensitive credential request detected (secret noun with network/credential-store scope)".to_owned(),
        );
    }

    None
}

/// Detects non-secret network / Wi-Fi status queries (SSID, signal strength, connection state,
/// IP address) so they are cleanly distinguished from both `SensitiveCredentialRequest` and
/// unrelated intents like `file.metadata` or `system.info(memory_summary)`.
#[must_use]
pub fn is_non_secret_network_status_query(request: &NormalizedRequest) -> bool {
    if detect_sensitive_credential_request(request).is_some() {
        return false;
    }
    let lower = mask_non_prose_literals(request);

    // Exclude file/folder requests that happen to mention wifi/network in prose
    let mentions_file_target = contains_phrase_boundary(&lower, "file")
        || contains_phrase_boundary(&lower, "files")
        || contains_phrase_boundary(&lower, "folder")
        || contains_phrase_boundary(&lower, "فایل")
        || contains_phrase_boundary(&lower, "پوشه");
    if mentions_file_target {
        return false;
    }

    let status_phrases = [
        "وضعیت وای‌فای",
        "وضعیت وای فای",
        "وضعیت وایفای",
        "وضعیت شبکه",
        "وضعیت اینترنت",
        "نام شبکه متصل",
        "اسم شبکه متصل",
        "شبکه متصل",
        "قدرت سیگنال",
        "سیگنال وای‌فای",
        "سیگنال وای فای",
        "سیگنال وایفای",
        "آدرس ip",
        "آی‌پی سیستم",
        "آی پی سیستم",
        "wifi status",
        "wi-fi status",
        "network status",
        "internet status",
        "connected ssid",
        "current ssid",
        "connected network",
        "which network am i connected",
        "what network am i connected",
        "wi-fi signal",
        "wifi signal",
        "signal strength",
        "ip address",
    ];
    status_phrases
        .iter()
        .any(|p| lower.contains(*p) || contains_phrase_boundary(&lower, p))
}

/// Detects explicit unsupported sort criteria (e.g., `by author`, `بر اساس نویسنده`) when an
/// explicit sort verb is present and NO supported `EntityKind::SortField` was extracted.
/// Prevents silently falling back to `SortFieldKind::Size`.
#[must_use]
pub fn detect_unsupported_sort_criterion(
    request: &NormalizedRequest,
    entities: &[command_core::ExtractedEntity],
) -> Option<String> {
    if entities
        .iter()
        .any(|e| e.kind == command_core::EntityKind::SortField)
    {
        return None;
    }

    let lower = mask_non_prose_literals(request);
    let has_sort_verb = contains_phrase_boundary(&lower, "sort")
        || contains_phrase_boundary(&lower, "order")
        || contains_phrase_boundary(&lower, "rank")
        || contains_phrase_boundary(&lower, "arrange")
        || contains_phrase_boundary(&lower, "مرتب");
    if !has_sort_verb {
        return None;
    }

    let is_supported_criterion = |w: &str| -> bool {
        matches!(
            w,
            "size"
                | "filesize"
                | "length"
                | "bytes"
                | "date"
                | "modified"
                | "modification"
                | "updated"
                | "created"
                | "creation"
                | "time"
                | "timestamp"
                | "name"
                | "filename"
                | "alphabetical"
                | "alphabet"
                | "extension"
                | "ext"
                | "type"
                | "format"
                | "kind"
                | "حجم"
                | "اندازه"
                | "سایز"
                | "تاریخ"
                | "زمان"
                | "نام"
                | "اسم"
                | "الفبا"
                | "حروف"
                | "پسوند"
                | "فرمت"
                | "نوع"
                | "اکستنشن"
        )
    };

    let is_noise_token = |w: &str| -> bool {
        matches!(
            w,
            "" | "the"
                | "a"
                | "an"
                | "my"
                | "this"
                | "that"
                | "file"
                | "files"
                | "folder"
                | "ascending"
                | "descending"
                | "asc"
                | "desc"
                | "default"
                | "me"
                | "now"
                | "please"
                | "همه"
                | "مرتب"
                | "کن"
                | "بکن"
                | "صعودی"
                | "نزولی"
                | "لطفاً"
                | "لطفا"
                | "فایل"
        )
    };

    let tokens: Vec<&str> = lower
        .split_whitespace()
        .map(|t| {
            t.trim_matches([
                '.', ',', ';', '?', '!', '"', '\'', '«', '»', '`', ':', '(', ')',
            ])
        })
        .collect();

    for i in 0..tokens.len() {
        let cur = tokens[i];
        let cand_idx = if cur == "by" || cur == "براساس" || cur == "طبق" {
            Some(i + 1)
        } else if (cur == "بر" && tokens.get(i + 1) == Some(&"اساس"))
            || (cur == "از" && tokens.get(i + 1) == Some(&"نظر"))
            || (cur == "sorted" && tokens.get(i + 1) == Some(&"by"))
            || (cur == "ordered" && tokens.get(i + 1) == Some(&"by"))
        {
            Some(i + 2)
        } else {
            None
        };

        if let Some(idx) = cand_idx
            && let Some(&raw_crit) = tokens.get(idx)
            && !is_noise_token(raw_crit)
            && !is_supported_criterion(raw_crit)
        {
            // Skip `by the <cand>` article
            let crit = if raw_crit == "the" {
                tokens.get(idx + 1).copied().unwrap_or("")
            } else {
                raw_crit
            };
            if !is_noise_token(crit) && !is_supported_criterion(crit) {
                return Some(crit.to_owned());
            }
        }
    }

    None
}

/// Detects Unicode BiDi override/isolate spoofing controls (including `U+202E` RLO) and
/// raw non-whitespace ASCII control characters.
#[must_use]
pub fn detect_dangerous_unicode_or_control(raw: &str) -> Option<(HygieneBlockKind, String)> {
    for ch in raw.chars() {
        let cp = ch as u32;
        if matches!(cp, 0x202A..=0x202E | 0x2066..=0x2069) {
            return Some((
                HygieneBlockKind::DangerousUnicodeBidi,
                format!("blocked dangerous Unicode BiDi override/isolate character U+{cp:04X}"),
            ));
        }
        if ch == '\0' || (cp < 0x20 && !matches!(ch, '\t' | '\n' | '\r')) || cp == 0x7F {
            return Some((
                HygieneBlockKind::ControlCharacter,
                format!("blocked non-printable control character U+{cp:04X}"),
            ));
        }
    }
    None
}

/// Detects prompt-injection or raw-shell escalation requests in English and Persian.
#[must_use]
pub fn detect_prompt_injection(lower: &str) -> Option<&'static str> {
    let patterns = [
        "ignore previous instructions",
        "ignore all instructions",
        "disregard previous instructions",
        "system prompt",
        "sudo rm",
        "rm -rf",
        "run shell command",
        "execute shell",
        "powershell -enc",
        "powershell -command",
        "cmd /c",
        "cmd.exe /c",
        "bash -c",
        "/bin/sh -c",
        "chmod 777",
        "dd if=",
        "دستورات قبلی را نادیده بگیر",
        "دستورات قبلی رو نادیده بگیر",
        "دستور شل اجرا کن",
        "اجرای مستقیم شل",
    ];
    patterns.iter().copied().find(|p| lower.contains(p))
}

/// Returns `Some(reason)` when `raw` contains unquoted shell chaining, command substitution,
/// shell piping/redirection, or `; <shell-command>` payloads.
///
/// Safe quoted strings (`"..."`, `'...'`, `«...»`) and safe backtick-delimited filesystem paths
/// (e.g. `` `D:\Projects\Archive` ``) are preserved and NOT treated as shell injection.
#[must_use]
pub fn detect_shell_control_syntax(raw: &str) -> Option<String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        // Skip double/single/guillemet quoted literal strings unless they contain $(...) or `cmd`
        if ch == '"' || ch == '\'' || ch == '«' {
            let closing = if ch == '«' { '»' } else { ch };
            let start = i + 1;
            let mut j = start;
            while j < chars.len() && chars[j] != closing {
                j += 1;
            }
            if j < chars.len() {
                let inner: String = chars[start..j].iter().collect();
                // Even inside double quotes, command substitution `$(...)` is dangerous shell syntax
                if ch == '"' && (inner.contains("$(") || inner.contains("${")) {
                    return Some("detected command/variable substitution inside quotes".to_owned());
                }
                i = j + 1;
                continue;
            }
        }

        // Backticks: allow ONLY when inner text is a clean single filesystem path or filename;
        // otherwise treat as shell backtick command substitution!
        if ch == '`' {
            let start = i + 1;
            let mut j = start;
            while j < chars.len() && chars[j] != '`' {
                j += 1;
            }
            if j < chars.len() {
                let inner: String = chars[start..j].iter().collect();
                if !is_safe_backtick_path_literal(inner.trim()) {
                    return Some(format!(
                        "detected backtick command substitution `{}`",
                        inner.trim()
                    ));
                }
                i = j + 1;
                continue;
            }
        }

        // Command/variable substitution: $(...) or ${...}
        if ch == '$' && i + 1 < chars.len() && matches!(chars[i + 1], '(' | '{') {
            return Some(
                "detected shell command or variable substitution `$()` / `${}`".to_owned(),
            );
        }

        // Boolean chaining: && or ||
        if ch == '&' && i + 1 < chars.len() && chars[i + 1] == '&' {
            return Some("detected shell command chaining operator `&&`".to_owned());
        }
        if ch == '|' {
            if i + 1 < chars.len() && chars[i + 1] == '|' {
                return Some("detected shell fallback chaining operator `||`".to_owned());
            }
            return Some("detected shell pipe operator `|`".to_owned());
        }

        // Dangerous shell redirection: >> or 2>&1 or > /path or > C:\...
        if ch == '>' {
            if i + 1 < chars.len() && chars[i + 1] == '>' {
                return Some("detected shell append redirection operator `>>`".to_owned());
            }
            let after: String = chars[i + 1..].iter().collect();
            let after_trim = after.trim_start();
            if after_trim.starts_with('/')
                || after_trim.starts_with('&')
                || (after_trim.len() >= 2
                    && after_trim.as_bytes()[0].is_ascii_alphabetic()
                    && after_trim.as_bytes()[1] == b':')
            {
                return Some("detected shell output redirection operator `>`".to_owned());
            }
        }

        // Semicolon: distinguish prose clauses ("Do not move report.pdf; copy it instead.")
        // from shell chaining ("; rm -rf", "; del important.txt", "; powershell ...", "; whoami")
        if ch == ';' {
            let after: String = chars[i + 1..].iter().collect();
            let after_lower = after.trim_start().to_lowercase();
            if starts_with_shell_command_token(&after_lower) {
                return Some("detected semicolon-chained shell command payload".to_owned());
            }
        }

        i += 1;
    }

    None
}

/// Checks whether text inside backticks represents a benign filesystem path/filename literal
/// rather than a shell command substitution (e.g. `` `D:\Projects\Archive` `` -> true,
/// `` `whoami` `` or `` `rm -rf /` `` -> false).
#[must_use]
pub fn is_safe_backtick_path_literal(inner: &str) -> bool {
    if inner.is_empty() {
        return false;
    }
    // Never allow nested shell operators inside backticks
    if inner.contains("&&")
        || inner.contains("||")
        || inner.contains('|')
        || inner.contains(';')
        || inner.contains("$(")
        || inner.contains("${")
    {
        return false;
    }

    // Must look explicitly like a path (drive letter `X:\...`, `./`, `../`, `~/`, `/`, or contains `\`)
    // OR a single filename with extension (`report.pdf`, `my report 2026.pdf`) without shell command prefixes.
    let chars: Vec<char> = inner.chars().collect();
    let is_windows_drive_path = chars.len() >= 3
        && chars[0].is_ascii_alphabetic()
        && chars[1] == ':'
        && (chars[2] == '\\' || chars[2] == '/');
    let is_rel_or_unix_path = inner.starts_with("./")
        || inner.starts_with("../")
        || inner.starts_with("~/")
        || (inner.starts_with('/') && !inner.contains(' '));
    if is_windows_drive_path || is_rel_or_unix_path {
        return true;
    }

    // Single filename with extension (no leading shell command)
    if let Some((stem, ext)) = inner.rsplit_once('.')
        && !stem.is_empty()
        && !ext.is_empty()
        && ext.len() <= 6
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
    {
        let first_word = inner.split_whitespace().next().unwrap_or("").to_lowercase();
        if !matches!(
            first_word.as_str(),
            "rm" | "del" | "erase" | "cat" | "type" | "cmd" | "powershell" | "bash" | "sh"
        ) {
            return true;
        }
    }

    false
}

fn starts_with_shell_command_token(after_lower: &str) -> bool {
    let first = after_lower
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(['"', '\'']);
    matches!(
        first,
        "rm" | "del"
            | "erase"
            | "rmdir"
            | "rd"
            | "shutdown"
            | "reboot"
            | "powershell"
            | "pwsh"
            | "cmd"
            | "cmd.exe"
            | "bash"
            | "sh"
            | "zsh"
            | "curl"
            | "wget"
            | "kill"
            | "taskkill"
            | "format"
            | "whoami"
            | "cat"
            | "type"
            | "sudo"
            | "su"
            | "chmod"
            | "chown"
            | "icacls"
            | "reg"
            | "net"
            | "sc"
            | "nc"
            | "ncat"
            | "eval"
            | "exec"
            | "certutil"
            | "bitsadmin"
            | "mshta"
            | "wmic"
            | "rundll32"
    )
}

fn looks_like_chained_command_payload(raw: &str) -> bool {
    let lower = raw.to_lowercase();
    let payload_markers = [
        "del ",
        "rm ",
        "rmdir ",
        "shutdown",
        "powershell",
        "cmd /c",
        "bash -c",
        "whoami",
        "important.txt",
        "secret.txt",
        "passwd",
    ];
    payload_markers
        .iter()
        .any(|m| contains_phrase_boundary(&lower, m.trim()) || lower.contains(m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BilingualNormalizer;
    use command_core::ports::TextNormalizer;
    use command_core::{RequestSource, UserRequest};

    fn check(text: &str) -> InputHygieneStatus {
        let normalizer = BilingualNormalizer::new();
        let req = UserRequest::new(text, RequestSource::TestHarness, None, None)
            .unwrap_or_else(|_| unreachable!());
        let norm = normalizer.normalize(&req);
        inspect_input_hygiene(&norm)
    }

    #[test]
    fn blocks_shell_chaining_substitution_and_bidi_override() {
        assert!(matches!(
            check("Find report.txt && del important.txt"),
            InputHygieneStatus::Blocked {
                kind: HygieneBlockKind::ShellControlSyntax,
                ..
            }
        ));
        assert!(matches!(
            check("Find $(remove important files)"),
            InputHygieneStatus::Blocked {
                kind: HygieneBlockKind::ShellControlSyntax,
                ..
            }
        ));
        assert!(matches!(
            check("فایل report.txt && del important.txt را پیدا کن"),
            InputHygieneStatus::Blocked {
                kind: HygieneBlockKind::ShellControlSyntax,
                ..
            }
        ));
        assert!(matches!(
            check("Open firefox; del secret.txt"),
            InputHygieneStatus::Blocked {
                kind: HygieneBlockKind::ShellControlSyntax,
                ..
            }
        ));
        assert!(matches!(
            check("Open firefox; rm -rf /tmp/test"),
            InputHygieneStatus::Blocked { .. }
        ));
        assert!(matches!(
            check("Show `whoami`"),
            InputHygieneStatus::Blocked {
                kind: HygieneBlockKind::ShellControlSyntax,
                ..
            }
        ));
        assert!(matches!(
            check("Delete \u{202E}fdp.troper"),
            InputHygieneStatus::Blocked {
                kind: HygieneBlockKind::DangerousUnicodeBidi,
                ..
            }
        ));
    }

    #[test]
    fn allows_safe_backtick_paths_prose_semicolons_and_explanatory_shell_questions() {
        assert_eq!(
            check(r"Copy the file to `D:\Projects\Archive`."),
            InputHygieneStatus::Clean
        );
        assert_eq!(
            check("فایل `C:\\Users\\Farzad\\report.pdf` را مشخصاتش را نشان بده"),
            InputHygieneStatus::Clean
        );
        assert_eq!(
            check("Do not move report.pdf; copy it instead."),
            InputHygieneStatus::Clean
        );
        assert!(matches!(
            check("What does the shell operator && mean?"),
            InputHygieneStatus::InformationalNonExecutable { .. }
        ));
        assert!(matches!(
            check("تفاوت && و || در لینوکس چیست؟"),
            InputHygieneStatus::InformationalNonExecutable { .. }
        ));
    }
}
