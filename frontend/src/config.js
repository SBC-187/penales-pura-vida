// Después de desplegar el contrato, pegá aquí su dirección (empieza con "C")
// o definila en la variable de entorno VITE_CONTRACT_ID al hacer el build.
export const CONTRACT_ID =
  import.meta.env.VITE_CONTRACT_ID || "PEGA_AQUI_LA_DIRECCION_DEL_CONTRATO";

export const RPC_URL =
  import.meta.env.VITE_RPC_URL || "https://soroban-testnet.stellar.org";
