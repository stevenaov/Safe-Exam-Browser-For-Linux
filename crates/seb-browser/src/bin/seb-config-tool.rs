use anyhow::Result;
use std::path::PathBuf;

fn main() -> Result<()> {
    let initial = std::env::args().nth(1).map(PathBuf::from);
    #[cfg(target_os = "linux")]
    {
        seb_browser::config_tool::launch_config_tool(initial)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = initial;
        anyhow::bail!("SEB-Linux Configuration Tool requiere Linux (GTK3).");
    }
}
