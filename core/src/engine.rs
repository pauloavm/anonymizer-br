//! Leitura, análise e gravação dos formatos suportados.
//! O arquivo original nunca é alterado: o resultado vai para um arquivo novo.

use crate::detect::{self, Action, Category};
use crate::fake::{self, Opts};
use crate::ner::{self, NerCfg};
use crate::number::{self, Locale, PerturbCfg};
use calamine::{open_workbook_auto, Data, Reader};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Msg(String),
    #[error("erro de leitura/gravação: {0}")]
    Io(#[from] std::io::Error),
}
impl From<String> for Error {
    fn from(s: String) -> Self {
        Error::Msg(s)
    }
}
pub type Result<T> = std::result::Result<T, Error>;
fn err<T>(m: impl Into<String>) -> Result<T> {
    Err(Error::Msg(m.into()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Csv,
    Excel,
    Json,
    JsonLines,
    Text,
}

pub fn kind_of(path: &Path) -> Kind {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
        Some("csv") | Some("tsv") => Kind::Csv,
        Some("xlsx") | Some("xlsm") | Some("xls") | Some("xlsb") | Some("ods") => Kind::Excel,
        Some("json") => Kind::Json,
        Some("jsonl") | Some("ndjson") => Kind::JsonLines,
        _ => Kind::Text,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct FieldInfo {
    pub key: String,
    pub sheet: Option<String>,
    pub name: String,
    pub category: Category,
    pub action: Action,
    pub reason: String,
    pub locale: Option<Locale>,
    pub count: usize,
    pub samples: Vec<String>,
    pub previews: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Analysis {
    pub kind: Kind,
    pub path: String,
    pub rows: usize,
    pub fields: Vec<FieldInfo>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FieldConfig {
    pub key: String,
    pub action: Action,
    pub category: Category,
    pub locale: Option<Locale>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RunConfig {
    pub fields: Vec<FieldConfig>,
    pub seed: Option<u64>,
    pub min_pct: Option<f64>,
    pub max_pct: Option<f64>,
    /// Usa o Python (Presidio/spaCy) para achar nomes em texto livre
    #[serde(default)]
    pub use_python: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub output: String,
    pub cells_changed: usize,
    pub fields_changed: usize,
    pub seed: u64,
}

impl RunConfig {
    fn opts(&self, seed: u64) -> Opts {
        let d = PerturbCfg::default();
        Opts { seed, perturb: PerturbCfg { min_pct: self.min_pct.unwrap_or(d.min_pct), max_pct: self.max_pct.unwrap_or(d.max_pct) } }
    }
}

pub fn new_seed() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(42)
}

/// Nome do arquivo de saída, ao lado do original, sem sobrescrever nada.
pub fn output_path(input: &Path, kind: Kind) -> PathBuf {
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("saida");
    let ext = match kind {
        Kind::Excel => "xlsx".to_string(),
        _ => input.extension().and_then(|e| e.to_str()).unwrap_or("txt").to_string(),
    };
    let dir = input.parent().unwrap_or(Path::new("."));
    let mut n = 0;
    loop {
        let name = if n == 0 { format!("{stem}.anonimizado.{ext}") } else { format!("{stem}.anonimizado ({n}).{ext}") };
        let p = dir.join(name);
        if !p.exists() && p != input {
            return p;
        }
        n += 1;
    }
}

// ---------------------------------------------------------------- tabelas

#[derive(Clone, Debug)]
struct Cell {
    text: String,
    /// veio como número nativo (Excel): ponto decimal, sem milhar
    num: bool,
}
impl Cell {
    fn s(t: impl Into<String>) -> Self {
        Cell { text: t.into(), num: false }
    }
}

struct Sheet {
    name: String,
    headers: Vec<String>,
    keys: Vec<String>,
    rows: Vec<Vec<Cell>>,
}

fn make_keys(headers: &[String], sheet: &str, multi: bool) -> Vec<String> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let base = if h.trim().is_empty() { format!("coluna {}", i + 1) } else { h.trim().to_string() };
            let n = seen.entry(base.clone()).or_default();
            *n += 1;
            let uniq = if *n > 1 { format!("{base} ({n})") } else { base };
            if multi { format!("{sheet}::{uniq}") } else { uniq }
        })
        .collect()
}

fn decode(bytes: &[u8]) -> (String, bool) {
    let (b, bom) = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) { (&bytes[3..], true) } else { (bytes, false) };
    match std::str::from_utf8(b) {
        Ok(s) => (s.to_string(), bom),
        // CSVs brasileiros costumam estar em Windows-1252/Latin-1
        Err(_) => (b.iter().map(|&x| cp1252(x)).collect(), true),
    }
}
fn cp1252(b: u8) -> char {
    match b {
        0x80 => '€', 0x82 => '‚', 0x83 => 'ƒ', 0x84 => '„', 0x85 => '…', 0x86 => '†', 0x87 => '‡', 0x88 => 'ˆ', 0x89 => '‰',
        0x8A => 'Š', 0x8B => '‹', 0x8C => 'Œ', 0x8E => 'Ž', 0x91 => '‘', 0x92 => '’', 0x93 => '“', 0x94 => '”', 0x95 => '•',
        0x96 => '–', 0x97 => '—', 0x98 => '˜', 0x99 => '™', 0x9A => 'š', 0x9B => '›', 0x9C => 'œ', 0x9E => 'ž', 0x9F => 'Ÿ',
        b => b as char,
    }
}

fn detect_delimiter(text: &str, path: &Path) -> u8 {
    if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("tsv")).unwrap_or(false) {
        return b'\t';
    }
    let line = text.lines().next().unwrap_or("");
    [b';', b',', b'\t', b'|'].into_iter().max_by_key(|d| line.bytes().filter(|b| b == d).count()).unwrap_or(b',')
}

struct CsvMeta {
    delim: u8,
    bom: bool,
}

fn read_csv(path: &Path) -> Result<(Vec<Sheet>, CsvMeta)> {
    let bytes = std::fs::read(path)?;
    let (text, bom) = decode(&bytes);
    let delim = detect_delimiter(&text, path);
    let mut rdr = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(delim).from_reader(text.as_bytes());
    let mut all: Vec<Vec<Cell>> = vec![];
    for rec in rdr.records() {
        let rec = rec.map_err(|e| Error::Msg(format!("CSV inválido: {e}")))?;
        all.push(rec.iter().map(Cell::s).collect());
    }
    if all.is_empty() {
        return err("o arquivo está vazio");
    }
    let headers: Vec<String> = all.remove(0).into_iter().map(|c| c.text).collect();
    let keys = make_keys(&headers, "", false);
    Ok((vec![Sheet { name: "".into(), headers, keys, rows: all }], CsvMeta { delim, bom }))
}

fn write_csv(path: &Path, sheet: &Sheet, meta: &CsvMeta) -> Result<()> {
    let mut w = csv::WriterBuilder::new().delimiter(meta.delim).flexible(true).from_writer(vec![]);
    w.write_record(&sheet.headers).map_err(|e| Error::Msg(e.to_string()))?;
    for r in &sheet.rows {
        w.write_record(r.iter().map(|c| c.text.as_str())).map_err(|e| Error::Msg(e.to_string()))?;
    }
    let mut data = w.into_inner().map_err(|e| Error::Msg(e.to_string()))?;
    if meta.bom {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.append(&mut data);
        data = b;
    }
    std::fs::write(path, data)?;
    Ok(())
}

fn float_text(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 {
        return format!("{}", f as i64);
    }
    let s = format!("{:.6}", f);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn excel_date(serial: f64) -> String {
    // serial do Excel: dias desde 1899-12-30
    let days = serial.floor() as i64;
    let (y, m, d) = civil(days - 25569);
    let frac = serial - serial.floor();
    if frac.abs() < 1e-9 {
        format!("{:04}-{:02}-{:02}", y, m, d)
    } else {
        let secs = (frac * 86400.0).round() as i64;
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", y, m, d, secs / 3600, secs / 60 % 60, secs % 60)
    }
}
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn read_excel(path: &Path) -> Result<Vec<Sheet>> {
    let mut wb = open_workbook_auto(path).map_err(|e| Error::Msg(format!("não foi possível abrir a planilha: {e}")))?;
    let names = wb.sheet_names().to_vec();
    let multi = names.len() > 1;
    let mut out = vec![];
    for name in names {
        let range = wb.worksheet_range(&name).map_err(|e| Error::Msg(format!("aba '{name}': {e}")))?;
        let mut rows: Vec<Vec<Cell>> = range
            .rows()
            .map(|r| {
                r.iter()
                    .map(|d| match d {
                        Data::Empty => Cell::s(""),
                        Data::String(s) => Cell::s(s.clone()),
                        Data::Float(f) => Cell { text: float_text(*f), num: true },
                        Data::Int(i) => Cell { text: i.to_string(), num: true },
                        Data::Bool(b) => Cell::s(b.to_string()),
                        Data::DateTime(dt) => Cell::s(excel_date(dt.as_f64())),
                        Data::DateTimeIso(s) | Data::DurationIso(s) => Cell::s(s.clone()),
                        Data::Error(_) => Cell::s(""),
                    })
                    .collect()
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        let headers: Vec<String> = rows.remove(0).into_iter().map(|c| c.text).collect();
        let keys = make_keys(&headers, &name, multi);
        out.push(Sheet { name, headers, keys, rows });
    }
    if out.is_empty() {
        return err("a planilha não tem dados");
    }
    Ok(out)
}

fn sheet_title(name: &str, i: usize) -> String {
    let t: String = name.chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect();
    if t.trim().is_empty() { format!("Planilha{}", i + 1) } else { t }
}

fn write_excel(path: &Path, sheets: &[Sheet]) -> Result<()> {
    let e = |x: rust_xlsxwriter::XlsxError| Error::Msg(x.to_string());
    let mut wb = rust_xlsxwriter::Workbook::new();
    for (i, sh) in sheets.iter().enumerate() {
        let ws = wb.add_worksheet();
        ws.set_name(sheet_title(&sh.name, i)).map_err(e)?;
        for (c, h) in sh.headers.iter().enumerate() {
            ws.write_string(0, c as u16, h).map_err(e)?;
        }
        for (r, row) in sh.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if cell.text.is_empty() {
                    continue;
                }
                match (cell.num, cell.text.parse::<f64>()) {
                    (true, Ok(n)) => ws.write_number((r + 1) as u32, c as u16, n).map_err(e)?,
                    _ => ws.write_string((r + 1) as u32, c as u16, &cell.text).map_err(e)?,
                };
            }
        }
    }
    wb.save(path).map_err(e)?;
    Ok(())
}

// ---------------------------------------------------------------- JSON

use serde_json::Value;

fn leaf_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn collect_json(v: &Value, key: Option<&str>, out: &mut BTreeMap<String, (usize, Vec<String>)>) {
    match v {
        Value::Object(m) => m.iter().for_each(|(k, x)| collect_json(x, Some(k), out)),
        Value::Array(a) => a.iter().for_each(|x| collect_json(x, key, out)),
        other => {
            if let (Some(k), Some(t)) = (key, leaf_text(other)) {
                let e = out.entry(k.to_string()).or_default();
                e.0 += 1;
                if e.1.len() < 500 {
                    e.1.push(t);
                }
            }
        }
    }
}

struct Ctx<'a> {
    cfg: BTreeMap<&'a str, (&'a FieldConfig, Option<Locale>)>,
    opts: Opts,
    changed: usize,
    touched: std::collections::BTreeSet<String>,
}

impl<'a> Ctx<'a> {
    fn apply(&mut self, key: &str, text: &str, num: bool) -> Option<String> {
        let (fc, loc) = *self.cfg.get(key)?;
        if fc.action == Action::Keep {
            return None;
        }
        let loc = if num { Some(Locale::Us) } else { loc };
        let out = fake::transform(text, fc.action, fc.category, loc, self.opts);
        if out != text {
            self.changed += 1;
            self.touched.insert(key.to_string());
            Some(out)
        } else {
            None
        }
    }
}

fn walk_json(v: &mut Value, key: Option<&str>, cx: &mut Ctx) {
    match v {
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                let k = k.clone();
                walk_json(x, Some(&k), cx);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| walk_json(x, key, cx)),
        Value::String(s) => {
            if let Some(k) = key {
                if let Some(o) = cx.apply(k, s, false) {
                    *s = o;
                }
            }
        }
        Value::Number(n) => {
            if let Some(k) = key {
                let is_int = n.is_i64() || n.is_u64();
                if let Some(o) = cx.apply(k, &n.to_string(), true) {
                    let nv = if is_int {
                        o.parse::<i64>().ok().map(Value::from)
                    } else {
                        o.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map(Value::Number)
                    };
                    *v = nv.unwrap_or(Value::String(o));
                }
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- texto livre (md, txt, ...)

const TEXT_CATS: [(Category, fn() -> &'static regex::Regex); 7] = [
    (Category::Email, detect::re_email),
    (Category::Cnpj, detect::re_cnpj),
    (Category::Cpf, detect::re_cpf),
    (Category::Card, detect::re_card),
    (Category::Ip, detect::re_ip),
    (Category::Cep, detect::re_cep),
    (Category::Phone, detect::re_phone),
];

fn cat_key(c: Category) -> String {
    serde_json::to_value(c).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

fn valid_for(c: Category, s: &str) -> bool {
    match c {
        Category::Cpf => detect::valid_cpf(s),
        Category::Cnpj => detect::valid_cnpj(s),
        Category::Card => detect::luhn(s),
        _ => true,
    }
}

/// Todos os trechos sensíveis do texto: (início, fim, categoria). Sem sobreposição.
fn text_matches(text: &str, names: &[String]) -> Vec<(usize, usize, Category)> {
    let mut found: Vec<(usize, usize, Category)> = vec![];
    let overlaps = |f: &Vec<(usize, usize, Category)>, s: usize, e: usize| f.iter().any(|(a, b, _)| s < *b && e > *a);
    for (cat, re) in TEXT_CATS.iter() {
        for m in re().find_iter(text) {
            if valid_for(*cat, m.as_str()) && !overlaps(&found, m.start(), m.end()) {
                found.push((m.start(), m.end(), *cat));
            }
        }
    }
    for n in names {
        for (i, _) in text.match_indices(n.as_str()) {
            if !overlaps(&found, i, i + n.len()) {
                found.push((i, i + n.len(), Category::Name));
            }
        }
    }
    found.sort_by_key(|f| f.0);
    found
}

fn ner_names(text: &str, ner: Option<&NerCfg>, use_python: bool) -> Result<Vec<String>> {
    match (use_python, ner) {
        (true, Some(cfg)) => ner::people(cfg, text).map_err(|e| Error::Msg(format!("Python/NER: {e}"))),
        (true, None) => err("o Python não foi encontrado; desmarque a opção de reconhecer nomes ou instale o Python"),
        _ => Ok(vec![]),
    }
}

// ---------------------------------------------------------------- API

fn col_samples(sh: &Sheet, c: usize, limit: usize) -> Vec<String> {
    sh.rows.iter().filter_map(|r| r.get(c)).map(|x| x.text.clone()).filter(|t| !t.trim().is_empty()).take(limit).collect()
}

fn previews(samples: &[String], action: Action, cat: Category, loc: Option<Locale>, o: Opts) -> Vec<String> {
    samples.iter().take(4).map(|s| fake::transform(s, action, cat, loc, o)).collect()
}

fn field_from(key: String, sheet: Option<String>, name: String, count: usize, samples: Vec<String>, o: Opts) -> FieldInfo {
    let sg = detect::suggest(&name, &samples);
    let shown: Vec<String> = samples.iter().take(4).cloned().collect();
    FieldInfo {
        previews: previews(&shown, sg.action, sg.category, sg.locale, o),
        key,
        sheet,
        name,
        category: sg.category,
        action: sg.action,
        reason: sg.reason,
        locale: sg.locale,
        count,
        samples: shown,
    }
}

/// Lê o arquivo e propõe o tratamento de cada campo. Não grava nada.
pub fn analyze(path: &Path, ner: Option<&NerCfg>, use_python: bool) -> Result<Analysis> {
    let kind = kind_of(path);
    let o = RunConfig { fields: vec![], seed: Some(1), min_pct: None, max_pct: None, use_python }.opts(1);
    let mut fields = vec![];
    let mut rows = 0;
    match kind {
        Kind::Csv | Kind::Excel => {
            let sheets = if kind == Kind::Csv { read_csv(path)?.0 } else { read_excel(path)? };
            let multi = sheets.len() > 1;
            for sh in &sheets {
                rows += sh.rows.len();
                for (c, key) in sh.keys.iter().enumerate() {
                    let n = sh.rows.iter().filter(|r| r.get(c).map(|x| !x.text.trim().is_empty()).unwrap_or(false)).count();
                    let mut f = field_from(key.clone(), multi.then(|| sh.name.clone()), sh.headers[c].clone(), n, col_samples(sh, c, 500), o);
                    if f.name.trim().is_empty() {
                        f.name = format!("coluna {}", c + 1);
                    }
                    fields.push(f);
                }
            }
        }
        Kind::Json | Kind::JsonLines => {
            let raw = std::fs::read_to_string(path)?;
            let mut map = BTreeMap::new();
            if kind == Kind::Json {
                let v: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| Error::Msg(format!("JSON inválido: {e}")))?;
                collect_json(&v, None, &mut map);
                rows = match &v { Value::Array(a) => a.len(), _ => 1 };
            } else {
                for (i, l) in raw.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
                    let v: Value = serde_json::from_str(l).map_err(|e| Error::Msg(format!("linha {}: {e}", i + 1)))?;
                    collect_json(&v, None, &mut map);
                    rows += 1;
                }
            }
            for (k, (n, samples)) in map {
                fields.push(field_from(k.clone(), None, k, n, samples, o));
            }
        }
        Kind::Text => {
            let (text, _) = decode(&std::fs::read(path)?);
            let names = ner_names(&text, ner, use_python)?;
            let m = text_matches(&text, &names);
            rows = text.lines().count();
            let mut by: BTreeMap<String, (Category, usize, Vec<String>)> = BTreeMap::new();
            for (s, e, c) in &m {
                let ent = by.entry(cat_key(*c)).or_insert((*c, 0, vec![]));
                ent.1 += 1;
                if ent.2.len() < 4 && !ent.2.contains(&text[*s..*e].to_string()) {
                    ent.2.push(text[*s..*e].to_string());
                }
            }
            for (k, (c, n, samples)) in by {
                fields.push(FieldInfo {
                    previews: previews(&samples, Action::Fake, c, None, o),
                    key: k,
                    sheet: None,
                    name: c.label().to_string(),
                    category: c,
                    action: Action::Fake,
                    reason: format!("{n} ocorrência(s) no texto"),
                    locale: None,
                    count: n,
                    samples,
                });
            }
        }
    }
    Ok(Analysis { kind, path: path.display().to_string(), rows, fields })
}

/// Pré-visualiza como ficam alguns valores com a ação escolhida.
pub fn preview(values: &[String], action: Action, cat: Category, loc: Option<Locale>, min_pct: Option<f64>, max_pct: Option<f64>) -> Vec<String> {
    let cfg = RunConfig { fields: vec![], seed: Some(1), min_pct, max_pct, use_python: false };
    previews(values, action, cat, loc, cfg.opts(1))
}

/// Gera o arquivo anonimizado ao lado do original.
pub fn process(path: &Path, cfg: &RunConfig, ner: Option<&NerCfg>) -> Result<Report> {
    let kind = kind_of(path);
    let seed = cfg.seed.unwrap_or_else(new_seed);
    let out = output_path(path, kind);
    let mut cx = Ctx { cfg: BTreeMap::new(), opts: cfg.opts(seed), changed: 0, touched: Default::default() };
    for f in &cfg.fields {
        cx.cfg.insert(f.key.as_str(), (f, f.locale));
    }
    match kind {
        Kind::Csv | Kind::Excel => {
            let (mut sheets, meta) = if kind == Kind::Csv {
                let (s, m) = read_csv(path)?;
                (s, Some(m))
            } else {
                (read_excel(path)?, None)
            };
            for sh in sheets.iter_mut() {
                for (c, key) in sh.keys.clone().iter().enumerate() {
                    let Some((fc, loc)) = cx.cfg.get(key.as_str()).copied() else { continue };
                    if fc.action == Action::Keep {
                        continue;
                    }
                    // a convenção decimal vem da coluna inteira, para valores ambíguos como "1.234"
                    let col_loc = loc.or_else(|| {
                        let vals = col_samples(sh, c, usize::MAX);
                        number::detect_locale(vals.iter().map(|s| s.as_str()))
                    });
                    for row in sh.rows.iter_mut() {
                        if let Some(cell) = row.get_mut(c) {
                            let l = if cell.num { Some(Locale::Us) } else { col_loc };
                            let o = fake::transform(&cell.text, fc.action, fc.category, l, cx.opts);
                            if o != cell.text {
                                cx.changed += 1;
                                cx.touched.insert(key.clone());
                                cell.text = o;
                                if fc.action != Action::Numbers {
                                    cell.num = false;
                                }
                            }
                        }
                    }
                }
            }
            if let Some(m) = meta { write_csv(&out, &sheets[0], &m)? } else { write_excel(&out, &sheets)? }
        }
        Kind::Json => {
            let raw = std::fs::read_to_string(path)?;
            let mut v: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| Error::Msg(format!("JSON inválido: {e}")))?;
            walk_json(&mut v, None, &mut cx);
            std::fs::write(&out, serde_json::to_string_pretty(&v).map_err(|e| Error::Msg(e.to_string()))?)?;
        }
        Kind::JsonLines => {
            let raw = std::fs::read_to_string(path)?;
            let mut o = String::new();
            for (i, l) in raw.lines().enumerate() {
                if l.trim().is_empty() {
                    continue;
                }
                let mut v: Value = serde_json::from_str(l).map_err(|e| Error::Msg(format!("linha {}: {e}", i + 1)))?;
                walk_json(&mut v, None, &mut cx);
                o.push_str(&v.to_string());
                o.push('\n');
            }
            std::fs::write(&out, o)?;
        }
        Kind::Text => {
            let (text, bom) = decode(&std::fs::read(path)?);
            let names = ner_names(&text, ner, cfg.use_python)?;
            let mut res = String::with_capacity(text.len());
            let mut last = 0;
            for (s, e, c) in text_matches(&text, &names) {
                let key = cat_key(c);
                let Some((fc, _)) = cx.cfg.get(key.as_str()).copied() else { continue };
                if fc.action == Action::Keep {
                    continue;
                }
                res.push_str(&text[last..s]);
                let o = fake::transform(&text[s..e], fc.action, c, None, cx.opts);
                if o != text[s..e] {
                    cx.changed += 1;
                    cx.touched.insert(key);
                }
                res.push_str(&o);
                last = e;
            }
            res.push_str(&text[last..]);
            let mut bytes = if bom { vec![0xEF, 0xBB, 0xBF] } else { vec![] };
            bytes.extend(res.into_bytes());
            std::fs::write(&out, bytes)?;
        }
    }
    Ok(Report { output: out.display().to_string(), cells_changed: cx.changed, fields_changed: cx.touched.len(), seed })
}
