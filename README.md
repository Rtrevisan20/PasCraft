<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="imagens/logo/pascraft-fundo-escuro.svg">
    <img src="imagens/logo/pascraft-fundo-claro.svg" alt="PasCraft" width="480">
  </picture>
</p>

[English](README.en.md)

IDE de Pascal feita do zero em Rust. Usa o compilador FPC e os componentes da LCL, e gera
arquivos `.pas` e `.lfm` normais, que o Lazarus também abre.

**Estado: em desenvolvimento.** Já dá para criar um projeto, desenhar formulários, escrever
código, compilar, executar e depurar. O plano está em [PLANO.md](PLANO.md).

> **Atenção:** até a versão 1.0, uma versão nova pode mudar nomes, propriedades e pastas, e um projeto feito
> em uma anterior pode precisar de ajustes, principalmente com o LMX e o CraftDAC. Guarde uma cópia do projeto
> antes de atualizar.

## Instalar

Precisa de Windows 10 ou mais novo, de 64 bits, e de uns 1,2 GB livres. Não precisa do Lazarus: o
PasCraft traz o Free Pascal 3.2.4, a LCL do Lazarus 4.8 e os pacotes mais usados, nas pastas
`compilador`, `source/lcl` e `source/componentes`. É sempre esse que a IDE usa.
Guarde os seus componentes em outra pasta: ao atualizar, o instalador troca a `source` inteira.

Baixe o instalador ou o `.zip` na [página de versões](https://github.com/Rtrevisan20/PasCraft/releases).
Os arquivos não têm assinatura digital, então o Windows pode mostrar um aviso antes de abrir.
Ao abrir o primeiro formulário, a IDE compila o designer com o FPC, e isso leva alguns segundos.

Desinstalar mantém as suas opções, em `%LOCALAPPDATA%\PasCraft`.

## Compilar a IDE

    cargo run --release
    cargo test

Compilada assim, e sem as pastas dela, a IDE usa um Lazarus instalado. Para montar as pastas, rode
`versao/montar-fpc32.ps1`, que compila o Free Pascal de 32 bits, e depois
`versao/montar-pascal.ps1`, que põe as pastas `compilador` e `source` em `target/release`, ao lado
do `pascraft.exe`. O `versao/montar-linux.ps1` completa com o que gera programas de Linux, e pede o
WSL com o pacote `gcc-mingw-w64-x86-64`. Nos testes, a variável
`PASCRAFT_LAZARUS` escolhe outro Lazarus. `versao/gerar.ps1` faz tudo e cria o instalador e o
`.zip`, com o Inno Setup 6 ou 7.

## Usar

| Atalho | Ação |
|---|---|
| Ctrl+Shift+N, Ctrl+O | Novo projeto, abrir |
| Ctrl+N, Ctrl+Alt+N | Nova unit, novo formulário; o botão **+ Novo** também cria um herdado e adiciona units que já existem |
| Botão direito em uma unit da lista | Renomear o arquivo e a unit no projeto todo, tirar a unit do projeto |
| Ctrl+Shift+A | Procurar a unit de uma classe, rotina ou constante e pôr no `uses` |
| "Pôr ... no uses", ao lado do erro no próprio código, no botão direito sobre o nome ou nas mensagens | Resolver um "Identifier not found" com a unit que falta |
| Ctrl+clique, Shift+clique ou arrastar nas mensagens, e Ctrl+C. Ctrl+A seleciona todas, e o botão direito também copia | Copiar várias mensagens do compilador |
| Ctrl+Shift+U | Organizar o `uses`, sem mudar o sentido do código |
| Ctrl+/ | Comentar ou descomentar a linha, ou as linhas selecionadas |
| Ctrl+Shift+K | Recolher ou abrir a rotina, como a caixa ao lado dos números das linhas |
| `try`, `begin` ou `repeat` e Enter ou Tab | Completar o bloco até o `end`. Com Tab, também `trye`, `if`, `ife`, `for`, `forin`, `while` e `case`: Tab vai para o próximo campo |
| Alt+F11 | Pôr no `uses` uma unit do projeto |
| Ctrl+Alt+P | Paleta: escreva o nome, Enter vai para a lista, as setas escolhem e Enter põe no formulário |
| F11, Ctrl+Alt+F11, Shift+Alt+F11 | Inspetor, projeto, estrutura |
| Ctrl+Alt+M, F, L, S, W | Mensagens, resultados, variáveis locais, pilha de chamadas, expressões |
| Arrastar da paleta | Pôr o componente no formulário; clicar nele e no formulário também serve |
| Arrastar na Estrutura | Pôr um ou vários componentes dentro de outro, ou de volta no formulário |
| ▼ ao lado de uma cor, no inspetor | Escolher a cor pelo nome, com uma amostra de cada uma |
| Botão direito em uma unit sublinhada no `uses` | Tirar a unit que o código não usa, ou todas elas. As que executam código ao iniciar têm um aviso à parte e só saem uma a uma |
| Ctrl+Espaço, Ctrl+Shift+Espaço | Autocompletar. O PowerToys Peek usa o Ctrl+Espaço: com ele ligado, use Ctrl+Shift+Espaço |
| Ctrl+J | Inserir um template, os da IDE e os seus |
| Ctrl+D | Formatar o arquivo, ou as linhas selecionadas |
| Ctrl+S, Ctrl+Shift+S | Salvar, salvar tudo |
| Ctrl+\ | Dividir o editor em dois, também no botão à direita das abas |
| Ctrl+F, Ctrl+R, Ctrl+Shift+F | Procurar, substituir, procurar no projeto |
| F3, Shift+F3 | Próxima ocorrência, anterior |
| F9, Ctrl+Shift+F9 | Depurar, executar sem o depurador |
| Ctrl+roda, Ctrl+ e Ctrl-, Ctrl+0 | Tamanho da letra do editor |
| Ctrl+F9, Shift+F9, Ctrl+F2 | Compilar, compilar tudo (Build), parar |
| Ctrl+F4, Ctrl+Shift+F11 | Fechar o arquivo, opções do projeto |
| Esc | Fechar a janela de opções que está na frente |
| F5, F4 | Ponto de parada, continuar até o cursor |
| F8, F7, Shift+F8 | Próxima linha, entrar na rotina, sair dela |
| F12 | Alternar entre código e formulário |
| Parar o mouse em um nome | Ver a declaração, o comentário ou `<summary>` escrito acima dela e onde ela está |
| Selecionar linhas e clicar no ícone da margem | Editar juntos os nomes iguais da seleção |
| Ctrl+K e um número, Ctrl e o número | Pôr um bookmark de 0 a 9, ir até ele |
| Ctrl+Shift+F12 | Mostrar só o editor, e trazer os painéis de volta |
| Botão direito no código | Recortar, copiar, colar, ordenar linhas, alinhar os `:=`, procurar |
| Arrastar uma aba | Mudar a ordem dos arquivos abertos |
| Ctrl, no designer | Mostrar com quem o componente está alinhado |

Clicar em um erro leva até a linha. No designer:

- Os componentes ficam em grupos à direita, todos os da LCL. O campo Procurar acha pelo nome.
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
- As propriedades ficam à esquerda, embaixo do projeto. Enter confirma, Esc desiste.

## Novo projeto

**Arquivo > Novo projeto** pergunta o tipo, o nome e o local: um aplicativo com janelas da LCL ou do
[LMX](#lmx), ou um programa de console, para [Windows ou Linux](#programas-para-linux). O projeto ganha uma pasta com o nome dele e o ícone do
PasCraft, que pode ser trocado nas opções.

Também dá para criar o que estende a própria IDE:

- **Pacote de componentes**: o `.lpk`, um componente de exemplo, o registro na paleta e, na pasta
  `teste`, um programa que o experimenta com F9. Uma unit nova sem formulário entra no pacote.
- **Plugin da IDE**: um programa com dois comandos de exemplo. F9 compila e instala.

**Projeto > Instalar na IDE** instala o pacote ou o plugin aberto, ou atualiza o já instalado.

## Grupo de projetos

O painel Projeto mostra o grupo, os projetos dele e, em cada um, as configurações, as plataformas e as
pastas. Os botões em cima adicionam e removem um projeto, salvam o grupo e compilam todos. O resto fica
no botão **⋯** e no botão direito.

- O projeto em negrito é o ativo: é ele que compila, executa e aparece no editor. Dois cliques em outro
  vão para ele, e cada um volta com os arquivos que tinha abertos.
- O grupo é salvo em um `.lpg`, o formato do Lazarus, e abre nos dois. Depois de salvo, o que você
  adiciona ou remove já vai para o arquivo.
- **Compilar todos** segue a ordem da lista e para no primeiro que falha.
- O botão direito em um projeto traz o menu do Delphi: compilar, compilar tudo (**Build**), limpar
  (**Clean**), compilar a partir dele, depurar, mudar a ordem, renomear, mostrar no Explorer, copiar o caminho,
  adicionar units e abrir as opções. Limpar só apaga o que o compilador consegue gerar de novo.
- Abrir um projeto que não está no grupo fecha o grupo.

## Tirar uma unit do projeto

Botão direito na unit, **Remover do projeto...**. Os arquivos ficam no disco, a menos que você marque
para mandá-los para a Lixeira. Se algum arquivo do projeto ainda usa a unit, a linha do `uses` passa a
ter um erro, mesmo que o Free Pascal ainda a ache na pasta. Uma unit da pasta que nunca esteve na lista
do projeto só gera um aviso.

## Opções do projeto

Em **Projeto > Opções do projeto** ficam:

- **Aplicativo:** título, ícone (de um `.ico`, `.png` ou `.bmp`), nome do `.exe`, 32 ou 64 bits,
  janelas ou console, telas com zoom e executar como administrador.
- **Formulários:** qual é o principal, e quais o programa cria ao iniciar, na ordem.
- **Versão:** o número e os textos que o Windows mostra nas propriedades do arquivo. Se você
  quiser, a compilação soma 1 a cada **Compilar**.
- **Compilador:** otimização, depuração, conferências ao executar e opções extras.
- **Pastas:** onde saem o `.exe` e as units compiladas, e onde procurar units e includes.

Tudo é guardado no `.lpi`, do jeito do Lazarus.

## Windows ou Linux, 32 ou 64 bits, Debug ou Release

As duas escolhas ficam na barra, ao lado de **Compilar**. Em um projeto novo, o programa sai como no
Delphi, em uma pasta para cada combinação:

    win32\Debug\projeto1.exe      win64\Debug\projeto1.exe
    win32\Release\projeto1.exe    win64\Release\projeto1.exe

- **Debug** leva as informações para depurar. **Release** é menor e mais rápido.
- Cada combinação tem o campo dela em **Projeto > Opções do projeto > Pastas**. Um campo vazio usa a
  pasta padrão, e um ponto é a pasta do projeto.
- A janela de opções mexe no modo em uso. O nome e as pastas de busca valem para todos.
- Um projeto antigo continua como estava. Para dividi-lo, abra a lista do modo e escolha **Criar
  Debug e Release**.

Os compiladores de 32 bits e de Linux vêm com o PasCraft.

### Programas para Linux

Escolha **Linux 64 bits** ou **Linux 32 bits** na mesma lista. O programa sai em `linux64` ou `linux32`,
sem `.exe`, feito no próprio Windows.

- Valem os projetos de console e os do [LMX](#lmx). As telas da LCL são só para Windows.
- Um programa do LMX é um arquivo só, e não pede nenhuma biblioteca: nem as do sistema. Ele precisa de
  uma área de trabalho com X11, ou com XWayland, que as de Wayland costumam trazer.
- Um programa com banco de dados usa as bibliotecas do Linux, como o pacote `libpq5` do PostgreSQL ou o
  `libsqlite3-0`. Elas têm de ser do mesmo tamanho do programa, 32 ou 64 bits.
- **Executar** e **Depurar** abrem o programa pelo WSL, no mesmo computador, ou em
  [outro Linux](#executar-em-outro-linux), pela rede.
- Pelo WSL, um banco SQLite em `D:\pasta\dados.db` também abre: o CraftDAC o procura em `/mnt/d`.
- Um programa de 32 bits com banco pede as bibliotecas de 32 bits. No Ubuntu:
  `sudo dpkg --add-architecture i386 && sudo apt update && sudo apt install libc6:i386 libsqlite3-0:i386 libpq5:i386`
- Se o programa fechar com um erro que ele não tratou, a mensagem e a linha aparecem em **Mensagens**.
- A depuração funciona como no Windows, nos dois tamanhos, e pede um Linux de 64 bits.
- O Free Pascal não lê do Linux o formato das datas e dos números. Ajuste o `DefaultFormatSettings` no
  começo do programa, se ele mostrar datas.

### Executar em outro Linux

Em **Ferramentas > Opções da IDE**, página **Conexões Linux**, fica onde os programas são abertos: no WSL, que não
pede configuração, ou em outro computador, pelo SSH.

1. No Linux, instale o servidor SSH. No Ubuntu: `sudo apt install openssh-server`.
2. Na IDE, clique em **Nova conexão** e preencha o endereço e o usuário.
3. Clique em **Preparar o acesso** e digite a senha no console que abre. É só uma vez: a IDE passa a
   entrar com uma chave, e não guarda a senha.
4. Clique em **Testar a conexão**. Ela diz se o Linux é de 32 ou 64 bits, se há uma área de trabalho
   aberta e quais bibliotecas de banco faltam.

A cada **Executar**, a IDE compila no Windows e envia o programa para a pasta de destino. Só ele é
enviado: os outros arquivos que ele usa têm de estar lá. A janela aparece na tela do Linux, se o mesmo
usuário estiver na área de trabalho. Um programa de console abre em um console aqui no Windows.

## Pastas de busca e Boss

As pastas de units e de includes do projeto ficam em **Projeto > Opções do projeto**, e são
guardadas no `.lpi`, como no Lazarus. O **Library Path**, que vale para todos os projetos como no
Delphi, fica em **Ferramentas > Opções da IDE**.

O [Boss](https://github.com/HashLoad/boss) escreve as dependências no `.lpi`. Se o projeto estiver
aberto, o PasCraft lê as pastas novas sozinho.

## Histórico

Embaixo do editor ficam **Formulário**, **Código** e **Histórico**. Cada vez que você salva, uma
versão do `.pas` e do formulário fica guardada: o Histórico mostra o que mudou desde cada uma e
volta a ela. São até 60 por arquivo, em `%LOCALAPPDATA%\PasCraft\history`, fora do projeto.

## Depurar

Clique na margem, ou use F5, para pôr um ponto de parada, e F9 para depurar. O layout muda para o de
depuração, com as variáveis locais, a pilha de chamadas e as suas expressões à esquerda, e volta no
fim; a lista no canto direito da barra troca de layout quando você quiser.

A seta ao lado de um objeto, registro ou vetor abre os campos dele, que continuam abertos a cada passo.
Uma interface mostra a classe que está por trás dela, e o que mudou desde a última parada fica em outra
cor. O mouse sobre um nome no código mostra o valor. O programa também para quando ocorre uma exceção, a
não ser que você desmarque *Parar nas exceções* no menu Executar.

## Continuar de onde parou

Ao iniciar, a IDE abre o que estava aberto: o projeto, os arquivos, os pontos de parada e as
expressões do depurador. Para começar sempre vazia, desmarque isso nas Opções. A seta ao lado de
Abrir mostra os projetos recentes e volta à página de boas-vindas, onde o × tira um projeto da
lista sem apagar nada do disco. Essa lista fica em `%LOCALAPPDATA%\PasCraft\session.json`.

Os atalhos começam como os do Delphi. Em **Ferramentas > Opções da IDE**, página Atalhos, dá para
trocar todos para o estilo do Lazarus ou do VS Code, ou uma tecla por vez.

## Código que não será compilado

O que um `{$IFDEF}` deixa de fora aparece mais apagado, conforme as opções do projeto, como `-dMEU`.
Nos arquivos `.inc` nada é apagado, porque depende da unit que os inclui.

## Personalizar

Em **Ferramentas > Opções da IDE** há nove temas: Escuro, Claro, Azul clássico, Omni, Dracula,
One Dark, Monokai, Nord e GitHub claro. Os seis últimos se inspiram nos do VS Code. Copie um deles para mudar cada cor, e exporte o seu para compartilhar em um arquivo.
Na página Editor ficam a fonte, o tamanho, a altura da linha, os espaços do Tab e a margem direita.
A quebra na margem direita é só visual: o arquivo não muda. O minimapa mostra o arquivo em miniatura,
com os erros e os pontos de parada; clique para ir a um trecho ou arraste para rolar.
Uma barra ao lado do número marca as linhas modificadas: da cor dos avisos se ainda não foram
salvas, e verde depois de salvas.
Na página Aparência, ou em **Exibir**, dá para deixar o menu e os botões em uma linha só, como no Delphi.
As escolhas são guardadas em `%LOCALAPPDATA%\PasCraft\options.json`.

### Templates

A IDE já vem com os templates do Lazarus e com equivalentes aos mais usados do Delphi, como `trycf`,
`classd`, `prop` e `forin`. Escreva o nome e aperte Tab. Os mais curtos e os que são parte de uma
expressão, como `is` para `IntToStr`, entram só pelo Ctrl+J.

A lista do autocompletar e a dos templates mudam de tamanho: arraste a borda da direita, a que fica longe
do cursor ou o canto. O tamanho fica guardado.

Uma seta ao lado de `break`, `continue`, `exit`, `raise` e `abort` diz para onde o programa vai: verde para
baixo ou de volta ao começo do laço, vermelha para uma exceção. Desligue em **Opções > Editor**.

Em **Ferramentas > Opções da IDE > Templates** você cria os seus, muda os da IDE ou importa os do Delphi
(`.xml`) e do Lazarus (`.dci`). `|Nome|` é um campo a preencher, e um `|` sozinho é onde o cursor
termina:

```
|Lista| := TStringList.Create;
try
  |
finally
  |Lista|.Free;
end;
```

### Formatação

O Ctrl+D acerta recuos, espaços, quebras de linha e as maiúsculas das palavras reservadas. O que ele
muda fica em **Opções da IDE > Formatação**. Se faltar um `end` ou um parêntese, o arquivo fica como está.

## Componentes e plugins

Já vêm instalados: SynEdit, VirtualTreeView, TAChart, SQLdb, DBF, SDF, MemDS, RTTI, IPro,
DateTimeCtrls, LazControls e os de impressão. O botão **Pacotes** instala qualquer outro `.lpk` e
remove os que você não usa. Eles aparecem na paleta de todos os projetos, e o
pacote entra no `.lpi` quando um componente dele é usado. Um pacote com defeito não é instalado, e
o designer continua como estava. Nada é escrito na pasta do Lazarus nem na do pacote.

Na aba **Plugins** entram programas que acrescentam comandos à IDE. Podem ser escritos em Pascal:
veja [plugins/LEIAME.md](plugins/LEIAME.md).

### Banco de dados: CraftDAC

O [CraftDAC](componentes/CraftDAC) já vem instalado, na página de mesmo nome da paleta. Trabalha com
SQLite, PostgreSQL, Firebird, MySQL e MariaDB, em programas da LCL e do LMX:

- `TCDConnection` e `TCDQuery`: a conexão e as consultas, com transações, parâmetros na chamada e aviso
  quando outra pessoa mudou o mesmo registro.
- `TCDTable`: abre uma tabela pelo nome, sem SQL.
- `TCDMemTable`: uma tabela na memória, que grava no banco só o que mudou, também um pedido com os itens.
- `TCDDataSource`: liga a consulta ou a tabela a uma grade e aos outros controles de dados.
- `TCDScript`: executa um arquivo `.sql` inteiro. `TCDMonitor`: mostra os comandos, os valores e o tempo.

Um **data module**, no botão **+ Novo**, guarda a conexão e as consultas para vários formulários. Pare o
mouse em um nome do CraftDAC para ver o que ele faz. O SQLite usa a
DLL que já vem com o Windows.

As DLLs dos outros bancos não vêm junto. Guarde as de 64 bits uma vez em
`%LOCALAPPDATA%\PasCraft\clientes`, nas pastas `postgresql`, `firebird` e `mariadb`, e a IDE as copia
para o lado dos programas que as usam. As de 32 bits vão em pastas com `-32` no fim, como `firebird-32`.

### Senhas e log: CraftArgon2 e CraftLog

As três bibliotecas vêm com a IDE e não precisam ser instaladas: ponha a unit no `uses`, e a IDE acrescenta
o pacote ao projeto ao salvar.

O [CraftArgon2](componentes/CraftArgon2) guarda e confere senhas com Argon2, em Pascal e sem DLL:

```pascal
uses CraftArgon2;

Hash := TCraftArgon2.HashPassword(Senha);            // guarde este texto no banco
if TCraftArgon2.VerifyPassword(Hash, Senha) then ...
```

O [CraftLog](componentes/CraftLog) grava um `.log` ao lado do programa, e várias threads podem usá-lo:

```pascal
uses CraftLog;

Log.Info('Pedido %d gravado', [Id]);
try
  Gravar;
except
  on E: Exception do
    Log.Error(E, 'Ao gravar o pedido');              // com a classe, a mensagem e a pilha
end;

Log.Level := llInfo;                                 // sem Trace e Debug
Log.FileLog.Rotation := lrDaily;                     // um arquivo por dia
Log.FileLog.MaxFiles := 30;                          // guarda os últimos 30
Log.AddTarget(TLogConsole.Create);                   // também no console
```

Sem configurar nada, o log começa um arquivo novo a cada 5 MB e guarda os 5 últimos. Para outro destino,
herde de `TLogTarget`.

O [CraftSkia](componentes/CraftSkia/LEIAME.md) desenha formas, sombras e texto em uma imagem, em Pascal e sem DLL.
É ele que desenha o LMX.

### LMX

O [LMX](componentes/LMX/LEIAME.md) é um framework visual próprio, desenhado pelo CraftSkia e sem a LCL. É um protótipo,
com poucos controles: painel, rótulo, campo de texto, botão e uma grade que mostra e edita os dados de uma tabela.
As propriedades e os eventos têm os nomes da LCL, e as cores, as linhas e os cantos se mudam no inspetor. O
programa é um arquivo só, sem DLL, em 32 ou 64 bits, para Windows e para Linux.

### Componentes personalizáveis

O pacote [componentes/PasCraftUI](componentes/PasCraftUI/PasCraftUI.lpk) traz um botão e um painel com
cantos, degradê, borda e sombra, e o botão tem uma aparência para cada estado, com animação entre
elas. Funciona no PasCraft e no Lazarus. É um protótipo: as propriedades ainda podem mudar.

## Como funciona

- `src/model`, `src/view`, `src/controller`: a IDE, em Rust.
- `host`: o processo de design, em Pascal. A IDE o compila com o FPC no primeiro uso, em
  `%LOCALAPPDATA%\PasCraft`. Ele cria os componentes reais fora da tela e manda a imagem.
  Se um componente travar ou cair, a IDE continua aberta e reinicia só esse processo.
- `debugger`: o processo de depuração, em Pascal, sobre o FpDebug do Lazarus.

## Limites de hoje

- O depurador mostra campos e variáveis, mas não chama funções. Uma propriedade aparece quando o
  campo dela tem o mesmo nome com F, como `FCaption`.
- Um formulário com componentes de um pacote que não está instalado não abre. A IDE avisa ao abrir o
  projeto e oferece instalar ou remover; sem escolher, o `.lfm` não é alterado.
- Os pacotes trazem os componentes, e não os menus e janelas que acrescentam ao Lazarus.
- Um formulário herdado mostra o que vem do formulário de origem e grava só as diferenças. Os
  frames ainda não abrem no designer.
- As imagens de um TImageList e as células de uma grade ainda não têm editor.
- Dos modos de compilação do Lazarus, só o padrão é usado.

## Licença

GPL-3.0 ou posterior. As pastas `host`, `plugins` e `componentes` usam a licença MIT, para aceitar
componentes, plugins e programas comerciais.
A LCL e os pacotes do Lazarus, na pasta `source` da IDE instalada, têm as licenças deles.
Os programas criados com a IDE pertencem a quem os fez.
As fontes JetBrains Mono e IBM Plex Sans, em `assets`, usam a licença SIL OFL 1.1.
