//! Binaire `palestre` : sous-commandes `exec`, `run`, `asm`, `disasm`, `match`.
//!
//! `palestre exec --listen <adresse>` est exigée telle quelle par le sujet (§2) : ne pas changer son interface.
//! Ce crate ne fait qu'appeler les autres : aucune logique métier ici.
#![forbid(unsafe_code)]

mod play_match;
mod vm_machine;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "palestre",
    version,
    about = "Machine à agents déterministe PBC v1"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Démarre le serveur d'exécution distante (annexe K).
    Exec {
        /// Adresse d'écoute, par exemple 127.0.0.1:9000.
        #[arg(long)]
        listen: String,
    },
    /// Exécute localement un agent `.pbc`.
    Run { program: PathBuf },
    /// Assemble un fichier texte en `.pbc`.
    Asm {
        source: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Désassemble un `.pbc` en texte lisible.
    Disasm { program: PathBuf },
    /// Joue un match entre deux agents dans l'arène locale.
    Match {
        /// Programme de l'agent A.
        a: PathBuf,
        /// Programme de l'agent B.
        b: PathBuf,
        /// Fichier de carte (par défaut : la carte 10 × 10 de l'arène).
        #[arg(long)]
        map: Option<PathBuf>,
        /// Graine des tirages de `RAND`.
        #[arg(long, default_value_t = 7)]
        seed: u64,
        /// Afficher la grille tous les N tours (0 : seulement au début et à la fin).
        #[arg(long, default_value_t = 25)]
        every: u32,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    if let Command::Match {
        a,
        b,
        map,
        seed,
        every,
    } = &cli.command
    {
        let options = play_match::MatchOptions {
            agent_a: a,
            agent_b: b,
            map: map.as_deref(),
            seed: *seed,
            every: *every,
        };
        return match play_match::run(&options) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("palestre match : {message}");
                ExitCode::FAILURE
            }
        };
    }

    let name = match cli.command {
        Command::Exec { .. } => "exec",
        Command::Run { .. } => "run",
        Command::Asm { .. } => "asm",
        Command::Disasm { .. } => "disasm",
        Command::Match { .. } => "match",
    };
    eprintln!("palestre {name} : pas encore implémenté");
    ExitCode::FAILURE
}
