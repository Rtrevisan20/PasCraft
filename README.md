# PasCraft

IDE de Pascal feita do zero em Rust. Usa o compilador FPC e os componentes da LCL, e gera
arquivos `.pas` e `.lfm` normais, que o Lazarus também abre.

**Estado: protótipo do designer de formulários.** O plano completo está em [PLANO.md](PLANO.md).

## Usar

Precisa de Windows 64 bits, Rust e Lazarus 4.8 em `C:\lazarus` (ou no caminho da variável
`PASCRAFT_LAZARUS`). A instalação do Lazarus é só lida.

    cargo run --release
    cargo test

- Escolha um componente à esquerda e clique no formulário.
- Arraste para mover, encaixando na grade de 8 pontos. Com Alt, sem grade.
- Setas movem de 1 em 1, Delete apaga.
- As propriedades ficam à direita. Enter confirma, Esc desiste.

## Como funciona

- `src/model`, `src/view`, `src/controller`: a IDE, em Rust.
- `host`: o processo de design, em Pascal. A IDE o compila com o FPC no primeiro uso, em
  `%LOCALAPPDATA%\PasCraft`. Ele cria os componentes reais fora da tela e manda a imagem.
  Se um componente travar ou cair, a IDE continua aberta e reinicia só esse processo.

## Licença

GPL-3.0 ou posterior. A pasta `host` usa a licença MIT, para aceitar componentes comerciais.
Os programas criados com a IDE pertencem a quem os fez.
