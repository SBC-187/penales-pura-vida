#![no_std]
//! # Penales Pura Vida
//!
//! Tanda de 5 penales contra un portero controlado por el contrato.
//! Elegís a dónde patear (izquierda, centro o derecha); el portero se tira
//! hacia un lado al azar. Si adivina, ataja; si no, es gol.

use soroban_sdk::{contract, contractimpl, contracttype, Address, Env};

// ---------------------------------------------------------------------------
// Constantes del juego
// ---------------------------------------------------------------------------

/// Tiros por tanda.
pub const TIROS_POR_TANDA: u32 = 5;

pub const IZQUIERDA: u32 = 0;
pub const CENTRO: u32 = 1;
pub const DERECHA: u32 = 2;

// ---------------------------------------------------------------------------
// Tipos
// ---------------------------------------------------------------------------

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
    /// Por ahora cada tiro es independiente (todavía no se guarda la tanda).
    pub fn patear(env: Env, _jugador: Address, direccion: u32) -> Resultado {
        // El portero se tira hacia un lado al azar.
        let portero = env.prng().gen_range::<u64>(0..=2) as u32;
        let gol = portero != direccion;

        Resultado {
            numero: 1,
            direccion,
            portero,
            gol,
            goles: if gol { 1 } else { 0 },
            terminada: false,
        }
    }
}
