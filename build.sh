#!/bin/bash
# Contador de palavras em um arquivo txt ou docx
set -euo pipefail

BIN_NAME="wordcounter"
OUT_DIR=""
WIN=false
TARGET_WINDOWS="x86_64-pc-windows-gnu"
TARGET_LINUX="x86_64-unknown-linux-gnu"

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

verifica_target() {
  TARGET="$1"

  # Adiciona os targets necessários
  #[ -z "$(rustup target list | grep x86_64-unknown-linux-gnu)" ] && rustup target add x86_64-unknown-linux-gnu
  #[ -z "$(rustup target list | grep x86_64-pc-windows-gnu)" ] && rustup target add x86_64-pc-windows-gnu  

  if ! rustup target list | grep -q "$TARGET"; then
    echo "Erro: Target '$TARGET' não encontrado. Execute o seguinte comando para adicionar:
  rustup target add $TARGET" >&2
    exit 1
  fi
}

function print_usage() {
  echo "Compila o projeto. Uso:"
  echo "./build.sh [-l] [-w] [-h] "
  echo "  -l : compila o projeto LINUX"
  echo "  -w : compila o projeto WINDOWS"
  echo "  -h : exibe esta ajuda"
  echo "Exemplos de como compilar: "
  echo " ./build.sh -l #Compila o projeto para Linux"
  echo " ./build.sh -w #Compila o projeto para Windows"
}

function compila() {
  [ "$WIN" = true ] && SO="Windows" || SO="Linux"
  echo "Compilando o projeto para ${SO}..."
  verifica_pkg "cargo"
  verifica_pkg "rustup"
  #verifica_pkg "mingw-w64"

  rustup update
  rustup default stable

  if [ "$WIN" = true ] ; then
    echo "Definindo target para Windows..."
    # compila para windows
    TARGET="$TARGET_WINDOWS"
    verifica_target "$TARGET"
    OUT_DIR="dist/windows"
    BIN_NAME="${BIN_NAME}.exe"
  else
    echo "Definindo target para Linux..."
    #x86_64-unknown-linux-gnu
    TARGET="$TARGET_LINUX"
    verifica_target "$TARGET"
    OUT_DIR="dist/linux"
  fi

  mkdir -p "${OUT_DIR}"
  cargo build --release --target "$TARGET"
  cp "target/${TARGET}/release/${BIN_NAME}" "${OUT_DIR}/${BIN_NAME}"

  echo "Binário gerado em: ${OUT_DIR}/${BIN_NAME}"
}

if [ "$OPTIND" -eq 0 ]; then
  echo "Nenhuma opção fornecida. Compilando para Linux por padrão..."
  WIN=false
  compila
  exit 0
fi

while getopts ':lwh' flag; do
  case "${flag}" in
    l) WIN=false
      compila
      exit 0 ;;
    w) 
      WIN=true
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

