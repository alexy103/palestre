//! Tests de la connexion : un client simulé (des trames préparées) converse avec le serveur, qui utilise une fausse
//! machine à la place de la VM.

use std::io::{self, Cursor, Read, Write};

use pbc::Fault;
use serde_json::{Value, json};
use vm::MEM_CELLS;

use super::*;
use crate::digest::sha256_hex;
use crate::frame::{MAX_CLIENT_LEN, MAX_SERVER_LEN, read_frame, write_frame};
use crate::machine::TurnOutcome;
use crate::message::SenseAnswer;
use crate::remote_env::RemoteEnv;

// --- la fausse machine : le code du programme est un petit script ---
//
//   0x00 : fin (HALT)            0x01 k : SENSE k, la valeur va dans la trace
//   0x02   : ACT MOVE 1          0x03   : RAND, la valeur va dans la trace
//   0x04 c v : mem[c] = v        0x05   : faute OutOfGas
//   Chaque instruction coûte 1 de gaz.

struct FakeRunner;

fn operand(code: &[u8], index: usize) -> u8 {
    code.get(index).copied().unwrap_or(0)
}

impl Runner for FakeRunner {
    fn run<S: Read + Write>(
        &self,
        program: &Program,
        mem: &mut [i64; MEM_CELLS],
        _gas_budget: u16,
        env: &mut RemoteEnv<'_, S>,
    ) -> TurnOutcome {
        let code = program.code();
        let mut outcome = TurnOutcome {
            gas_used: 0,
            fault: None,
            trace: Vec::new(),
        };
        let mut pc = 0;
        while let Some(&op) = code.get(pc) {
            outcome.gas_used += 1;
            match op {
                0x00 => break,
                0x01 => {
                    match env.ask_sense(operand(code, pc + 1)) {
                        SenseAnswer::Value(value) => outcome.trace.push(value),
                        SenseAnswer::BadSensor => {
                            outcome.fault = Some(Fault::BadSensor);
                            break;
                        }
                    }
                    pc += 1;
                }
                0x02 => outcome.trace.push(i64::from(env.ask_act("MOVE", 1))),
                0x03 => outcome.trace.push(env.ask_rand()),
                0x04 => {
                    let cell = usize::from(operand(code, pc + 1));
                    if let Some(slot) = mem.get_mut(cell) {
                        *slot = i64::from(operand(code, pc + 2));
                    }
                    pc += 2;
                }
                0x05 => {
                    outcome.fault = Some(Fault::OutOfGas);
                    break;
                }
                _ => {
                    outcome.fault = Some(Fault::BadOpcode);
                    break;
                }
            }
            pc += 1;
        }
        outcome
    }
}

// --- le client simulé ---

struct ScriptedStream {
    input: Cursor<Vec<u8>>,
    output: Vec<u8>,
}

impl Read for ScriptedStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.input.read(buf)
    }
}

impl Write for ScriptedStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.output.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Une trame du client.
fn frame(kind: FrameKind, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_frame(&mut bytes, kind, payload, MAX_CLIENT_LEN).unwrap();
    bytes
}

fn open() -> Vec<u8> {
    frame(FrameKind::Open, br#"{"proto":1}"#)
}

/// Les octets d'un `.pbc` valide dont le code est `code` (A.1) : aucune constante.
fn pbc_bytes(code: &[u8]) -> Vec<u8> {
    let mut bytes = b"PBC1".to_vec();
    bytes.extend_from_slice(&[1, 0, 0, 0]);
    bytes.extend_from_slice(&u32::try_from(code.len()).unwrap().to_be_bytes());
    bytes.extend_from_slice(code);
    bytes
}

fn submit(code: &[u8]) -> Vec<u8> {
    frame(FrameKind::Submit, &pbc_bytes(code))
}

fn mem_json(len: usize) -> String {
    format!("[{}]", vec!["0"; len].join(","))
}

fn exec_with(session: &str, mem_len: usize, budget: i64) -> Vec<u8> {
    let json = format!(
        r#"{{"session":"{session}","mem":{},"budget":{budget}}}"#,
        mem_json(mem_len)
    );
    frame(FrameKind::Exec, json.as_bytes())
}

fn exec(session: &str) -> Vec<u8> {
    exec_with(session, 256, 1000)
}

fn reply(kind: FrameKind, json: &str) -> Vec<u8> {
    frame(kind, json.as_bytes())
}

/// Fait converser le serveur avec ces trames du client, puis rend ce que le serveur a écrit.
fn converse(script: &[Vec<u8>]) -> Vec<Frame> {
    let mut stream = ScriptedStream {
        input: Cursor::new(script.concat()),
        output: Vec::new(),
    };
    Connection::new(&mut stream, &FakeRunner).serve();

    let mut reader = &stream.output[..];
    let mut frames = Vec::new();
    while !reader.is_empty() {
        frames.push(read_frame(&mut reader, MAX_SERVER_LEN).unwrap());
    }
    frames
}

fn kinds(frames: &[Frame]) -> Vec<FrameKind> {
    frames.iter().map(|frame| frame.kind).collect()
}

fn json_of(frame: &Frame) -> Value {
    serde_json::from_slice(&frame.payload).unwrap()
}

fn error_code(frame: &Frame) -> String {
    assert_eq!(frame.kind, FrameKind::Error);
    json_of(frame)["code"].as_str().unwrap().to_owned()
}

// --- une conversation complète ---

#[test]
fn une_conversation_complete() {
    let code = [0x01, 6, 0x02, 0x03, 0x04, 3, 7, 0x00];
    let frames = converse(&[
        open(),
        submit(&code),
        exec("1"),
        reply(FrameKind::Sensed, r#"{"value":5}"#),
        reply(FrameKind::Acted, r#"{"ok":true}"#),
        reply(FrameKind::Drew, r#"{"value":9}"#),
    ]);

    use FrameKind::*;
    assert_eq!(kinds(&frames), [Ready, Session, Sense, Act, Rand, Result]);

    let ready = r#"{"proto":1,"spec":"PBC1","spec_version":"1.9.0","sessions_max":16}"#;
    assert_eq!(frames[0].payload, ready.as_bytes());

    let session = json_of(&frames[1]);
    assert_eq!(session["session"], "1");
    assert_eq!(session["code_len"], code.len());
    assert_eq!(session["pbc_sha256"], sha256_hex(&pbc_bytes(&code)));

    assert_eq!(json_of(&frames[2]), json!({"k": 6}));
    assert_eq!(json_of(&frames[3]), json!({"kind": "MOVE", "arg": 1}));
    assert_eq!(json_of(&frames[4]), json!({}));

    let result = json_of(&frames[5]);
    assert_eq!(result["gas_used"], 5);
    assert_eq!(result["fault"], Value::Null);
    assert_eq!(result["act"], json!({"kind": "MOVE", "arg": 1, "ok": true}));
    assert_eq!(result["trace"], json!([5, 1, 9]));
    assert_eq!(result["mem"][3], 7);
    assert_eq!(result["mem"].as_array().unwrap().len(), 256);
}

#[test]
fn une_session_peut_etre_executee_plusieurs_fois_avec_le_meme_resultat() {
    let frames = converse(&[
        open(),
        submit(&[0x01, 6, 0x04, 3, 7, 0x00]),
        exec("1"),
        reply(FrameKind::Sensed, r#"{"value":5}"#),
        exec("1"),
        reply(FrameKind::Sensed, r#"{"value":5}"#),
    ]);

    use FrameKind::*;
    assert_eq!(
        kinds(&frames),
        [Ready, Session, Sense, Result, Sense, Result]
    );
    assert_eq!(frames[2], frames[4]);
    assert_eq!(frames[3], frames[5]);
}

#[test]
fn la_memoire_ne_survit_pas_a_un_exec() {
    // La session 1 écrit la cellule 3 ; la session 2 ne fait rien : sa mémoire vient de son seul EXEC (K.9).
    let frames = converse(&[
        open(),
        submit(&[0x04, 3, 7, 0x00]),
        submit(&[0x00]),
        exec("1"),
        exec("2"),
    ]);

    assert_eq!(json_of(&frames[3])["mem"][3], 7);
    assert_eq!(json_of(&frames[4])["mem"][3], 0);
}

#[test]
fn chaque_session_execute_son_programme() {
    let frames = converse(&[
        open(),
        submit(&[0x04, 1, 1, 0x00]),
        submit(&[0x04, 2, 2, 0x00]),
        exec("2"),
    ]);

    assert_eq!(json_of(&frames[1])["session"], "1");
    assert_eq!(json_of(&frames[2])["session"], "2");
    let mem = json_of(&frames[3])["mem"].clone();
    assert_eq!((mem[1].clone(), mem[2].clone()), (json!(0), json!(2)));
}

#[test]
fn une_faute_garde_les_ecritures_deja_faites() {
    let frames = converse(&[open(), submit(&[0x04, 3, 7, 0x05]), exec("1")]);

    let result = json_of(&frames[2]);
    assert_eq!(result["fault"], "OutOfGas");
    assert_eq!(result["mem"][3], 7);
    assert_eq!(result["act"], Value::Null);
}

#[test]
fn un_capteur_inconnu_pour_le_client_leve_bad_sensor() {
    let frames = converse(&[
        open(),
        submit(&[0x01, 200, 0x00]),
        exec("1"),
        reply(FrameKind::Sensed, r#"{"fault":"BadSensor"}"#),
    ]);

    assert_eq!(json_of(&frames[3])["fault"], "BadSensor");
}

// --- les refus qui laissent la connexion ouverte (K.8) ---

#[test]
fn la_dix_septieme_session_est_refusee_sans_fermer() {
    let mut script = vec![open()];
    script.extend((0..17).map(|_| submit(&[0x00])));
    script.push(exec("1"));
    let frames = converse(&script);

    assert_eq!(frames.len(), 1 + 16 + 1 + 1);
    assert!(frames[1..17].iter().all(|f| f.kind == FrameKind::Session));
    assert_eq!(error_code(&frames[17]), "too_many_sessions");
    assert_eq!(frames[18].kind, FrameKind::Result);
}

#[test]
fn table_pleine_et_programme_invalide_donnent_too_many_sessions() {
    // La place est vérifiée avant le chargement (D-012) : c'est ce refus-là qui gagne, et la connexion reste ouverte.
    let mut script = vec![open()];
    script.extend((0..16).map(|_| submit(&[0x00])));
    script.push(frame(FrameKind::Submit, b"pas un pbc"));
    script.push(exec("1"));
    let frames = converse(&script);

    assert_eq!(error_code(&frames[17]), "too_many_sessions");
    assert_eq!(frames[18].kind, FrameKind::Result);
}

#[test]
fn une_session_inconnue_est_refusee_sans_fermer() {
    let frames = converse(&[open(), exec("9"), submit(&[0x00])]);

    assert_eq!(error_code(&frames[1]), "no_such_session");
    assert_eq!(frames[2].kind, FrameKind::Session);
}

// --- les refus qui ferment la connexion (K.8) ---
// Chaque script se termine par un SUBMIT valide : s'il était lu, le serveur y répondrait par un SESSION, et l'`ERROR`
// ne serait plus la dernière trame écrite.

fn assert_error_then_closed(script: &[Vec<u8>], code: &str) {
    let frames = converse(script);
    assert_eq!(error_code(frames.last().unwrap()), code);
}

#[test]
fn un_programme_invalide_ferme_la_connexion() {
    let garbage = frame(FrameKind::Submit, b"pas un pbc");
    assert_error_then_closed(&[open(), garbage, submit(&[0x00])], "bad_program");
}

#[test]
fn un_submit_vide_est_un_bad_program() {
    let empty = frame(FrameKind::Submit, b"");
    assert_error_then_closed(&[open(), empty, submit(&[0x00])], "bad_program");
}

#[test]
fn une_version_de_protocole_inconnue_ferme_la_connexion() {
    let bad = frame(FrameKind::Open, br#"{"proto":2}"#);
    assert_error_then_closed(&[bad, submit(&[0x00])], "bad_proto");
}

#[test]
fn une_memoire_de_mauvaise_taille_ferme_la_connexion() {
    for len in [0, 255, 257] {
        let script = [
            open(),
            submit(&[0x00]),
            exec_with("1", len, 1000),
            submit(&[0x00]),
        ];
        assert_error_then_closed(&script, "bad_memory");
    }
}

#[test]
fn un_budget_hors_bornes_ferme_la_connexion() {
    for budget in [0, -1, 65536] {
        let script = [
            open(),
            submit(&[0x00]),
            exec_with("1", 256, budget),
            submit(&[0x00]),
        ];
        assert_error_then_closed(&script, "bad_budget");
    }
}

#[test]
fn une_trame_hors_etat_ferme_la_connexion() {
    let sensed = reply(FrameKind::Sensed, r#"{"value":1}"#);
    let ready = reply(FrameKind::Ready, "{}");
    let greeting = [submit(&[0x00]), exec("1"), sensed.clone(), ready.clone()];
    let idle = [open(), ready, sensed, reply(FrameKind::Result, "{}")];

    for unexpected in greeting {
        assert_error_then_closed(&[unexpected, open(), submit(&[0x00])], "unexpected_message");
    }
    for unexpected in idle {
        let script = [open(), unexpected, submit(&[0x00])];
        assert_error_then_closed(&script, "unexpected_message");
    }
}

#[test]
fn une_trame_invalide_ferme_avec_bad_frame() {
    let bad_type = vec![0x99, 0, 0, 0, 0];
    let too_long = vec![0x15, 0x7F, 0xFF, 0xFF, 0xFF];
    let bad_json = frame(FrameKind::Exec, b"pas du json");
    let bad_session = frame(
        FrameKind::Exec,
        format!(r#"{{"session":"a b","mem":{},"budget":10}}"#, mem_json(256)).as_bytes(),
    );

    for invalid in [bad_type, too_long, bad_json, bad_session] {
        assert_error_then_closed(&[open(), invalid, submit(&[0x00])], "bad_frame");
    }
}

// --- les coupures et les rappels qui échouent ---

#[test]
fn une_coupure_ferme_sans_erreur() {
    assert!(converse(&[]).is_empty());
    assert_eq!(kinds(&converse(&[open()])), [FrameKind::Ready]);

    let truncated = vec![0x13, 0, 0, 0, 9, b'P'];
    assert_eq!(kinds(&converse(&[open(), truncated])), [FrameKind::Ready]);
}

#[test]
fn une_coupure_pendant_un_rappel_ne_donne_pas_de_result() {
    let frames = converse(&[open(), submit(&[0x01, 6, 0x00]), exec("1")]);

    use FrameKind::*;
    assert_eq!(kinds(&frames), [Ready, Session, Sense]);
}

#[test]
fn une_mauvaise_reponse_pendant_un_rappel_ferme_sans_result() {
    let frames = converse(&[open(), submit(&[0x01, 6, 0x00]), exec("1"), open()]);

    use FrameKind::*;
    assert_eq!(kinds(&frames), [Ready, Session, Sense, Error]);
    assert_eq!(error_code(&frames[3]), "unexpected_message");
}
