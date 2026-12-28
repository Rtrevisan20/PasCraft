<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="imagens/logo/pascraft-fundo-escuro.svg">
    <img src="imagens/logo/pascraft-fundo-claro.svg" alt="PasCraft" width="480">
  </picture>
</p>

IDE de Pascal feita do zero em Rust. Usa o compilador FPC e os componentes da LCL, e gera
arquivos `.pas` e `.lfm` normais, que o Lazarus também abre.

**Estado: em desenvolvimento.** Já dá para criar um projeto, desenhar formulários, escrever
código, compilar, executar e depurar. O plano está em [PLANO.md](PLANO.md).

## Usar

Precisa de Windows 64 bits, Rust e Lazarus 4.8 em `C:\lazarus` (ou no caminho da variável
`PASCRAFT_LAZARUS`). A instalação do Lazarus é só lida.

    cargo run --release
    cargo test

| Atalho | Ação |
|---|---|
| Ctrl+Shift+N, Ctrl+O | Novo projeto, abrir |
| Ctrl+S, Ctrl+Shift+S | Salvar, salvar tudo |
| Ctrl+F, Ctrl+R, Ctrl+Shift+F | Procurar, substituir, procurar no projeto |
| F3, Shift+F3 | Próxima ocorrência, anterior |
| F9, Ctrl+Shift+F9 | Depurar, executar sem o depurador |
| Ctrl+roda, Ctrl+ e Ctrl-, Ctrl+0 | Tamanho da letra do editor |
| Ctrl+F9, Ctrl+F2 | Compilar, parar |
| F5, F4 | Ponto de parada, continuar até o cursor |
| F8, F7, Shift+F8 | Próxima linha, entrar na rotina, sair dela |
| F12 | Alternar entre código e formulário |

Clicar em um erro leva até a linha. No designer:

- Os componentes ficam em grupos à esquerda, todos os da LCL. O campo Procurar acha pelo nome.
- Escolha um componente e clique no formulário.
- Arraste para mover, encaixando na grade de 8 pontos. Com Alt, sem grade.
- As alças mudam o tamanho, também do formulário.
- Setas movem de 1 em 1; com Shift, mudam o tamanho. Delete apaga.
- Dois cliques criam o evento mais usado do componente e abrem o código dele. Os outros
  ficam na aba Eventos do Inspetor.
- Ctrl ou Shift e um clique selecionam vários componentes, e arrastar a partir do fundo do
  formulário seleciona os que o retângulo tocar. O Inspetor muda todos de uma vez, e o que é
  diferente entre eles aparece vazio. Ctrl+A seleciona tudo, e Esc volta ao de fora.
- Ctrl+C, Ctrl+X e Ctrl+V copiam, recortam e colam, também entre formulários e com o Lazarus.
- O botão direito alinha, iguala tamanhos, espaça e muda o que fica na frente. O primeiro
  selecionado é a referência.
- O menu principal aparece no formulário. Clique em **Novo item** para criar, e no Inspetor
  mude o texto. Dois cliques criam o evento.
- Colunas, painéis e outras coleções abrem no Inspetor, com botões para criar, ordenar e apagar.
  Os nós de uma árvore e os itens de uma lista são editados como texto, um por linha.
- Ctrl+Z desfaz, Ctrl+Y refaz.
- Ao salvar ou compilar, eventos que ficaram sem código são apagados. Um comentário dentro
  do método basta para mantê-lo.
- As propriedades ficam à direita. Enter confirma, Esc desiste.

## Depurar

Clique na margem, ou use F5, para pôr um ponto de parada, e F9 para depurar. Com o programa parado,
o painel à direita mostra as variáveis, as expressões que você escreveu e as chamadas. O mouse sobre
um nome no código mostra o valor. O programa também para quando ocorre uma exceção, a não ser que você
desmarque a opção.

## Continuar de onde parou

Ao iniciar, a IDE abre o que estava aberto: o projeto, os arquivos, os pontos de parada e as
expressões do depurador. Para começar sempre vazia, desmarque isso nas Opções. A seta ao lado de
Abrir mostra os projetos recentes. Essa lista fica em `%LOCALAPPDATA%\PasCraft\session.json`.

Os atalhos podem ser trocados nas Opções, página Atalhos, uma tecla por vez ou todos para o estilo do
VS Code.

## Personalizar

O botão de controles deslizantes, depois de Pacotes, abre as Opções. Há três temas: Escuro, Claro e
Azul clássico. Copie um deles para mudar cada cor, e exporte o seu para compartilhar em um arquivo.
Na página Editor ficam a fonte, o tamanho, a altura da linha, os espaços do Tab e a margem direita.
A quebra na margem direita é só visual: o arquivo não muda. O minimapa mostra o arquivo em miniatura,
com os erros e os pontos de parada; clique para ir a um trecho ou arraste para rolar.
Uma barra ao lado do número marca as linhas modificadas: da cor dos avisos se ainda não foram
salvas, e verde depois de salvas.
As escolhas são guardadas em `%LOCALAPPDATA%\PasCraft\options.json`.

## Componentes e plugins

O botão **Pacotes** instala componentes: os que vêm com o Lazarus, como SQLdb, TAChart e
DateTimePicker, ou qualquer outro `.lpk`. Eles aparecem na paleta de todos os projetos, e o
pacote entra no `.lpi` quando um componente dele é usado. Um pacote com defeito não é instalado, e
o designer continua como estava. Nada é escrito na pasta do Lazarus nem na do pacote.

Na aba **Plugins** entram programas que acrescentam comandos à IDE. Podem ser escritos em Pascal:
veja [plugins/LEIAME.md](plugins/LEIAME.md).

### Componentes personalizáveis

O pacote [componentes/PasCraftUI.lpk](componentes/PasCraftUI.lpk) traz um botão e um painel com
cantos, degradê, borda e sombra, e o botão tem uma aparência para cada estado, com animação entre
elas. Funciona no PasCraft e no Lazarus. É um protótipo: as propriedades ainda podem mudar.

## Como funciona

- `src/model`, `src/view`, `src/controller`: a IDE, em Rust.
- `host`: o processo de design, em Pascal. A IDE o compila com o FPC no primeiro uso, em
  `%LOCALAPPDATA%\PasCraft`. Ele cria os componentes reais fora da tela e manda a imagem.
  Se um componente travar ou cair, a IDE continua aberta e reinicia só esse processo.
- `debugger`: o processo de depuração, em Pascal, sobre o FpDebug que vem com o Lazarus.

## Limites de hoje

- O depurador mostra campos e variáveis, mas não chama funções. Uma propriedade aparece quando o
  campo dela tem o mesmo nome com F, como `FCaption`.
- Um formulário com componentes de um pacote que não está instalado não abre, mas o código
  continua editável e o `.lfm` não é alterado.
- Os pacotes trazem os componentes, e não os menus e janelas que acrescentam ao Lazarus.
- As imagens de um TImageList e as células de uma grade ainda não têm editor.
- Dos modos de compilação do Lazarus, só o padrão é usado.

## Licença

GPL-3.0 ou posterior. As pastas `host`, `plugins` e `componentes` usam a licença MIT, para aceitar componentes
e plugins comerciais.
Os programas criados com a IDE pertencem a quem os fez.
A fonte JetBrains Mono, em `assets`, usa a licença SIL OFL 1.1.
