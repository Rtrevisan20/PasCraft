# PasCraft: IDE de Pascal em Rust

**Objetivo:** IDE feita do zero em Rust, para a comunidade, que gera `.pas`, `.lfm`, `.lpr` e `.lpi` normais. De fora, só o FPC (compilador) e a LCL (componentes visuais).

## Decisões propostas
- **Interface:** egui, tudo em Rust. É a mesma base do [PhotoCraft](https://github.com/storytold/photocraft/wiki). O editor de código será nosso.
- **Licença:** GPL-3.0 ou posterior para a IDE: quem distribuir uma versão modificada precisa abrir o código. Os programas criados nela continuam livres para vender. O `host` leva uma licença permissiva (MIT), para aceitar componentes comerciais.
- **Primeiro alvo:** Windows 64 bits, com FPC 3.2.4 e a LCL do Lazarus 4.8 recompilada com ele. O 3.2.2 fica de reserva, se os testes não passarem.
- **Sem exigir o Lazarus:** a IDE leva o compilador, a LCL, o FpDebug e 12 pacotes, em `compilador`, `source/lcl` e `source/componentes`, ao lado dela. `versao/montar-pascal.ps1` as monta a partir de `C:\Lazarus-fpc324` e do Free Pascal de 32 bits, que `versao/montar-fpc32.ps1` compila do código oficial. Quem quiser usa o próprio Lazarus.
- **Nome:** uma busca rápida não achou outro PasCraft. Antes de divulgar, checar marca e deixar claro que não é um produto oficial da suíte ArtCraft.

## Estrutura (MVC, prefixo PasCraft)
- `src/model/`: projeto, texto, `.lfm`, opções. Ex.: `pascraft_project.rs`
- `src/view/`: janelas e painéis. Ex.: `pascraft_editor_view.rs`
- `src/controller/`: ações e ligação entre os dois. Ex.: `pascraft_build_controller.rs`
- `host/`: processo de design em Pascal. Ex.: `PasCraftHostMain.pas`
- No Rust os arquivos ficam em minúsculas com `_`, porque o compilador avisa quando fogem disso.

## Etapas
1. **Protótipo do designer (maior risco). Feita.** O Rust compila e abre o `host`, que mostra um formulário com um `TButton` real dentro da janela da IDE. Pronto quando der para mover o botão, mudar o `Caption`, salvar o `.lfm` e o Lazarus abrir o resultado.
2. **IDE mínima. Feita.** Abrir projeto, editar com cores, compilar, executar e clicar no erro para ir até a linha.
   - Junto com ela: logo, ícone do programa e ícones da interface, antes de publicar no GitHub.
3. **Designer utilizável. Feita.** Paleta, Inspetor de Objetos, eventos que criam o método no `.pas`, desfazer.
4. **Analisador de Pascal em Rust. Feita.** Autocompletar, ir para a declaração e erros enquanto digita.
5. **Componentes e plugins. Feita.** Instalar um pacote recompila só o `host`. Plugins rodam em processo separado, por uma API que nossos painéis já usam desde a etapa 2.
6. **Depurador. Feita.** Por último, por ser grande e independente do resto.
7. **Personalização. Feita.** Temas, cores, fonte e ajustes do editor. Quebra de linha na margem e minimapa feitos. Atalhos feitos.
8. **Edição do dia a dia. Feita.** Substituir, procurar no projeto, reabrir o que estava aberto, linhas modificadas.
9. **Designer completo. Feito.** Vários de uma vez, copiar e colar, alinhar, menu no formulário, coleções, nós e itens.
10. **Componentes personalizáveis, protótipo. Feito.** Um botão e um painel: 0,16 ms por botão e 20 ms por um painel de 1920x1080 com sombra.
11. **Primeira versão para baixar. Pronta.** Instalador, `.zip`, README em inglês, o Free Pascal e a LCL junto com a IDE, pacotes já instalados, formulários herdados, projetos de console, página de boas-vindas editor dividido em dois, adicionar, remover e renomear no projeto, menus, opções do projeto (ícone, versão, compilador), 32 e 64 bits, Debug e Release com uma pasta para cada combinação, como no Delphi, histórico de versões de cada arquivo, pastas de busca (projeto e globais, compatíveis com o Boss), guias de alinhamento e abas que mudam de lugar.
12. **Painéis encaixáveis. Pronta, na versão 0.2.0.** Arrastar, agrupar em abas, esconder na borda e soltar em janela própria, com o comportamento do HDDock.
13. **Atualizador da IDE.** Consultar as releases do GitHub, avisar quando houver uma versão mais nova, mostrar as novidades, baixar o instalador, conferir com o `SHA256.txt` e instalar, sem perder opções nem arquivos abertos. Quem usa o `.zip` recebe o link para baixar. A consulta ao iniciar pode ser desligada nas opções.
14. **Acertos do componente de banco. Feitos.**
    - **Unit sem uso:** a IDE não avisava que a `CraftDAC.DB` e a `DB` sobravam no `uses`, porque elas trazem units que executam código ao iniciar. Agora avisa e deixa tirar, menos a `CraftDAC.DB` quando o programa usa o SQLdb por conta própria.
    - **Hints dos componentes:** os sete hints de parâmetro não usado não aparecem mais, no FPC 3.2.2 e no 3.2.4.
    - **Pacote que faltava:** apagar o componente antes de salvar deixava a unit no `uses` sem o pacote no projeto, e ele não compilava.
15. **CraftDAC, os componentes de banco.** Ficam em `componentes/CraftDAC`, com units `CraftDAC.DB`, `CraftDAC.MemTable` e assim por diante, e as classes começam com `TCD`, como `TCDQuery`. Nesta ordem, todos para projetos da LCL e do LMX:
    1. **`TCDMemTable`. Feito.** Tabela na memória sobre o `TBufDataset`, com uma janela de campos como a do Delphi, que abre com um duplo clique, `CopyFrom` de uma consulta, filtro e ordem por texto, gravar e abrir em arquivo.
    2. **`TCDScript`. Feito.** Vários comandos de um arquivo `.sql`, tudo ou nada, com a linha do
       erro. Entende `DELIMITER`, `SET TERM` e o corpo de gatilhos e procedimentos.
    3. **`TCDTable`. Feito.** Abre uma tabela pelo nome, sem SQL, e liga a principal com o detalhe.
    4. **Parâmetros na chamada. Feito.** `Execute` do `TCDConnection`, e `Open` e `ExecSQL` do
       `TCDQuery`: `Execute('delete from x where id = :id', [3])`.
    5. **Janela de campos no `TCDQuery` e no `TCDTable`. Feito.** Igual à do `TCDMemTable`, com os campos
       que o banco diz que o SQL tem. A chave primária e os campos calculados funcionam ao gravar.
    6. **Gravar só o que mudou. Feito.** O `TCDMemTable` anota as mudanças: `ApplyUpdates(CDQuery1)` as grava em
       uma transação e `CancelUpdates` desfaz. Um pedido e os itens
       dele, ligados por `MasterSource`, são gravados juntos, e os itens recebem o número que o banco deu. Falta
       guardar as mudanças pendentes no arquivo de `FileName`.
    7. **Valor inicial de um campo. Feito.** Fica em `DefaultExpression`, no Inspetor: um valor, ou `Date`, `Time`
       e `Now`. Vale no `TCDMemTable`, no `TCDQuery` e no `TCDTable`.
    8. **`TCDMonitor`. Feito.** Os comandos enviados, com os valores, os registros e o tempo de cada um. `MinTime`
       mostra só os lentos e `FileName` guarda em um arquivo.
    - **Para o futuro:** `TCDStoredProc`, SQL Server e Oracle.
    - **Melhorias pedidas em 31/12/2026**, feitas antes do passo 16:
      1. **Editor. Feito.** Fonte Light mais fina no tema escuro, mão com Ctrl sobre um nome, nomes iguais marcados
         com um duplo clique, edição conjunta dos nomes iguais da seleção e bookmarks de 0 a 9.
      2. **Designer. Feito.** Vários componentes selecionados mudam de tamanho juntos, por qualquer alça.
      3. **Painel do projeto. Feito.** Ícones próprios para o programa, uma unit e um formulário e um data module.
      4. **Data module. Feito.** Criado pelo "+", guarda só o que não aparece na tela. Um formulário escolhe no
         Inspetor o que está nele, como `DataModule1.CDQuery1`, sem precisar da unit no `uses`. Vale também no LMX.
         Limite: trocar o nome de um componente do data module não muda os formulários que o usam; eles avisam ao
         abrir.
      5. **Projeto com um componente que não está instalado. Feito.** Ao abrir, uma janela mostra quais são e onde
         estão, e oferece instalar, abrindo a tela de pacotes, remover do projeto ou cancelar. Remover tira também o que
         está dentro deles, a unit do `uses` e o pacote do projeto. A versão de antes fica no Histórico.
      6. **Janela da compilação. Feito.** Mostra o projeto, a etapa, a unit atual, as linhas, o tempo, os erros, os
         avisos e as dicas, com um botão de cancelar. O título diz se está compilando ou compilando tudo. Fecha sozinha
         no fim, e uma caixa desliga isso.
      7. **Informação ao parar o mouse em um nome. Feito.** Depois de meio segundo, mostra a declaração colorida, o
         comentário ou `<summary>` escrito acima dela, a unit e a linha. Uma opção do editor desliga isso. Com várias
         rotinas de mesmo nome (`overload`), escolhe pela quantidade de valores passados. O CraftDAC tem um `<summary>`
         em tudo o que o programa usa.
16. **Componentes nativos do LMX.** Hoje há painel, rótulo, campo de texto e botão. A ordem depois da grade ainda pode mudar:
    1. **Grade ligada a dados (`TLMXDBGrid`). Pronta.** Mostra e edita as linhas de um `TDataSource`, com rolagem, teclado,
       mouse, largura das colunas mudada com o mouse, caixas de marcar e textos cortados com "…". As
       colunas são escolhidas no designer: campo, título, largura e só leitura. Digita na
       célula, inclui e exclui linhas, e grava a linha ao sair dela. Depois: escolher em uma lista ou calendário, ordenar pelo título, filtro e totais. Com ela, o texto do LMX
       passou a mostrar emojis e letras que a fonte não tem.
    2. **Campo de texto completo:** o que faltar ao atual, como máscara, texto de ajuda e várias linhas, e a ligação com um campo da tabela.
    3. **Caixa de número:** inteiro, decimal e dinheiro. Põe os pontos enquanto a pessoa digita, aceita limites e nunca arredonda nem corta sem avisar.
    4. **Caixa de data, lista, caixa de combinação e caixa de marcar**, também ligadas à tabela.
    5. **Painel de cadastro:** alinha sozinho os rótulos e os campos, em uma ou mais colunas, e fecha o espaço de um campo escondido.
    6. **Estilos:** um arquivo com as cores e formas do programa inteiro, com tema claro e escuro.
17. **IDE pela linha de comando.** Conferir um formulário e compilar, com a resposta em JSON, para scripts e para uma IA.
18. **Pastas da IDE mais organizadas. Feito.** O caminho de cada parte vem de um lugar só,
    `src/model/pascraft_folders.rs`.
    - `compilador`: o FPC. `source/lcl`: a LCL. `source/componentes`: os pacotes do Lazarus e os nossos, lado a lado.
    - `source/packager` e `source/images`: a lista dos pacotes do Lazarus e os ícones que eles usam.
    - `plugins` e `licencas`. As pastas `exemplos` e `ajuda` entram quando houver o que pôr nelas.
    - No repositório, os nossos pacotes ficam em `componentes`.
19. **LMX no padrão da LCL.** Units `LMX.Forms` e tipos `TLMXColor` (feito). Depois: cada componente na
    página da paleta em que a LCL põe o equivalente, `TCDDataSource` no CraftDAC, e as propriedades da LCL em todos.
    Paleta nas páginas da LCL e `TCDDataSource`: prontos. `Align`, `Anchors`, margens e
    aparência (cor, fonte, opacidade, cursor e dica), teclado e eventos: prontos.
    As propriedades do campo de texto, do rótulo, do botão e do painel e o `ShowModal`: prontos.
    As da grade (`Options`, altura das linhas, colunas e eventos): prontas.
20. **CraftArgon2. Feito.** A HD-Argon2Lib4D do dono, em `componentes/CraftArgon2`. Basta o `uses`.
21. **CraftLog. Feito.** Log próprio, com o log4pascal (MIT) só de referência: níveis, várias threads, arquivo
    por dia ou tamanho, exceções com a pilha e outros destinos.
22. **CraftSkia. Feito.** O desenho do LMX em Pascal, sem a DLL do Skia, só com o que os controles usam.
    O Skia4Delphi é só inspiração.
23. **LMX em 32 bits. Feito.** O mesmo projeto compila para 32 e 64 bits.
24. **LMX no Linux, em 32 e 64 bits. Feito.** A `LMX.Forms` fala com uma plataforma, que é a do Windows ou a do Linux.
    A do Linux conversa direto com o X11, e o programa não pede nenhuma biblioteca. A IDE compila para Linux e
    executa e depura pelo WSL ou por SSH, com as conexões nas opções. Junto veio o redesenho só do que mudou.
    Falta: o formato das datas do sistema, e testar em um Linux fora do WSL.
25. **Imagem e SVG no LMX.** Sem data: há coisas mais importantes antes.
   - `TLMXImage` com PNG, JPG, BMP e GIF sem animação, lidos pelo FPC. Falta ao CraftSkia desenhar a imagem:
     redimensionar com qualidade, transparência e cantos arredondados.
   - Formas livres, linhas com espessura, girar, escalar e degradês no CraftSkia. Servem também aos outros controles.
   - SVG no mesmo `TLMXImage`, começando pelo que os ícones usam. Sem filtros, animações e CSS avançado.

## Como vamos trabalhar
- Cada etapa termina com testes automáticos e com você testando antes do commit.
- Se a etapa 1 falhar, paramos e revemos o designer antes de construir o resto.
- Fora do plano por enquanto: compilador próprio, a IDE no Linux, macOS, Android e iOS.

## Decidido
- Interface em egui, licença GPL-3.0 ou posterior.
- LCL própria, em `source/lcl`. Não há mais a opção de escolher outro Lazarus.
- GitHub na etapa 2.

## Componentes personalizáveis, no espírito do FMX
Pacote em Pascal sobre a LCL, que funciona também no Lazarus. Entra depois da etapa 5.
- Componentes desenhados por nós: cantos, bordas, degradê, sombra, opacidade, imagem.
- Estados (normal, mouse em cima, pressionado, desabilitado) com animação entre eles.
- Qualquer componente dentro de outro, como no FMX.
- Estilos em arquivo, trocados no programa inteiro de uma vez, com editor visual na IDE.
- Protótipo antes do pacote: um botão e um painel, para medir desenho e velocidade.
- Consequência para a etapa 3: o Inspetor precisa editar propriedades dentro de propriedades.

## Em avaliação: projetos VCL
Abrir e criar projetos VCL do Delphi na IDE. O dono vai avaliar antes de virar etapa. O que pesa na decisão:
- A VCL e o compilador são da Embarcadero e não podem ir junto com o PasCraft. Compilar um projeto VCL depende do Delphi instalado, com a licença da pessoa.
- Antes de usar o Delphi instalado, conferir se o contrato dele permite isso em uma IDE concorrente.
- Sem o Delphi, o caminho é converter o projeto para a LCL: `.dfm` para `.lfm` e as units do `uses`. Componentes de terceiros precisam de um equivalente.

## Referência: lumiStudio
https://github.com/civilian7/lumiStudio (MIT): IDE de Object Pascal para Windows, com componentes próprios desenhados em Direct2D.
- Só as ideias, tiradas do README e da ajuda: os itens 6 e 7 da etapa 15 e as etapas 16 e 17. Nada de copiar código, e não abrir os fontes dela.

## Referência: CrawRAD
https://github.com/ModernRustWorks/crawrad (GPL-3.0-only): IDE RAD em Rust para programas em Rust.
- Etapa 3, designer: `crawrad-designer` (seleção, alças, grade), sem depender da tela.
- Etapa 5, plugins: `crawrad-extension-api` e `crawrad-extension-host`.
- Etapa 6, depurador: `crawrad-dap`, cliente genérico que conversa com o `lldb-dap`. Confirmar
  antes se o `lldb-dap` entende os programas do FPC.
- Copiar código de lá: manter os créditos, e o PasCraft passa a ser distribuído só sob a GPL 3.
