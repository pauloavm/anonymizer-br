//! Ponte opcional com o Python (Presidio/spaCy) para achar nomes em texto livre.
//! Sem Python, o app continua funcionando só com regras (regex + nome da coluna).

use serde::Deserialize;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Clone, Debug)]
pub struct NerCfg {
    pub python: PathBuf,
    pub script: PathBuf,
}

#[derive(Deserialize)]
struct Entity {
    text: String,
    label: String,
}

#[derive(Deserialize)]
struct Reply {
    #[serde(default)]
    entities: Vec<Entity>,
    #[serde(default)]
    error: Option<String>,
}

fn base(cfg: &NerCfg) -> Command {
    let mut c = Command::new(&cfg.python);
    c.arg("-I").arg(&cfg.script);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sem janela de console
    }
    c
}

/// Procura um Python utilizável: o embutido no instalador ou o do sistema.
pub fn find_python(bundled: Option<PathBuf>) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = vec![];
    if let Ok(p) = std::env::var("ANON_PYTHON") {
        cands.push(p.into());
    }
    if let Some(b) = bundled {
        cands.push(b);
    }
    for n in ["python3", "python", "py"] {
        cands.push(n.into());
    }
    cands.into_iter().find(|p| {
        Command::new(p)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

/// Diz se o Presidio/spaCy está pronto. Devolve a mensagem do script.
pub fn check(cfg: &NerCfg) -> Result<String, String> {
    let out = base(cfg).arg("--check").output().map_err(|e| e.to_string())?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() { Ok(s) } else { Err(if s.is_empty() { String::from_utf8_lossy(&out.stderr).trim().to_string() } else { s }) }
}

/// Devolve (texto encontrado, rótulo) para os trechos que parecem pessoas.
pub fn people(cfg: &NerCfg, text: &str) -> Result<Vec<String>, String> {
    let mut child = base(cfg)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let payload = serde_json::json!({ "text": text }).to_string();
    child.stdin.take().unwrap().write_all(payload.as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let r: Reply = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    if let Some(e) = r.error {
        return Err(e);
    }
    let mut v: Vec<String> = r
        .entities
        .into_iter()
        .filter(|e| matches!(e.label.as_str(), "PERSON" | "PER"))
        .map(|e| e.text.trim().to_string())
        .filter(|t| t.chars().count() > 2)
        .collect();
    v.sort();
    v.dedup();
    Ok(v)
}
