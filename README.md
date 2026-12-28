<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="imagens/logo/pascraft-fundo-escuro.svg">
    <img src="imagens/logo/pascraft-fundo-claro.svg" alt="PasCraft" width="480">
  </picture>
</p>

IDE de Pascal feita do zero em Rust. Usa o compilador FPC e os componentes da LCL, e gera
arquivos `.pas` e `.lfm` normais, que o Lazarus também abre.

**Estado: em desenvolvimento, etapa 3 de 6.** Já dá para criar um projeto, desenhar
formulários, escrever código, compilar e executar. O plano está em [PLANO.md](PLANO.md).

## Usar

Precisa de Windows 64 bits, Rust e Lazarus 4.8 em `C:\lazarus` (ou no caminho da variável
`PASCRAFT_LAZARUS`). A instalação do Lazarus é só lida.

    cargo run --release
    cargo test

| Atalho | Ação |
|---|---|
| Ctrl+Shift+N, Ctrl+O | Novo projeto, abrir |
| Ctrl+S, Ctrl+Shift+S | Salvar, salvar tudo |
| F9, Ctrl+F9, Ctrl+F2 | Executar, compilar, parar |
| F12 | Alternar entre código e formulário |
| Ctrl+F, F3 | Procurar, próxima ocorrência |

Clicar em um erro leva até a linha. No designer:

- Os componentes ficam em grupos à esquerda, todos os da LCL. O campo Procurar acha pelo nome.
- Escolha um componente e clique no formulário.
- Arraste para mover, encaixando na grade de 8 pontos. Com Alt, sem grade.
- As alças mudam o tamanho, também do formulário.
- Setas movem de 1 em 1; com Shift, mudam o tamanho. Delete apaga.
- Dois cliques criam o evento mais usado do componente e abrem o código dele. Os outros
  ficam na aba Eventos do Inspetor.
- Ctrl+Z desfaz, Ctrl+Y refaz.
- Ao salvar ou compilar, eventos que ficaram sem código são apagados. Um comentário dentro
  do método basta para mantê-lo.
- As propriedades ficam à direita. Enter confirma, Esc desiste.

## Como funciona

- `src/model`, `src/view`, `src/controller`: a IDE, em Rust.
- `host`: o processo de design, em Pascal. A IDE o compila com o FPC no primeiro uso, em
  `%LOCALAPPDATA%\PasCraft`. Ele cria os componentes reais fora da tela e manda a imagem.
  Se um componente travar ou cair, a IDE continua aberta e reinicia só esse processo.

## Limites de hoje

- Ainda não há autocompletar, depurador nem instalação de componentes.
- O designer conhece os componentes da LCL. Um formulário com componentes de outros pacotes
  não abre, mas o código continua editável e o `.lfm` não é alterado.
- Menus são editados pelo Inspetor (Novo item) e ainda não aparecem no desenho do formulário.
- Colunas, nós de árvore e outras coleções ainda não têm editor.
- Dos modos de compilação do Lazarus, só o padrão é usado.
- Os pacotes que o projeto usa precisam já ter sido compilados no Lazarus.

## Licença

GPL-3.0 ou posterior. A pasta `host` usa a licença MIT, para aceitar componentes comerciais.
Os programas criados com a IDE pertencem a quem os fez.
A fonte JetBrains Mono, em `assets`, usa a licença SIL OFL 1.1.
