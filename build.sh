#!/bin/bash
# Contador de palavras em um arquivo txt ou docx
set -euo pipefail

BIN_NAME="wordcounter"
OUT_DIR=""

function verifica_pkg() {
  CMD="$1"
  PKG="${2:-$1}"
  echo "Verificando se o comando '$CMD' está instalado..."
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "Erro: '$1' não encontrado no PATH. 
Execute o seguinte comando para instalar:
  sudo apt-get install $PKG" >&2
    exit 1
  fi
}

function print_usage() {
  echo "Compila o projeto. Uso:"
  echo "./build.sh [-b] [-h] "
  echo "  -b : compila em dist/linux"  
  echo "  -h : exibe esta ajuda"  
}

function compila() {
  echo "Compilando o projeto..."
  verifica_pkg "cargo"
  verifica_pkg "rustup"

  OUT_DIR="dist/linux"

  mkdir -p "${OUT_DIR}"
  cargo build --release
  cp "target/release/${BIN_NAME}" "${OUT_DIR}/${BIN_NAME}"

  echo "Binário gerado em: ${OUT_DIR}/${BIN_NAME}"
}

if [ "$OPTIND" -eq 0 ]; then
  echo "Nenhuma opção fornecida ..."
  compila
  exit 0
fi

while getopts ':bh' flag; do
  case "${flag}" in
    b)
      compila
      exit 0 ;;
    h)
      print_usage
      exit 0 ;;
    \?)
      echo "Opção inválida: -$OPTARG" >&2
      print_usage
      exit 1 ;;
  esac
done   

