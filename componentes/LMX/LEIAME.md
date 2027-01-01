# LMX, protótipo

Framework visual próprio do PasCraft, sem a LCL, desenhado pelo [CraftSkia](../CraftSkia/LEIAME.md). Ainda é um protótipo, com poucos controles.

## Projetos
Em **Novo projeto**, há dois tipos de aplicativo com janelas, e eles não se misturam:
- **Aplicativo com janelas:** só a LCL. A paleta não mostra o LMX.
- **Aplicativo com janelas (LMX):** só o LMX. A paleta mostra só os controles dele, nas páginas em que a LCL tem os equivalentes, e os do CraftDAC. Não precisa instalar pacote, e o programa é um arquivo só, em 32 ou 64 bits.

## Posição dos controles
Como na LCL, no designer e no programa:
- **`Align`** encosta o controle em um lado do pai. Os de cima e de baixo vêm primeiro, depois os lados, e o `alClient` fica com o que sobrar.
- **`Anchors`** prende o controle aos lados do pai, para ele andar ou esticar junto. Sem nenhum, ele fica no meio. Só vale sem `Align`.
- **`Margins`** é o espaço em volta de um controle com `Align`; **`Padding`**, o espaço por dentro do painel. `Around` soma nos quatro lados.
- **`Constraints`** limita o tamanho, também o da janela.

## Aparência
- **`Color`** é a cor do fundo, com os nomes da LCL (`clRed`, `clBtnFace`), da unit `LMX.Graphics`. `clDefault` é a de sempre, e `clNone` não desenha o fundo.
- **`Font`** vale para os controles de dentro que não escolherem outra (`ParentFont`). A cor dela só não passa para quem tem fundo próprio, como o campo e o botão.
- **`Opacity`** vai de 0 a 1 e vale também para os controles de dentro.
- **`Visible`**: um escondido não ocupa o lugar do `Align`. No designer ele continua aparecendo.
- **`Enabled`**: desligado, o controle e os de dentro ficam apagados, sem mouse nem teclado.
- **`Cursor`**: com `crDefault`, é o do pai.
- **`Hint`** aparece com `ShowHint` ligado no controle ou, pelo `ParentShowHint`, no formulário.

## Teclado e eventos
Os eventos têm os nomes e os parâmetros da LCL. Os tipos deles, como `TMouseButton`, estão em `LMX.Controls`.

- **Em todos os controles:** `OnClick`, `OnResize`, `OnMouseDown`, `OnMouseMove`, `OnMouseUp`, `OnMouseEnter`, `OnMouseLeave` e `OnMouseWheel`. O `OnDblClick` está em todos menos no botão, em que dois cliques rápidos são dois `OnClick`.
- **No botão, no campo de texto e na grade:** `TabOrder`, `TabStop`, `OnEnter`, `OnExit`, `OnKeyDown`, `OnKeyPress`, `OnUTF8KeyPress` e `OnKeyUp`.
- **No painel:** `TabOrder`, que é a vez dos controles de dentro, `OnEnter` e `OnExit`, que avisam quando o teclado entra nele e sai.
- **No formulário:** os do mouse e das teclas, `KeyPreview`, `OnActivate`, `OnDeactivate`, `OnHide`, `OnCloseQuery` e `OnClose`.

O que convém saber:
- **Segurar o foco:** no `OnExit`, chame o `SetFocus` do próprio controle ou gere uma exceção. O outro controle não recebe nenhum evento.
- **Enter como Tab:** ligue o `KeyPreview` e, no `OnKeyDown` do formulário, troque `Key` de 13 para 9.
- **Cancelar uma tecla:** `Key := 0` no `OnKeyDown` cancela também a letra. O Backspace, o Enter e os atalhos como o Ctrl+V só se cancelam ali, e não no `OnKeyPress`.
- **Letras com acento** vêm só no `OnUTF8KeyPress`.
- **Na grade,** `OnClick` e `OnDblClick` só valem sobre uma linha, e as teclas da célula aberta passam pelos eventos da grade.

## Campo de texto
- **`FocusLine`** é a linha de quando o campo tem o foco, e **`Border`**, a de sempre. As duas têm `Visible`, `Color`, `Width` e `Sides`, que escolhe os lados: esquerda, cima, direita e baixo.
- **Só uma linha embaixo:** deixe só o `lsBottom` no `Sides` das duas.
- **Onde a `FocusLine` não aparece,** a `Border` continua, com o foco também. Para não ter nada ali, desligue o `Visible` dela.
- **`CornerRadius`** é o arredondado dos cantos. 0 os deixa retos.
- **Como na LCL:** `Alignment`, `TextHint`, `MaxLength`, `ReadOnly`, `PasswordChar`, `CharCase`, `NumbersOnly`, `AutoSelect` e `OnEditingDone`. O `NumbersOnly` só aceita algarismos, sem sinal nem vírgula.

## Rótulo, botão e painel
- **Texto:** `Alignment` e `WordWrap` nos três. Na altura, o rótulo tem o `Layout`, e o painel, o `VerticalAlignment`. O painel nasce com o `Caption` vazio.
- **`AutoSize`**, no rótulo e no botão, deixa o controle do tamanho do texto. Com o `WordWrap`, só a altura muda. Ele nasce desligado, diferente do `TLabel` da LCL.
- **`Border`** e **`CornerRadius`**, no botão e no painel, são os mesmos do campo de texto. A borda do botão nasce desligada, e escolher a cor, a espessura ou os lados dela a liga.
- **`Default`** e **`Cancel`**, no botão: o Enter e o Esc clicam nele de qualquer lugar do formulário. Na grade, o Enter continua abrindo a célula.
- **`ModalResult`**, no botão, fecha um formulário aberto com o `ShowModal`, que devolve esse valor. No `OnClick`, `ModalResult := mrNone` desiste de fechar.

```pascal
Form2 := TForm2.Create(nil);
try
  if Form2.ShowModal = mrOK then
    Gravar;
finally
  Form2.Free;
end;
```

## Botão e grade
- **`FocusLine`**, no botão, é a linha por dentro de quem tem o foco: `Visible` liga e desliga, `Color` é a cor, `Width`, a espessura, e `Spacing`, o espaço até a borda.
- **`Appearance`**, na grade, junta as cores dela:
  - `AlternateRows` pinta linha sim, linha não, com a cor de `AlternateColor`. Escolher a cor já liga.
  - `SelectedColor` é a linha selecionada, e `SelectedFontColor`, o texto dela.
  - `FixedColor` é o fundo dos títulos das colunas, e `TitleFont`, a fonte deles.

## Como rodar
```
sh componentes/LMX/compilar.sh LMXDemo     # e LMXBench, LMXTest, LMXSharp
```
O `LMXGridTest` confere a grade e o texto. Os programas de teste ficam em `testes`.

## Grade
`TLMXDBGrid`, na unit `LMX.DBGrids`: escolha o `DataSource`. Com `Columns` vazia, ela mostra todos os campos. No designer, um `TCDQuery` não abre o banco, e os dados aparecem só no programa. Para escolher o campo de uma coluna em uma lista, crie antes os campos com dois cliques na consulta; sem isso, escreva o nome.

**`Options`**, com os nomes da LCL:
- `dgTitles`, `dgIndicator`, `dgColLines` e `dgRowLines` escolhem o que aparece. `dgAlwaysShowSelection` mantém a linha selecionada à vista sem o foco.
- `dgColumnResize` e `dgColumnMove` deixam mudar a largura e a ordem das colunas com o mouse.
- `dgRowSelect` escolhe a linha toda e não deixa editar, como desligar o `dgEditing`. O Enter passa a ser do botão `Default`.
- `dgTabs` faz o Tab andar pelas células. `dgConfirmDelete` pergunta antes de excluir.

**Colunas:** `Alignment`, `Color`, `Font` e `Visible`, em cada uma. **Altura das linhas:** `DefaultRowHeight`, em que zero acompanha a fonte.

**Eventos:** `OnTitleClick`, `OnCellClick` e `OnDrawColumnCell`. No de desenho, os campos valem os da linha da célula, e `DefaultDrawColumnCell` muda só as cores:

```pascal
procedure TForm1.LMXDBGrid1DrawColumnCell(Sender: TObject; const Canvas: ILMXCanvas;
  const Rect: TLMXRect; DataCol: Integer; Column: TLMXColumn; State: TGridDrawState);
begin
  if (Column.FieldName = 'saldo') and (Column.Field.AsFloat < 0) then
    LMXDBGrid1.DefaultDrawColumnCell(Canvas, Rect, DataCol, Column, State, clDefault, clRed);
end;
```

Com um fundo transparente (`Color` em `clNone`), desligue também o `DefaultDrawing` e desenhe todas as células: o texto novo sairia por cima do antigo.

Para editar:
- **Enter, F2 ou digitar** abre a célula. Enter termina, Esc desiste, e Tab vai para a próxima já aberta.
- **Sair da linha** grava. Um segundo Esc desfaz a linha inteira. Sair da grade só passa o texto para o campo: quem grava é o `Post` do programa ou a mudança de linha.
- **Insert** põe uma linha, que some se nada for digitado. **Ctrl+Delete** exclui, e pergunta antes se `dgConfirmDelete` estiver ligado.
- **Espaço ou um clique na caixa** marca e desmarca um campo booleano.
- Não abrem: a grade ou a coluna com `ReadOnly`, um campo que não se pode mudar, um número automático e um texto com várias linhas. Com `AutoEdit` desligado no `TDataSource`, o programa precisa chamar o `Edit` antes.

## Resultados (30/12/2026, uma máquina, Windows 11, tela em 100%)
O texto e o painel foram medidos ainda com a DLL do Skia.
- **Texto:** nitidez 1,08 em 100% e 1,04 em 150%; o ClearType do Windows dá 1,09 e 0,97 (`LMXSharp`). Em 150%, a janela recebeu a mensagem de troca de escala, sem uma tela física nessa escala.
- **Acentos:** `ãéôàüçÕ` com as teclas de acento, nos teclados Internacional e ABNT2 (`LMXTest`).
- **Painel de 1920x1080 com sombra:** 2,0 ms para desenhar, 2,5 ms com a cópia para a tela. O da LCL: 18 e 19 ms (`LMXBench`). Tudo pelo processador.
- **Designer:** mostra, aninha, arrasta, redimensiona, edita e salva no `.lfm` (`tests/pascraft_lmx.rs`).

O `LMXPartTest` compara o desenho só do que mudou com o da janela inteira, em várias escalas. O `LMXLinuxTest` roda no Linux, com uma janela de verdade.

## Desenhar só o que mudou
Um controle chama `Invalidate` quando pode mudar o que está fora dele, e a janela inteira é desenhada. Quando só o lugar dele muda, ele chama `Refresh`, que é mais rápido.

## Como está dividido
- `LMX.Canvas`: a interface de desenho. `LMX.Skia.Canvas` a liga ao CraftSkia.
- `LMX.Controls` e `LMX.Forms`: a base dos controles e a janela.
- `LMX.Platform`: o que a janela pede ao sistema. `LMX.Platform.Windows` e `LMX.Platform.Linux` são as duas que existem, e o resto do LMX não sabe em qual está. `LMX.X11` conversa com o servidor de janelas do Linux pelo protocolo dele, sem a libX11: por isso o programa não pede nenhuma biblioteca.
- `LMX.Keys`: os códigos das teclas, iguais aos da LCL e aos do Windows.
- `LMX.StdCtrls`, `LMX.ExtCtrls` e `LMX.DBGrids`: os controles, separados como na LCL.
- Até a 0.3.0, as units eram `LmxForms`, `LmxControls` e assim por diante. Ao abrir um projeto com esses nomes, a IDE oferece trocar e guarda uma cópia dos arquivos.
- `LMX.Design`: o que o designer pede a um controle. A cópia dele está em `host/PasCraftHostForeign.pas`.

## O que falta resolver
- O `LMXTest` travou 2 vezes, com a suíte da IDE rodando junto. Não se repetiu em cerca de 950 execuções, e a causa não é conhecida.
- No Linux, falta testar fora do WSL. As teclas de alfabetos que não são o latino só funcionam nos teclados que mandam o código Unicode, e o editor de chinês e japonês não aparece.
- No designer, o formulário é um `TForm` que faz o papel do `TLMXForm`, só com as propriedades que os dois têm. Os controles ainda não mudam de ordem.
- Faltam temporizador, menus, caixas de diálogo e os outros controles. Para avisos há o `ShowMessage`.
- Os emojis feitos de várias partes, como as famílias, saem separados, e o árabe sai sem ligar as letras.
- Sem leitor de tela, sem posição da janela de composição (chinês, japonês) e sem escrita da direita para a esquerda.

## Licenças
O LMX: MIT, em `LICENSE`.
