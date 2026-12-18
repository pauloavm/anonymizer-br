use anon_core::engine::{analyze, process, FieldConfig, RunConfig};
use std::path::PathBuf;

fn tmp(name: &str, content: &[u8]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("anon_e2e_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join(name);
    std::fs::write(&p, content).unwrap();
    p
}

fn run(p: &PathBuf, use_suggested: bool) -> (anon_core::engine::Analysis, String) {
    let a = analyze(p, None, false).unwrap();
    assert!(use_suggested);
    let fields = a.fields.iter().map(|f| FieldConfig { key: f.key.clone(), action: f.action, category: f.category, locale: f.locale }).collect();
    let r = process(p, &RunConfig { fields, seed: Some(7), min_pct: None, max_pct: None, use_python: false }, None).unwrap();
    (a, std::fs::read_to_string(r.output).unwrap_or_default())
}

#[test]
fn csv_brasileiro() {
    let src = "id;nome;cpf;email;saldo;obs\n1;Maria Silva;123.456.789-09;maria@x.com;R$ 1.234,56;ok\n2;João Souza;111.444.777-35;joao@y.com;-R$ 758,54;ok\n";
    let p = tmp("br.csv", src.as_bytes());
    let (a, out) = run(&p, true);
    let by = |n: &str| a.fields.iter().find(|f| f.name == n).unwrap();
    assert_eq!(format!("{:?}", by("saldo").category), "Money");
    assert_eq!(format!("{:?}", by("saldo").locale), "Some(Br)");
    assert_eq!(format!("{:?}", by("id").action), "Keep");
    assert_eq!(format!("{:?}", by("obs").action), "Keep");
    println!("{out}");
    assert!(!out.contains("Maria") && !out.contains("123.456.789-09") && !out.contains("maria@x.com"));
    assert!(out.contains("R$ ") && out.contains("-R$ "), "{out}");
    assert!(out.starts_with("id;nome;"));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), src, "original alterado!");
}

#[test]
fn csv_americano_ponto() {
    let p = tmp("us.csv", b"price,qty\n1,234.56,3\n".as_ref());
    let p2 = tmp("us2.csv", b"name,price\nAnn,\"1,234.56\"\nBob,\"-20.10\"\n");
    let _ = p;
    let (a, out) = run(&p2, true);
    println!("{out}");
    assert_eq!(format!("{:?}", a.fields[1].locale), "Some(Us)");
    assert!(out.contains('.'));
    assert!(out.lines().nth(2).unwrap().contains(",-"), "{out}");
}

#[test]
fn json_e_markdown() {
    let j = tmp("d.json", br#"[{"nome":"Ana Lima","cpf":"123.456.789-09","valor":758.54,"qtd":3,"saldo":"R$ -10,00"}]"#);
    let (_, out) = run(&j, true);
    println!("{out}");
    assert!(!out.contains("Ana Lima") && !out.contains("758.54"));
    assert!(out.contains("\"qtd\": 3"));
    let m = tmp("n.md", "# Cliente\nContato: ana@x.com, CPF 123.456.789-09, tel (11) 98765-4321.\n".as_bytes());
    let (_, out) = run(&m, true);
    println!("{out}");
    assert!(!out.contains("ana@x.com") && !out.contains("123.456.789-09") && out.contains("# Cliente"));
}

#[test]
fn excel_ida_e_volta() {
    // gera um xlsx com o próprio gravador e lê de volta pelo analisador
    let mut wb = rust_xlsxwriter::Workbook::new();
    let ws = wb.add_worksheet();
    ws.write_string(0, 0, "Nome").unwrap();
    ws.write_string(0, 1, "Valor").unwrap();
    ws.write_string(1, 0, "Carlos Pereira").unwrap();
    ws.write_number(1, 1, -758.54).unwrap();
    ws.write_string(2, 0, "Paula Dias").unwrap();
    ws.write_number(2, 1, 1200.5).unwrap();
    let d = std::env::temp_dir().join(format!("anon_e2e_x_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("p.xlsx");
    wb.save(&p).unwrap();
    let a = analyze(&p, None, false).unwrap();
    let fields = a.fields.iter().map(|f| FieldConfig { key: f.key.clone(), action: f.action, category: f.category, locale: f.locale }).collect();
    let r = process(&p, &RunConfig { fields, seed: Some(3), min_pct: None, max_pct: None, use_python: false }, None).unwrap();
    let a2 = analyze(std::path::Path::new(&r.output), None, false).unwrap();
    println!("{:?}", a2.fields.iter().map(|f| f.samples.clone()).collect::<Vec<_>>());
    assert!(a2.fields[0].samples.iter().all(|s| s != "Carlos Pereira"));
    let v: f64 = a2.fields[1].samples[0].parse().unwrap();
    assert!(v < 0.0 && (v + 758.54).abs() / 758.54 < 0.045, "{v}");
}
