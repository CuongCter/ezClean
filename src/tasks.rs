//! Scheduled Tasks: liệt kê và bật/tắt tác vụ hẹn giờ.

use crate::util::*;
use serde::Deserialize;

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "PascalCase")]
pub struct TaskInfo {
    pub task_name: String,
    pub task_path: String,
    pub state: String,
    pub author: String,
    pub action: String,
}

impl TaskInfo {
    pub fn is_microsoft(&self) -> bool {
        self.task_path.to_lowercase().starts_with("\\microsoft\\")
    }
    pub fn enabled(&self) -> bool {
        self.state != "Disabled"
    }
    pub fn state_text(&self) -> &str {
        match self.state.as_str() {
            "Ready" => "Sẵn sàng",
            "Running" => "Đang chạy",
            "Disabled" => "Đã tắt",
            "Queued" => "Đang chờ",
            s => s,
        }
    }
}

pub fn list_tasks() -> Result<Vec<TaskInfo>, String> {
    let script = r#"
$r = Get-ScheduledTask | ForEach-Object {
  $acts = @($_.Actions | ForEach-Object { ("$($_.Execute) $($_.Arguments)").Trim() }) -join ' ; '
  [pscustomobject]@{ TaskName="$($_.TaskName)"; TaskPath="$($_.TaskPath)"; State="$($_.State)"; Author="$($_.Author)"; Action="$acts" }
}
if (-not $r) { $r = @() }
ConvertTo-Json -InputObject @($r) -Compress
"#;
    let out = run_powershell(script)?;
    let mut v: Vec<TaskInfo> = parse_json_list(&out)?;
    v.sort_by_key(|t| t.task_name.to_lowercase());
    Ok(v)
}

pub fn set_enabled(task: &TaskInfo, enabled: bool) -> Result<String, String> {
    let cmd = if enabled { "Enable-ScheduledTask" } else { "Disable-ScheduledTask" };
    run_powershell(&format!(
        "{cmd} -TaskName {} -TaskPath {} | Out-Null",
        ps_quote(&task.task_name),
        ps_quote(&task.task_path)
    ))?;
    Ok(format!(
        "Đã {} tác vụ {}",
        if enabled { "bật" } else { "tắt" },
        task.task_name
    ))
}
