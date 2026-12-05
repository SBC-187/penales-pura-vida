import {
  conectarWallet,
  contratoConfigurado,
  enlaceContrato,
  enlaceTx,
  leerEstadisticas,
  leerRecord,
  leerSalon,
  leerTanda,
  patear,
  reiniciar,
  vidaRecord,
  vidaTanda,
} from "./stellar.js";

const TIROS = 5;
const NOMBRES = ["la izquierda", "el centro", "la derecha"];

const $ = (id) => document.getElementById(id);
const ui = {
  conectar: $("btn-conectar"),
  reiniciar: $("btn-reiniciar"),
  aviso: $("aviso"),
  numTiro: $("num-tiro"),
  goles: $("goles"),
  puntos: $("puntos"),
  portero: $("portero"),
  pelota: $("pelota"),
  mensaje: $("mensaje"),
  vidaTanda: $("vida-tanda"),
  enlaceTx: $("enlace-tx"),
  record: $("record"),
  vidaRecord: $("vida-record"),
  salon: $("salon"),
  estadisticas: $("estadisticas"),
  enlaceContrato: $("enlace-contrato"),
  zonas: [...document.querySelectorAll(".zona")],
};

let jugador = null;
let ocupado = false;
let tirosActuales = []; // para seguir mostrando la tanda cuando termina

// ---------------------------------------------------------------------------
// Utilidades de presentación
// ---------------------------------------------------------------------------

const corta = (a) => `${a.slice(0, 4)}…${a.slice(-4)}`;

function duracion(segundos) {
  if (segundos == null) return null;
  if (segundos < 60) return `${Math.max(segundos, 0)} s`;
  if (segundos < 3600) return `${Math.round(segundos / 60)} min`;
  if (segundos < 86400) return `${Math.round(segundos / 3600)} h`;
  return `${Math.round(segundos / 86400)} días`;
}

function avisar(texto) {
  ui.aviso.textContent = texto;
  ui.aviso.hidden = !texto;
}

function mensaje(texto, tono = "") {
  ui.mensaje.textContent = texto;
  ui.mensaje.dataset.tono = tono;
}

function bloquear(si) {
  ocupado = si;
  ui.zonas.forEach((z) => (z.disabled = si || !jugador));
  ui.reiniciar.disabled = si;
}

function pintarPuntos(tiros = []) {
  ui.puntos.innerHTML = "";
  for (let i = 0; i < TIROS; i++) {
    const li = document.createElement("li");
    const t = tiros[i];
    li.className = t ? (t.gol ? "gol" : "atajada") : "";
    li.title = t ? (t.gol ? "Gol" : "Atajada") : "Pendiente";
    ui.puntos.append(li);
  }
}

function pintarTanda(tanda) {
  const tiros = tanda?.tiros ?? [];
  tirosActuales = tiros;
  pintarPuntos(tiros);
  ui.numTiro.textContent = tiros.length ? `${tiros.length}/${TIROS}` : "–";
  ui.goles.textContent = tanda?.goles ?? 0;
  ui.reiniciar.hidden = !tiros.length;
}

/** Anima el tiro: la pelota va a `dir` y el portero se tira a `portero`. */
function animar(dir, portero) {
  ui.pelota.dataset.pos = "none";
  ui.portero.dataset.pos = "1";
  void ui.pelota.offsetWidth; // reinicia la transición
  ui.pelota.dataset.pos = String(dir);
  ui.portero.dataset.pos = String(portero);
}

// ---------------------------------------------------------------------------
// Datos del contrato
// ---------------------------------------------------------------------------

async function refrescarTanda() {
  if (!jugador) return;
  const [tanda, vida] = await Promise.all([leerTanda(jugador), vidaTanda(jugador)]);
  pintarTanda(tanda);
  if (tanda && vida != null) {
    ui.vidaTanda.textContent = `⏳ Tu tanda expira en ${duracion(vida)} si no seguís`;
    ui.vidaTanda.hidden = false;
  } else {
    ui.vidaTanda.hidden = true;
  }
}

async function refrescarRecord() {
  if (!jugador) return;
  const [r, vida] = await Promise.all([leerRecord(jugador), vidaRecord(jugador)]);
  const valores = r ? [r.tandas, r.goles, `${r.mejor_tanda}/5`, r.tandas_perfectas] : ["0", "0", "–", "0"];
  ui.record.querySelectorAll("dd").forEach((dd, i) => (dd.textContent = valores[i]));
  ui.vidaRecord.textContent =
    r && vida != null
      ? `Tu récord queda guardado ${duracion(vida)} más; cada tanda que terminás lo extiende.`
      : "Terminá una tanda para guardar tu récord.";
}

async function refrescarGlobal() {
  const [salon, stats] = await Promise.all([leerSalon(), leerEstadisticas()]);
  ui.salon.innerHTML = "";
  if (!salon?.length) {
    ui.salon.innerHTML = '<li class="vacio">Nadie ha terminado una tanda todavía.</li>';
  } else {
    for (const { jugador: j, goles } of salon) {
      const li = document.createElement("li");
      li.innerHTML = `<span>${corta(j)}${j === jugador ? " <b>(vos)</b>" : ""}</span><strong>${goles} ⚽</strong>`;
      ui.salon.append(li);
    }
  }
  const [tandas, goles] = stats ?? [0, 0];
  const pct = tandas ? Math.round((goles / (tandas * TIROS)) * 100) : 0;
  ui.estadisticas.textContent = `${tandas} tandas · ${goles} goles · ${pct}% de efectividad`;
}

async function refrescarTodo() {
  try {
    await Promise.all([refrescarTanda(), refrescarRecord(), refrescarGlobal()]);
  } catch (e) {
    console.error(e);
    avisar(`No pude leer el contrato: ${e.message}`);
  }
}

// ---------------------------------------------------------------------------
// Acciones
// ---------------------------------------------------------------------------

async function alConectar() {
  try {
    jugador = await conectarWallet();
    ui.conectar.textContent = corta(jugador);
    ui.conectar.classList.add("conectado");
    avisar("");
    bloquear(false);
    mensaje("Elegí a dónde patear.");
    await refrescarTodo();
  } catch (e) {
    avisar(e.message);
  }
}

async function alPatear(dir) {
  if (ocupado || !jugador) return;
  bloquear(true);
  mensaje(`Pateando a ${NOMBRES[dir]}… firmá en Freighter.`);
  try {
    const { hash, valor: r } = await patear(jugador, dir);
    const tirosFinales = [...tirosActuales, { gol: r.gol }];
    animar(r.direccion, r.portero);
    ui.enlaceTx.href = enlaceTx(hash);
    ui.enlaceTx.hidden = false;

    await new Promise((ok) => setTimeout(ok, 650));
    if (r.gol) {
      mensaje(`¡GOOOL! El portero se tiró a ${NOMBRES[r.portero]}.`, "gol");
    } else {
      mensaje(`¡Atajada! Adivinó que ibas a ${NOMBRES[r.direccion]}.`, "atajada");
    }

    if (r.terminada) {
      const remate =
        r.goles === 5 ? "¡Tanda perfecta, pura vida! 🇨🇷" :
        r.goles >= 3 ? "¡Ganaste la tanda!" : "Esta vez ganó el portero.";
      setTimeout(() => mensaje(`Fin de la tanda: ${r.goles}/5. ${remate} Tocá el arco para otra.`, r.goles >= 3 ? "gol" : "atajada"), 1400);
    }
    await refrescarTodo();
    if (r.terminada) {
      // La tanda ya se borró del contrato; dejamos el resultado en pantalla.
      pintarPuntos(tirosFinales);
      ui.numTiro.textContent = "5/5";
      ui.goles.textContent = r.goles;
    }
  } catch (e) {
    console.error(e);
    mensaje(`No se pudo patear: ${e.message}`, "atajada");
  } finally {
    bloquear(false);
  }
}

async function alReiniciar() {
  if (ocupado) return;
  bloquear(true);
  mensaje("Abandonando la tanda… firmá en Freighter.");
  try {
    await reiniciar(jugador);
    mensaje("Tanda nueva. Elegí a dónde patear.");
    ui.pelota.dataset.pos = "none";
    ui.portero.dataset.pos = "1";
    await refrescarTodo();
  } catch (e) {
    mensaje(`No se pudo reiniciar: ${e.message}`, "atajada");
  } finally {
    bloquear(false);
  }
}

// ---------------------------------------------------------------------------
// Inicio
// ---------------------------------------------------------------------------

ui.conectar.addEventListener("click", alConectar);
ui.reiniciar.addEventListener("click", alReiniciar);
ui.zonas.forEach((z) => z.addEventListener("click", () => alPatear(Number(z.dataset.dir))));

pintarPuntos();
bloquear(false);

if (!contratoConfigurado()) {
  avisar("Falta configurar la dirección del contrato (VITE_CONTRACT_ID o src/config.js).");
  ui.conectar.disabled = true;
} else {
  ui.enlaceContrato.href = enlaceContrato();
  refrescarGlobal().catch((e) => avisar(`No pude leer el contrato: ${e.message}`));
}

// La cuenta regresiva del TTL se actualiza sola cada 30 s.
setInterval(() => {
  if (jugador && !ocupado) refrescarTanda().catch(() => {});
}, 30_000);
