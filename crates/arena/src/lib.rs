//! Arène locale (annexe E) : grille, ressources, murs, déroulement des tours (E.2), capteurs (E.3), actions (E.4) et fin
//! de partie (E.5).
//!
//! Responsable : Alexy (D), qui porte aussi les tests de conformité sur le corpus (`corpus/`).
//!
//! # Règles propres à ce crate
//!
//! - L'arène joue le rôle du « monde » : elle répond aux rappels de la machine, comme le client distant de l'annexe K.
//! - L'atomicité du tour (E.2) est appliquée ici : sur une faute, la mémoire de l'agent est restaurée ; le gaz, la trace
//!   et l'action tentée ne le sont pas.
//! - Le déroulement d'un match est entièrement déterministe : même entrée, même partie. Le hasard ne vient que des
//!   réponses à `RAND`, tirées d'une graine explicite.
#![forbid(unsafe_code)]
