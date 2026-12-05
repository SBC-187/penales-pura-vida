// Todo lo que habla con la red: wallet (Freighter), RPC de Soroban y el contrato.
import { Networks } from "@stellar/stellar-sdk";
import { getNetworkDetails, isConnected, requestAccess } from "@stellar/freighter-api";

const PASSPHRASE = Networks.TESTNET;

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
