//! Вычислительное ядро: токенизатор + рекурсивный парсер выражений.

use serde::{Deserialize, Serialize};
use std::f64::consts::{E, PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum AngleMode {
    Deg,
    Rad,
    Grad,
}

impl AngleMode {
    pub const ALL: [AngleMode; 3] = [AngleMode::Deg, AngleMode::Rad, AngleMode::Grad];

    pub fn label(self) -> &'static str {
        match self {
            AngleMode::Deg => "DEG",
            AngleMode::Rad => "RAD",
            AngleMode::Grad => "GRAD",
        }
    }

    pub fn next(self) -> Self {
        match self {
            AngleMode::Deg => AngleMode::Rad,
            AngleMode::Rad => AngleMode::Grad,
            AngleMode::Grad => AngleMode::Deg,
        }
    }

    fn to_rad(self, x: f64) -> f64 {
        match self {
            AngleMode::Deg => x.to_radians(),
            AngleMode::Rad => x,
            AngleMode::Grad => x * PI / 200.0,
        }
    }

    fn from_rad(self, x: f64) -> f64 {
        match self {
            AngleMode::Deg => x.to_degrees(),
            AngleMode::Rad => x,
            AngleMode::Grad => x * 200.0 / PI,
        }
    }
}

#[derive(Clone, Copy)]
pub struct EvalCtx {
    pub angle: AngleMode,
    pub programmer: bool,
    pub base: u32,
    pub ans: f64,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Id(String),
    Op(char),
    Shl,
    Shr,
    LP,
    RP,
}

fn tokenize(src: &str, ctx: &EvalCtx) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = src
        .chars()
        .map(|c| match c {
            '×' | '·' => '*',
            '÷' => '/',
            '−' | '–' => '-',
            ',' => '.',
            c => c,
        })
        .collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if ctx.programmer && c.is_ascii_hexdigit() {
            let st = i;
            while i < chars.len() && chars[i].is_ascii_hexdigit() {
                i += 1;
            }
            let s: String = chars[st..i].iter().collect();
            let v = i64::from_str_radix(&s, ctx.base)
                .map_err(|_| format!("Недопустимое число: {s}"))?;
            out.push(Tok::Num(v as f64));
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let st = i;
            let mut seen_e = false;
            while i < chars.len() {
                let d = chars[i];
                if d.is_ascii_digit() || d == '.' {
                    i += 1;
                } else if (d == 'e' || d == 'E')
                    && !seen_e
                    && i > st
                    && i + 1 < chars.len()
                    && (chars[i + 1].is_ascii_digit()
                        || ((chars[i + 1] == '+' || chars[i + 1] == '-')
                            && i + 2 < chars.len()
                            && chars[i + 2].is_ascii_digit()))
                {
                    seen_e = true;
                    i += 2;
                } else {
                    break;
                }
            }
            let s: String = chars[st..i].iter().collect();
            let v: f64 = s.parse().map_err(|_| format!("Неверное число: {s}"))?;
            out.push(Tok::Num(v));
            continue;
        }
        let special = match c {
            'π' => Some("pi"),
            'τ' => Some("tau"),
            '√' => Some("sqrt"),
            '∛' => Some("cbrt"),
            _ => None,
        };
        if let Some(name) = special {
            out.push(Tok::Id(name.into()));
            i += 1;
            continue;
        }
        if c.is_alphabetic() {
            let st = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let s: String = chars[st..i].iter().collect::<String>().to_lowercase();
            out.push(Tok::Id(s));
            continue;
        }
        if c == '<' || c == '>' {
            if i + 1 < chars.len() && chars[i + 1] == c {
                out.push(if c == '<' { Tok::Shl } else { Tok::Shr });
                i += 2;
                continue;
            }
            return Err("Неизвестный оператор".into());
        }
        match c {
            '(' => out.push(Tok::LP),
            ')' => out.push(Tok::RP),
            '+' | '-' | '*' | '/' | '^' | '%' | '!' | '&' | '|' | '~' => out.push(Tok::Op(c)),
            _ => return Err(format!("Неизвестный символ: {c}")),
        }
        i += 1;
    }
    Ok(out)
}

type R = Result<f64, String>;

struct Parser<'a> {
    t: Vec<Tok>,
    p: usize,
    ctx: &'a EvalCtx,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.p)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.t.get(self.p).cloned();
        if t.is_some() {
            self.p += 1;
        }
        t
    }

    fn is_op(&self, c: char) -> bool {
        matches!(self.peek(), Some(Tok::Op(x)) if *x == c)
    }

    // | (самый низкий приоритет)
    fn or(&mut self) -> R {
        let mut a = self.xor()?;
        while self.is_op('|') {
            self.p += 1;
            let b = self.xor()?;
            a = ((a as i64) | (b as i64)) as f64;
        }
        Ok(a)
    }

    // ^ как XOR только в режиме программиста (иначе это степень)
    fn xor(&mut self) -> R {
        let mut a = self.and()?;
        while self.ctx.programmer && self.is_op('^') {
            self.p += 1;
            let b = self.and()?;
            a = ((a as i64) ^ (b as i64)) as f64;
        }
        Ok(a)
    }

    fn and(&mut self) -> R {
        let mut a = self.shift()?;
        while self.is_op('&') {
            self.p += 1;
            let b = self.shift()?;
            a = ((a as i64) & (b as i64)) as f64;
        }
        Ok(a)
    }

    fn shift(&mut self) -> R {
        let mut a = self.add()?;
        loop {
            let left = match self.peek() {
                Some(Tok::Shl) => true,
                Some(Tok::Shr) => false,
                _ => break,
            };
            self.p += 1;
            let b = self.add()? as i64;
            let x = a as i64;
            let s = b.clamp(0, 63) as u32;
            a = (if left { x.wrapping_shl(s) } else { x >> s }) as f64;
        }
        Ok(a)
    }

    fn add(&mut self) -> R {
        let mut a = self.mul()?;
        loop {
            if self.is_op('+') {
                self.p += 1;
                a += self.mul()?;
            } else if self.is_op('-') {
                self.p += 1;
                a -= self.mul()?;
            } else {
                break;
            }
        }
        Ok(a)
    }

    fn mul(&mut self) -> R {
        let mut a = self.unary()?;
        loop {
            if self.is_op('*') {
                self.p += 1;
                a *= self.unary()?;
            } else if self.is_op('/') {
                self.p += 1;
                let b = self.unary()?;
                a = self.div(a, b)?;
            } else if self.is_op('%') {
                self.p += 1;
                let b = self.unary()?;
                a = self.modulo(a, b)?;
            } else if !self.ctx.programmer
                && matches!(self.peek(), Some(Tok::LP) | Some(Tok::Id(_)))
            {
                // неявное умножение: 2(3+4), 2π
                a *= self.unary()?;
            } else {
                break;
            }
        }
        Ok(a)
    }

    fn div(&self, a: f64, b: f64) -> R {
        if self.ctx.programmer {
            (a as i64)
                .checked_div(b as i64)
                .map(|v| v as f64)
                .ok_or_else(|| "Деление на ноль".to_string())
        } else if b == 0.0 {
            Err("Деление на ноль".into())
        } else {
            Ok(a / b)
        }
    }

    fn modulo(&self, a: f64, b: f64) -> R {
        if self.ctx.programmer {
            (a as i64)
                .checked_rem(b as i64)
                .map(|v| v as f64)
                .ok_or_else(|| "Деление на ноль".to_string())
        } else if b == 0.0 {
            Err("Деление на ноль".into())
        } else {
            Ok(a % b)
        }
    }

    fn unary(&mut self) -> R {
        if self.is_op('-') {
            self.p += 1;
            return Ok(-self.unary()?);
        }
        if self.is_op('+') {
            self.p += 1;
            return self.unary();
        }
        if self.is_op('~') {
            self.p += 1;
            let v = self.unary()?;
            return Ok((!(v as i64)) as f64);
        }
        self.pow()
    }

    fn pow(&mut self) -> R {
        let base = self.postfix()?;
        if !self.ctx.programmer && self.is_op('^') {
            self.p += 1;
            let e = self.unary()?;
            let r = base.powf(e);
            if r.is_nan() {
                return Err("Недопустимая операция".into());
            }
            return Ok(r);
        }
        Ok(base)
    }

    fn postfix(&mut self) -> R {
        let mut v = self.primary()?;
        while !self.ctx.programmer && self.is_op('!') {
            self.p += 1;
            v = factorial(v)?;
        }
        Ok(v)
    }

    fn primary(&mut self) -> R {
        match self.next() {
            Some(Tok::Num(v)) => Ok(v),
            Some(Tok::LP) => {
                let v = self.or()?;
                match self.next() {
                    Some(Tok::RP) => Ok(v),
                    _ => Err("Нет закрывающей скобки".into()),
                }
            }
            Some(Tok::Id(name)) => self.ident(&name),
            Some(_) => Err("Неожиданный символ".into()),
            None => Err("Неполное выражение".into()),
        }
    }

    fn ident(&mut self, name: &str) -> R {
        match name {
            "pi" => return Ok(PI),
            "e" => return Ok(E),
            "tau" => return Ok(TAU),
            "ans" => return Ok(self.ctx.ans),
            _ => {}
        }
        if !matches!(self.peek(), Some(Tok::LP)) {
            return Err(format!("Неизвестное имя: {name}"));
        }
        self.p += 1;
        let x = self.or()?;
        match self.next() {
            Some(Tok::RP) => {}
            _ => return Err("Нет закрывающей скобки".into()),
        }
        let a = self.ctx.angle;
        let bad = || "Недопустимый ввод".to_string();
        let r = match name {
            "sin" => snap(a.to_rad(x).sin()),
            "cos" => snap(a.to_rad(x).cos()),
            "tan" => snap(a.to_rad(x).tan()),
            "asin" => {
                if !(-1.0..=1.0).contains(&x) {
                    return Err(bad());
                }
                a.from_rad(x.asin())
            }
            "acos" => {
                if !(-1.0..=1.0).contains(&x) {
                    return Err(bad());
                }
                a.from_rad(x.acos())
            }
            "atan" => a.from_rad(x.atan()),
            "sinh" => x.sinh(),
            "cosh" => x.cosh(),
            "tanh" => x.tanh(),
            "ln" => {
                if x <= 0.0 {
                    return Err(bad());
                }
                x.ln()
            }
            "log" => {
                if x <= 0.0 {
                    return Err(bad());
                }
                x.log10()
            }
            "log2" => {
                if x <= 0.0 {
                    return Err(bad());
                }
                x.log2()
            }
            "sqrt" => {
                if x < 0.0 {
                    return Err(bad());
                }
                x.sqrt()
            }
            "cbrt" => x.cbrt(),
            "abs" => x.abs(),
            "exp" => x.exp(),
            "floor" => x.floor(),
            "ceil" => x.ceil(),
            "round" => x.round(),
            "fact" => factorial(x)?,
            _ => return Err(format!("Неизвестная функция: {name}")),
        };
        if r.is_nan() || r.is_infinite() {
            Err("Результат не определён".into())
        } else {
            Ok(r)
        }
    }
}

fn snap(x: f64) -> f64 {
    if x.abs() < 1e-14 {
        0.0
    } else {
        x
    }
}

fn factorial(v: f64) -> R {
    if v < 0.0 || v.fract() != 0.0 {
        return Err("Факториал определён для целых n ≥ 0".into());
    }
    if v > 170.0 {
        return Err("Слишком большое число".into());
    }
    let mut r = 1.0;
    let mut i = 2.0;
    while i <= v {
        r *= i;
        i += 1.0;
    }
    Ok(r)
}

/// Вычислить выражение. Недостающие закрывающие скобки добавляются автоматически.
pub fn eval(src: &str, ctx: &EvalCtx) -> Result<f64, String> {
    let mut toks = tokenize(src, ctx)?;
    if toks.is_empty() {
        return Err("Пусто".into());
    }
    let mut depth: i32 = 0;
    for t in &toks {
        match t {
            Tok::LP => depth += 1,
            Tok::RP => depth -= 1,
            _ => {}
        }
    }
    if depth < 0 {
        return Err("Лишняя закрывающая скобка".into());
    }
    for _ in 0..depth {
        toks.push(Tok::RP);
    }
    let mut p = Parser { t: toks, p: 0, ctx };
    let v = p.or()?;
    if p.p < p.t.len() {
        return Err("Неожиданный символ".into());
    }
    if v.is_nan() || v.is_infinite() {
        return Err("Результат не определён".into());
    }
    Ok(v)
}

/// Красивый вывод числа с заданным числом значащих цифр.
pub fn format_f64(v: f64, precision: usize) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if !(1e-9..1e15).contains(&a) {
        let s = format!("{:.*e}", precision.saturating_sub(1), v);
        let (m, e) = s.split_once('e').unwrap_or((s.as_str(), "0"));
        let m = if m.contains('.') {
            m.trim_end_matches('0').trim_end_matches('.')
        } else {
            m
        };
        return format!("{m}e{e}");
    }
    let mag = a.log10().floor() as i32;
    let decimals = (precision as i32 - 1 - mag).clamp(0, 30) as usize;
    let mut s = format!("{:.*}", decimals, v);
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".into();
    }
    s
}

/// Целое число в системе счисления base (знак + модуль).
pub fn format_int(v: f64, base: u32) -> String {
    let n = v as i64;
    let mag = n.unsigned_abs();
    let s = match base {
        16 => format!("{:X}", mag),
        8 => format!("{:o}", mag),
        2 => format!("{:b}", mag),
        _ => format!("{}", mag),
    };
    if n < 0 {
        format!("-{s}")
    } else {
        s
    }
}

/// Разбить цифры на группы по n справа налево.
pub fn group(s: &str, n: usize) -> String {
    let neg = s.starts_with('-');
    let chars: Vec<char> = s.trim_start_matches('-').chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && (chars.len() - i) % n == 0 {
            out.push(' ');
        }
        out.push(*c);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(prog: bool, base: u32) -> EvalCtx {
        EvalCtx { angle: AngleMode::Deg, programmer: prog, base, ans: 0.0 }
    }
    fn ev(s: &str) -> f64 {
        eval(s, &c(false, 10)).unwrap()
    }
    fn evp(s: &str, base: u32) -> f64 {
        eval(s, &c(true, base)).unwrap()
    }

    #[test]
    fn arithmetic() {
        assert_eq!(ev("2+3*4"), 14.0);
        assert_eq!(ev("-2^2"), -4.0);
        assert_eq!(ev("2^3^2"), 512.0);
        assert_eq!(ev("2^-1"), 0.5);
        assert_eq!(ev("(1+2)(3+4)"), 21.0);
        assert_eq!(ev("5!"), 120.0);
        assert_eq!(ev("10%3"), 1.0);
        assert_eq!(ev("2×3÷6−1"), 0.0);
        assert_eq!(ev("1.5e3"), 1500.0);
        assert_eq!(ev("(2+3"), 5.0); // авто-закрытие скобки
    }

    #[test]
    fn functions() {
        assert!((ev("sin(30)") - 0.5).abs() < 1e-12);
        assert_eq!(ev("cos(90)"), 0.0);
        assert!((ev("2π") - 2.0 * PI).abs() < 1e-12);
        assert_eq!(ev("sqrt(16)"), 4.0);
        assert!((ev("log(1000)") - 3.0).abs() < 1e-12);
        assert!(eval("1/0", &c(false, 10)).is_err());
        assert!(eval("sqrt(-1)", &c(false, 10)).is_err());
    }

    #[test]
    fn programmer() {
        assert_eq!(evp("FF+1", 16), 256.0);
        assert_eq!(evp("FF&F", 16), 15.0);
        assert_eq!(evp("1<<4", 10), 16.0);
        assert_eq!(evp("~0", 10), -1.0);
        assert_eq!(evp("7/2", 10), 3.0);
        assert_eq!(evp("1010^0110", 2), 12.0);
        assert!(eval("12", &c(true, 2)).is_err());
    }

    #[test]
    fn formatting() {
        assert_eq!(format_f64(0.1 + 0.2, 12), "0.3");
        assert_eq!(format_f64(5.0, 12), "5");
        assert_eq!(format_f64(1e20, 12), "1e20");
        assert_eq!(format_int(255.0, 16), "FF");
        assert_eq!(format_int(-5.0, 2), "-101");
        assert_eq!(group("11111111", 4), "1111 1111");
    }
}
