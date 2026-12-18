//! Geração de valores substitutos determinísticos, no mesmo formato do original.

use crate::detect::{self, Action, Category};
use crate::number::{self, Locale, PerturbCfg};
use crate::rng::Rng;
use sha2::{Digest, Sha256};

const FIRST: &[&str] = &[
    "Ana", "Bruno", "Carla", "Diego", "Elisa", "Felipe", "Gabriela", "Hugo", "Isabela", "João", "Karina", "Lucas", "Marina",
    "Nicolas", "Olívia", "Paulo", "Quênia", "Rafael", "Sofia", "Tiago", "Ursula", "Vítor", "Wesley", "Yara", "Zeca", "Beatriz",
    "Caio", "Daniela", "Eduardo", "Fernanda", "Gustavo", "Helena", "Igor", "Julia", "Leandro", "Mariana", "Natália", "Otávio",
];
const LAST: &[&str] = &[
    "Almeida", "Barbosa", "Cardoso", "Dias", "Esteves", "Ferreira", "Gomes", "Henrique", "Ibrahim", "Junqueira", "Lima",
    "Machado", "Nogueira", "Oliveira", "Pereira", "Queiroz", "Ribeiro", "Santos", "Teixeira", "Uchoa", "Vieira", "Xavier",
    "Zanetti", "Araújo", "Batista", "Campos", "Duarte", "Freitas", "Moreira", "Rocha", "Siqueira", "Tavares",
];
const STREETS: &[&str] = &[
    "Rua das Flores", "Avenida Central", "Rua do Comércio", "Travessa da Paz", "Alameda dos Ipês", "Rua Nova", "Avenida Brasil",
    "Rua do Sol", "Praça da Liberdade", "Rua das Palmeiras",
];

fn pick<'a>(rng: &mut Rng, list: &'a [&'a str]) -> &'a str {
    list[rng.below(list.len())]
}

/// Troca cada dígito por outro, mantendo todo o resto (pontuação, espaços, letras).
fn replace_digits(rng: &mut Rng, s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_digit() { char::from(b'0' + rng.below(10) as u8) } else { c }).collect()
}

/// Reaplica a pontuação de `template` sobre uma sequência de dígitos.
fn apply_digits(template: &str, new_digits: &[u32]) -> String {
    let mut it = new_digits.iter();
    template
        .chars()
        .map(|c| if c.is_ascii_digit() { it.next().map(|d| char::from(b'0' + *d as u8)).unwrap_or(c) } else { c })
        .collect()
}

fn fake_cpf(rng: &mut Rng, orig: &str) -> String {
    let mut d: Vec<u32> = (0..9).map(|_| rng.below(10) as u32).collect();
    if d.iter().all(|x| *x == d[0]) {
        d[8] = (d[8] + 1) % 10;
    }
    d.extend(detect::cpf_check(&d));
    if orig.chars().any(|c| !c.is_ascii_digit()) { apply_digits(orig, &d) } else { d.iter().map(|x| x.to_string()).collect() }
}

fn fake_cnpj(rng: &mut Rng, orig: &str) -> String {
    let mut d: Vec<u32> = (0..8).map(|_| rng.below(10) as u32).collect();
    d.extend([0, 0, 0, 1]);
    d.extend(detect::cnpj_check(&d));
    if orig.chars().any(|c| !c.is_ascii_digit()) { apply_digits(orig, &d) } else { d.iter().map(|x| x.to_string()).collect() }
}

fn fake_card(rng: &mut Rng, orig: &str) -> String {
    let n = orig.chars().filter(|c| c.is_ascii_digit()).count().max(13);
    let mut d: Vec<u32> = (0..n - 1).map(|_| rng.below(10) as u32).collect();
    // dígito de verificação Luhn
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, x)| if i % 2 == 0 { let y = x * 2; if y > 9 { y - 9 } else { y } } else { *x })
        .sum();
    d.push((10 - sum % 10) % 10);
    apply_digits(orig, &d)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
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

/// Desloca a data em até ±180 dias, mantendo o formato (dd/mm/aaaa ou aaaa-mm-dd).
fn fake_date(rng: &mut Rng, orig: &str) -> Option<String> {
    let t = orig.trim();
    let (sep, dmy) = if t.contains('/') { ('/', true) } else if t.contains('-') { ('-', false) } else { return None };
    let p: Vec<&str> = t.split(sep).collect();
    if p.len() != 3 {
        return None;
    }
    let nums: Option<Vec<i64>> = p.iter().map(|x| x.trim().parse().ok()).collect();
    let n = nums?;
    let (y, m, d) = if dmy { (n[2], n[1], n[0]) } else { (n[0], n[1], n[2]) };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let shift = rng.below(361) as i64 - 180;
    let (y2, m2, d2) = civil_from_days(days_from_civil(y, m, d) + if shift == 0 { 1 } else { shift });
    Some(if dmy { format!("{:02}/{:02}/{:04}", d2, m2, y2) } else { format!("{:04}-{:02}-{:02}", y2, m2, d2) })
}

fn slug(s: &str) -> String {
    detect::normalize(s).replace(' ', ".")
}

fn fake_name(rng: &mut Rng, orig: &str) -> String {
    let words = orig.split_whitespace().count().max(1);
    let mut out = vec![pick(rng, FIRST).to_string()];
    for _ in 1..words.min(4) {
        out.push(pick(rng, LAST).to_string());
    }
    if words == 1 { out[0].clone() } else { out.join(" ") }
}

/// Valor falso do mesmo tipo e com o mesmo formato do original.
pub fn fake_value(cat: Category, orig: &str, seed: u64) -> String {
    let mut rng = Rng::from_str_seed(seed, orig);
    match cat {
        Category::Name => fake_name(&mut rng, orig),
        Category::Cpf => fake_cpf(&mut rng, orig),
        Category::Cnpj => fake_cnpj(&mut rng, orig),
        Category::Rg | Category::Phone | Category::Cep => replace_digits(&mut rng, orig),
        Category::Card => fake_card(&mut rng, orig),
        Category::Email => {
            let user = format!("{}.{}", slug(pick(&mut rng, FIRST)), slug(pick(&mut rng, LAST)));
            format!("{}{}@exemplo.com", user, rng.below(100))
        }
        Category::Address => format!("{}, {}", pick(&mut rng, STREETS), 1 + rng.below(2000)),
        Category::BirthDate => fake_date(&mut rng, orig).unwrap_or_else(|| replace_digits(&mut rng, orig)),
        Category::Ip => format!("10.{}.{}.{}", rng.below(256), rng.below(256), 1 + rng.below(254)),
        Category::Money => number::perturb(orig, None, seed, PerturbCfg::default()).unwrap_or_else(|| replace_digits(&mut rng, orig)),
        Category::Other => replace_digits(&mut rng, orig),
    }
}

pub fn mask_value(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() { '*' } else { c }).collect()
}

pub fn hash_value(s: &str, seed: u64) -> String {
    let mut h = Sha256::new();
    h.update(seed.to_le_bytes());
    h.update(s.as_bytes());
    let d = h.finalize();
    d.iter().take(6).map(|b| format!("{:02x}", b)).collect()
}

/// Opções que valem para a execução inteira.
#[derive(Clone, Copy, Debug)]
pub struct Opts {
    pub seed: u64,
    pub perturb: PerturbCfg,
}

/// Aplica a ação escolhida a um valor. Vazio continua vazio.
pub fn transform(value: &str, action: Action, cat: Category, locale: Option<Locale>, o: Opts) -> String {
    if value.trim().is_empty() {
        return value.to_string();
    }
    match action {
        Action::Keep => value.to_string(),
        Action::Mask => mask_value(value),
        Action::Hash => hash_value(value, o.seed),
        Action::Fake => fake_value(cat, value, o.seed),
        // se não for número (ex.: "N/A"), não mexe
        Action::Numbers => number::perturb(value, locale, o.seed, o.perturb).unwrap_or_else(|| value.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpf_falso_e_valido_e_mesmo_formato() {
        let f = fake_value(Category::Cpf, "123.456.789-09", 1);
        assert!(detect::valid_cpf(&f), "{f}");
        assert_eq!(f.len(), 14);
        assert_ne!(f, "123.456.789-09");
        assert_eq!(f, fake_value(Category::Cpf, "123.456.789-09", 1));
        let g = fake_value(Category::Cpf, "12345678909", 1);
        assert_eq!(g.len(), 11);
    }

    #[test]
    fn cnpj_e_cartao() {
        let f = fake_value(Category::Cnpj, "11.222.333/0001-81", 3);
        assert!(detect::valid_cnpj(&f), "{f}");
        let c = fake_value(Category::Card, "4111 1111 1111 1111", 3);
        assert!(detect::luhn(&c), "{c}");
        assert_eq!(c.len(), 19);
    }

    #[test]
    fn data_mantem_formato() {
        let d = fake_value(Category::BirthDate, "15/03/1990", 5);
        assert_eq!(d.len(), 10);
        assert_eq!(&d[2..3], "/");
        let d = fake_value(Category::BirthDate, "1990-03-15", 5);
        assert_eq!(&d[4..5], "-");
    }

    #[test]
    fn telefone_mantem_pontuacao() {
        let p = fake_value(Category::Phone, "(11) 98765-4321", 9);
        assert_eq!(p.len(), 15);
        assert_eq!(&p[..1], "(");
    }

    #[test]
    fn dinheiro_exemplo_do_usuario() {
        let o = Opts { seed: 1, perturb: PerturbCfg::default() };
        let out = transform("R$ 758,54", Action::Numbers, Category::Money, Some(Locale::Br), o);
        assert!(out.starts_with("R$ ") && out.contains(','), "{out}");
        let neg = transform("-1.500,00", Action::Numbers, Category::Money, Some(Locale::Br), o);
        assert!(neg.starts_with('-'), "{neg}");
    }
}
