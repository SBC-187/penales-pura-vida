#![cfg(test)]

use super::*;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::Env;

fn preparar() -> (Env, Address, PenalesClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register(Penales, ());
    let client = PenalesClient::new(&env, &id);
    (env, id, client)
}


#[test]
fn cada_tiro_respeta_las_reglas() {
    let (env, _, client) = preparar();
    let jugador = Address::generate(&env);

    let mut goles = 0;
    for i in 0..TIROS_POR_TANDA {
        let direccion = i % 3;
        let r = client.patear(&jugador, &direccion);
        assert_eq!(r.numero, i + 1);
        assert_eq!(r.direccion, direccion);
        assert!(r.portero <= DERECHA);
        // Regla del juego: es gol si y solo si el portero se tiró al otro lado.
        assert_eq!(r.gol, r.portero != r.direccion);
        if r.gol {
            goles += 1;
        }
        assert_eq!(r.goles, goles);
        assert_eq!(r.terminada, i + 1 == TIROS_POR_TANDA);
    }
}

#[test]
fn la_tanda_en_curso_se_guarda_y_se_borra_al_terminar() {
    let (env, _, client) = preparar();
    let jugador = Address::generate(&env);

    assert_eq!(client.tanda(&jugador), None);
    client.patear(&jugador, &IZQUIERDA);
    client.patear(&jugador, &DERECHA);
    let tanda = client.tanda(&jugador).unwrap();
    assert_eq!(tanda.tiros.len(), 2);

    client.patear(&jugador, &CENTRO);
    client.patear(&jugador, &CENTRO);
    let ultimo = client.patear(&jugador, &CENTRO);
    assert!(ultimo.terminada);
    // Al terminar, la tanda temporal se elimina.
    assert_eq!(client.tanda(&jugador), None);
}

#[test]
fn direccion_invalida_falla() {
    let (env, _, client) = preparar();
    let jugador = Address::generate(&env);
    let r = client.try_patear(&jugador, &3);
    assert_eq!(
        r.err().unwrap().unwrap(),
        soroban_sdk::Error::from_contract_error(Error::DireccionInvalida as u32)
    );
}

#[test]
#[should_panic]
fn patear_requiere_la_firma_del_jugador() {
    let env = Env::default(); // sin mock_all_auths
    let id = env.register(Penales, ());
    let client = PenalesClient::new(&env, &id);
    client.patear(&Address::generate(&env), &IZQUIERDA);
}
