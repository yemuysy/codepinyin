// Only linked by the isolated native test build.
fn fixture(app: &mut tauri::App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let config = &app.config().app.windows[0];
    assert!(!config.visible && !config.create);
    let window = tauri::WebviewWindowBuilder::from_config(app, config)?
        .data_directory(std::env::current_dir()?.join("webview2"))
        .build()?;
    assert!(!window.is_visible()?);
    Ok(())
}
#[tauri::command]
fn finish(window: tauri::WebviewWindow, report: String, passed: bool) -> Result<(), ()> {
    use std::io::Write;
    if window.label() != "main" || report.len() > 4096 {
        return Err(());
    }
    let mut out = std::fs::File::create_new("report.json").map_err(|_| ())?;
    out.write_all(report.as_bytes()).map_err(|_| ())?;
    window.app_handle().exit(if passed { 0 } else { 1 });
    Ok(())
}
