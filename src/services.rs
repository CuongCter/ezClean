//! Windows Services: liệt kê, đổi kiểu khởi động, dừng/chạy.

use crate::util::*;
use serde::Deserialize;

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "PascalCase")]
pub struct ServiceInfo {
    pub name: String,
    pub display_name: String,
    pub state: String,
    pub start_mode: String,
    pub path_name: String,
    pub description: String,
    #[serde(skip)]
    pub is_windows: bool,
}

impl ServiceInfo {
    pub fn state_text(&self) -> &str {
        match self.state.as_str() {
            "Running" => "Đang chạy",
            "Stopped" => "Đã dừng",
            "Paused" => "Tạm dừng",
            "Start Pending" => "Đang khởi động",
            "Stop Pending" => "Đang dừng",
            s => s,
        }
    }
    pub fn mode_text(&self) -> &str {
        match self.start_mode.as_str() {
            "Auto" => "Tự động",
            "Manual" => "Thủ công",
            "Disabled" => "Vô hiệu hoá",
            "Boot" => "Boot",
            "System" => "System",
            s => s,
        }
    }
}

pub fn list_services() -> Result<Vec<ServiceInfo>, String> {
    let script = r#"
$r = Get-CimInstance Win32_Service | ForEach-Object {
  [pscustomobject]@{ Name="$($_.Name)"; DisplayName="$($_.DisplayName)"; State="$($_.State)"; StartMode="$($_.StartMode)"; PathName="$($_.PathName)"; Description="$($_.Description)" }
}
if (-not $r) { $r = @() }
ConvertTo-Json -InputObject @($r) -Compress
"#;
    let out = run_powershell(script)?;
    let mut v: Vec<ServiceInfo> = parse_json_list(&out)?;
    let win = norm(&windows_dir());
    for s in v.iter_mut() {
        let p = s.path_name.to_lowercase().replace('"', "");
        s.is_windows = p.is_empty() || p.starts_with(&win) || p.contains("\\windows\\");
    }
    v.sort_by_key(|s| s.display_name.to_lowercase());
    Ok(v)
}

/// mode: "Automatic" | "Manual" | "Disabled"
pub fn set_start_mode(name: &str, mode: &str) -> Result<String, String> {
    run_powershell(&format!(
        "Set-Service -Name {} -StartupType {mode}",
        ps_quote(name)
    ))?;
    Ok(format!("Đã đổi kiểu khởi động của dịch vụ {name}"))
}

pub fn start(name: &str) -> Result<String, String> {
    run_powershell(&format!("Start-Service -Name {}", ps_quote(name)))?;
    Ok(format!("Đã chạy dịch vụ {name}"))
}

pub fn stop(name: &str) -> Result<String, String> {
    run_powershell(&format!("Stop-Service -Name {} -Force", ps_quote(name)))?;
    Ok(format!("Đã dừng dịch vụ {name}"))
}
