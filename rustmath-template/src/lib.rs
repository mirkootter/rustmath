//! Renderer-independent display notation. Parse against the list of visible
//! arguments in input order. Each must occur once, in any display order.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Argument(usize),
    Symbol(char),
    Text(String),
    Relation(String),
    Row(Vec<Item>),
    Operator(Box<Item>),
    Scripts {
        base: Box<Item>,
        sub: Option<Box<Item>>,
        sup: Option<Box<Item>>,
    },
    Fraction(Box<Item>, Box<Item>),
    Radical(Box<Item>),
    BreakBefore(u16, Box<Item>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    root: Item,
    arity: usize,
}

impl Template {
    pub fn parse(source: &str, names: &[&str]) -> Result<Self, String> {
        let mut parser = Parser {
            rest: source,
            names,
            used: vec![false; names.len()],
        };
        let root = parser.row(0)?;
        if !parser.rest.is_empty() {
            return Err("unexpected `}` in display".into());
        }
        if let Some(i) = parser.used.iter().position(|used| !used) {
            return Err(format!("missing display argument `{}`", names[i]));
        }
        Ok(Self {
            root,
            arity: names.len(),
        })
    }

    pub fn root(&self) -> &Item {
        &self.root
    }

    pub fn arity(&self) -> usize {
        self.arity
    }
}

struct Parser<'a> {
    rest: &'a str,
    names: &'a [&'a str],
    used: Vec<bool>,
}

impl Parser<'_> {
    fn eat(&mut self, ch: char) -> bool {
        self.rest = self.rest.trim_start();
        if let Some(rest) = self.rest.strip_prefix(ch) {
            self.rest = rest;
            true
        } else {
            false
        }
    }

    fn word(&mut self) -> &str {
        let len = self
            .rest
            .find(|c: char| !c.is_alphanumeric())
            .unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(len);
        self.rest = rest;
        word
    }

    fn literal(&mut self) -> Result<String, String> {
        if !self.eat('{') {
            return Err("expected `{` before display literal".into());
        }
        let (text, rest) = self
            .rest
            .split_once('}')
            .ok_or("unclosed display literal")?;
        self.rest = rest;
        Ok(text.to_owned())
    }

    fn group(&mut self, depth: usize) -> Result<Box<Item>, String> {
        if !self.eat('{') {
            return Err("expected braced display argument".into());
        }
        let item = self.row(depth + 1)?;
        if !self.eat('}') {
            return Err("missing `}` in display".into());
        }
        Ok(Box::new(item))
    }

    fn argument(&mut self, name: &str) -> Result<Item, String> {
        let i = self
            .names
            .iter()
            .position(|n| *n == name)
            .ok_or_else(|| format!("unknown display argument `{name}`"))?;
        if self.used[i] {
            return Err(format!("repeated display argument `{name}`"));
        }
        self.used[i] = true;
        Ok(Item::Argument(i))
    }

    fn primary(&mut self, ch: char, depth: usize) -> Result<Item, String> {
        if ch == '{' {
            return Ok(*self.group(depth)?);
        }
        if ch.is_alphabetic() {
            let name = self.word().to_owned();
            return self.argument(&name);
        }
        self.rest = &self.rest[ch.len_utf8()..];
        match ch {
            '_' | '^' => Err("display script has no base".into()),
            '@' => match self.word().to_owned().as_str() {
                "arg" => {
                    let name = self.literal()?;
                    self.argument(&name)
                }
                "text" => Ok(Item::Text(self.literal()?)),
                "rel" => Ok(Item::Relation(self.literal()?)),
                "op" => Ok(Item::Operator(self.group(depth)?)),
                "frac" => Ok(Item::Fraction(self.group(depth)?, self.group(depth)?)),
                "sqrt" => Ok(Item::Radical(self.group(depth)?)),
                "break" => {
                    let penalty = self
                        .literal()?
                        .parse()
                        .map_err(|_| "invalid break penalty")?;
                    Ok(Item::BreakBefore(penalty, self.group(depth)?))
                }
                cmd => Err(format!("unknown display command `@{cmd}`")),
            },
            '\\' => {
                let next = self
                    .rest
                    .chars()
                    .next()
                    .ok_or("unfinished display escape")?;
                self.rest = &self.rest[next.len_utf8()..];
                Ok(Item::Symbol(next))
            }
            _ => Ok(Item::Symbol(ch)),
        }
    }

    fn row(&mut self, depth: usize) -> Result<Item, String> {
        if depth > 64 {
            return Err("display template nesting exceeds 64 levels".into());
        }
        let mut items = Vec::new();
        loop {
            self.rest = self.rest.trim_start();
            let Some(ch) = self.rest.chars().next() else {
                break;
            };
            if ch == '}' {
                break;
            }
            let base = self.primary(ch, depth)?;
            let (mut sub, mut sup) = (None, None);
            loop {
                let slot = if self.eat('_') {
                    &mut sub
                } else if self.eat('^') {
                    &mut sup
                } else {
                    break;
                };
                if slot.is_some() {
                    return Err("duplicate display script".into());
                }
                *slot = Some(self.group(depth)?);
            }
            items.push(if sub.is_some() || sup.is_some() {
                Item::Scripts {
                    base: Box::new(base),
                    sub,
                    sup,
                }
            } else {
                base
            });
        }
        match items.len() {
            0 => Err("empty display expression".into()),
            1 => Ok(items.pop().unwrap()),
            _ => Ok(Item::Row(items)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_each_named_slot_once_in_any_order() {
        let t = Template::parse("@frac{ψ}{@arg{base_1}}", &["base_1", "ψ"]).unwrap();
        assert_eq!(
            t.root(),
            &Item::Fraction(Box::new(Item::Argument(1)), Box::new(Item::Argument(0)))
        );
        for bad in [
            "a",
            "a b a",
            "a^{c}",
            "a^{b",
            "{a} b}",
            "a^b",
            "a^{b}^{1}",
            "@oops{a} b",
        ] {
            assert!(Template::parse(bad, &["a", "b"]).is_err(), "{bad}");
        }
    }
}
