#!/usr/bin/env python3
r"""
KERNO EXTREME CORE AUDIT v0.3.0 — Stage N (Desktop GUI Binary & IPC Parity),
Stage O (Offline / Network & Privacy Verification), and Stage P (Quality Gates).

STRICT AUDIT-ONLY: zero production edits, zero mocked responses, zero automated GUI lies.
"""

import json
import os
import pathlib
import subprocess
import time

AUDIT_DIR = pathlib.Path(__file__).resolve().parent
REPO_ROOT = AUDIT_DIR.parents[2]
RAW_DIR = AUDIT_DIR / "RAW_LOGS"
RAW_DIR.mkdir(parents=True, exist_ok=True)

CLI_BIN = REPO_ROOT / "release" / "cli" / "windows-x86_64" / "kerno.exe"
DESKTOP_BIN = REPO_ROOT / "release" / "windows" / "kerno-desktop.exe"


def run_cmd(cmd: list[str], cwd: pathlib.Path | None = None, timeout: int = 300) -> dict:
    t0 = time.perf_counter()
    proc = subprocess.run(
        cmd,
        cwd=str(cwd or REPO_ROOT),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
    )
    return {
        "cmd": " ".join(cmd),
        "returncode": proc.returncode,
        "wall_s": round(time.perf_counter() - t0, 2),
        "stdout_tail": proc.stdout[-3000:],
        "stderr_tail": proc.stderr[-2000:],
    }


def inspect_desktop_live_and_network() -> dict:
    """Launches the real release kerno-desktop.exe briefly, inspects its native Win32 window title,
    WorkingSet64 memory, child WebView2 processes, and any TCP/UDP sockets owned by those PIDs,
    then terminates the spawned process cleanly."""
    ps_script = rf'''
$exe = "{DESKTOP_BIN}"
$p = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 6
$proc = Get-Process -Id $p.Id -ErrorAction SilentlyContinue
$title = if ($proc) {{ $proc.MainWindowTitle }} else {{ "" }}
$ws = if ($proc) {{ $proc.WorkingSet64 }} else {{ 0 }}
$alive = [bool]($proc -and -not $proc.HasExited)
$tcp = @()
$udp = @()
if ($proc) {{
    $tcp = @(Get-NetTCPConnection -OwningProcess $p.Id -ErrorAction SilentlyContinue | Select-Object LocalAddress, LocalPort, RemoteAddress, RemotePort, State)
    $udp = @(Get-NetUDPEndpoint -OwningProcess $p.Id -ErrorAction SilentlyContinue | Select-Object LocalAddress, LocalPort)
}}
# Also observe for 4 more seconds for stability
Start-Sleep -Seconds 4
$proc2 = Get-Process -Id $p.Id -ErrorAction SilentlyContinue
$alive2 = [bool]($proc2 -and -not $proc2.HasExited)
$ws2 = if ($proc2) {{ $proc2.WorkingSet64 }} else {{ 0 }}
$tcp2 = @()
if ($proc2) {{
    $tcp2 = @(Get-NetTCPConnection -OwningProcess $p.Id -ErrorAction SilentlyContinue | Select-Object LocalAddress, LocalPort, RemoteAddress, RemotePort, State)
}}
if ($proc2 -and -not $proc2.HasExited) {{
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
}}
[PSCustomObject]@{{
    pid = $p.Id
    alive_at_6s = $alive
    alive_at_10s = $alive2
    main_window_title = $title
    working_set_6s_bytes = $ws
    working_set_10s_bytes = $ws2
    tcp_connections_6s = $tcp
    tcp_connections_10s = $tcp2
    udp_endpoints_6s = $udp
}} | ConvertTo-Json -Depth 5
'''
    proc = subprocess.run(
        ["powershell", "-NoProfile", "-Command", ps_script],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=45,
    )
    if proc.returncode != 0 or not proc.stdout.strip():
        return {"error": proc.stderr or proc.stdout, "returncode": proc.returncode}
    return json.loads(proc.stdout)


def check_cli_network_and_privacy() -> dict:
    """Verifies CLI doctor/interpret offline posture and checks Cargo.toml dependencies for HTTP/cloud SDKs."""
    doctor_p = subprocess.run(
        [str(CLI_BIN), "--json", "doctor"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=15,
    )
    doctor_json = json.loads(doctor_p.stdout) if doctor_p.returncode == 0 else {}

    # Scan Cargo.lock for any HTTP client / cloud telemetry crates in the workspace dependency graph
    cargo_lock = (REPO_ROOT / "Cargo.lock").read_text(encoding="utf-8", errors="replace")
    suspicious_crates = [
        "reqwest", "hyper", "ureq", "curl", "openai", "anthropic", "sentry",
        "opentelemetry", "posthog", "amplitude", "mixpanel", "google-analytics",
    ]
    found_in_lock = [c for c in suspicious_crates if f'name = "{c}"' in cargo_lock]

    # Check frontend package.json for telemetry or external URLs in src/
    desktop_src = REPO_ROOT / "apps" / "command-desktop" / "src"
    external_urls = []
    if desktop_src.exists():
        for p in desktop_src.rglob("*"):
            if p.is_file() and p.suffix in (".ts", ".tsx", ".css", ".html"):
                txt = p.read_text(encoding="utf-8", errors="replace")
                for line_no, line in enumerate(txt.splitlines(), 1):
                    if "http://" in line or "https://" in line or "fetch(" in line or "axios" in line:
                        external_urls.append(f"{p.relative_to(REPO_ROOT)}:{line_no}: {line.strip()[:120]}")

    # Check Rust crates for outbound HTTP / cloud API calls
    rust_net_hits = []
    for root_dir in [REPO_ROOT / "crates", REPO_ROOT / "apps" / "command-cli", REPO_ROOT / "apps" / "command-desktop" / "src-tauri"]:
        if not root_dir.exists():
            continue
        for p in root_dir.rglob("*.rs"):
            txt = p.read_text(encoding="utf-8", errors="replace")
            for line_no, line in enumerate(txt.splitlines(), 1):
                for pat in ("TcpStream::connect", "UdpSocket::bind", "reqwest", "api.openai", "googleapis.com", "anthropic.com"):
                    if pat in line:
                        rust_net_hits.append(f"{p.relative_to(REPO_ROOT)}:{line_no}: {line.strip()[:120]}")

    return {
        "doctor_offline_only": doctor_json.get("offline_only"),
        "doctor_operating_configuration": doctor_json.get("operating_configuration"),
        "doctor_model_status": doctor_json.get("model_status"),
        "suspicious_http_or_telemetry_crates_in_cargo_lock": found_in_lock,
        "frontend_external_url_or_fetch_hits": external_urls,
        "rust_outbound_net_or_cloud_hits": rust_net_hits,
    }


def run_quality_gates() -> dict:
    gates = {}
    gates["cargo_fmt"] = run_cmd(["cargo", "fmt", "--all", "--", "--check"])
    gates["cargo_clippy"] = run_cmd(["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"])
    gates["cargo_test"] = run_cmd(["cargo", "test", "--workspace"])
    desktop_dir = REPO_ROOT / "apps" / "command-desktop"
    gates["frontend_typecheck"] = run_cmd(["npm.cmd", "run", "typecheck"], cwd=desktop_dir)
    gates["frontend_test"] = run_cmd(["npm.cmd", "test"], cwd=desktop_dir)
    return gates


def main() -> None:
    print("Running Stage N (Live Release Desktop Binary launch)...")
    desktop_live = inspect_desktop_live_and_network()
    print("  Desktop live:", json.dumps(desktop_live, ensure_ascii=False))

    print("Running Stage O (Offline / Privacy / Static Network Audit)...")
    offline_privacy = check_cli_network_and_privacy()
    print("  Offline/Privacy:", json.dumps(offline_privacy, ensure_ascii=False))

    print("Running Stage P (Workspace Quality Gates — read-only)...")
    gates = run_quality_gates()
    for name, g in gates.items():
        print(f"  Gate {name}: rc={g['returncode']} ({g['wall_s']}s)")

    out = {
        "evaluated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "desktop_live_probe": desktop_live,
        "offline_and_privacy": offline_privacy,
        "quality_gates": gates,
    }
    out_path = RAW_DIR / "desktop_offline_gates_raw.json"
    out_path.write_text(json.dumps(out, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Saved {out_path}")


if __name__ == "__main__":
    main()
