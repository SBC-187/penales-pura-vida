#![cfg(test)]

use super::*;
use soroban_sdk::testutils::storage::{Instance as _, Persistent as _, Temporary as _};
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::Env;

fn preparar() -> (Env, Address, PenalesClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register(Penales, ());
    let client = PenalesClient::new(&env, &id);
    (env, id, client)
}

fn jugar_tanda(client: &PenalesClient, jugador: &Address) -> u32 {
    let mut ultimo = None;
    for i in 0..TIROS_POR_TANDA {
        ultimo = Some(client.patear(jugador, &(i % 3)));
    }
    ultimo.unwrap().goles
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
fn el_record_acumula_tandas() {
    let (env, _, client) = preparar();
    let jugador = Address::generate(&env);
    assert_eq!(client.record(&jugador), None);

    let g1 = jugar_tanda(&client, &jugador);
    let g2 = jugar_tanda(&client, &jugador);

    let record = client.record(&jugador).unwrap();
    assert_eq!(record.tandas, 2);
    assert_eq!(record.goles, g1 + g2);
    assert_eq!(record.mejor_tanda, g1.max(g2));
    assert_eq!(client.estadisticas(), (2, g1 + g2));
}

#[test]
fn reiniciar_abandona_la_tanda() {
    let (env, _, client) = preparar();
    let jugador = Address::generate(&env);
    client.patear(&jugador, &IZQUIERDA);
    client.reiniciar(&jugador);
    assert_eq!(client.tanda(&jugador), None);
    let r = client.patear(&jugador, &IZQUIERDA);
    assert_eq!(r.numero, 1);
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

#[test]
fn el_salon_queda_ordenado_y_sin_repetidos() {
    let (env, _, client) = preparar();
    for _ in 0..8 {
        let jugador = Address::generate(&env);
        jugar_tanda(&client, &jugador);
        jugar_tanda(&client, &jugador);
    }
    let salon = client.salon();
    assert!(salon.len() <= TAMANO_SALON);
    for i in 1..salon.len() {
        assert!(salon.get(i - 1).unwrap().goles >= salon.get(i).unwrap().goles);
    }
    for i in 0..salon.len() {
        for j in (i + 1)..salon.len() {
            assert_ne!(salon.get(i).unwrap().jugador, salon.get(j).unwrap().jugador);
        }
    }
}

// ---------------------------------------------------------------------------
// TTL
// ---------------------------------------------------------------------------

#[test]
fn ttl_de_la_tanda_temporal_es_de_una_hora() {
    let (env, id, client) = preparar();
    let jugador = Address::generate(&env);
    client.patear(&jugador, &IZQUIERDA);

    let ttl = env.as_contract(&id, || {
        env.storage()
            .temporary()
            .get_ttl(&DataKey::Tanda(jugador.clone()))
    });
    assert_eq!(ttl, TANDA_TTL_EXTENDER);
}

#[test]
fn la_tanda_abandonada_expira_sola() {
    let (env, _, client) = preparar();
    let jugador = Address::generate(&env);
    client.patear(&jugador, &IZQUIERDA);
    client.patear(&jugador, &DERECHA);
    assert!(client.tanda(&jugador).is_some());

    // Pasa más de una hora sin que el jugador patee.
    env.ledger()
        .with_mut(|l| l.sequence_number += TANDA_TTL_EXTENDER + 1);

    assert_eq!(client.tanda(&jugador), None);
    // Al volver a patear, empieza una tanda nueva desde el tiro 1.
    assert_eq!(client.patear(&jugador, &CENTRO).numero, 1);
}

#[test]
fn seguir_pateando_mantiene_viva_la_tanda() {
    let (env, _, client) = preparar();
    let jugador = Address::generate(&env);
    client.patear(&jugador, &IZQUIERDA);

    // 50 minutos después (queda menos del umbral) vuelve a patear...
    env.ledger()
        .with_mut(|l| l.sequence_number += TANDA_TTL_EXTENDER - TANDA_TTL_UMBRAL + 10);
    client.patear(&jugador, &DERECHA);

    // ...y 50 minutos más tarde la tanda sigue ahí.
    env.ledger()
        .with_mut(|l| l.sequence_number += TANDA_TTL_EXTENDER - TANDA_TTL_UMBRAL + 10);
    assert_eq!(client.tanda(&jugador).unwrap().tiros.len(), 2);
}

#[test]
fn ttl_del_record_y_la_instancia_es_de_30_dias() {
    let (env, id, client) = preparar();
    let jugador = Address::generate(&env);
    jugar_tanda(&client, &jugador);

    let (ttl_record, ttl_instancia) = env.as_contract(&id, || {
        (
            env.storage()
                .persistent()
                .get_ttl(&DataKey::Record(jugador.clone())),
            env.storage().instance().get_ttl(),
        )
    });
    assert!(ttl_record >= RECORD_TTL_EXTENDER);
    assert!(ttl_instancia >= INSTANCIA_TTL_EXTENDER);
}
