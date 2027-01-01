program LMXGridTest;

{$mode objfpc}{$H+}
{$apptype console}
{$R LMXDemo.rc}

{
  Confere a grade e o texto do LMX em uma janela fora da tela, e grava em PNG o que apareceu.
  Uso: LMXGridTest pasta. Usa o SQLite do Windows, na memória, e também o PostgreSQL da variável
  PASCRAFT_PG, se ela existir (a mesma do TesteServidores).
}

uses
  Windows, Messages, SysUtils, Classes, Math, DB, FPImage, FPWritePNG, CraftDAC.DataSource, CraftDAC.DB,
  CraftDAC.Driver, CraftDAC.MemTable, CraftDAC.Table, LMX.Canvas, LMX.Graphics, LMX.Skia.Canvas, LMX.Controls, LMX.ExtCtrls, LMX.StdCtrls, LMX.Forms, LMX.DBGrids;

const
  Grin = #$F0#$9F#$98#$80;
  Header = 31; // a borda e o título
  Row = 26;

var
  Form: TLMXForm;
  Grid: TLMXDBGrid;
  Connection: TCDConnection;
  Query: TCDQuery;
  Table: TCDMemTable;
  Source: TDataSource;
  Failures: Integer = 0;

procedure Check(const AName, AExpected, AGot: String);
begin
  if AExpected = AGot then
    WriteLn('ok     ', AName, ': ', AGot)
  else
  begin
    Inc(Failures);
    WriteLn('FALHOU ', AName, ': esperado "', AExpected, '", veio "', AGot, '"');
  end;
end;

procedure Check(const AName: String; AExpected, AGot: Integer);
begin
  Check(AName, IntToStr(AExpected), IntToStr(AGot));
end;

procedure Check(const AName: String; AOk: Boolean);
begin
  Check(AName, 'True', BoolToStr(AOk, True));
end;

procedure Paint;
begin
  // A janela fora da tela pode não receber o WM_PAINT: o desenho é pedido direto
  Form.PaintTree((Form as ILMXHost).Measure);
  GdiFlush;
end;

procedure SavePng(const AFile: String);
var
  Image: TFPMemoryImage;
  Writer: TFPWriterPNG;
  X, Y: Integer;
  P: PByte;
begin
  Paint;
  Image := TFPMemoryImage.Create(Form.PixelWidth, Form.PixelHeight);
  Writer := TFPWriterPNG.Create;
  try
    P := Form.Bits;
    for Y := 0 to Image.Height - 1 do
      for X := 0 to Image.Width - 1 do
      begin
        Image.Colors[X, Y] := FPColor(P[2] * 257, P[1] * 257, P[0] * 257);
        Inc(P, 4);
      end;
    Image.SaveToFile(IncludeTrailingPathDelimiter(ParamStr(1)) + AFile, Writer);
  finally
    Writer.Free;
    Image.Free;
  end;
end;

{ X e Y a partir do canto da grade }
function Spot(AX, AY: Integer): LPARAM;
begin
  Result := LPARAM((Round((Grid.Top + AY) * Form.Scale) and $FFFF) shl 16
    or (Round((Grid.Left + AX) * Form.Scale) and $FFFF));
end;

procedure Drag(AFromX, AFromY, AToX, AToY: Integer);
begin
  SendMessageW(Form.Handle, WM_LBUTTONDOWN, MK_LBUTTON, Spot(AFromX, AFromY));
  if (AFromX <> AToX) or (AFromY <> AToY) then
    SendMessageW(Form.Handle, WM_MOUSEMOVE, MK_LBUTTON, Spot(AToX, AToY));
  SendMessageW(Form.Handle, WM_LBUTTONUP, 0, Spot(AToX, AToY));
end;

procedure Press(AKey: Word; AControl: Boolean = False);
var
  State: TKeyboardState;
begin
  FillChar(State, SizeOf(State), 0);
  if AControl then
    State[VK_CONTROL] := $80;
  SetKeyboardState(State);
  SendMessageW(Form.Handle, WM_KEYDOWN, AKey, 1);
  FillChar(State, SizeOf(State), 0);
  SetKeyboardState(State);
end;

procedure Wheel(ADelta: Integer);
var
  P: TPoint;
begin
  P.X := Round((Grid.Left + 50) * Form.Scale);
  P.Y := Round((Grid.Top + 60) * Form.Scale);
  ClientToScreen(Form.Handle, P);
  SendMessageW(Form.Handle, WM_MOUSEWHEEL, WPARAM(DWORD(Word(SmallInt(ADelta))) shl 16),
    LPARAM((P.Y and $FFFF) shl 16 or (P.X and $FFFF)));
end;

{ O pedaço da grade tem algum ponto diferente do fundo }
function HasInk(ALeft, ATop, ARight, ABottom: Integer): Boolean;
var
  X, Y: Integer;
  P: PDWord;
begin
  Result := False;
  for Y := Round((Grid.Top + ATop) * Form.Scale) to Round((Grid.Top + ABottom) * Form.Scale) do
    for X := Round((Grid.Left + ALeft) * Form.Scale) to Round((Grid.Left + ARight) * Form.Scale) do
    begin
      P := PDWord(Form.Bits) + Y * Form.PixelWidth + X;
      // Uma letra é bem mais escura que o fundo e que a linha selecionada
      if (P^ and $FF) < $90 then
        Exit(True);
    end;
end;

procedure TestText;
var
  Canvas: ILMXCanvas;
  Font: TLMXFontData;
  Text: String;
  Room: Integer;
  Fits: Boolean;
  I: Integer;
begin
  Canvas := (Form as ILMXHost).Measure;
  Font := LMXFont('Segoe UI', 12);
  Check('texto que cabe fica igual', 'João', LMXFitText(Canvas, 'João', Font, 100));
  Check('quebra de linha vira um espaço', 'um dois', LMXFitText(Canvas, 'um'#13#10'dois', Font, 100));
  Check('sem espaço nem para o sinal', '', LMXFitText(Canvas, 'João', Font, 3));
  Check('vazio', '', LMXFitText(Canvas, '', Font, 50));
  Text := LMXFitText(Canvas, 'Conceição da Conceição', Font, 70);
  Check('cortado termina com o sinal', #$E2#$80#$A6, Copy(Text, Length(Text) - 2, 3));
  Fits := True;
  for Room := 0 to 200 do
  begin
    Text := LMXFitText(Canvas, 'Ação ' + Grin + 'é' + Grin + ' coração' + #$CC#$81 + ' fim', Font, Room);
    Fits := Fits and (Canvas.TextWidth(Text, Font) <= Room)
      and (UTF8Encode(UTF8Decode(Text)) = Text) and (Pos('?', Text) = 0);
  end;
  Check('nunca passa da largura nem parte uma letra', Fits);
  // A largura de uma letra que a fonte não tem é a da fonte que a empresta
  Check('o emoji tem largura de emoji', Canvas.TextWidth(Grin, Font) > 11);
  Check('a soma das partes é o todo', Abs(Canvas.TextWidth('a' + Grin + 'b', Font)
    - Canvas.TextWidth('a', Font) - Canvas.TextWidth(Grin, Font) - Canvas.TextWidth('b', Font)) < 0.01);
  Text := StringOfChar('x', 5000000);
  I := GetTickCount64;
  Text := LMXFitText(Canvas, Text, Font, 200);
  Check('um texto de 5 MB não demora', GetTickCount64 - I < 200);
  Check('byte inválido não trava', LMXFitText(Canvas, 'a'#$FF#$C3, Font, 200) <> '');
end;

procedure CreateData;
var
  I: Integer;
begin
  Connection := TCDConnection.Create(Form);
  Connection.DatabaseName := ':memory:';
  Connection.Execute('create table cliente (id integer primary key, nome varchar(40), '
    + 'saldo numeric(10,2), ativo boolean, nascimento date, obs text)');
  Connection.StartTransaction;
  for I := 1 to 500 do
    Connection.Execute('insert into cliente values (:id, :n, :s, :a, :d, :o)', [I,
      'João da Conceição ' + IntToStr(I), I * 1.5, Odd(I), '2026-01-31',
      'Observação ' + Grin + ' bem longa, que não cabe na coluna'#13#10'e tem outra linha']);
  Connection.Execute('update cliente set nome = null, saldo = null, ativo = null where id = 3');
  Connection.Commit;
  Query := TCDQuery.Create(Form);
  Query.Connection := Connection;
  Query.SQL.Text := 'select * from cliente order by id';
  Source := TCDDataSource.Create(Form);
  Source.DataSet := Query;
end;

function Id: Integer;
begin
  Result := Source.DataSet.FieldByName('id').AsInteger;
end;

procedure TestGrid;
var
  Column: TLMXColumn;
  I, Width: Integer;
  Start: QWord;
begin
  Grid := TLMXDBGrid.Create(Form);
  Grid.Parent := Form;
  Grid.SetBounds(10, 10, 560, 300);
  Form.FocusControl(Grid);
  Paint;
  Check('sem tabela não há colunas', 0, Grid.ShownColumns);
  Press(VK_DOWN);
  Wheel(-120);
  Drag(50, 100, 50, 100);

  Grid.DataSource := Source;
  Query.Open;
  Check('sem Columns, mostra todos os campos', 6, Grid.ShownColumns);
  Check('linhas que cabem', (300 - 2 - 30 - 12) div Row, Grid.VisibleRows);

  Check('primeira linha', 1, Id);
  Paint;
  for I := 0 to Grid.VisibleRows - 1 do
    if not HasInk(2, Header + I * Row + 4, 82, Header + I * Row + 20) then
      Check('linha desenhada', I, -1);
  Check('desenhar não muda o registro', 1, Id);
  SavePng('grade-campos.png');

  Press(VK_DOWN);
  Check('seta para baixo', 2, Id);
  Press(VK_UP);
  Press(VK_UP);
  Check('seta para cima, no começo', 1, Id);
  Press(VK_NEXT);
  Check('PageDown', 1 + Grid.VisibleRows, Id);
  Press(VK_PRIOR);
  Check('PageUp', 1, Id);
  Press(VK_END, True);
  Check('Ctrl+End', 500, Id);
  Paint;
  for I := 0 to Grid.VisibleRows - 1 do
    if not HasInk(2, Header + I * Row + 4, 82, Header + I * Row + 20) then
      Check('no fim, a tela continua cheia', I, -1);
  Press(VK_HOME, True);
  Check('Ctrl+Home', 1, Id);
  Wheel(-120);
  Check('roda para baixo', 4, Id);
  Wheel(-60);
  Check('meio passo da roda espera', 4, Id);
  Wheel(-60);
  Check('e o outro meio anda', 7, Id);
  Wheel(120);
  Check('roda para cima', 4, Id);
  Press(VK_HOME, True);

  // Clique: a linha 5 da tela, na segunda coluna
  Width := Grid.ShownColumns;
  Drag(100, Header + 4 * Row + 5, 100, Header + 4 * Row + 5);
  Check('clique na linha', 5, Id);
  Check('clique na coluna', 'nome', Grid.SelectedField.FieldName);
  Press(VK_RIGHT);
  Check('seta para o lado', 'saldo', Grid.SelectedField.FieldName);
  Press(VK_HOME);
  Press(VK_LEFT);
  Check('Home', 'id', Grid.SelectedField.FieldName);
  Press(VK_END);
  Check('End', 'obs', Grid.SelectedField.FieldName);
  Check('texto longo inteiro', 'Observação', Copy(LMXFieldText(Grid.SelectedField), 1, 12));
  SavePng('grade-fim-da-linha.png');
  Press(VK_HOME);
  Check('clicar não mudou as colunas', Width, Grid.ShownColumns);

  // A barra vertical: até o fim, e abaixo dela
  Drag(560 - 7, Header + 8, 560 - 7, 400);
  Check('arrastar a barra até o fim', 500, Id);
  Drag(560 - 7, Header + 10, 560 - 7, Header + 10);
  Check('clicar acima da barra volta uma página', 500 - Grid.VisibleRows, Id);

  // Colunas escolhidas
  Grid.Columns.BeginUpdate;
  Column := Grid.Columns.Add;
  Column.FieldName := 'nome';
  Column.Title := 'Cliente';
  Column.Width := 120;
  Column := Grid.Columns.Add;
  Column.FieldName := 'saldo';
  Column := Grid.Columns.Add;
  Column.FieldName := 'nao_existe';
  Grid.Columns.EndUpdate;
  Check('colunas escolhidas', 3, Grid.ShownColumns);
  TFloatField(Query.FieldByName('saldo')).DisplayFormat := '#,##0.00';
  Query.First;
  Drag(121, 15, 181, 15);
  Check('arrastar a borda do título', 180, Grid.Columns[0].Width);
  Drag(181, 15, -300, 15);
  Check('a coluna não some', 24, Grid.Columns[0].Width);
  Grid.Columns[0].Width := 120;
  Check('a borda mostra a seta de largura', Grid.CursorAt(121, 15) = crSizeWE);
  Check('fora dela, a comum', Grid.CursorAt(60, 15) = crDefault);
  SavePng('grade-colunas.png');

  // Mudar os dados por fora
  Query.Close;
  Paint;
  Check('fechada, as colunas ficam', 3, Grid.ShownColumns);
  Check('fechada, sem campo', Grid.SelectedField = nil);
  Press(VK_DOWN);
  Query.SQL.Text := 'select * from cliente where id < 1';
  Query.Open;
  Paint;
  Press(VK_DOWN);
  Press(Ord('C'), True);
  Drag(50, 100, 50, 100);
  Check('tabela vazia', 0, Query.RecordCount);
  Query.Close;
  Query.SQL.Text := 'select * from cliente order by id';

  // Uma tabela na memória, com filtro, e com a grade mudando de altura
  Grid.Columns.Clear;
  Table := TCDMemTable.Create(Form);
  Query.Open;
  Table.CopyFrom(Query);
  Query.Close;
  Table.First;
  Source.DataSet := Table;
  Check('a tabela na memória', 6, Grid.ShownColumns);
  Table.Last;
  Grid.Height := 120;
  Paint;
  Check('menor, continua no registro', 500, Id);
  Grid.Height := 400;
  Paint;
  Check('maior, continua no registro', 500, Id);
  for I := 0 to Grid.VisibleRows - 1 do
    if not HasInk(2, Header + I * Row + 4, 82, Header + I * Row + 20) then
      Check('maior, a tela se enche', I, -1);
  SavePng('grade-memoria.png');
  Table.Filter := 'id <= 2';
  Table.Filtered := True;
  Table.First;
  Paint;
  Check('com filtro, a terceira linha some',
    not HasInk(2, Header + 2 * Row + 4, 82, Header + 2 * Row + 20));
  Table.Filtered := False;
  Table.First;
  Table.Delete;
  Check('apagar por fora', 2, Id);
  Table.DisableControls;
  while not Table.EOF do
    Table.Next;
  Table.EnableControls;
  Paint;

  Start := GetTickCount64;
  for I := 1 to 100 do
    Paint;
  WriteLn('desenhar: ', (GetTickCount64 - Start) / 100:0:2, ' ms');

  // Apagar em qualquer ordem
  Source.Free;
  Source := nil;
  Check('sem a fonte', Grid.DataSource = nil);
  Paint;
  Source := TDataSource.Create(Form);
  Source.DataSet := Table;
  Grid.DataSource := Source;
  Table.Free;
  Paint;
  Check('sem a tabela', 0, Grid.ShownColumns);
end;

{ A cor no canto direito de uma linha, $RRGGBB. -1: o dos títulos }
function RowColor(ARow: Integer): Integer;
var
  X, Y: Integer;
begin
  Paint;
  X := Round((Grid.Left + 4) * Form.Scale);
  Y := Round((Grid.Top + 5) * Form.Scale);
  if ARow >= 0 then
    Y := Round((Grid.Top + Header + ARow * Row + 3) * Form.Scale);
  Result := (PDWord(Form.Bits) + Y * Form.PixelWidth + X)^ and $FFFFFF;
end;

procedure TestColors;
var
  I, Before, First: Integer;
  Old: TDataSet;
  Lfm: TStringStream;
  Stream: TMemoryStream;
  Other: TLMXDBGrid;
begin
  Old := Source.DataSet;
  Source.DataSet := Query;
  Query.Open;
  Check('sem zebrado, as linhas são iguais', RowColor(1), RowColor(2));
  Grid.Appearance.AlternateColor := clYellow;
  Check('escolher a cor liga o zebrado', Grid.Appearance.AlternateRows);
  Check('a segunda linha', $FFFF00, RowColor(1));
  Check('e não a terceira', $FFFFFF, RowColor(2));
  // Desce bem além da tela e volta um pouco: as linhas pares continuam amarelas
  for I := 1 to 15 do
    Wheel(-120);
  for I := 1 to 3 do
    Press(VK_UP);
  Paint;
  Before := 0;
  First := 0;
  for I := 0 to Grid.VisibleRows - 2 do
    if (RowColor(I) <> $FFFF00) and (RowColor(I) <> $FFFFFF) then
      First := I;
  for I := 0 to Grid.VisibleRows - 2 do
    if I <> First then
      if Odd(Id + I - First) then
        Inc(Before, Ord(RowColor(I) <> $FFFFFF))
      else
        Inc(Before, Ord(RowColor(I) <> $FFFF00));
  Check('depois de rolar, as pares continuam com a cor', 0, Before);
  Grid.Appearance.AlternateRows := False;
  Check('desligar o zebrado', $FFFFFF, RowColor(Ord(First = 0)));
  Query.First;

  Grid.Appearance.FixedColor := clNavy;
  Check('o fundo dos títulos', $000080, RowColor(-1));
  Grid.Appearance.TitleFont.Color := clWhite;
  Check('a fonte dos títulos continua em negrito', Grid.Appearance.TitleFont.Style = [fsBold]);
  SavePng('grade-cores.png');

  Stream := TMemoryStream.Create;
  Other := TLMXDBGrid.Create(nil);
  Grid.Appearance.TitleFont.Style := [];
  Grid.DataSource := nil;
  Stream.WriteComponent(Grid);
  Grid.DataSource := Source;
  Stream.Position := 0;
  Stream.ReadComponent(Other);
  Check('gravar e ler as cores', (Other.Appearance.AlternateColor = clYellow) and not Other.Appearance.AlternateRows
    and (Other.Appearance.FixedColor = clNavy) and (Other.Appearance.TitleFont.Color = clWhite) and (Other.Appearance.TitleFont.Style = []));
  Other.Free;
  Stream.Free;

  Grid.Appearance.SelectedColor := clRed;
  Check('a cor da seleção', $FF0000, RowColor(Source.DataSet.RecNo - 1));
  SavePng('grade-selecao.png');
  Form.FocusControl(nil);
  Check('sem o foco, mais clara', $FF8080, RowColor(Source.DataSet.RecNo - 1));
  Form.FocusControl(Grid);
  Grid.Appearance.SelectedColor := clDefault;

  // Um formulário gravado quando estas propriedades eram soltas
  Lfm := TStringStream.Create('object TLMXDBGrid'#10'  AlternateRows = True'#10'  AlternateColor = clYellow'#10
    + '  FixedColor = 8388608'#10'  TitleFont.Color = clWhite'#10'  TitleFont.Height = -20'#10
    + '  TitleFont.Name = ''Arial'''#10'  TitleFont.Style = [fsItalic]'#10'end'#10);
  Stream := TMemoryStream.Create;
  ObjectTextToBinary(Lfm, Stream);
  Stream.Position := 0;
  Other := TLMXDBGrid.Create(nil);
  Stream.ReadComponent(Other);
  with Other.Appearance do
    Check('lê as propriedades soltas de antes', AlternateRows and (AlternateColor = clYellow)
      and (FixedColor = clNavy) and (TitleFont.Color = clWhite) and (TitleFont.Size = 15)
      and (TitleFont.Name = 'Arial') and (TitleFont.Style = [fsItalic]));
  Other.Free;
  Stream.Free;
  Lfm.Free;
  Grid.Appearance.TitleFont.Reset;
  Check('o tamanho dos títulos é o da grade', 9, Grid.Appearance.TitleFont.Size);

  Before := Grid.VisibleRows;
  Form.Font.Size := 18;
  Check('com a fonte maior cabem menos linhas', Grid.VisibleRows < Before);
  Press(VK_END, True);
  Paint;
  SavePng('grade-fonte.png');
  Form.Font.Size := 0;
  Check('e voltam com a de antes', Before, Grid.VisibleRows);
  Grid.Appearance.TitleFont.Reset;
  Grid.Appearance.FixedColor := clDefault;
  Grid.Appearance.AlternateColor := clDefault;
  Grid.Appearance.AlternateRows := False;
  Query.Close;
  Source.DataSet := Old;
end;

procedure TypeText(const AText: String);
var
  Typed: UnicodeString;
  I: Integer;
begin
  Typed := UTF8Decode(AText);
  for I := 1 to Length(Typed) do
    SendMessageW(Form.Handle, WM_CHAR, Ord(Typed[I]), 1);
end;

{ O que está gravado no banco, e não o que a consulta mostra }
function Stored(const ASQL: String): String;
var
  Other: TCDQuery;
begin
  Other := TCDQuery.Create(nil);
  try
    Other.Connection := Connection;
    Other.SQL.Text := ASQL;
    Other.Open;
    Result := Other.Fields[0].AsString;
  finally
    Other.Free;
  end;
end;

var
  Answer: WPARAM;
  Asked: Integer = 0;
  Seen: Boolean;

{ Responde à pergunta, que para o programa até alguém clicar }
procedure AnswerBox(AWindow: HWND; AMessage: UINT; AId: UINT_PTR; ATime: DWORD); stdcall;
var
  Box: HWND;
begin
  Box := GetLastActivePopup(Form.Handle);
  if (Box = 0) or (Box = Form.Handle) then
    Exit;
  // Insiste até ela fechar: a primeira resposta pode chegar antes de a janela estar pronta
  Seen := True;
  PostMessageW(Box, WM_COMMAND, Answer, 0);
end;

procedure DeleteAnswering(AAnswer: WPARAM);
begin
  Answer := AAnswer;
  Seen := False;
  SetTimer(Form.Handle, 77, 30, @AnswerBox);
  Press(VK_DELETE, True);
  KillTimer(Form.Handle, 77);
  Inc(Asked, Ord(Seen));
end;

procedure Click(AX, AY: Integer);
begin
  Drag(AX, AY, AX, AY);
end;

type
  TCounter = class
    Clicks, Doubles, Keys, Enters, Exits: Integer;
    procedure Click(Sender: TObject);
    procedure DblClick(Sender: TObject);
    procedure KeyDown(Sender: TObject; var Key: Word; Shift: TShiftState);
    procedure Enter(Sender: TObject);
    procedure Leave(Sender: TObject);
  end;

procedure TCounter.Click(Sender: TObject);
begin
  Inc(Clicks);
end;

procedure TCounter.DblClick(Sender: TObject);
begin
  Inc(Doubles);
end;

procedure TCounter.KeyDown(Sender: TObject; var Key: Word; Shift: TShiftState);
begin
  Inc(Keys);
end;

procedure TCounter.Enter(Sender: TObject);
begin
  Inc(Enters);
end;

procedure TCounter.Leave(Sender: TObject);
begin
  Inc(Exits);
end;

{ Os eventos da grade, que está na posição 10, 10 }
procedure TestEvents(AEdit: TLMXEdit);
var
  Count: TCounter;

  procedure DoubleClick(AX, AY: Integer);
  begin
    Click(AX, AY);
    SendMessageW(Form.Handle, WM_LBUTTONDBLCLK, MK_LBUTTON,
      MakeLParam(Round(AX * Form.Scale), Round(AY * Form.Scale)));
    SendMessageW(Form.Handle, WM_LBUTTONUP, 0, MakeLParam(Round(AX * Form.Scale), Round(AY * Form.Scale)));
  end;

begin
  Count := TCounter.Create;
  Grid.OnClick := @Count.Click;
  Grid.OnDblClick := @Count.DblClick;
  Grid.OnKeyDown := @Count.KeyDown;
  Grid.OnEnter := @Count.Enter;
  Grid.OnExit := @Count.Leave;
  DoubleClick(30, 100);
  Check('dois cliques em uma linha', (Count.Clicks = 1) and (Count.Doubles = 1));
  DoubleClick(30, 20);
  Check('nos títulos não contam', (Count.Clicks = 1) and (Count.Doubles = 1));
  DoubleClick(10 + Grid.Width - 6, 250);
  Check('nem na barra', (Count.Clicks = 1) and (Count.Doubles = 1));
  Grid.SelectedColumn := 1;
  Count.Keys := 0;
  Press(VK_F2);
  Check('a célula abre', Grid.Editing);
  Press(VK_RIGHT);
  Check('as teclas da célula são da grade', Count.Keys = 2);
  Press(VK_ESCAPE);
  Check('abrir e fechar a célula não é sair da grade', not Grid.Editing and (Count.Enters = 0) and (Count.Exits = 0));
  Press(VK_F2);
  Grid.Appearance.SelectedColor := clRed;
  Press(VK_ESCAPE);
  Press(VK_F2);
  Check('a linha da célula aberta acompanha a seleção', TLMXEdit(Grid.Children[0]).FocusLine.Color = RGBToColor(166, 0, 0));
  Grid.Appearance.SelectedColor := clDefault;
  AEdit.SetFocus;
  Check('sair dela com a célula aberta é', not Grid.Editing and (Count.Exits = 1));
  Grid.SetFocus;
  Check('e voltar', Count.Enters = 1);
  Grid.OnClick := nil;
  Grid.OnDblClick := nil;
  Grid.OnKeyDown := nil;
  Grid.OnEnter := nil;
  Grid.OnExit := nil;
  Count.Free;
end;

{ Os mesmos passos em uma consulta e em uma tabela na memória }
procedure TestEdit(AData: TDataSet; const AName: String);
var
  Edit: TLMXEdit;
  Count: Integer;

  procedure GoTo_(AId: Integer; const AField: String);
  var
    I: Integer;
  begin
    AData.Locate('id', AId, []);
    for I := 0 to Grid.ShownColumns - 1 do
    begin
      Grid.SelectedColumn := I;
      if Grid.SelectedField.FieldName = AField then
        Exit;
    end;
  end;

  function Value(const AField: String): String;
  begin
    Result := AData.FieldByName(AField).AsString;
  end;

begin
  WriteLn('--- ', AName);
  Grid := TLMXDBGrid.Create(Form);
  Grid.Parent := Form;
  Grid.SetBounds(10, 10, 560, 300);
  Edit := TLMXEdit.Create(Form);
  Edit.Parent := Form;
  Edit.SetBounds(10, 330, 100, 32);
  Source := TDataSource.Create(Form);
  Source.DataSet := AData;
  AData.Open;
  Grid.DataSource := Source;
  Form.FocusControl(Grid);
  TestEvents(Edit);

  GoTo_(5, 'nome');
  Press(VK_F2);
  Check('F2 abre a célula', Grid.Editing);
  Check('abrir não mexe na tabela', AData.State = dsBrowse);
  Paint;
  Press(VK_ESCAPE);
  Check('Esc fecha', not Grid.Editing);
  Check('e o foco volta', (Form as ILMXHost).Focused = Grid);

  Press(VK_RETURN);
  TypeText('José ' + Grin);
  Check('digitar põe a tabela em edição', AData.State = dsEdit);
  SavePng('grade-editando-' + AName + '.png');
  Press(VK_RETURN);
  Check('Enter fecha', not Grid.Editing);
  Check('e passa o texto', 'José ' + Grin, Value('nome'));
  Paint;
  Check('a linha ainda não foi gravada', AData.State = dsEdit);
  Press(VK_DOWN);
  Check('descer grava a linha', AData.State = dsBrowse);
  Check('e anda uma', 6, Id);
  Press(VK_UP);
  Check('o texto ficou', 'José ' + Grin, Value('nome'));

  TypeText('Maria');
  Press(VK_DOWN);
  Check('digitar abre, e descer grava', 6, Id);
  Press(VK_UP);
  Check('o texto digitado direto', 'Maria', Value('nome'));
  TypeText('Errado');
  Press(VK_ESCAPE);
  Press(VK_ESCAPE);
  Check('Esc duas vezes desfaz a linha', AData.State = dsBrowse);
  Check('e o texto volta', 'Maria', Value('nome'));

  TypeText('Ana');
  AData.Next;
  AData.Prior;
  Check('andar por código também grava', 'Ana', Value('nome'));
  Check('e fecha a célula', not Grid.Editing);
  TypeText('Bia');
  AData.Cancel;
  Check('cancelar por código fecha', not Grid.Editing);
  Check('e não grava', 'Ana', Value('nome'));
  TypeText('Caio');
  Wheel(-120);
  Wheel(120);
  AData.Locate('id', 5, []);
  Check('a roda grava', 'Caio', Value('nome'));
  Press(VK_F2);
  Press(VK_TAB);
  Check('Tab vai para a outra coluna', 'saldo', Grid.SelectedField.FieldName);
  Check('já aberta', Grid.Editing);
  TypeText('x');
  Check('letra não entra em número', AData.State = dsBrowse);
  TypeText('12' + DefaultFormatSettings.DecimalSeparator + '5');
  Form.FocusControl(Edit);
  Check('sair da grade fecha a célula', not Grid.Editing);
  Check('e o foco vai', (Form as ILMXHost).Focused = Edit);
  Check('com o valor', Abs(AData.FieldByName('saldo').AsFloat - 12.5) < 0.001);
  AData.Post;
  Press(VK_TAB);

  Form.FocusControl(Grid);
  GoTo_(5, 'saldo');
  TypeText('--');
  Press(VK_DOWN);
  Check('valor errado segura na célula', Grid.Editing);
  Check('e na linha', 5, Id);
  Click(50, 345);
  Check('clicar fora também não sai', (Form as ILMXHost).Focused <> Edit);
  Press(VK_ESCAPE);
  Press(VK_ESCAPE);
  Check('Esc desfaz o valor errado', Abs(AData.FieldByName('saldo').AsFloat - 12.5) < 0.001);
  Press(VK_F2);
  Press(VK_DELETE);
  Press(VK_RETURN);
  Check('número vazio é nulo', AData.FieldByName('saldo').IsNull);
  AData.Post;

  GoTo_(5, 'ativo');
  Check('marcado', AData.FieldByName('ativo').AsBoolean);
  TypeText(' ');
  Check('espaço desmarca', not AData.FieldByName('ativo').AsBoolean);
  Check('sem abrir a célula', not Grid.Editing);
  Press(VK_DOWN);
  Press(VK_UP);
  Check('e fica gravado', not AData.FieldByName('ativo').AsBoolean);
  GoTo_(3, 'ativo');
  TypeText(' ');
  Check('nulo passa a marcado', AData.FieldByName('ativo').AsBoolean);
  AData.Post;

  GoTo_(5, 'obs');
  Press(VK_F2);
  Check('texto com várias linhas não abre', not Grid.Editing);

  AData.First;
  GoTo_(5, 'nome');
  Count := AData.RecordCount;
  Press(VK_INSERT);
  Check('Insert põe uma linha', AData.State = dsInsert);
  Paint;
  Press(VK_DOWN);
  Check('vazia, ela some', AData.State = dsBrowse);
  Check('e volta para a de baixo', 5, Id);
  Check('sem gravar nada', Count, AData.RecordCount);
  Press(VK_INSERT);
  Grid.SelectedColumn := 0;
  TypeText('9001');
  Check('o número automático não se digita', (AData.FieldByName('id').DataType = ftAutoInc)
    <> Grid.Editing);
  // No PostgreSQL ele é um inteiro comum, e quem recusa é o banco
  if Grid.Editing then
    Press(VK_ESCAPE);
  Press(VK_RIGHT);
  TypeText('Nova');
  Press(VK_TAB);
  TypeText('7');
  Press(VK_UP);
  Check('a linha nova foi gravada', AData.State = dsBrowse);
  Check('e conta', Count + 1, AData.RecordCount);
  Check('com o nome', AData.Locate('nome', 'Nova', []));
  Check('e o saldo', 7, AData.FieldByName('saldo').AsInteger);

  Grid.ReadOnly := True;
  Press(VK_F2);
  TypeText('z');
  Press(VK_INSERT);
  DeleteAnswering(IDYES);
  Check('somente leitura não muda nada', (AData.State = dsBrowse) and not Grid.Editing);
  Check('nem pergunta', 0, Asked);
  Grid.ReadOnly := False;
  DeleteAnswering(IDNO);
  Check('Ctrl+Delete pergunta', 1, Asked);
  Check('Não deixa a linha', Count + 1, AData.RecordCount);
  DeleteAnswering(IDYES);
  Check('perguntou de novo', 2, Asked);
  Check('Sim exclui', Count, AData.RecordCount);
  Asked := 0;
  Press(VK_INSERT);
  Press(VK_DELETE, True);
  Check('linha nova sai sem perguntar', Count, AData.RecordCount);

  GoTo_(5, 'nome');
  Source.AutoEdit := False;
  TypeText('z');
  Check('sem AutoEdit não abre', not Grid.Editing);
  Source.AutoEdit := True;
  AData.FieldByName('nome').ReadOnly := True;
  TypeText('z');
  Check('campo só de leitura não abre', not Grid.Editing);
  AData.FieldByName('nome').ReadOnly := False;
  Press(VK_F2);
  TypeText(StringOfChar('a', 60));
  Press(VK_RETURN);
  Check('o tamanho do campo limita', 40, Length(Value('nome')));
  AData.Cancel;

  Grid.Columns.Add.FieldName := 'nome';
  Grid.Columns[0].ReadOnly := True;
  TypeText('z');
  Check('coluna só de leitura não abre', not Grid.Editing);
  Grid.Columns[0].ReadOnly := False;
  Grid.Columns.Add.FieldName := 'ativo';
  Grid.Columns[1].Width := 60;
  Grid.Columns[0].Width := 120;
  AData.First;
  Count := Ord(AData.FieldByName('ativo').AsBoolean);
  Click(1 + 120 + 30, Header + 13);
  Check('clicar na caixa muda', 1 - Count, Ord(AData.FieldByName('ativo').AsBoolean));
  Click(1 + 120 + 6, Header + 13);
  Check('ao lado dela, não', 1 - Count, Ord(AData.FieldByName('ativo').AsBoolean));
  AData.Cancel;

  // Fechar e apagar com a célula aberta
  Grid.SelectedColumn := 0;
  TypeText('abc');
  AData.Close;
  Check('fechar a tabela fecha a célula', not Grid.Editing);
  Paint;
  AData.Open;
  TypeText('abc');
  Grid.Free;
  Check('apagar a grade solta o foco', (Form as ILMXHost).Focused = nil);
  AData.Cancel;
  Press(VK_DOWN);
  Click(50, 345);
  Edit.Free;
  Source.Free;
  Paint;
end;

type
  TGridEvents = class
    Log: String;
    Focused, Selected: Integer;
    Red: Boolean;
    procedure Title(Column: TLMXColumn);
    procedure Cell(Column: TLMXColumn);
    procedure Draw(Sender: TObject; const Canvas: ILMXCanvas; const Rect: TLMXRect; DataCol: Integer;
      Column: TLMXColumn; State: TGridDrawState);
  end;

{ Ordenar fecha e abre a tabela, e a coluna tem que continuar valendo }
procedure TGridEvents.Title(Column: TLMXColumn);
begin
  Query.Close;
  Query.Open;
  Log := Log + 'titulo ' + Column.FieldName + ' ';
end;

procedure TGridEvents.Cell(Column: TLMXColumn);
begin
  Log := Log + Column.FieldName + '=' + Column.Field.AsString + ' ';
end;

procedure TGridEvents.Draw(Sender: TObject; const Canvas: ILMXCanvas; const Rect: TLMXRect;
  DataCol: Integer; Column: TLMXColumn; State: TGridDrawState);
begin
  Inc(Selected, Ord(gdSelected in State));
  Inc(Focused, Ord(gdFocused in State));
  if Red and (Column.FieldName = 'id') and (Column.Field.AsInteger = 2) then
    TLMXDBGrid(Sender).DefaultDrawColumnCell(Canvas, Rect, DataCol, Column, State, clRed, clWhite);
end;

{ A cor em um ponto da grade }
function Dot(AX, AY: Integer): Integer;
begin
  Paint;
  Result := (PDWord(Form.Bits) + Round((Grid.Top + AY) * Form.Scale) * Form.PixelWidth
    + Round((Grid.Left + AX) * Form.Scale))^ and $FFFFFF;
end;

function Ink(ALeft, ATop, ARight, ABottom: Integer): Boolean;
begin
  Paint;
  Result := HasInk(ALeft, ATop, ARight, ABottom);
end;

procedure TestOptions;
var
  Old: TDataSet;
  Events: TGridEvents;
  Usual: TDBGridOptions;
  Lfm: TStringStream;
  Stream: TMemoryStream;
  Other: TLMXDBGrid;
  Before, Rows, Tall: Integer;
begin
  Tall := Grid.Height;
  Grid.Height := 300;
  Old := Source.DataSet;
  Source.DataSet := Query;
  Query.Open;
  Query.First;
  Events := TGridEvents.Create;
  Usual := Grid.Options;
  Form.FocusControl(Grid);

  Grid.OnTitleClick := @Events.Title;
  Grid.OnCellClick := @Events.Cell;
  Click(20, 10);
  Check('OnTitleClick, com a tabela aberta de novo', 'titulo id ', Events.Log);
  Events.Log := '';
  Click(20, Header + Row + 5);
  Check('OnCellClick, na linha clicada', 'id=2 ', Events.Log);
  Events.Log := '';
  Drag(20, 10, 200, 10);
  Check('soltar em outro título não é um clique', '', Events.Log);
  Check('e sem dgColumnMove a coluna fica', 'id', Query.Fields[0].FieldName);

  Query.First;
  Press(VK_DOWN);
  Press(VK_DOWN);
  Grid.OnDrawColumnCell := @Events.Draw;
  Events.Selected := 0;
  Events.Focused := 0;
  Paint;
  Check('gdFocused em uma célula só', 1, Events.Focused);
  Check('gdSelected na linha toda', Events.Selected > 1);
  Events.Red := True;
  Check('DefaultDrawColumnCell com outra cor', $FF0000, Dot(4, Header + Row + 3));
  Check('só na linha pedida', $FFFFFF, Dot(4, Header + 3));
  Check('desenhar não muda o registro', 3, Id);
  Events.Red := False;
  Grid.DefaultDrawing := False;
  Check('sem DefaultDrawing não há texto', not Ink(2, Header + 4, 82, Header + 20));
  Grid.DefaultDrawing := True;
  Grid.OnDrawColumnCell := nil;

  Query.First;
  Rows := Grid.VisibleRows;
  Grid.Options := Usual - [dgTitles];
  Check('sem títulos cabem mais linhas', Grid.VisibleRows > Rows);
  Click(20, Row + 5);
  Check('e a primeira fica em cima', 2, Id);
  Grid.Options := Usual + [dgIndicator];
  Click(10, Header + 5);
  Check('clicar no indicador escolhe a linha', 1, Id);
  Check('o sinal da linha atual', Ink(3, Header + 4, 18, Header + 22));
  Check('e só dela', not Ink(3, Header + Row + 4, 18, Header + Row + 22));
  Grid.DefaultRowHeight := 40;
  Check('DefaultRowHeight', (300 - 1 - Header - 12) div 40, Grid.VisibleRows);
  Click(40, Header + 45);
  Check('o clique acompanha', 2, Id);
  Grid.DefaultRowHeight := 0;

  Grid.Options := Usual + [dgRowSelect];
  Press(VK_F2);
  Check('dgRowSelect não abre a célula', not Grid.Editing);
  Check('e o Enter fica para o botão Default', not Grid.WantsKey(lkEnter));
  Grid.Options := Usual - [dgEditing];
  Press(VK_F2);
  Check('nem sem dgEditing', not Grid.Editing);
  Grid.Options := Usual - [dgAlwaysShowSelection];
  Check('com o foco, a seleção aparece', RowColor(1) <> $FFFFFF);
  Form.FocusControl(nil);
  Check('sem ele, não', $FFFFFF, RowColor(1));
  Form.FocusControl(Grid);

  Grid.Options := Usual + [dgTabs];
  Query.First;
  Grid.SelectedColumn := 4;
  Press(VK_TAB);
  Check('dgTabs anda nas células', 5, Grid.SelectedColumn);
  Press(VK_TAB);
  Check('e vai para a linha de baixo', '2 0', IntToStr(Id) + ' ' + IntToStr(Grid.SelectedColumn));
  Check('para trás também', Grid.KeyTab(True) and (Id = 1) and (Grid.SelectedColumn = 5));
  Grid.SelectedColumn := 0;
  Check('no começo sai da grade', not Grid.KeyTab(True));
  Query.Last;
  Grid.SelectedColumn := 5;
  Check('e no fim', not Grid.KeyTab(False));
  Query.First;

  Grid.SelectedColumn := 0;
  Grid.Options := Usual + [dgColumnMove];
  Drag(20, 10, 200, 10);
  Check('dgColumnMove nos campos', 'nome id', Query.Fields[0].FieldName + ' ' + Query.Fields[1].FieldName);
  Query.Fields[1].Index := 0;
  Grid.Columns.Add.FieldName := 'id';
  Grid.Columns.Add.FieldName := 'nome';
  Grid.Columns.Add.FieldName := 'saldo';
  Grid.Columns[0].Width := 80;
  Grid.Columns[1].Width := 200;
  Grid.Columns[2].Width := 100;
  Drag(20, 10, 330, 10);
  Check('e nas colunas', 'nome saldo id', Grid.Columns[0].FieldName + ' ' + Grid.Columns[1].FieldName + ' '
    + Grid.Columns[2].FieldName);
  Grid.Columns[2].Index := 0;

  Check('o alinhamento é o do campo', Grid.Columns[0].Alignment = taRightJustify);
  Check('o número à direita', not Ink(4, Header + Row + 4, 50, Header + Row + 20));
  Grid.Columns[0].Alignment := taLeftJustify;
  Check('ou o escolhido', Ink(4, Header + Row + 4, 30, Header + Row + 20));
  Grid.Columns[1].Color := clYellow;
  Check('a cor da coluna', $FFFF00, Dot(84, Header + Row + 3));
  Check('só dela', $FFFFFF, Dot(40, Header + Row + 3));
  Check('a seleção por cima', Dot(84, Header + 3) <> $FFFF00);
  Rows := Grid.VisibleRows;
  Grid.Columns[1].Font.Size := 24;
  Check('uma fonte maior aumenta as linhas', Grid.VisibleRows < Rows);
  Grid.Columns[1].Font.Size := 0;
  Check('e volta', Rows, Grid.VisibleRows);
  Grid.Columns[1].Font.Color := clRed;
  Grid.Columns[1].Font.Style := [fsBold];
  SavePng('grade-opcoes.png');
  Grid.Columns[2].Visible := False;
  Check('Visible', 2, Grid.ShownColumns);

  Stream := TMemoryStream.Create;
  Lfm := TStringStream.Create('');
  Other := TLMXDBGrid.Create(nil);
  Stream.WriteComponent(Grid);
  Stream.Position := 0;
  Stream.ReadComponent(Other);
  Check('gravar e ler', (Other.Options = Grid.Options) and (Other.Columns[1].Color = clYellow)
    and (Other.Columns[1].Font.Color = clRed) and not Other.Columns[2].Visible
    and (Other.Columns[0].Alignment = taLeftJustify));
  Stream.Position := 0;
  ObjectBinaryToText(Stream, Lfm);
  Before := Pos('Alignment', Lfm.DataString);
  Check('só o alinhamento escolhido é gravado', (Before > 0)
    and (Pos('Alignment', Lfm.DataString, Before + 1) = 0));
  Other.Free;
  Lfm.Free;
  Stream.Free;
  // Um formulário de antes tem a propriedade solta
  Lfm := TStringStream.Create('object G: TLMXDBGrid'#10'  ConfirmDelete = False'#10'end'#10);
  Stream := TMemoryStream.Create;
  ObjectTextToBinary(Lfm, Stream);
  Stream.Position := 0;
  Other := TLMXDBGrid.Create(nil);
  Stream.ReadComponent(Other);
  Check('ConfirmDelete de antes vai para Options', Other.Options = DefaultGridOptions - [dgConfirmDelete]);
  Other.Free;
  Lfm.Free;
  Stream.Free;

  Grid.Columns.Clear;
  Grid.Options := Usual;
  Grid.OnTitleClick := nil;
  Grid.OnCellClick := nil;
  Events.Free;
  Grid.Height := Tall;
  Query.First;
  Source.DataSet := Old;
end;

procedure TestEditing;
var
  Memory: TCDMemTable;
begin
  Grid.Free;
  Source.Free;
  Query.Close;
  TestEdit(Query, 'consulta');
  Check('no banco: o nome', 'Caio', Stored('select nome from cliente where id = 5'));
  Check('no banco: o saldo nulo', '', Stored('select saldo from cliente where id = 5'));
  Check('no banco: as linhas', '500', Stored('select count(*) from cliente'));
  Query.Close;
  Connection.Execute('update cliente set ativo = true where id = 5');
  Connection.Execute('update cliente set ativo = null where id = 3');
  Memory := TCDMemTable.Create(Form);
  Query.Open;
  Memory.CopyFrom(Query);
  Query.Close;
  TestEdit(Memory, 'memoria');
  Source := TDataSource.Create(Form);
  Grid := TLMXDBGrid.Create(Form);
  Grid.Parent := Form;
  Grid.DataSource := Source;
end;

{ A chave "generated always" e uma coluna que um gatilho preenche a cada mudança }
procedure TestPostgreSQL;
var
  Parts: TStringArray;
  Server: TCDConnection;
  Data: TCDTable;
begin
  Parts := GetEnvironmentVariable('PASCRAFT_PG').Split([';']);
  if Length(Parts) < 6 then
  begin
    WriteLn('PASCRAFT_PG não existe: a grade não foi testada no PostgreSQL');
    Exit;
  end;
  Grid.Free;
  Source.Free;
  Server := TCDConnection.Create(Form);
  Server.Database := dkPostgreSQL;
  Server.HostName := Parts[0];
  Server.Port := StrToInt(Parts[1]);
  Server.DatabaseName := Parts[2];
  Server.UserName := Parts[3];
  Server.Password := Parts[4];
  Server.Server.LibraryFile := Parts[5];
  Server.Execute('drop table if exists lmx_cliente');
  Server.Execute('create table lmx_cliente (id integer generated always as identity primary key, '
    + 'nome varchar(40), saldo numeric(10,2), ativo boolean default true, obs text, '
    + 'editado_em timestamp, maiusculo text generated always as (upper(nome)) stored)');
  Server.Execute('create or replace function lmx_editado() returns trigger as $$ begin '
    + 'new.editado_em = clock_timestamp(); return new; end $$ language plpgsql');
  Server.Execute('create trigger lmx_t before insert or update on lmx_cliente for each row '
    + 'execute procedure lmx_editado()');
  Server.Execute('insert into lmx_cliente (nome, saldo, ativo, obs) select ''Cliente '' || n, n, '
    + 'true, ''uma'' || chr(10) || ''duas'' from generate_series(1, 50) n');
  Server.Execute('update lmx_cliente set ativo = null where id = 3');
  Data := TCDTable.Create(Form);
  Data.Connection := Server;
  Data.TableName := 'lmx_cliente';
  TestEdit(Data, 'postgresql');
  Server.Execute('drop table lmx_cliente');
  Server.Execute('drop function lmx_editado()');
  Source := TDataSource.Create(Form);
  Grid := TLMXDBGrid.Create(Form);
  Grid.Parent := Form;
  Grid.DataSource := Source;
end;

procedure TestStream;
var
  Stream: TMemoryStream;
  Other: TLMXDBGrid;
begin
  Grid.Columns.Add.FieldName := 'nome';
  Grid.Columns[0].Title := 'Ação';
  Grid.Columns[0].Width := 90;
  Grid.Columns[0].ReadOnly := True;
  Stream := TMemoryStream.Create;
  Other := TLMXDBGrid.Create(nil);
  try
    Stream.WriteComponent(Grid);
    Stream.Position := 0;
    Stream.ReadComponent(Other);
    Check('gravar e ler as colunas', 'nome Ação 90 True', Other.Columns[0].FieldName + ' '
      + Other.Columns[0].Title + ' ' + IntToStr(Other.Columns[0].Width) + ' '
      + BoolToStr(Other.Columns[0].ReadOnly, True));
    Check('a tela tem as colunas lidas', 1, Other.ShownColumns);
  finally
    Other.Free;
    Stream.Free;
  end;
end;

begin
  SetConsoleOutputCP(CP_UTF8);
  SetTextCodePage(Output, CP_UTF8);
  Form := TLMXForm.Create(nil);
  try
    Form.SetBounds(-3000, 0, 580, 420);
    Form.Show;
    try
      TestText;
      CreateData;
      TestGrid;
      TestColors;
      TestOptions;
      TestEditing;
      TestPostgreSQL;
      TestStream;
    except
      on E: Exception do
      begin
        Inc(Failures);
        WriteLn('ERRO ', E.ClassName, ': ', E.Message);
        DumpExceptionBackTrace(Output);
      end;
    end;
  finally
    Form.Free;
  end;
  WriteLn(Failures, ' falha(s)');
  Halt(Ord(Failures > 0));
end.
