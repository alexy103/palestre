//! Les messages envoyés par le client (K.3), lus tels quels : les vérifications sont dans `validate.rs`.
//!
//! Un champ JSON inconnu est ignoré (D-009). `SUBMIT` n'a pas de structure : son payload est le fichier `.pbc`.

use serde::Deserialize;

/// `OPEN` : version du protocole et nom d'affichage facultatif.
#[derive(Debug, Deserialize)]
pub struct Open {
    pub proto: i64,
    pub client: Option<String>,
}

/// `EXEC` : la session à exécuter, la mémoire initiale et le budget de gaz.
#[derive(Debug, Deserialize)]
pub struct Exec {
    pub session: String,
    pub mem: Vec<i64>,
    pub budget: i64,
}

/// `SENSED` : une valeur, ou une faute, jamais les deux.
#[derive(Debug, Deserialize)]
pub struct Sensed {
    pub value: Option<i64>,
    pub fault: Option<String>,
}

/// `ACTED` : l'issue de l'action.
#[derive(Debug, Deserialize)]
pub struct Acted {
    pub ok: bool,
}

/// `DREW` : la valeur tirée.
#[derive(Debug, Deserialize)]
pub struct Drew {
    pub value: i64,
}
