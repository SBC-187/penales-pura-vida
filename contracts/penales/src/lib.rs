#![no_std]
//! # Penales Pura Vida
//!
//! Tanda de 5 penales contra un portero controlado por el contrato.
//! Elegís a dónde patear (izquierda, centro o derecha); el portero se tira
//! hacia un lado al azar. Si adivina, ataja; si no, es gol.
//!
//! La tanda en curso se guarda en almacenamiento `temporary`: si la abandonás,
//! expira sola y no paga renta.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, Address, Env, Vec,
};

// ---------------------------------------------------------------------------
// Constantes del juego
// ---------------------------------------------------------------------------

/// Tiros por tanda.
pub const TIROS_POR_TANDA: u32 = 5;

pub const IZQUIERDA: u32 = 0;
pub const CENTRO: u32 = 1;
pub const DERECHA: u32 = 2;

// ---------------------------------------------------------------------------
// Constantes de TTL (1 ledger ≈ 5 segundos)
// ---------------------------------------------------------------------------

const LEDGERS_POR_HORA: u32 = 720;

/// Tanda en curso (temporary): vive ~1 hora desde el último tiro.
/// Si quedan menos de ~15 min, se vuelve a estirar a 1 hora.
pub const TANDA_TTL_UMBRAL: u32 = LEDGERS_POR_HORA / 4;
pub const TANDA_TTL_EXTENDER: u32 = LEDGERS_POR_HORA;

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
        } else {
            // Mientras se juega, la tanda se mantiene viva ~1 hora.
            env.storage().temporary().set(&llave, &tanda);
            env.storage()
                .temporary()
                .extend_ttl(&llave, TANDA_TTL_UMBRAL, TANDA_TTL_EXTENDER);
        }

        Resultado {
            numero,
            direccion,
            portero,
            gol,
            goles: tanda.goles,
            terminada,
        }
    }

    /// Tanda en curso del jugador, o `None` si no tiene (o si expiró).
    pub fn tanda(env: Env, jugador: Address) -> Option<Tanda> {
        env.storage().temporary().get(&DataKey::Tanda(jugador))
    }
}

#[cfg(test)]
mod test;
