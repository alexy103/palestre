//! Tests du serveur sur un vrai port TCP, avec une fausse machine à la place de la VM.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use pbc::Program;
use serde_json::{Value, json};
use vm::MEM_CELLS;

use super::*;
use crate::frame::{Frame, FrameKind, MAX_CLIENT_LEN, MAX_SERVER_LEN, read_frame, write_frame};
use crate::machine::TurnOutcome;
use crate::message::SenseAnswer;
use crate::remote_env::RemoteEnv;

/// Demande le capteur 6, range la valeur dans `mem[0]` et la trace.
struct SensingRunner;

impl Runner for SensingRunner {
    fn run<S: Read + Write>(
        &self,
        _program: &Program,
        mem: &mut [i64; MEM_CELLS],
        _gas_budget: u16,
        env: &mut RemoteEnv<'_, S>,
    ) -> TurnOutcome {
        let value = match env.ask_sense(6) {
            SenseAnswer::Value(value) => value,
            SenseAnswer::BadSensor => -1,
        };
        mem[0] = value;
        TurnOutcome {
            gas_used: 1,
            fault: None,
            trace: vec![value],
        }
    }
}

/// Démarre un serveur qui s'arrête après `connections` connexions.
fn start_server(connections: usize) -> (SocketAddr, JoinHandle<()>) {
    let listener = bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        serve_connections(listener.incoming().take(connections), &SensingRunner);
    });
    (address, server)
}

/// Un client. Sa lecture expire après 5 secondes, pour qu'un test bloqué échoue au lieu d'attendre sans fin.
fn connect(address: SocketAddr) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream
}

fn send(stream: &mut TcpStream, kind: FrameKind, payload: &[u8]) {
    write_frame(stream, kind, payload, MAX_CLIENT_LEN).unwrap();
}

fn receive(stream: &mut TcpStream) -> Frame {
    read_frame(stream, MAX_SERVER_LEN).unwrap()
}

fn json_of(frame: &Frame) -> Value {
    serde_json::from_slice(&frame.payload).unwrap()
}

/// `OPEN`, `SUBMIT` d'un programme valide (un seul `HALT`), puis `EXEC` jusqu'au rappel `SENSE`.
fn open_submit_exec(stream: &mut TcpStream) {
    send(stream, FrameKind::Open, br#"{"proto":1}"#);
    assert_eq!(receive(stream).kind, FrameKind::Ready);

    send(
        stream,
        FrameKind::Submit,
        b"PBC1\x01\x00\x00\x00\x00\x00\x00\x01\x00",
    );
    let session = receive(stream);
    assert_eq!(session.kind, FrameKind::Session);
    assert_eq!(json_of(&session)["session"], "1");

    let mem = vec!["0"; MEM_CELLS].join(",");
    let exec = format!(r#"{{"session":"1","mem":[{mem}],"budget":1000}}"#);
    send(stream, FrameKind::Exec, exec.as_bytes());
    assert_eq!(receive(stream).kind, FrameKind::Sense);
}

/// Une conversation complète, du `OPEN` au `RESULT`.
fn run_conversation(address: SocketAddr, sensed: i64) {
    let mut stream = connect(address);
    open_submit_exec(&mut stream);

    let reply = json!({ "value": sensed }).to_string();
    send(&mut stream, FrameKind::Sensed, reply.as_bytes());
    let result = receive(&mut stream);
    assert_eq!(result.kind, FrameKind::Result);
    assert_eq!(json_of(&result)["mem"][0], sensed);
    assert_eq!(json_of(&result)["trace"], json!([sensed]));
}

#[test]
fn une_conversation_complete_sur_tcp() {
    let (address, server) = start_server(1);
    run_conversation(address, 42);
    server.join().unwrap();
}

#[test]
fn deux_clients_l_un_apres_l_autre() {
    // Chaque connexion a ses propres sessions : les deux reçoivent la session "1".
    let (address, server) = start_server(2);
    run_conversation(address, 1);
    run_conversation(address, 2);
    server.join().unwrap();
}

#[test]
fn un_client_coupe_en_plein_exec_n_arrete_pas_le_serveur() {
    let (address, server) = start_server(2);

    let mut gone = connect(address);
    open_submit_exec(&mut gone);
    drop(gone); // le serveur attend SENSED : il voit une coupure

    run_conversation(address, 7);
    server.join().unwrap();
}

#[test]
fn des_octets_absurdes_n_arretent_pas_le_serveur() {
    let (address, server) = start_server(2);

    let mut hostile = connect(address);
    // Cinq octets exactement, tous lus par le serveur : un type de trame inconnu.
    hostile.write_all(&[0x99, 0, 0, 0, 0]).unwrap();
    let error = receive(&mut hostile);
    assert_eq!(error.kind, FrameKind::Error);
    assert_eq!(json_of(&error)["code"], "bad_frame");
    assert_eq!(hostile.read(&mut [0u8; 1]).unwrap(), 0, "connexion fermée");

    run_conversation(address, 7);
    server.join().unwrap();
}

#[test]
fn un_second_client_attend_la_fin_du_premier() {
    let (address, server) = start_server(2);

    let mut first = connect(address);
    send(&mut first, FrameKind::Open, br#"{"proto":1}"#);
    assert_eq!(receive(&mut first).kind, FrameKind::Ready);

    let mut second = connect(address);
    send(&mut second, FrameKind::Open, br#"{"proto":1}"#);
    second
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let waiting = second.read(&mut [0u8; 1]).unwrap_err().kind();
    assert!(matches!(
        waiting,
        ErrorKind::WouldBlock | ErrorKind::TimedOut
    ));

    drop(first);
    second
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    assert_eq!(receive(&mut second).kind, FrameKind::Ready);
    drop(second);
    server.join().unwrap();
}

#[test]
fn une_erreur_d_accept_n_arrete_pas_le_serveur() {
    let listener = bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let failed = Err(io::Error::from(ErrorKind::ConnectionAborted));
        let connections = std::iter::once(failed).chain(listener.incoming().take(1));
        serve_connections(connections, &SensingRunner);
    });

    run_conversation(address, 3);
    server.join().unwrap();
}

#[test]
fn une_adresse_invalide_est_une_erreur_typee() {
    let error = bind("pas-une-adresse").unwrap_err();
    assert!(error.to_string().contains("pas-une-adresse"));
}

#[test]
fn un_port_deja_pris_est_une_erreur_typee() {
    let first = bind("127.0.0.1:0").unwrap();
    let address = first.local_addr().unwrap().to_string();
    assert!(matches!(bind(&address), Err(ServerError::Bind { .. })));
}
