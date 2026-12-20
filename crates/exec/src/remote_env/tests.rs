//! Tests de `RemoteEnv` : le client est un flux en mémoire qui rejoue des réponses préparées.

use std::io::{self, Cursor, Read, Write};

use super::*;
use crate::error::{ErrorCode, ProtocolError};
use crate::frame::{Frame, MAX_CLIENT_LEN, MAX_SERVER_LEN, read_frame, write_frame};

/// Un client simulé : lit les réponses préparées, et garde tout ce que le serveur écrit.
struct ScriptedStream {
    replies: Cursor<Vec<u8>>,
    written: Vec<u8>,
}

impl Read for ScriptedStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.replies.read(buf)
    }
}

impl Write for ScriptedStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.written.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Un flux dont l'écriture échoue toujours.
struct BrokenPipe;

impl Read for BrokenPipe {
    fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Ok(0)
    }
}

impl Write for BrokenPipe {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Les octets d'une trame du client.
fn reply(kind: FrameKind, json: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_frame(&mut bytes, kind, json.as_bytes(), MAX_CLIENT_LEN).unwrap();
    bytes
}

fn client_saying(replies: &[Vec<u8>]) -> ScriptedStream {
    ScriptedStream {
        replies: Cursor::new(replies.concat()),
        written: Vec::new(),
    }
}

/// Les trames que le serveur a écrites, dans l'ordre.
fn questions(stream: &ScriptedStream) -> Vec<Frame> {
    let mut reader = &stream.written[..];
    let mut frames = Vec::new();
    while !reader.is_empty() {
        frames.push(read_frame(&mut reader, MAX_SERVER_LEN).unwrap());
    }
    frames
}

fn question(kind: FrameKind, json: &str) -> Frame {
    Frame {
        kind,
        payload: json.as_bytes().to_vec(),
    }
}

fn is_protocol_error(failure: &Failure, expected: ErrorCode) -> bool {
    matches!(failure, Failure::Protocol(ProtocolError { code, .. }) if *code == expected)
}

// --- les trois rappels ---

#[test]
fn sense_envoie_le_capteur_et_lit_la_valeur() {
    let mut stream = client_saying(&[reply(FrameKind::Sensed, r#"{"value":-1}"#)]);
    let answer = RemoteEnv::new(&mut stream).ask_sense(7);

    assert_eq!(answer, SenseAnswer::Value(-1));
    assert_eq!(
        stream.written,
        [&[0x16, 0, 0, 0, 7][..], br#"{"k":7}"#].concat()
    );
}

#[test]
fn sense_lit_la_faute_bad_sensor() {
    let mut stream = client_saying(&[reply(FrameKind::Sensed, r#"{"fault":"BadSensor"}"#)]);
    let mut env = RemoteEnv::new(&mut stream);

    assert_eq!(env.ask_sense(200), SenseAnswer::BadSensor);
    assert_eq!(env.finish(), Ok(None));
}

#[test]
fn act_envoie_l_action_et_note_son_issue() {
    let mut stream = client_saying(&[reply(FrameKind::Acted, r#"{"ok":true}"#)]);
    let mut env = RemoteEnv::new(&mut stream);

    assert!(env.ask_act("MOVE", 2));
    let expected = ActRecord {
        kind: "MOVE",
        arg: 2,
        ok: true,
    };
    assert_eq!(env.finish(), Ok(Some(expected)));
    assert_eq!(
        questions(&stream),
        vec![question(FrameKind::Act, r#"{"kind":"MOVE","arg":2}"#)]
    );
}

#[test]
fn une_action_echouee_est_notee_avec_ok_false() {
    let mut stream = client_saying(&[reply(FrameKind::Acted, r#"{"ok":false}"#)]);
    let mut env = RemoteEnv::new(&mut stream);

    assert!(!env.ask_act("EAT", -3));
    let expected = ActRecord {
        kind: "EAT",
        arg: -3,
        ok: false,
    };
    assert_eq!(env.finish(), Ok(Some(expected)));
}

#[test]
fn rand_envoie_un_objet_vide_et_lit_la_valeur() {
    let mut stream = client_saying(&[reply(FrameKind::Drew, r#"{"value":42}"#)]);
    let value = RemoteEnv::new(&mut stream).ask_rand();

    assert_eq!(value, 42);
    assert_eq!(stream.written, [0x1A, 0, 0, 0, 2, b'{', b'}']);
}

#[test]
fn sans_action_finish_rend_none() {
    let mut stream = client_saying(&[reply(FrameKind::Drew, r#"{"value":1}"#)]);
    let mut env = RemoteEnv::new(&mut stream);
    env.ask_rand();
    assert_eq!(env.finish(), Ok(None));
}

#[test]
fn le_transcript_suit_l_ordre_des_rappels() {
    let mut stream = client_saying(&[
        reply(FrameKind::Sensed, r#"{"value":6}"#),
        reply(FrameKind::Drew, r#"{"value":9}"#),
        reply(FrameKind::Acted, r#"{"ok":true}"#),
    ]);
    let mut env = RemoteEnv::new(&mut stream);

    assert_eq!(env.ask_sense(5), SenseAnswer::Value(6));
    assert_eq!(env.ask_rand(), 9);
    assert!(env.ask_act("TAKE", 0));
    assert!(env.finish().is_ok());

    assert_eq!(
        questions(&stream),
        vec![
            question(FrameKind::Sense, r#"{"k":5}"#),
            question(FrameKind::Rand, "{}"),
            question(FrameKind::Act, r#"{"kind":"TAKE","arg":0}"#),
        ]
    );
}

// --- les échecs ---

#[test]
fn un_client_qui_se_tait_est_une_coupure() {
    let mut stream = client_saying(&[]);
    let mut env = RemoteEnv::new(&mut stream);

    assert_eq!(env.ask_sense(0), SenseAnswer::Value(0));
    assert_eq!(env.finish(), Err(Failure::Lost));
}

#[test]
fn une_reponse_tronquee_est_une_coupure() {
    let mut stream = client_saying(&[vec![0x17, 0, 0, 0, 5, b'{']]);
    let mut env = RemoteEnv::new(&mut stream);

    env.ask_sense(0);
    assert_eq!(env.finish(), Err(Failure::Lost));
}

#[test]
fn une_ecriture_qui_echoue_est_une_coupure() {
    let mut stream = BrokenPipe;
    let mut env = RemoteEnv::new(&mut stream);

    assert_eq!(env.ask_rand(), 0);
    assert_eq!(env.finish(), Err(Failure::Lost));
}

#[test]
fn une_reponse_du_mauvais_genre_est_un_unexpected_message() {
    // ACTED à la place de SENSED.
    let mut stream = client_saying(&[reply(FrameKind::Acted, r#"{"ok":true}"#)]);
    let mut env = RemoteEnv::new(&mut stream);

    env.ask_sense(0);
    let failure = env.finish().unwrap_err();
    assert!(is_protocol_error(&failure, ErrorCode::UnexpectedMessage));
}

#[test]
fn le_genre_est_verifie_avant_le_json() {
    // Mauvais genre ET JSON invalide : c'est le genre qui est signalé (K.3).
    let mut stream = client_saying(&[reply(FrameKind::Open, "pas du json")]);
    let mut env = RemoteEnv::new(&mut stream);

    env.ask_rand();
    let failure = env.finish().unwrap_err();
    assert!(is_protocol_error(&failure, ErrorCode::UnexpectedMessage));
}

#[test]
fn un_json_invalide_est_un_bad_frame() {
    let mut stream = client_saying(&[reply(FrameKind::Drew, "pas du json")]);
    let mut env = RemoteEnv::new(&mut stream);

    env.ask_rand();
    let failure = env.finish().unwrap_err();
    assert!(is_protocol_error(&failure, ErrorCode::BadFrame));
}

#[test]
fn un_sensed_incoherent_est_un_bad_frame() {
    let incoherent = [
        r#"{}"#,
        r#"{"value":1,"fault":"BadSensor"}"#,
        r#"{"fault":"OutOfGas"}"#,
        r#"{"fault":"BadHeader"}"#,
    ];
    for json in incoherent {
        let mut stream = client_saying(&[reply(FrameKind::Sensed, json)]);
        let mut env = RemoteEnv::new(&mut stream);

        env.ask_sense(0);
        let failure = env.finish().unwrap_err();
        assert!(is_protocol_error(&failure, ErrorCode::BadFrame), "{json}");
    }
}

#[test]
fn un_type_de_trame_inconnu_est_un_bad_frame() {
    let mut stream = client_saying(&[vec![0x99, 0, 0, 0, 0]]);
    let mut env = RemoteEnv::new(&mut stream);

    env.ask_sense(0);
    let failure = env.finish().unwrap_err();
    assert!(is_protocol_error(&failure, ErrorCode::BadFrame));
}

#[test]
fn une_trame_trop_grande_est_un_bad_frame() {
    let mut stream = client_saying(&[vec![0x17, 0x7F, 0xFF, 0xFF, 0xFF]]);
    let mut env = RemoteEnv::new(&mut stream);

    env.ask_sense(0);
    let failure = env.finish().unwrap_err();
    assert!(is_protocol_error(&failure, ErrorCode::BadFrame));
}

// --- après un échec ---

#[test]
fn apres_un_echec_les_reponses_sont_neutres_et_le_reseau_est_ignore() {
    // Une seule réponse du client, du mauvais genre ; les réponses suivantes seraient valides mais ne doivent
    // jamais être lues.
    let mut stream = client_saying(&[
        reply(FrameKind::Acted, r#"{"ok":true}"#),
        reply(FrameKind::Drew, r#"{"value":42}"#),
        reply(FrameKind::Acted, r#"{"ok":true}"#),
    ]);
    let mut env = RemoteEnv::new(&mut stream);

    env.ask_sense(1);
    assert_eq!(env.ask_sense(2), SenseAnswer::Value(0));
    assert_eq!(env.ask_rand(), 0);
    assert!(!env.ask_act("MOVE", 0));
    assert!(env.finish().is_err());

    // Seule la première question est partie.
    assert_eq!(
        questions(&stream),
        vec![question(FrameKind::Sense, r#"{"k":1}"#)]
    );
}

#[test]
fn la_premiere_cause_est_conservee() {
    let mut stream = client_saying(&[reply(FrameKind::Open, "{}")]);
    let mut env = RemoteEnv::new(&mut stream);

    env.ask_rand();
    env.ask_rand();
    let failure = env.finish().unwrap_err();
    assert!(is_protocol_error(&failure, ErrorCode::UnexpectedMessage));
}

#[test]
fn une_action_apres_un_echec_n_est_pas_notee() {
    let mut stream = client_saying(&[]);
    let mut env = RemoteEnv::new(&mut stream);

    env.ask_rand();
    env.ask_act("MOVE", 0);
    assert_eq!(env.finish(), Err(Failure::Lost));
}
