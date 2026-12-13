//! A tiny, safe arithmetic-expression compiler. It parses a restricted expression (numbers, the operators
//! `+ - * / %`, parentheses, variable names and a few whitelisted functions) into an AST and emits the
//! equivalent Kotlin `Double` expression. Nothing from a spec is ever copied verbatim into generated code:
//! only recognised tokens become output, so a malformed or malicious formula can never inject Kotlin.
//!
//! Supported functions: round, floor, ceil, abs, sqrt, min, max, pow, log, ln, sin, cos, tan, clamp, iff
//! (iff(cond, a, b) chooses a when cond != 0). Comparisons `< > <= >= == !=` yield 1.0/0.0.

#[derive(Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Var(String),
    Unary(char, Box<Expr>),
    Bin(String, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

const FUNCS: &[(&str, usize)] = &[
    ("round", 1), ("floor", 1), ("ceil", 1), ("abs", 1), ("sqrt", 1), ("ln", 1), ("log", 1),
    ("sin", 1), ("cos", 1), ("tan", 1), ("min", 2), ("max", 2), ("pow", 2), ("clamp", 3), ("iff", 3),
];

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    vars: &'a [String],
}

impl<'a> Parser<'a> {
    fn ws(&mut self) { while self.i < self.s.len() && (self.s[self.i] as char).is_whitespace() { self.i += 1; } }
    fn peek(&self) -> u8 { if self.i < self.s.len() { self.s[self.i] } else { 0 } }

    fn eat(&mut self, c: u8) -> bool { self.ws(); if self.peek() == c { self.i += 1; true } else { false } }

    // expression := compare
    fn expr(&mut self) -> Result<Expr, String> { self.compare() }

    fn compare(&mut self) -> Result<Expr, String> {
        let mut left = self.add()?;
        loop {
            self.ws();
            let two = if self.i + 1 < self.s.len() { &self.s[self.i..self.i + 2] } else { &[] };
            let op = match two { b"<=" | b">=" | b"==" | b"!=" => { let o = std::str::from_utf8(two).unwrap().to_string(); self.i += 2; o }
                _ => match self.peek() { b'<' => { self.i += 1; "<".into() } b'>' => { self.i += 1; ">".into() } _ => break } };
            let right = self.add()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn add(&mut self) -> Result<Expr, String> {
        let mut left = self.mul()?;
        loop {
            self.ws();
            match self.peek() { b'+' => { self.i += 1; left = Expr::Bin("+".into(), Box::new(left), Box::new(self.mul()?)); }
                b'-' => { self.i += 1; left = Expr::Bin("-".into(), Box::new(left), Box::new(self.mul()?)); }
                _ => break }
        }
        Ok(left)
    }

    fn mul(&mut self) -> Result<Expr, String> {
        let mut left = self.unary()?;
        loop {
            self.ws();
            match self.peek() { b'*' => { self.i += 1; left = Expr::Bin("*".into(), Box::new(left), Box::new(self.unary()?)); }
                b'/' => { self.i += 1; left = Expr::Bin("/".into(), Box::new(left), Box::new(self.unary()?)); }
                b'%' => { self.i += 1; left = Expr::Bin("%".into(), Box::new(left), Box::new(self.unary()?)); }
                _ => break }
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        self.ws();
        if self.eat(b'-') { return Ok(Expr::Unary('-', Box::new(self.unary()?))); }
        if self.eat(b'+') { return self.unary(); }
        self.atom()
    }

    fn atom(&mut self) -> Result<Expr, String> {
        self.ws();
        let c = self.peek();
        if c == b'(' {
            self.i += 1;
            let e = self.expr()?;
            if !self.eat(b')') { return Err("missing )".into()); }
            return Ok(e);
        }
        if c.is_ascii_digit() || c == b'.' {
            let start = self.i;
            while self.i < self.s.len() && ((self.s[self.i] as char).is_ascii_digit() || self.s[self.i] == b'.') { self.i += 1; }
            let n: f64 = std::str::from_utf8(&self.s[start..self.i]).unwrap().parse().map_err(|_| "bad number")?;
            return Ok(Expr::Num(n));
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let start = self.i;
            while self.i < self.s.len() && ((self.s[self.i] as char).is_ascii_alphanumeric() || self.s[self.i] == b'_') { self.i += 1; }
            let name = std::str::from_utf8(&self.s[start..self.i]).unwrap().to_string();
            self.ws();
            if self.peek() == b'(' {
                self.i += 1;
                let Some(&(_, arity)) = FUNCS.iter().find(|(n, _)| *n == name) else { return Err(format!("unknown function {name}")) };
                let mut args = vec![];
                if !self.eat(b')') {
                    loop {
                        args.push(self.expr()?);
                        if self.eat(b')') { break; }
                        if !self.eat(b',') { return Err("expected , or )".into()); }
                    }
                }
                if args.len() != arity { return Err(format!("{name} needs {arity} argument(s)")); }
                return Ok(Expr::Call(name, args));
            }
            // named constants
            match name.as_str() {
                "pi" | "PI" => return Ok(Expr::Num(std::f64::consts::PI)),
                "e" | "E" => return Ok(Expr::Num(std::f64::consts::E)),
                _ => {}
            }
            if !self.vars.iter().any(|v| v == &name) { return Err(format!("unknown variable {name}")); }
            return Ok(Expr::Var(name));
        }
        Err(format!("unexpected character '{}'", c as char))
    }
}

/// Parse an expression, allowing only the given variable names.
pub fn parse(src: &str, vars: &[String]) -> Result<Expr, String> {
    if src.len() > 2000 { return Err("expression too long".into()); }
    let mut p = Parser { s: src.as_bytes(), i: 0, vars };
    let e = p.expr()?;
    p.ws();
    if p.i != p.s.len() { return Err(format!("unexpected '{}'", &src[p.i..])); }
    Ok(e)
}

/// Emit a Kotlin Double expression. Variables are referenced as-is (the caller guarantees a Double val of that
/// name is in scope). Comparisons produce 1.0/0.0.
pub fn to_kotlin(e: &Expr) -> String {
    match e {
        Expr::Num(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 { format!("{:.1}", n) } else { format!("{n}") }
        }
        Expr::Var(v) => v.clone(),
        Expr::Unary(op, x) => format!("({op}{})", to_kotlin(x)),
        Expr::Bin(op, a, b) => match op.as_str() {
            "<" | ">" | "<=" | ">=" => format!("(if ({} {op} {}) 1.0 else 0.0)", to_kotlin(a), to_kotlin(b)),
            "==" => format!("(if ({} == {}) 1.0 else 0.0)", to_kotlin(a), to_kotlin(b)),
            "!=" => format!("(if ({} != {}) 1.0 else 0.0)", to_kotlin(a), to_kotlin(b)),
            "%" => format!("({} % {})", to_kotlin(a), to_kotlin(b)),
            _ => format!("({} {op} {})", to_kotlin(a), to_kotlin(b)),
        },
        Expr::Call(name, args) => {
            let a: Vec<String> = args.iter().map(to_kotlin).collect();
            match name.as_str() {
                "round" => format!("kotlin.math.round({})", a[0]),
                "floor" => format!("kotlin.math.floor({})", a[0]),
                "ceil" => format!("kotlin.math.ceil({})", a[0]),
                "abs" => format!("kotlin.math.abs({})", a[0]),
                "sqrt" => format!("kotlin.math.sqrt({})", a[0]),
                "ln" => format!("kotlin.math.ln({})", a[0]),
                "log" => format!("kotlin.math.log10({})", a[0]),
                "sin" => format!("kotlin.math.sin({})", a[0]),
                "cos" => format!("kotlin.math.cos({})", a[0]),
                "tan" => format!("kotlin.math.tan({})", a[0]),
                "min" => format!("kotlin.math.min({}, {})", a[0], a[1]),
                "max" => format!("kotlin.math.max({}, {})", a[0], a[1]),
                "pow" => format!("Math.pow({}, {})", a[0], a[1]),
                "clamp" => format!("({}).coerceIn({}, {})", a[0], a[1], a[2]),
                "iff" => format!("(if (({}) != 0.0) {} else {})", a[0], a[1], a[2]),
                _ => "0.0".into(),
            }
        }
    }
}

/// Parse and compile in one step; returns a Kotlin Double expression, or an error.
pub fn compile(src: &str, vars: &[String]) -> Result<String, String> {
    Ok(to_kotlin(&parse(src, vars)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v() -> Vec<String> { vec!["bill".into(), "tip".into(), "people".into(), "weight".into(), "height".into()] }

    #[test]
    fn compiles_valid_expressions() {
        assert!(compile("bill * (1 + tip/100) / people", &v()).is_ok());
        assert_eq!(compile("2 + 3 * 4", &v()).unwrap(), "(2.0 + (3.0 * 4.0))");
        assert!(compile("weight / pow(height/100, 2)", &v()).unwrap().contains("Math.pow"));
        assert!(compile("round(bill * 100) / 100", &v()).unwrap().contains("kotlin.math.round"));
        assert!(compile("clamp(tip, 0, 100)", &v()).unwrap().contains("coerceIn"));
        assert!(compile("iff(people > 1, bill/people, bill)", &v()).unwrap().contains("if ("));
        assert!(compile("-weight + 3", &v()).is_ok());
        assert!(compile("pi * 2", &v()).unwrap().contains("3.14159"));
    }

    #[test]
    fn rejects_unsafe_or_invalid() {
        assert!(compile("System.exit(0)", &v()).is_err());      // unknown function
        assert!(compile("foobar + 1", &v()).is_err());           // unknown variable
        assert!(compile("bill ; drop", &v()).is_err());          // stray token
        assert!(compile("bill +", &v()).is_err());               // incomplete
        assert!(compile("(bill", &v()).is_err());                // unbalanced
        assert!(compile("min(bill)", &v()).is_err());            // wrong arity
        assert!(compile("\"evil\"", &v()).is_err());             // string literal
        assert!(compile("bill.hashCode()", &v()).is_err());      // member access
    }

    #[test]
    fn no_raw_identifiers_leak() {
        // Only whitelisted variables survive; anything else is a parse error, so no injection is possible.
        for bad in ["Runtime", "ProcessBuilder", "println(1)", "javaClass"] {
            assert!(compile(bad, &v()).is_err(), "{bad} should be rejected");
        }
    }
}
