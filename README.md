# Contador de palavras

## Instalação do Rust
---
```bash
sudo apt install -y cargo rustup mingw-w64
rustup update
rustup default stable
```

## Como compilar
---
Na compilação, o build.sh verifica as depenências e instala se necessário.

./build.sh [-b] [-h]
```bash
./build.sh -b 
```

## Exemplo
---

Levantando o serviço:
```bash
export WORDCOUNTER_PORT="8000"

cargo run 
```
ou
```
dist/linux/wordcounter
```

Testando:
```
cat << 'EOF' > "arquivo.txt"
joao joao jose maria maria maria maria antonio
EOF

curl -X POST http://localhost:8000/relatorio \
  -F "arquivo=@arquivo.txt"

```
Resultado
```bash
  4 maria
  2 joao
  1 antonio
  1 jose

```

### Contato

<douglas@sti.ufpb.br>