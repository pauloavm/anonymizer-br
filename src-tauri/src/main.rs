#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anon_core::detect::{Action, Category};
use anon_core::engine::{self, Analysis, Report, RunConfig};
use anon_core::ner::{self, NerCfg};
use anon_core::number::Locale;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// Localiza o Python (embutido no instalador, ou o do sistema) e o script de nomes.
fn ner_cfg(app: &AppHandle) -> Option<NerCfg> {
    let res = app.path().resource_dir().ok()?;
    let script = res.join("python").join("ner_sidecar.py");
    let script = if script.exists() { script } else { PathBuf::from("python/ner_sidecar.py") };
    let bundled = if cfg!(windows) { res.join("python-runtime").join("python.exe") } else { res.join("python-runtime").join("bin").join("python3") };
    let python = ner::find_python(bundled.exists().then_some(bundled))?;
    Some(NerCfg { python, script })
}

#[tauri::command(async)]
fn python_status(app: AppHandle) -> serde_json::Value {
    match ner_cfg(&app) {
        None => serde_json::json!({ "ok": false, "message": "Python não encontrado. O app funciona sem ele, só não reconhece nomes em texto livre." }),
        Some(c) => match ner::check(&c) {
            Ok(m) => serde_json::json!({ "ok": true, "message": m }),
            Err(e) => serde_json::json!({ "ok": false, "message": format!("Python encontrado, mas: {e}") }),
        },
    }
}

#[tauri::command(async)]
fn analyze_file(app: AppHandle, path: String, use_python: bool) -> Result<Analysis, String> {
    let n = ner_cfg(&app);
    engine::analyze(Path::new(&path), n.as_ref(), use_python).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn preview_values(values: Vec<String>, action: Action, category: Category, locale: Option<Locale>, min_pct: Option<f64>, max_pct: Option<f64>) -> Vec<String> {
    engine::preview(&values, action, category, locale, min_pct, max_pct)
}

#[tauri::command(async)]
fn run_file(app: AppHandle, path: String, config: RunConfig) -> Result<Report, String> {
    let n = ner_cfg(&app);
    engine::process(Path::new(&path), &config, n.as_ref()).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![python_status, analyze_file, preview_values, run_file])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o aplicativo");
}
