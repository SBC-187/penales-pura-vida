#!/usr/bin/env bash
# Compila y despliega el contrato en Testnet, y guarda la dirección para el frontend.
# Uso: ./scripts/deploy.sh [nombre-de-la-identidad]
set -euo pipefail

IDENTIDAD="${1:-penales-admin}"
RED="testnet"
WASM="target/wasm32v1-none/release/penales.wasm"

cd "$(dirname "$0")/.."

if ! stellar keys address "$IDENTIDAD" >/dev/null 2>&1; then
  echo "→ Creando la identidad '$IDENTIDAD' y fondeándola con Friendbot…"
  stellar keys generate "$IDENTIDAD" --network "$RED" --fund
fi

echo "→ Corriendo tests…"
cargo test --quiet

echo "→ Compilando el contrato…"
stellar contract build

echo "→ Desplegando en $RED…"
CONTRACT_ID=$(stellar contract deploy \
  --wasm "$WASM" \
  --source-account "$IDENTIDAD" \
  --network "$RED" \
  --alias penales)

echo "VITE_CONTRACT_ID=$CONTRACT_ID" > frontend/.env.local

echo
echo "✅ Contrato desplegado: $CONTRACT_ID"
echo "   https://stellar.expert/explorer/testnet/contract/$CONTRACT_ID"
echo "   Guardado en frontend/.env.local. Pegalo también en el README y en frontend/src/config.js."
