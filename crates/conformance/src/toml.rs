//! Lecteur TOML minimal, écrit à la main (D-003). Il ne lit que ce dont les `case.toml` du corpus ont besoin :
//!
//! - une paire `clé = valeur` par ligne (clés simples : `budget`, `mem`, `0`, `200`…) ;
//! - les en-têtes `[[exec]]`, qui commencent une nouvelle exécution ;
//! - les valeurs : texte `"…"`, entier, `true` / `false`, tableau `[…]`, table `{ … }`, sur une seule ligne ;
//! - les commentaires `#` et les lignes vides.
//!
//! Tout le reste est refusé par une erreur qui donne le numéro de ligne : un cas mal lu en silence serait pire.

use thiserror::Error;

/// Une valeur TOML.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Bool(bool),
    Array(Vec<Value>),
    /// Une table : des paires (clé, valeur), dans l'ordre du fichier.
    Table(Vec<(String, Value)>),
}

/// Erreur de lecture, avec le numéro de ligne (la première ligne est la ligne 1).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("ligne {line} : {message}")]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

/// Lit un document et rend sa table principale.
///
/// Chaque `[[nom]]` ajoute une nouvelle table dans le tableau `nom` ; les paires qui suivent vont dans cette
/// table, jusqu'au prochain `[[…]]`.
pub fn parse(text: &str) -> Result<Vec<(String, Value)>, ParseError> {
    let mut root: Vec<(String, Value)> = Vec::new();
    // Le `[[nom]]` en cours, s'il y en a un.
    let mut current_section: Option<String> = None;

    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        match parse_line(line, &mut root, &mut current_section) {
            Ok(()) => {}
            Err(message) => {
                return Err(ParseError {
                    line: line_number,
                    message,
                });
            }
        }
    }
    Ok(root)
}

/// Traite une ligne du document.
fn parse_line(
    line: &str,
    root: &mut Vec<(String, Value)>,
    current_section: &mut Option<String>,
) -> Result<(), String> {
    let mut cursor = Cursor::new(line);
    cursor.skip_spaces();

    // Ligne vide ou commentaire : rien à faire.
    if cursor.at_end_of_line() {
        return Ok(());
    }

    // En-tête `[[nom]]`.
    if cursor.eat_text("[[") {
        let name = cursor.read_key()?;
        if !cursor.eat_text("]]") {
            return Err("`]]` attendu".to_string());
        }
        cursor.expect_end_of_line()?;
        start_section(root, &name)?;
        *current_section = Some(name);
        return Ok(());
    }
    if cursor.peek() == Some('[') {
        return Err("les tables `[nom]` ne sont pas prises en charge".to_string());
    }

    // Paire `clé = valeur`.
    let key = cursor.read_key()?;
    cursor.skip_spaces();
    if !cursor.eat('=') {
        return Err("`=` attendu après la clé".to_string());
    }
    let value = cursor.read_value()?;
    cursor.expect_end_of_line()?;

    // La paire va dans la section en cours, ou dans la table principale s'il n'y en a pas.
    let table = match current_section {
        Some(name) => last_table_of_section(root, name)?,
        None => root,
    };
    insert(table, key, value)
}

/// Ajoute une paire à une table, en refusant une clé déjà présente.
fn insert(table: &mut Vec<(String, Value)>, key: String, value: Value) -> Result<(), String> {
    for (existing, _) in table.iter() {
        if *existing == key {
            return Err(format!("clé `{key}` définie deux fois"));
        }
    }
    table.push((key, value));
    Ok(())
}

/// `[[nom]]` : ajoute une table vide dans le tableau `nom` (en le créant si besoin).
fn start_section(root: &mut Vec<(String, Value)>, name: &str) -> Result<(), String> {
    for (key, value) in root.iter_mut() {
        if key == name {
            return match value {
                Value::Array(items) => {
                    items.push(Value::Table(Vec::new()));
                    Ok(())
                }
                _ => Err(format!(
                    "`{name}` existe déjà et n'est pas une liste de tables"
                )),
            };
        }
    }
    root.push((
        name.to_string(),
        Value::Array(vec![Value::Table(Vec::new())]),
    ));
    Ok(())
}

/// La dernière table du tableau `nom` : celle que remplit la section en cours.
fn last_table_of_section<'a>(
    root: &'a mut [(String, Value)],
    name: &str,
) -> Result<&'a mut Vec<(String, Value)>, String> {
    for (key, value) in root.iter_mut() {
        if key == name {
            if let Value::Array(items) = value {
                if let Some(Value::Table(table)) = items.last_mut() {
                    return Ok(table);
                }
            }
        }
    }
    Err(format!("section `{name}` introuvable"))
}

/// Un curseur qui avance caractère par caractère dans une ligne.
struct Cursor {
    chars: Vec<char>,
    position: usize,
}

impl Cursor {
    fn new(line: &str) -> Cursor {
        Cursor {
            chars: line.chars().collect(),
            position: 0,
        }
    }

    /// Le caractère courant, sans avancer.
    fn peek(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    /// Avance d'un caractère si c'est `c`, et dit si c'était le cas.
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    /// Avance sur tout `text` s'il est là ; sinon ne bouge pas.
    fn eat_text(&mut self, text: &str) -> bool {
        let start = self.position;
        for c in text.chars() {
            if !self.eat(c) {
                self.position = start;
                return false;
            }
        }
        true
    }

    fn skip_spaces(&mut self) {
        while self.peek() == Some(' ') || self.peek() == Some('\t') {
            self.position += 1;
        }
    }

    /// Fin de ligne, ou début d'un commentaire ?
    fn at_end_of_line(&self) -> bool {
        self.peek().is_none() || self.peek() == Some('#')
    }

    /// Après une valeur : seuls des espaces ou un commentaire peuvent suivre.
    fn expect_end_of_line(&mut self) -> Result<(), String> {
        self.skip_spaces();
        if self.at_end_of_line() {
            Ok(())
        } else {
            Err("caractères inattendus en fin de ligne".to_string())
        }
    }

    /// Une clé : lettres, chiffres, `_` et `-`.
    fn read_key(&mut self) -> Result<String, String> {
        self.skip_spaces();
        let mut key = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                key.push(c);
                self.position += 1;
            } else {
                break;
            }
        }
        if key.is_empty() {
            return Err("clé attendue".to_string());
        }
        Ok(key)
    }

    /// Une valeur, reconnue à son premier caractère.
    fn read_value(&mut self) -> Result<Value, String> {
        self.skip_spaces();
        match self.peek() {
            Some('"') => self.read_string(),
            Some('[') => self.read_array(),
            Some('{') => self.read_table(),
            Some('t') | Some('f') => self.read_bool(),
            Some(c) if c == '-' || c == '+' || c.is_ascii_digit() => self.read_integer(),
            Some(c) => Err(format!("valeur inattendue commençant par `{c}`")),
            None => Err("valeur attendue".to_string()),
        }
    }

    /// `"texte"`, avec les échappements `\"`, `\\`, `\n` et `\t`.
    fn read_string(&mut self) -> Result<Value, String> {
        self.eat('"');
        let mut text = String::new();
        loop {
            match self.peek() {
                None => return Err("texte non terminé".to_string()),
                Some('"') => {
                    self.position += 1;
                    return Ok(Value::Str(text));
                }
                Some('\\') => {
                    self.position += 1;
                    match self.peek() {
                        Some('"') => text.push('"'),
                        Some('\\') => text.push('\\'),
                        Some('n') => text.push('\n'),
                        Some('t') => text.push('\t'),
                        _ => return Err("échappement non pris en charge".to_string()),
                    }
                    self.position += 1;
                }
                Some(c) => {
                    text.push(c);
                    self.position += 1;
                }
            }
        }
    }

    /// Un entier, avec un signe éventuel ; `_` est permis entre les chiffres (`1_000`).
    fn read_integer(&mut self) -> Result<Value, String> {
        let mut digits = String::new();
        if let Some(sign) = self.peek() {
            if sign == '-' || sign == '+' {
                digits.push(sign);
                self.position += 1;
            }
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                digits.push(c);
            } else if c != '_' {
                break;
            }
            self.position += 1;
        }
        match digits.parse::<i64>() {
            Ok(n) => Ok(Value::Int(n)),
            Err(_) => Err(format!("entier invalide `{digits}`")),
        }
    }

    fn read_bool(&mut self) -> Result<Value, String> {
        if self.eat_text("true") {
            Ok(Value::Bool(true))
        } else if self.eat_text("false") {
            Ok(Value::Bool(false))
        } else {
            Err("`true` ou `false` attendu".to_string())
        }
    }

    /// `[valeur, valeur, …]`
    fn read_array(&mut self) -> Result<Value, String> {
        self.eat('[');
        let mut items = Vec::new();
        loop {
            self.skip_spaces();
            if self.eat(']') {
                return Ok(Value::Array(items));
            }
            items.push(self.read_value()?);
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

    /// `{ clé = valeur, clé = valeur, … }`
    fn read_table(&mut self) -> Result<Value, String> {
        self.eat('{');
        let mut table = Vec::new();
        loop {
            self.skip_spaces();
            if self.eat('}') {
                return Ok(Value::Table(table));
            }
            let key = self.read_key()?;
            self.skip_spaces();
            if !self.eat('=') {
                return Err("`=` attendu dans la table".to_string());
            }
            let value = self.read_value()?;
            insert(&mut table, key, value)?;
            self.skip_spaces();
            if self.eat(',') {
                continue;
            }
            if self.eat('}') {
                return Ok(Value::Table(table));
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
