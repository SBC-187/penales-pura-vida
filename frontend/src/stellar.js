// Todo lo que habla con la red: wallet (Freighter), RPC de Soroban y el contrato.
import {
  Account,
  Address,
  BASE_FEE,
  Contract,
  Keypair,
  Networks,
  TransactionBuilder,
  nativeToScVal,
  rpc,
  scValToNative,
  xdr,
} from "@stellar/stellar-sdk";
import {
  getNetworkDetails,
  isConnected,
  requestAccess,
  signTransaction,
} from "@stellar/freighter-api";
import { CONTRACT_ID, RPC_URL } from "./config.js";

const PASSPHRASE = Networks.TESTNET;
const SEGUNDOS_POR_LEDGER = 5;

const server = new rpc.Server(RPC_URL);
// Se crea al usarlo para que la página cargue aunque falte configurar la dirección.
const contrato = () => new Contract(CONTRACT_ID);
export const contratoConfigurado = () => /^C[A-Z2-7]{55}$/.test(CONTRACT_ID);

// Cuenta "de mentira" para simular lecturas cuando no hay wallet conectada.
const LECTOR = Keypair.random().publicKey();

// ---------------------------------------------------------------------------
// Wallet
// ---------------------------------------------------------------------------

export async function conectarWallet() {
  const { isConnected: hayFreighter } = await isConnected();
  if (!hayFreighter) {
    throw new Error("No encontré Freighter. Instalá la extensión desde freighter.app");
  }
  const acceso = await requestAccess();
  if (acceso.error) throw new Error(acceso.error.message || "Acceso denegado");

  const red = await getNetworkDetails();
  if (red.networkPassphrase !== PASSPHRASE) {
    throw new Error("Cambiá Freighter a la red TESTNET y volvé a conectar.");
  }
  return acceso.address;
}

// ---------------------------------------------------------------------------
// Llamadas al contrato
// ---------------------------------------------------------------------------

const direccionScVal = (direccion) => new Address(direccion).toScVal();

/** Simula una función de solo lectura y devuelve el valor ya convertido a JS. */
async function leer(metodo, ...args) {
  const tx = new TransactionBuilder(new Account(LECTOR, "0"), {
    fee: BASE_FEE,
    networkPassphrase: PASSPHRASE,
  })
    .addOperation(contrato().call(metodo, ...args))
    .setTimeout(30)
    .build();

  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(sim.error);
  return sim.result ? scValToNative(sim.result.retval) : null;
}

/** Arma, firma con Freighter, envía y espera una transacción. */
async function escribir(jugador, metodo, ...args) {
  const cuenta = await server.getAccount(jugador);
  const tx = new TransactionBuilder(cuenta, {
    fee: BASE_FEE,
    networkPassphrase: PASSPHRASE,
  })
    .addOperation(contrato().call(metodo, ...args))
    .setTimeout(60)
    .build();

  // prepareTransaction simula y agrega recursos, auth y el footprint.
  const preparada = await server.prepareTransaction(tx);

  const firmada = await signTransaction(preparada.toXDR(), {
    networkPassphrase: PASSPHRASE,
    address: jugador,
  });
  if (firmada.error) throw new Error(firmada.error.message || "Firma cancelada");

  const envio = await server.sendTransaction(
    TransactionBuilder.fromXDR(firmada.signedTxXdr, PASSPHRASE),
  );
  if (envio.status === "ERROR") throw new Error("La red rechazó la transacción");

  const final = await server.pollTransaction(envio.hash, { attempts: 30 });
  if (final.status !== "SUCCESS") throw new Error(`Transacción ${final.status}`);
  return {
    hash: envio.hash,
    valor: final.returnValue ? scValToNative(final.returnValue) : null,
  };
}

// API del juego -------------------------------------------------------------

export const patear = (jugador, direccion) =>
  escribir(jugador, "patear", direccionScVal(jugador), nativeToScVal(direccion, { type: "u32" }));

export const reiniciar = (jugador) => escribir(jugador, "reiniciar", direccionScVal(jugador));

export const leerTanda = (jugador) => leer("tanda", direccionScVal(jugador));
export const leerRecord = (jugador) => leer("record", direccionScVal(jugador));
export const leerSalon = () => leer("salon");
export const leerEstadisticas = () => leer("estadisticas");

// ---------------------------------------------------------------------------
// TTL: cuánto le queda de vida a un dato guardado en el contrato
// ---------------------------------------------------------------------------

// DataKey::Tanda(jugador) se codifica como el vector [Symbol("Tanda"), Address].
const llave = (variante, jugador) =>
  xdr.ScVal.scvVec([xdr.ScVal.scvSymbol(variante), direccionScVal(jugador)]);

/** Devuelve los segundos que faltan para que expire el dato, o null si no existe. */
async function segundosDeVida(variante, jugador, durabilidad) {
  try {
    const [entrada, ultimo] = await Promise.all([
      server.getContractData(CONTRACT_ID, llave(variante, jugador), durabilidad),
      server.getLatestLedger(),
    ]);
    if (!entrada.liveUntilLedgerSeq) return null;
    return (entrada.liveUntilLedgerSeq - ultimo.sequence) * SEGUNDOS_POR_LEDGER;
  } catch {
    return null; // no existe (o ya expiró)
  }
}

export const vidaTanda = (jugador) =>
  segundosDeVida("Tanda", jugador, rpc.Durability.Temporary);
export const vidaRecord = (jugador) =>
  segundosDeVida("Record", jugador, rpc.Durability.Persistent);

export const enlaceTx = (hash) => `https://stellar.expert/explorer/testnet/tx/${hash}`;
export const enlaceContrato = () =>
  `https://stellar.expert/explorer/testnet/contract/${CONTRACT_ID}`;
