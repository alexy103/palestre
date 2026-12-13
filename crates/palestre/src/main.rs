//! Binaire `palestre` : sous-commandes `exec`, `run`, `asm`, `disasm`, `match`.
//!
//! `palestre exec --listen <adresse>` est exigée telle quelle par le sujet (§2) : ne pas changer son interface.
//! Ce crate ne fait qu'appeler les autres : aucune logique métier ici.
#![forbid(unsafe_code)]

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
    Match { a: PathBuf, b: PathBuf },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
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
