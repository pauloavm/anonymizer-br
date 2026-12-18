//! Identifica quais campos parecem dados pessoais/sensíveis ou valores numéricos.

use crate::number;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Name,
    Cpf,
    Cnpj,
    Rg,
    Email,
    Phone,
    Cep,
    Address,
    BirthDate,
    Card,
    Ip,
    /// Valores numéricos/financeiros (receberão variação discreta)
    Money,
    Other,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::Name => "Nome",
            Category::Cpf => "CPF",
            Category::Cnpj => "CNPJ",
            Category::Rg => "RG",
            Category::Email => "E-mail",
            Category::Phone => "Telefone",
            Category::Cep => "CEP",
            Category::Address => "Endereço",
            Category::BirthDate => "Data de nascimento",
            Category::Card => "Cartão",
            Category::Ip => "IP",
            Category::Money => "Valor numérico",
            Category::Other => "Outro",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Deixa como está
    Keep,
    /// Troca por um valor falso do mesmo tipo e formato
    Fake,
    /// Troca letras/números por `*`
    Mask,
    /// Troca por um código hash curto (irreversível)
    Hash,
    /// Varia o número um pouco (mantém sinal e formato)
    Numbers,
}

pub fn normalize(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'ã' | 'â' | 'ä' | 'Á' | 'À' | 'Ã' | 'Â' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'Ê' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' => 'i',
            'ó' | 'ò' | 'õ' | 'ô' | 'ö' | 'Ó' | 'Õ' | 'Ô' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' => 'u',
            'ç' | 'Ç' => 'c',
            c => c.to_ascii_lowercase(),
        })
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn has_word(h: &str, words: &[&str]) -> bool {
    h.split(' ').any(|w| words.contains(&w))
}
fn has_part(h: &str, parts: &[&str]) -> bool {
    parts.iter().any(|p| h.contains(p))
}

/// Chute pelo nome da coluna/chave.
pub fn category_from_name(name: &str) -> Option<Category> {
    let h = normalize(name);
    if h.is_empty() {
        return None;
    }
    // ordem importa: específicos primeiro
    if has_part(&h, &["cpf"]) {
        return Some(Category::Cpf);
    }
    if has_part(&h, &["cnpj"]) {
        return Some(Category::Cnpj);
    }
    if has_word(&h, &["rg", "identidade"]) || h.contains("registro geral") {
        return Some(Category::Rg);
    }
    if has_part(&h, &["email", "e mail", "correio"]) {
        return Some(Category::Email);
    }
    if has_part(&h, &["telefone", "celular", "whatsapp", "fone", "phone", "mobile"]) || has_word(&h, &["tel", "cel"]) {
        return Some(Category::Phone);
    }
    if has_word(&h, &["cep", "zip", "postal"]) || has_part(&h, &["zipcode", "codigo postal"]) {
        return Some(Category::Cep);
    }
    if has_part(&h, &["endereco", "logradouro", "address", "rua", "bairro", "street"]) {
        return Some(Category::Address);
    }
    if has_part(&h, &["nascimento", "birth", "dtnasc"]) || h == "dn" {
        return Some(Category::BirthDate);
    }
    if has_part(&h, &["cartao", "card", "pan"]) && !has_part(&h, &["cardinal"]) {
        return Some(Category::Card);
    }
    if has_word(&h, &["ip"]) || has_part(&h, &["ipaddress", "ip address", "endereco ip"]) {
        return Some(Category::Ip);
    }
    if has_part(&h, &["nome", "name", "cliente", "paciente", "titular", "funcionario", "mae", "pai", "responsavel", "solicitante"])
        && !has_part(&h, &["arquivo", "file", "usuario", "user", "produto", "empresa", "company", "cidade", "pais", "estado", "campo", "coluna"])
    {
        return Some(Category::Name);
    }
    if has_part(
        &h,
        &[
            "valor", "preco", "price", "amount", "salario", "salary", "saldo", "balance", "total", "custo", "cost",
            "receita", "revenue", "despesa", "faturamento", "lucro", "profit", "renda", "income", "pagamento", "payment",
            "montante", "credito", "debito", "limite", "tarifa", "taxa", "comissao", "multa", "juros", "desconto",
        ],
    ) {
        return Some(Category::Money);
    }
    None
}

fn re(cell: &'static OnceLock<Regex>, p: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(p).unwrap())
}

pub fn re_cpf() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\b\d{3}\.?\d{3}\.?\d{3}-?\d{2}\b")
}
pub fn re_cnpj() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\b\d{2}\.?\d{3}\.?\d{3}/?\d{4}-?\d{2}\b")
}
pub fn re_email() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}")
}
pub fn re_phone() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?:\+?55\s?)?(?:\(?\d{2}\)?[\s\-]?)(?:9\s?)?\d{4}[\s\-]?\d{4}\b")
}
pub fn re_cep() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\b\d{5}-\d{3}\b")
}
pub fn re_card() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\b(?:\d{4}[ \-]?){3}\d{4}\b")
}
pub fn re_ip() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b")
}

fn digits(s: &str) -> Vec<u32> {
    s.chars().filter_map(|c| c.to_digit(10)).collect()
}

pub fn valid_cpf(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 11 || d.iter().all(|x| *x == d[0]) {
        return false;
    }
    cpf_check(&d[..9]) == d[9..]
}

/// Dígitos verificadores de CPF a partir dos 9 primeiros.
pub fn cpf_check(first9: &[u32]) -> Vec<u32> {
    let mut v: Vec<u32> = first9.to_vec();
    for _ in 0..2 {
        let n = v.len() as u32 + 1;
        let sum: u32 = v.iter().enumerate().map(|(i, x)| x * (n - i as u32)).sum();
        let r = (sum * 10) % 11;
        v.push(if r == 10 { 0 } else { r });
    }
    v[9..].to_vec()
}

pub fn valid_cnpj(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 14 || d.iter().all(|x| *x == d[0]) {
        return false;
    }
    cnpj_check(&d[..12]) == d[12..]
}

pub fn cnpj_check(first12: &[u32]) -> Vec<u32> {
    let mut v: Vec<u32> = first12.to_vec();
    for _ in 0..2 {
        let weights: Vec<u32> = if v.len() == 12 {
            vec![5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]
        } else {
            vec![6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]
        };
        let sum: u32 = v.iter().zip(weights.iter()).map(|(a, b)| a * b).sum();
        let r = sum % 11;
        v.push(if r < 2 { 0 } else { 11 - r });
    }
    v[12..].to_vec()
}

pub fn luhn(s: &str) -> bool {
    let d = digits(s);
    if d.len() < 13 || d.len() > 19 {
        return false;
    }
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, x)| {
            if i % 2 == 1 {
                let y = x * 2;
                if y > 9 { y - 9 } else { y }
            } else {
                *x
            }
        })
        .sum();
    sum % 10 == 0
}

/// Classifica um valor isolado pelo conteúdo (regex + validação).
pub fn category_from_value(v: &str) -> Option<Category> {
    let t = v.trim();
    if t.is_empty() {
        return None;
    }
    let full = |r: &Regex| r.find(t).map(|m| m.start() == 0 && m.end() == t.len()).unwrap_or(false);
    if full(re_email()) {
        return Some(Category::Email);
    }
    if full(re_cnpj()) && valid_cnpj(t) {
        return Some(Category::Cnpj);
    }
    if full(re_cpf()) && valid_cpf(t) {
        return Some(Category::Cpf);
    }
    if full(re_card()) && luhn(t) {
        return Some(Category::Card);
    }
    if full(re_ip()) {
        return Some(Category::Ip);
    }
    if full(re_cep()) {
        return Some(Category::Cep);
    }
    if full(re_phone()) && t.chars().any(|c| c == '(' || c == '+' || c == '-' || c == ' ') {
        return Some(Category::Phone);
    }
    None
}

fn looks_like_id_name(name: &str) -> bool {
    let h = normalize(name);
    has_word(&h, &["id", "codigo", "cod", "code", "seq", "indice", "index", "numero", "num", "sku", "ano", "year", "mes", "dia", "idade", "age", "qtd", "quantidade"])
        || h.ends_with(" id")
}

/// Proposta de tratamento para um campo.
#[derive(Clone, Debug, Serialize)]
pub struct Suggestion {
    pub category: Category,
    pub action: Action,
    pub reason: String,
    pub locale: Option<number::Locale>,
}

/// Junta o nome do campo e uma amostra de valores para sugerir o que fazer.
pub fn suggest(name: &str, samples: &[String]) -> Suggestion {
    let non_empty: Vec<&str> = samples.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let locale = number::detect_locale(non_empty.iter().copied());

    // 1) pelo conteúdo (maioria dos valores)
    if !non_empty.is_empty() {
        let mut counts: std::collections::HashMap<Category, usize> = std::collections::HashMap::new();
        for v in &non_empty {
            if let Some(c) = category_from_value(v) {
                *counts.entry(c).or_default() += 1;
            }
        }
        if let Some((cat, n)) = counts.into_iter().max_by_key(|(_, n)| *n) {
            if n * 10 >= non_empty.len() * 6 {
                return Suggestion {
                    category: cat,
                    action: Action::Fake,
                    reason: format!("{} de {} valores parecem {}", n, non_empty.len(), cat.label()),
                    locale,
                };
            }
        }
    }
    // 2) pelo nome
    if let Some(cat) = category_from_name(name) {
        if cat == Category::Money {
            let numeric = non_empty.iter().filter(|s| number::parse(s, locale).is_some()).count();
            if non_empty.is_empty() || numeric * 10 >= non_empty.len() * 7 {
                return Suggestion {
                    category: Category::Money,
                    action: Action::Numbers,
                    reason: format!("nome da coluna sugere valor ({})", describe_locale(locale)),
                    locale,
                };
            }
        } else {
            return Suggestion { category: cat, action: Action::Fake, reason: format!("nome da coluna sugere {}", cat.label()), locale };
        }
    }
    // 3) coluna numérica com cara de dinheiro (decimais ou moeda) e que não seja ID
    if !non_empty.is_empty() && !looks_like_id_name(name) {
        let parsed: Vec<number::Parsed> = non_empty.iter().filter_map(|s| number::parse(s, locale)).collect();
        if parsed.len() * 10 >= non_empty.len() * 8 {
            let money_like = parsed.iter().filter(|p| p.decimals > 0 || !p.prefix.trim().is_empty()).count();
            if money_like * 2 >= parsed.len() {
                return Suggestion {
                    category: Category::Money,
                    action: Action::Numbers,
                    reason: format!("valores numéricos com decimais/moeda ({})", describe_locale(locale)),
                    locale,
                };
            }
        }
    }
    Suggestion { category: Category::Other, action: Action::Keep, reason: "sem indício de dado sensível".into(), locale }
}

pub fn describe_locale(l: Option<number::Locale>) -> &'static str {
    match l {
        Some(number::Locale::Br) => "decimal com vírgula",
        Some(number::Locale::Us) => "decimal com ponto",
        None => "sem separador decimal",
    }
}
