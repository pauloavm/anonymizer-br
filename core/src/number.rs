//! Detecção de formato numérico (vírgula/ponto) e variação discreta de valores.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// Convenção de separadores de um número.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Locale {
    /// 1.234,56 (Brasil/Europa): ponto = milhar, vírgula = decimal
    Br,
    /// 1,234.56 (EUA): vírgula = milhar, ponto = decimal
    Us,
}

impl Locale {
    pub fn decimal(self) -> char {
        match self {
            Locale::Br => ',',
            Locale::Us => '.',
        }
    }
    pub fn thousands(self) -> char {
        match self {
            Locale::Br => '.',
            Locale::Us => ',',
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NegStyle {
    None,
    Minus,       // -123
    Parens,      // (123)
    TrailingMinus, // 123-
}

/// Um número já decomposto, com tudo que é preciso para reescrevê-lo igual.
#[derive(Clone, Debug)]
pub struct Parsed {
    pub prefix: String, // "R$ ", "$", ...
    pub suffix: String, // " %", " reais", ...
    pub neg: NegStyle,
    pub value: f64, // sempre >= 0; o sinal está em `neg`
    pub decimals: usize,
    pub use_thousands: bool,
    pub locale: Locale,
}

/// Resultado de olhar um único texto: o separador é certo, ambíguo ou não há.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    Certain(Locale),
    Ambiguous,
    NoSeparator,
}

fn split_affixes(s: &str) -> Option<(String, String, NegStyle, String)> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let mut neg = NegStyle::None;
    let mut body = t;
    // (R$ 10,00)
    if body.starts_with('(') && body.ends_with(')') {
        neg = NegStyle::Parens;
        body = &body[1..body.len() - 1];
    }
    let is_num_char = |c: char| c.is_ascii_digit() || c == '.' || c == ',';
    let first = body.find(is_num_char)?;
    let last = body.rfind(is_num_char)?;
    let mut prefix = body[..first].to_string();
    let mut suffix = body[last + 1..].to_string();
    let core = body[first..=last].to_string();
    // sinal antes do prefixo ("-R$ 10") ou colado ao número ("R$ -10")
    if neg == NegStyle::None {
        if let Some(p) = prefix.strip_suffix('-') {
            neg = NegStyle::Minus;
            prefix = format!("{}", p);
            // preserva "-R$ " reconstruindo na saída com o sinal antes do prefixo
            prefix = format!("\u{0}{}", prefix); // marcador: sinal vem antes do prefixo
        } else if prefix.trim_start().starts_with('-') {
            neg = NegStyle::Minus;
            prefix = prefix.replacen('-', "\u{0}", 1);
        } else if let Some(s2) = suffix.strip_prefix('-') {
            neg = NegStyle::TrailingMinus;
            suffix = s2.to_string();
        }
    }
    // só aceita prefixos/sufixos curtos e sem dígitos (evita tratar "ab12cd" como número)
    if prefix.chars().count() > 6 || suffix.chars().count() > 10 {
        return None;
    }
    if prefix.chars().any(|c| c.is_alphanumeric()) && prefix.chars().filter(|c| c.is_alphabetic()).count() > 3 {
        return None;
    }
    Some((prefix, suffix, neg, core))
}

/// Analisa só o miolo ("1.234,56") e diz o que dá para concluir sobre o separador.
pub fn hint_core(core: &str) -> Hint {
    let dots = core.matches('.').count();
    let commas = core.matches(',').count();
    match (dots, commas) {
        (0, 0) => Hint::NoSeparator,
        (_, _) if dots > 0 && commas > 0 => {
            // o último separador é o decimal
            if core.rfind('.').unwrap() > core.rfind(',').unwrap() {
                Hint::Certain(Locale::Us)
            } else {
                Hint::Certain(Locale::Br)
            }
        }
        (d, 0) => {
            if d > 1 {
                // 1.234.567 -> ponto é milhar
                Hint::Certain(Locale::Br)
            } else {
                let after = core.len() - core.find('.').unwrap() - 1;
                if after == 3 { Hint::Ambiguous } else { Hint::Certain(Locale::Us) }
            }
        }
        (0, c) => {
            if c > 1 {
                Hint::Certain(Locale::Us)
            } else {
                let after = core.len() - core.find(',').unwrap() - 1;
                if after == 3 { Hint::Ambiguous } else { Hint::Certain(Locale::Br) }
            }
        }
        _ => Hint::Ambiguous,
    }
}

pub fn hint(s: &str) -> Hint {
    match split_affixes(s) {
        Some((_, _, _, core)) => hint_core(&core),
        None => Hint::NoSeparator,
    }
}

/// Descobre a convenção predominante em uma amostra de valores de uma coluna.
/// Retorna `None` se não houve nenhum indício (só inteiros sem separador).
pub fn detect_locale<'a, I: IntoIterator<Item = &'a str>>(samples: I) -> Option<Locale> {
    let (mut br, mut us) = (0usize, 0usize);
    for s in samples {
        if let Hint::Certain(l) = hint(s) {
            match l {
                Locale::Br => br += 1,
                Locale::Us => us += 1,
            }
        }
    }
    match (br, us) {
        (0, 0) => None,
        (b, u) if b >= u => Some(Locale::Br),
        _ => Some(Locale::Us),
    }
}

/// Converte texto em número usando a convenção dada (ou a inferida do próprio texto).
pub fn parse(s: &str, col_locale: Option<Locale>) -> Option<Parsed> {
    let (prefix, suffix, neg, core) = split_affixes(s)?;
    let locale = match hint_core(&core) {
        Hint::Certain(l) => l,
        // ambíguo ("1.234"): segue a coluna; sem pista, assume Brasil
        Hint::Ambiguous | Hint::NoSeparator => col_locale.unwrap_or(Locale::Br),
    };
    let (dec, th) = (locale.decimal(), locale.thousands());
    if core.starts_with(dec) && core.len() == 1 {
        return None;
    }
    // o separador de milhar só vale se os grupos tiverem 3 dígitos
    let int_part;
    let frac_part;
    match core.rfind(dec) {
        Some(i) => {
            int_part = &core[..i];
            frac_part = &core[i + 1..];
        }
        None => {
            int_part = &core[..];
            frac_part = "";
        }
    }
    if int_part.contains(dec) || frac_part.contains(th) || frac_part.contains(dec) {
        return None;
    }
    let use_thousands = int_part.contains(th);
    if use_thousands {
        let groups: Vec<&str> = int_part.split(th).collect();
        if groups[0].is_empty() || groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3) {
            return None;
        }
    }
    let digits: String = int_part.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || !frac_part.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // zeros à esquerda ("00123") costumam ser códigos, não valores
    if digits.len() > 1 && digits.starts_with('0') && frac_part.is_empty() {
        return None;
    }
    let value: f64 = format!("{}.{}", digits, if frac_part.is_empty() { "0" } else { frac_part })
        .parse()
        .ok()?;
    Some(Parsed {
        prefix,
        suffix,
        neg,
        value,
        decimals: frac_part.len(),
        use_thousands,
        locale,
    })
}

/// Escreve o número no mesmo formato do original.
pub fn format(p: &Parsed, value: f64) -> String {
    let (dec, th) = (p.locale.decimal(), p.locale.thousands());
    let raw = format!("{:.*}", p.decimals, value.abs());
    let (int_s, frac_s) = match raw.split_once('.') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (raw.clone(), String::new()),
    };
    let int_fmt = if p.use_thousands {
        let mut out = String::new();
        for (i, ch) in int_s.chars().enumerate() {
            if i > 0 && (int_s.len() - i) % 3 == 0 {
                out.push(th);
            }
            out.push(ch);
        }
        out
    } else {
        int_s
    };
    let num = if p.decimals > 0 { format!("{}{}{}", int_fmt, dec, frac_s) } else { int_fmt };
    let is_zero = value.abs() < 0.5 * 10f64.powi(-(p.decimals as i32));
    let neg = p.neg != NegStyle::None && !is_zero;
    let pre = p.prefix.replace('\u{0}', if neg && p.neg == NegStyle::Minus { "-" } else { "" });
    match (neg, p.neg) {
        (true, NegStyle::Parens) => format!("({}{}{})", pre, num, p.suffix),
        (true, NegStyle::TrailingMinus) => format!("{}{}-{}", pre, num, p.suffix),
        (true, NegStyle::Minus) => {
            if p.prefix.contains('\u{0}') {
                format!("{}{}{}", pre, num, p.suffix) // "-R$ 10"
            } else {
                format!("{}-{}{}", pre, num, p.suffix)
            }
        }
        _ => format!("{}{}{}", pre, num, p.suffix),
    }
}

/// Configuração da variação numérica.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PerturbCfg {
    /// Variação mínima em % do valor (ex.: 0.3)
    pub min_pct: f64,
    /// Variação máxima em % do valor (ex.: 4.0)
    pub max_pct: f64,
}

impl Default for PerturbCfg {
    fn default() -> Self {
        Self { min_pct: 0.3, max_pct: 4.0 }
    }
}

/// Varia o valor de forma pequena e determinística: o mesmo texto com a mesma
/// semente sempre dá o mesmo resultado. O sinal é preservado e o formato também.
/// Texto que não é número volta como `None`.
pub fn perturb(s: &str, col_locale: Option<Locale>, seed: u64, cfg: PerturbCfg) -> Option<String> {
    let p = parse(s, col_locale)?;
    if p.value == 0.0 {
        return Some(s.to_string());
    }
    let mut rng = Rng::from_str_seed(seed, s);
    let (lo, hi) = (cfg.min_pct.min(cfg.max_pct) / 100.0, cfg.max_pct.max(cfg.min_pct) / 100.0);
    let step = 10f64.powi(-(p.decimals as i32));
    let mut out = p.value;
    for _ in 0..8 {
        let mag = lo + (hi - lo) * rng.next_f64();
        let sign = if rng.next_f64() < 0.5 { -1.0 } else { 1.0 };
        let mut cand = p.value * (1.0 + sign * mag);
        // arredonda para a mesma quantidade de casas
        cand = (cand / step).round() * step;
        // nunca troca o sinal nem zera
        if cand > 0.0 && (cand - p.value).abs() >= step * 0.5 {
            out = cand;
            break;
        }
    }
    if (out - p.value).abs() < step * 0.5 {
        // valores minúsculos: força pelo menos 1 unidade da última casa
        out = p.value + step;
    }
    Some(format(&p, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecta_formatos() {
        assert_eq!(hint("1.234,56"), Hint::Certain(Locale::Br));
        assert_eq!(hint("1,234.56"), Hint::Certain(Locale::Us));
        assert_eq!(hint("758,54"), Hint::Certain(Locale::Br));
        assert_eq!(hint("758.54"), Hint::Certain(Locale::Us));
        assert_eq!(hint("1.234"), Hint::Ambiguous);
        assert_eq!(hint("1.234.567"), Hint::Certain(Locale::Br));
        assert_eq!(hint("1,234,567"), Hint::Certain(Locale::Us));
        assert_eq!(hint("R$ 10"), Hint::NoSeparator);
    }

    #[test]
    fn coluna_decide_ambiguos() {
        let col = ["1.234", "10,50", "3.200,00", "7"];
        assert_eq!(detect_locale(col.iter().copied()), Some(Locale::Br));
        let col = ["1,234", "10.50", "3,200.00"];
        assert_eq!(detect_locale(col.iter().copied()), Some(Locale::Us));
        let p = parse("1.234", Some(Locale::Us)).unwrap();
        assert_eq!(p.value, 1.234);
        let p = parse("1.234", Some(Locale::Br)).unwrap();
        assert_eq!(p.value, 1234.0);
    }

    #[test]
    fn formato_preservado() {
        let cfg = PerturbCfg::default();
        for s in ["R$ 758,54", "R$ 1.234,56", "1,234.56", "-R$ 10,00", "R$ -10,00", "(1.500,00)", "12,5 %", "1234,50", "42"] {
            let out = perturb(s, None, 7, cfg).unwrap();
            assert_ne!(out, s, "{s} não mudou");
            let a = parse(s, None).unwrap();
            let b = parse(&out, Some(a.locale)).unwrap();
            assert_eq!(a.prefix, b.prefix, "{s} -> {out}");
            assert_eq!(a.suffix, b.suffix, "{s} -> {out}");
            assert_eq!(a.neg, b.neg, "{s} -> {out}");
            assert_eq!(a.decimals, b.decimals, "{s} -> {out}");
            assert!(a.use_thousands == b.use_thousands || b.value < 1000.0, "{s} -> {out}");
            let ratio = (b.value - a.value).abs() / a.value;
            assert!(ratio <= 0.045, "{s} -> {out} variou {ratio}");
        }
    }

    #[test]
    fn sinal_negativo_continua() {
        let cfg = PerturbCfg::default();
        for i in 0..200u64 {
            let out = perturb("-758,54", None, i, cfg).unwrap();
            assert!(out.starts_with('-'), "{out}");
        }
    }

    #[test]
    fn deterministico() {
        let cfg = PerturbCfg::default();
        assert_eq!(perturb("R$ 758,54", None, 1, cfg), perturb("R$ 758,54", None, 1, cfg));
        assert_ne!(perturb("R$ 758,54", None, 1, cfg), perturb("R$ 758,54", None, 2, cfg));
    }

    #[test]
    fn nao_numeros() {
        assert!(perturb("abc", None, 1, PerturbCfg::default()).is_none());
        assert!(perturb("00123", None, 1, PerturbCfg::default()).is_none());
        assert!(perturb("", None, 1, PerturbCfg::default()).is_none());
    }
}
