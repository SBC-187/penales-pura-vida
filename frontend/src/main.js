import { conectarWallet, contratoConfigurado, enlaceTx, patear } from "./stellar.js";

const TIROS = 5;
const NOMBRES = ["la izquierda", "el centro", "la derecha"];

const $ = (id) => document.getElementById(id);
const ui = {
  conectar: $("btn-conectar"),
  aviso: $("aviso"),
  numTiro: $("num-tiro"),
  goles: $("goles"),
  puntos: $("puntos"),
  portero: $("portero"),
  pelota: $("pelota"),
  mensaje: $("mensaje"),
  enlaceTx: $("enlace-tx"),
  zonas: [...document.querySelectorAll(".zona")],
};

let jugador = null;
let ocupado = false;
let tiros = [];

const corta = (a) => `${a.slice(0, 4)}…${a.slice(-4)}`;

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
}

function pintarPuntos() {
  ui.puntos.innerHTML = "";
  for (let i = 0; i < TIROS; i++) {
    const li = document.createElement("li");
    const t = tiros[i];
    li.className = t ? (t.gol ? "gol" : "atajada") : "";
    ui.puntos.append(li);
  }
}

/** Anima el tiro: la pelota va a `dir` y el portero se tira a `portero`. */
function animar(dir, portero) {
  ui.pelota.dataset.pos = "none";
  ui.portero.dataset.pos = "1";
  void ui.pelota.offsetWidth; // reinicia la transición
  ui.pelota.dataset.pos = String(dir);
  ui.portero.dataset.pos = String(portero);
}

async function alConectar() {
  try {
    jugador = await conectarWallet();
    ui.conectar.textContent = corta(jugador);
    ui.conectar.classList.add("conectado");
    avisar("");
    bloquear(false);
    mensaje("Elegí a dónde patear.");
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
    if (r.numero === 1) tiros = [];
    tiros.push({ gol: r.gol });
    animar(r.direccion, r.portero);
    ui.enlaceTx.href = enlaceTx(hash);
    ui.enlaceTx.hidden = false;
    pintarPuntos();
    ui.numTiro.textContent = `${r.numero}/${TIROS}`;
    ui.goles.textContent = r.goles;
    mensaje(r.gol ? "¡GOOOL!" : "¡Atajada!", r.gol ? "gol" : "atajada");
    if (r.terminada) mensaje(`Fin de la tanda: ${r.goles}/5.`, r.goles >= 3 ? "gol" : "atajada");
  } catch (e) {
    console.error(e);
    mensaje(`No se pudo patear: ${e.message}`, "atajada");
  } finally {
    bloquear(false);
  }
}

ui.conectar.addEventListener("click", alConectar);
ui.zonas.forEach((z) => z.addEventListener("click", () => alPatear(Number(z.dataset.dir))));

pintarPuntos();
bloquear(false);

if (!contratoConfigurado()) {
  avisar("Falta configurar la dirección del contrato (VITE_CONTRACT_ID o src/config.js).");
  ui.conectar.disabled = true;
}
