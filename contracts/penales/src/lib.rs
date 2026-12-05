#![no_std]
//! # Penales Pura Vida
//!
//! Tanda de 5 penales contra un portero controlado por el contrato.
//! Elegís a dónde patear (izquierda, centro o derecha); el portero se tira
//! hacia un lado al azar. Si adivina, ataja; si no, es gol.
//!
//! ## Cómo se usa el almacenamiento (y su TTL)
//!
//! | Dato                          | Tipo         | Por qué                                                        |
//! |-------------------------------|--------------|----------------------------------------------------------------|
//! | Tanda en curso del jugador    | `temporary`  | Es efímera: si la abandonás, expira sola y no paga renta.      |
//! | Récord del jugador            | `persistent` | Es tu historial: se extiende cada vez que terminás una tanda.  |
//! | Estadísticas + salón de fama  | `instance`   | Datos pequeños de todo el contrato; viven con la instancia.    |

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, Address,
    Env, Vec,
};

// ---------------------------------------------------------------------------
// Constantes del juego
// ---------------------------------------------------------------------------

/// Tiros por tanda.
pub const TIROS_POR_TANDA: u32 = 5;
/// Cuántos jugadores guarda el salón de la fama.
pub const TAMANO_SALON: u32 = 5;

pub const IZQUIERDA: u32 = 0;
pub const CENTRO: u32 = 1;
pub const DERECHA: u32 = 2;

// ---------------------------------------------------------------------------
// Constantes de TTL (1 ledger ≈ 5 segundos)
// ---------------------------------------------------------------------------

const LEDGERS_POR_HORA: u32 = 720;
const LEDGERS_POR_DIA: u32 = 17_280;

/// Tanda en curso (temporary): vive ~1 hora desde el último tiro.
/// Si quedan menos de ~15 min, se vuelve a estirar a 1 hora.
pub const TANDA_TTL_UMBRAL: u32 = LEDGERS_POR_HORA / 4;
pub const TANDA_TTL_EXTENDER: u32 = LEDGERS_POR_HORA;

/// Récord del jugador (persistent): se estira a 30 días al terminar cada tanda
/// cuando le quedan menos de 7 días.
pub const RECORD_TTL_UMBRAL: u32 = 7 * LEDGERS_POR_DIA;
pub const RECORD_TTL_EXTENDER: u32 = 30 * LEDGERS_POR_DIA;

/// Instancia del contrato (código + estadísticas globales + salón de la fama).
pub const INSTANCIA_TTL_UMBRAL: u32 = 7 * LEDGERS_POR_DIA;
pub const INSTANCIA_TTL_EXTENDER: u32 = 30 * LEDGERS_POR_DIA;

// ---------------------------------------------------------------------------
// Tipos
// ---------------------------------------------------------------------------

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// La dirección debe ser 0 (izquierda), 1 (centro) o 2 (derecha).
    DireccionInvalida = 1,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// temporary: tanda en curso de un jugador.
    Tanda(Address),
    /// persistent: récord histórico de un jugador.
    Record(Address),
    /// instance: total de tandas jugadas en el contrato.
    TotalTandas,
    /// instance: total de goles anotados en el contrato.
    TotalGoles,
    /// instance: top de jugadores por goles en su carrera.
    Salon,
}

/// Un tiro ya resuelto.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tiro {
    pub direccion: u32,
    pub portero: u32,
    pub gol: bool,
}

/// La tanda que el jugador está pateando ahora mismo.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tanda {
    pub tiros: Vec<Tiro>,
    pub goles: u32,
}

/// Lo que devuelve cada llamada a `patear`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Resultado {
    /// Número de tiro dentro de la tanda (1..=5).
    pub numero: u32,
    pub direccion: u32,
    pub portero: u32,
    pub gol: bool,
    /// Goles acumulados en esta tanda.
    pub goles: u32,
    /// `true` cuando este fue el quinto tiro.
    pub terminada: bool,
}

/// Historial de un jugador.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub tandas: u32,
    pub goles: u32,
    pub mejor_tanda: u32,
    pub tandas_perfectas: u32,
}

/// Evento emitido en cada tiro (lo puede escuchar cualquier indexador).
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PenalPateado {
    #[topic]
    pub jugador: Address,
    pub numero: u32,
    pub direccion: u32,
    pub portero: u32,
    pub gol: bool,
}

/// Entrada del salón de la fama.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Leyenda {
    pub jugador: Address,
    pub goles: u32,
}

// ---------------------------------------------------------------------------
// Contrato
// ---------------------------------------------------------------------------

#[contract]
pub struct Penales;

#[contractimpl]
impl Penales {
    /// Patea un penal hacia `direccion` (0 = izquierda, 1 = centro, 2 = derecha).
    /// Si el jugador no tiene una tanda en curso, se abre una nueva.
    pub fn patear(env: Env, jugador: Address, direccion: u32) -> Resultado {
        jugador.require_auth();
        if direccion > DERECHA {
            panic_with_error!(&env, Error::DireccionInvalida);
        }
        extender_instancia(&env);

        let llave = DataKey::Tanda(jugador.clone());
        let mut tanda: Tanda = env
            .storage()
            .temporary()
            .get(&llave)
            .unwrap_or(Tanda {
                tiros: Vec::new(&env),
                goles: 0,
            });

        // El portero se tira hacia un lado al azar.
        let portero = env.prng().gen_range::<u64>(0..=2) as u32;
        let gol = portero != direccion;
        if gol {
            tanda.goles += 1;
        }
        tanda.tiros.push_back(Tiro {
            direccion,
            portero,
            gol,
        });

        let numero = tanda.tiros.len();
        let terminada = numero >= TIROS_POR_TANDA;

        if terminada {
            // La tanda ya no sirve: se borra en vez de esperar a que expire.
            env.storage().temporary().remove(&llave);
            cerrar_tanda(&env, &jugador, tanda.goles);
        } else {
            // Mientras se juega, la tanda se mantiene viva ~1 hora.
            env.storage().temporary().set(&llave, &tanda);
            env.storage()
                .temporary()
                .extend_ttl(&llave, TANDA_TTL_UMBRAL, TANDA_TTL_EXTENDER);
        }

        PenalPateado {
            jugador,
            numero,
            direccion,
            portero,
            gol,
        }
        .publish(&env);

        Resultado {
            numero,
            direccion,
            portero,
            gol,
            goles: tanda.goles,
            terminada,
        }
    }

    /// Abandona la tanda en curso (si existe) para empezar de cero.
    pub fn reiniciar(env: Env, jugador: Address) {
        jugador.require_auth();
        env.storage()
            .temporary()
            .remove(&DataKey::Tanda(jugador));
    }

    /// Tanda en curso del jugador, o `None` si no tiene (o si expiró).
    pub fn tanda(env: Env, jugador: Address) -> Option<Tanda> {
        env.storage().temporary().get(&DataKey::Tanda(jugador))
    }

    /// Récord histórico del jugador, o `None` si nunca terminó una tanda.
    pub fn record(env: Env, jugador: Address) -> Option<Record> {
        env.storage().persistent().get(&DataKey::Record(jugador))
    }

    /// Los mejores jugadores por goles en su carrera.
    pub fn salon(env: Env) -> Vec<Leyenda> {
        env.storage()
            .instance()
            .get(&DataKey::Salon)
            .unwrap_or(Vec::new(&env))
    }

    /// (tandas jugadas, goles anotados) en todo el contrato.
    pub fn estadisticas(env: Env) -> (u32, u32) {
        let s = env.storage().instance();
        (
            s.get(&DataKey::TotalTandas).unwrap_or(0),
            s.get(&DataKey::TotalGoles).unwrap_or(0),
        )
    }
}

// ---------------------------------------------------------------------------
// Funciones internas
// ---------------------------------------------------------------------------

fn extender_instancia(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCIA_TTL_UMBRAL, INSTANCIA_TTL_EXTENDER);
}

/// Guarda el resultado de una tanda terminada en el récord, las estadísticas
/// globales y el salón de la fama.
fn cerrar_tanda(env: &Env, jugador: &Address, goles: u32) {
    // Récord personal (persistent).
    let llave = DataKey::Record(jugador.clone());
    let mut record: Record = env.storage().persistent().get(&llave).unwrap_or(Record {
        tandas: 0,
        goles: 0,
        mejor_tanda: 0,
        tandas_perfectas: 0,
    });
    record.tandas += 1;
    record.goles += goles;
    if goles > record.mejor_tanda {
        record.mejor_tanda = goles;
    }
    if goles == TIROS_POR_TANDA {
        record.tandas_perfectas += 1;
    }
    env.storage().persistent().set(&llave, &record);
    env.storage()
        .persistent()
        .extend_ttl(&llave, RECORD_TTL_UMBRAL, RECORD_TTL_EXTENDER);

    // Estadísticas globales (instance).
    let s = env.storage().instance();
    let total_tandas: u32 = s.get(&DataKey::TotalTandas).unwrap_or(0);
    let total_goles: u32 = s.get(&DataKey::TotalGoles).unwrap_or(0);
    s.set(&DataKey::TotalTandas, &(total_tandas + 1));
    s.set(&DataKey::TotalGoles, &(total_goles + goles));

    actualizar_salon(env, jugador, record.goles);
}

/// Mantiene el top `TAMANO_SALON` ordenado de mayor a menor por goles.
fn actualizar_salon(env: &Env, jugador: &Address, goles: u32) {
    let actual: Vec<Leyenda> = env
        .storage()
        .instance()
        .get(&DataKey::Salon)
        .unwrap_or(Vec::new(env));

    let mut nuevo: Vec<Leyenda> = Vec::new(env);
    let mut insertado = false;
    for leyenda in actual.iter() {
        if leyenda.jugador == *jugador {
            continue; // se vuelve a insertar con sus goles nuevos
        }
        if !insertado && goles > leyenda.goles {
            nuevo.push_back(Leyenda {
                jugador: jugador.clone(),
                goles,
            });
            insertado = true;
        }
        nuevo.push_back(leyenda);
    }
    if !insertado {
        nuevo.push_back(Leyenda {
            jugador: jugador.clone(),
            goles,
        });
    }
    while nuevo.len() > TAMANO_SALON {
        nuevo.pop_back();
    }
    env.storage().instance().set(&DataKey::Salon, &nuevo);
}

#[cfg(test)]
mod test;
