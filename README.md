# ⚽ Penales Pura Vida

> Pateás una tanda de 5 penales contra un portero que vive en un contrato de Stellar: elegís izquierda, centro o derecha, y si el portero se tira al otro lado, es gol.

Minijuego para el **Pura Vida Arcade** (Pura Vida Bootcamp). La lógica del juego (reglas, portero y resultado de cada tiro) corre en un contrato Soroban desplegado en **Testnet**, y el frontend permite jugar desde una wallet Freighter.

| | |
|---|---|
| **Contrato en Testnet** | `CCNTLXR7FJOPD5NSEP3RXKDFNQUS2CYPOKEFJPFQRYRS75MFYRVM7TA3` |
| **Explorador** | https://stellar.expert/explorer/testnet/contract/CCNTLXR7FJOPD5NSEP3RXKDFNQUS2CYPOKEFJPFQRYRS75MFYRVM7TA3 |
| **Jugar** | https://SBC-187.github.io/penales-pura-vida/ |

---

## Cómo se juega

1. Instalá [Freighter](https://www.freighter.app/), cambiala a **Testnet** y fondeá tu cuenta con Friendbot (Freighter tiene el botón).
2. Abrí la página y tocá **Conectar wallet**.
3. Tocá la parte del arco a la que querés patear: **izquierda**, **centro** o **derecha**. Cada tiro es una transacción que firmás en Freighter.
4. El contrato tira al portero hacia un lado al azar (1 de 3).
   - Si el portero se tira a otro lado → **¡Gol!**
   - Si adivina → **¡Atajada!**
5. Después del quinto tiro, la tanda se cierra:
   - 5/5 → *¡Tanda perfecta, pura vida!*
   - 3 o más → ganaste la tanda
   - Menos de 3 → ganó el portero
6. Tu resultado se suma a tu récord y, si te alcanza, entrás al **salón de la fama** (top 5 por goles en tu carrera).

Si dejás una tanda a medias más de una hora, expira sola y la próxima vez empezás de cero. También podés abandonarla con **Abandonar tanda**.

---

## Cómo usé el TTL y por qué

En Soroban cada dato guardado tiene un **TTL** (cuántos ledgers le quedan de vida) y paga renta mientras vive. Por eso cada dato del juego va en el tipo de almacenamiento que le corresponde según cuánto tiene que durar:

| Dato | Almacenamiento | TTL | Por qué |
|---|---|---|---|
| **Tanda en curso** (`Tanda(jugador)`) | `temporary` | ~1 hora; se vuelve a estirar a 1 h en cada tiro si le quedan menos de 15 min | Es un dato efímero. Si el jugador abandona la tanda, no tiene sentido pagar para guardarla: **expira sola**. Al terminar el quinto tiro se **borra** de una vez (`remove`) en lugar de esperar a que expire. |
| **Récord del jugador** (`Record(jugador)`) | `persistent` | se extiende a ~30 días cada vez que el jugador termina una tanda y le quedan menos de 7 días | Es el historial del jugador y no debería perderse. Los jugadores activos mantienen vivo su récord jugando; si alguien deja de jugar por mucho tiempo, su récord se **archiva** (no se borra) y se puede restaurar. |
| **Estadísticas globales y salón de la fama** (`TotalTandas`, `TotalGoles`, `Salon`) | `instance` | se extiende a ~30 días en cada tiro cuando le quedan menos de 7 días | Son datos pequeños de todo el contrato que se leen en casi cada llamada, así que viven junto con la instancia. Mientras alguien juegue, el contrato no se archiva. |

Detalles de la implementación (`contracts/penales/src/lib.rs`):

- Las constantes de TTL están arriba del contrato y están calculadas en ledgers (1 ledger ≈ 5 s): `LEDGERS_POR_HORA = 720`, `LEDGERS_POR_DIA = 17_280`.
- `extend_ttl(umbral, extender_a)` solo escribe cuando el TTL baja del **umbral**, así no se paga una extensión en cada llamada.
- El salón de la fama se limita a 5 jugadores para que la instancia no crezca sin límite (todo lo de `instance` se carga en cada llamada).
- El frontend muestra el TTL en vivo: "⏳ Tu tanda expira en X min" y "Tu récord queda guardado X días más", leyendo `liveUntilLedgerSeq` de cada entrada con el RPC.

Los tests verifican este comportamiento: que la tanda temporal nace con 1 hora de TTL, que **una tanda abandonada desaparece** al pasar ese tiempo, que seguir pateando la mantiene viva, y que el récord y la instancia quedan con al menos 30 días.

---

## Funciones del contrato

| Función | Firma | Qué hace |
|---|---|---|
| `patear` | `(jugador: Address, direccion: u32) -> Resultado` | Requiere la firma del jugador. `0` = izquierda, `1` = centro, `2` = derecha. Abre una tanda si no hay una en curso. |
| `reiniciar` | `(jugador: Address)` | Abandona la tanda en curso. |
| `tanda` | `(jugador: Address) -> Option<Tanda>` | Tanda en curso (o nada si no hay o expiró). |
| `record` | `(jugador: Address) -> Option<Record>` | Tandas, goles, mejor tanda y tandas perfectas. |
| `salon` | `() -> Vec<Leyenda>` | Top 5 por goles. |
| `estadisticas` | `() -> (u32, u32)` | Tandas y goles en todo el contrato. |

Cada tiro emite el evento `penal_pateado` con el jugador como tópico.

Probarlo desde la terminal:

```bash
stellar contract invoke --id penales --source-account penales-admin --network testnet \
  -- patear --jugador penales-admin --direccion 2
```

---

## Estructura

```
.
├── contracts/penales/     # Contrato Soroban (Rust)
│   └── src/
│       ├── lib.rs         # Reglas del juego y manejo de TTL
│       └── test.rs        # Tests (reglas, récord, salón y TTL)
├── frontend/              # Página con Vite + stellar-sdk + Freighter
│   ├── index.html
│   └── src/
│       ├── config.js      # Dirección del contrato y RPC
│       ├── stellar.js     # Wallet, llamadas al contrato y lectura de TTL
│       ├── main.js        # Lógica de la interfaz
│       └── style.css
├── scripts/deploy.sh      # Compila, prueba y despliega en Testnet
└── .github/workflows/pages.yml  # Publica el frontend en GitHub Pages
```

---

## Correrlo localmente

Requisitos: Rust con el target `wasm32v1-none`, [Stellar CLI](https://developers.stellar.org/docs/tools/cli) y Node.js 20+.

```bash
# Tests del contrato
cargo test

# Desplegar en Testnet (crea la identidad si no existe)
./scripts/deploy.sh

# Frontend
cd frontend
npm install
npm run dev
```

`deploy.sh` guarda la dirección del contrato en `frontend/.env.local`. Para la versión publicada, pegá la dirección en `frontend/src/config.js` (o definí la variable `CONTRACT_ID` en *Settings → Secrets and variables → Actions → Variables*).

### Publicar en GitHub Pages

1. En el repo: *Settings → Pages → Source: GitHub Actions*.
2. Hacé push a `main`; el workflow construye `frontend/` y lo publica.

---

## Limitaciones

- El portero usa el PRNG de Soroban (`env.prng()`). Sirve para un juego en Testnet, pero no es aleatoriedad segura para apuestas con dinero real: quien produce el bloque podría influir en el resultado.
- Cada tiro es una transacción, así que hay que esperar unos segundos por tiro mientras la red la confirma.
