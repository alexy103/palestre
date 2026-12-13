//! Lecteur TOML minimal, écrit à la main (D-003) : il couvre le sous-ensemble utilisé par les `case.toml` du
//! corpus, et rien de plus.
//!
//! Pris en charge :
//! - une paire `clé = valeur` par ligne, clés nues (`budget`, `0`, `sense`…) ;
//! - les en-têtes de tableau de tables `[[nom]]` ;
//! - les valeurs : chaîne `"…"` (échappements `\"`, `\\`, `\n`, `\t`), entier signé, `true` / `false`,
//!   tableau `[…]` et table en ligne `{ … }`, imbriqués, **sur une seule ligne** ;
//! - les commentaires `#` et les lignes vides.
//!
//! Tout le reste (tables `[nom]`, chaînes multilignes, flottants, dates…) est refusé par une erreur, jamais
//! ignoré en silence.

use thiserror::Error;

/// Une valeur TOML.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Bool(bool),
    Array(Vec<Value>),
    /// Table : liste ordonnée de paires `(clé, valeur)`.
    Table(Vec<(String, Value)>),
}

/// Erreur de lecture, avec le numéro de ligne (à partir de 1).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("ligne {line} : {message}")]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

/// Lit un document complet et rend sa table racine.
///
/// Chaque `[[nom]]` ajoute une nouvelle table au tableau `nom` de la racine ; les paires qui suivent vont dans
/// cette table, jusqu'au prochain en-tête.
pub fn parse(text: &str) -> Result<Vec<(String, Value)>, ParseError> {
    let mut root: Vec<(String, Value)> = Vec::new();
    // Nom du tableau de tables en cours de remplissage, s'il y en a un.
    let mut current: Option<String> = None;

    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let err = |message: &str| ParseError {
            line,
            message: message.to_string(),
        };
        let mut cur = Cursor::new(raw);
        cur.skip_spaces();
        if cur.at_end_or_comment() {
            continue;
        }

        if cur.eat_str("[[") {
            let name = cur
                .key()
                .ok_or_else(|| err("nom de tableau attendu après `[[`"))?;
            if !cur.eat_str("]]") {
                return Err(err("`]]` attendu"));
            }
            cur.expect_line_end().map_err(|m| err(&m))?;
            push_array_table(&mut root, &name).map_err(|m| err(&m))?;
            current = Some(name);
            continue;
        }
        if cur.peek() == Some('[') {
            return Err(err("les tables `[nom]` ne sont pas prises en charge"));
        }

        let key = cur.key().ok_or_else(|| err("clé attendue"))?;
        cur.skip_spaces();
        if !cur.eat('=') {
            return Err(err("`=` attendu après la clé"));
        }
        let value = cur.value().map_err(|m| err(&m))?;
        cur.expect_line_end().map_err(|m| err(&m))?;

        let target = match &current {
            None => &mut root,
            Some(name) => last_array_table(&mut root, name).map_err(|m| err(&m))?,
        };
        if target.iter().any(|(k, _)| *k == key) {
            return Err(err(&format!("clé `{key}` définie deux fois")));
        }
        target.push((key, value));
    }
    Ok(root)
}

/// Ajoute une table vide au tableau `name` de la racine (en le créant au besoin).
fn push_array_table(root: &mut Vec<(String, Value)>, name: &str) -> Result<(), String> {
    match root.iter_mut().find(|(k, _)| k == name) {
        Some((_, Value::Array(items))) => {
            items.push(Value::Table(Vec::new()));
            Ok(())
        }
        Some(_) => Err(format!(
            "`{name}` existe déjà et n'est pas un tableau de tables"
        )),
        None => {
            root.push((
                name.to_string(),
                Value::Array(vec![Value::Table(Vec::new())]),
            ));
            Ok(())
        }
    }
}

/// Rend la dernière table du tableau `name`.
fn last_array_table<'a>(
    root: &'a mut [(String, Value)],
    name: &str,
) -> Result<&'a mut Vec<(String, Value)>, String> {
    match root.iter_mut().find(|(k, _)| k == name) {
        Some((_, Value::Array(items))) => match items.last_mut() {
            Some(Value::Table(table)) => Ok(table),
            _ => Err(format!("`{name}` ne se termine pas par une table")),
        },
        _ => Err(format!("tableau `{name}` introuvable")),
    }
}

/// Curseur sur les caractères d'une ligne.
struct Cursor {
    chars: Vec<char>,
    pos: usize,
}

impl Cursor {
    fn new(line: &str) -> Self {
        Cursor {
            chars: line.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_str(&mut self, s: &str) -> bool {
        let start = self.pos;
        for c in s.chars() {
            if !self.eat(c) {
                self.pos = start;
                return false;
            }
        }
        true
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t')) {
            self.pos += 1;
        }
    }

    fn at_end_or_comment(&self) -> bool {
        matches!(self.peek(), None | Some('#'))
    }

    /// Après une valeur ou un en-tête : seuls des espaces ou un commentaire peuvent suivre.
    fn expect_line_end(&mut self) -> Result<(), String> {
        self.skip_spaces();
        if self.at_end_or_comment() {
            Ok(())
        } else {
            Err("caractères inattendus en fin de ligne".to_string())
        }
    }

    /// Clé nue : lettres ASCII, chiffres, `_` et `-`.
    fn key(&mut self) -> Option<String> {
        self.skip_spaces();
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            self.pos += 1;
        }
        if self.pos == start {
            return None;
        }
        Some(self.chars.get(start..self.pos)?.iter().collect())
    }

    fn value(&mut self) -> Result<Value, String> {
        self.skip_spaces();
        match self.peek() {
            Some('"') => self.string().map(Value::Str),
            Some('[') => self.array(),
            Some('{') => self.inline_table(),
            Some('t' | 'f') => self.boolean(),
            Some(c) if c == '-' || c == '+' || c.is_ascii_digit() => self.integer(),
            Some(c) => Err(format!("valeur inattendue commençant par `{c}`")),
            None => Err("valeur attendue".to_string()),
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.eat('"');
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return Err("chaîne non terminée".to_string()),
                Some('"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some('\\') => {
                    self.pos += 1;
                    let escaped = match self.peek() {
                        Some('"') => '"',
                        Some('\\') => '\\',
                        Some('n') => '\n',
                        Some('t') => '\t',
                        _ => return Err("échappement non pris en charge".to_string()),
                    };
                    out.push(escaped);
                    self.pos += 1;
                }
                Some(c) => {
                    out.push(c);
                    self.pos += 1;
                }
            }
        }
    }

    fn integer(&mut self) -> Result<Value, String> {
        let start = self.pos;
        if matches!(self.peek(), Some('-' | '+')) {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '_') {
            self.pos += 1;
        }
        let text: String = self
            .chars
            .get(start..self.pos)
            .unwrap_or_default()
            .iter()
            .filter(|c| **c != '_')
            .collect();
        text.parse::<i64>()
            .map(Value::Int)
            .map_err(|_| format!("entier invalide `{text}`"))
    }

    fn boolean(&mut self) -> Result<Value, String> {
        if self.eat_str("true") {
            Ok(Value::Bool(true))
        } else if self.eat_str("false") {
            Ok(Value::Bool(false))
        } else {
            Err("`true` ou `false` attendu".to_string())
        }
    }

    fn array(&mut self) -> Result<Value, String> {
        self.eat('[');
        let mut items = Vec::new();
        loop {
            self.skip_spaces();
            if self.eat(']') {
                return Ok(Value::Array(items));
            }
            items.push(self.value()?);
            self.skip_spaces();
            if self.eat(',') {
                continue;
            }
            if self.eat(']') {
                return Ok(Value::Array(items));
            }
            return Err("`,` ou `]` attendu dans le tableau".to_string());
        }
    }

    fn inline_table(&mut self) -> Result<Value, String> {
        self.eat('{');
        let mut pairs: Vec<(String, Value)> = Vec::new();
        loop {
            self.skip_spaces();
            if self.eat('}') {
                return Ok(Value::Table(pairs));
            }
            let key = self.key().ok_or("clé attendue dans la table")?;
            self.skip_spaces();
            if !self.eat('=') {
                return Err("`=` attendu dans la table".to_string());
            }
            let value = self.value()?;
            if pairs.iter().any(|(k, _)| *k == key) {
                return Err(format!("clé `{key}` définie deux fois"));
            }
            pairs.push((key, value));
            self.skip_spaces();
            if self.eat(',') {
                continue;
            }
            if self.eat('}') {
                return Ok(Value::Table(pairs));
            }
            return Err("`,` ou `}` attendu dans la table".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get<'a>(table: &'a [(String, Value)], key: &str) -> &'a Value {
        &table.iter().find(|(k, _)| k == key).unwrap().1
    }

    #[test]
    fn lit_un_cas_complet() {
        let doc = parse(
            r#"
description = "an execution whose remaining gas is exactly zero"
category = "gas"   # commentaire

[[exec]]
budget = 12
mem = { 3 = 42, 200 = -5 }
answers = [{ sense = 0 }, { act = true }]

[[exec]]
"#,
        )
        .unwrap();
        assert_eq!(get(&doc, "category"), &Value::Str("gas".into()));
        let Value::Array(execs) = get(&doc, "exec") else {
            panic!("exec doit être un tableau")
        };
        assert_eq!(execs.len(), 2);
        let Value::Table(first) = &execs[0] else {
            panic!()
        };
        assert_eq!(get(first, "budget"), &Value::Int(12));
        assert_eq!(
            get(first, "mem"),
            &Value::Table(vec![
                ("3".into(), Value::Int(42)),
                ("200".into(), Value::Int(-5))
            ])
        );
        assert_eq!(execs[1], Value::Table(vec![]));
    }

    #[test]
    fn echappements_dans_les_chaines() {
        let doc = parse(r#"d = "a \"b\" \\ c""#).unwrap();
        assert_eq!(get(&doc, "d"), &Value::Str(r#"a "b" \ c"#.into()));
    }

    #[test]
    fn refuse_ce_qui_n_est_pas_pris_en_charge() {
        for bad in [
            "[table]",
            "x = 1.5",
            "x = \"non terminée",
            "x = 1 2",
            "x = [1, 2",
            "x = 1\nx = 2",
            "= 3",
        ] {
            assert!(parse(bad).is_err(), "aurait dû refuser : {bad:?}");
        }
    }

    #[test]
    fn signale_la_ligne_fautive() {
        let err = parse("a = 1\n\nb = @").unwrap_err();
        assert_eq!(err.line, 3);
    }
}
