program LmxGridTest;

{$mode objfpc}{$H+}
{$apptype console}
{$R LmxDemo.rc}

{
  Confere a grade e o texto do LMX em uma janela fora da tela, e grava em PNG o que apareceu.
  Uso: LmxGridTest pasta. Usa o SQLite do Windows, na memória.
}

uses
  Windows, Messages, SysUtils, Classes, Math, DB, FPImage, FPWritePNG, CraftDAC.DB,
  CraftDAC.MemTable, LmxCanvas, LmxCanvasSkia, LmxControls, LmxForms, LmxDBGrid;

const
  Grin = #$F0#$9F#$98#$80;
  Header = 31; // a borda e o título
  Row = 26;

var
  Form: TLmxForm;
  Grid: TLmxDBGrid;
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
  Form.PaintTree((Form as ILmxHost).Measure);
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
  Canvas: ILmxCanvas;
  Font: TLmxFont;
  Text: String;
  Room: Integer;
  Fits: Boolean;
  I: Integer;
begin
  Canvas := (Form as ILmxHost).Measure;
  Font := LmxFont('Segoe UI', 12);
  Check('texto que cabe fica igual', 'João', LmxFitText(Canvas, 'João', Font, 100));
  Check('quebra de linha vira um espaço', 'um dois', LmxFitText(Canvas, 'um'#13#10'dois', Font, 100));
  Check('sem espaço nem para o sinal', '', LmxFitText(Canvas, 'João', Font, 3));
  Check('vazio', '', LmxFitText(Canvas, '', Font, 50));
  Text := LmxFitText(Canvas, 'Conceição da Conceição', Font, 70);
  Check('cortado termina com o sinal', #$E2#$80#$A6, Copy(Text, Length(Text) - 2, 3));
  Fits := True;
  for Room := 0 to 200 do
  begin
    Text := LmxFitText(Canvas, 'Ação ' + Grin + 'é' + Grin + ' coração' + #$CC#$81 + ' fim', Font, Room);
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
  Text := LmxFitText(Canvas, Text, Font, 200);
  Check('um texto de 5 MB não demora', GetTickCount64 - I < 200);
  Check('byte inválido não trava', LmxFitText(Canvas, 'a'#$FF#$C3, Font, 200) <> '');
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
  Source := TDataSource.Create(Form);
  Source.DataSet := Query;
end;

function Id: Integer;
begin
  Result := Source.DataSet.FieldByName('id').AsInteger;
end;

procedure TestGrid;
var
  Column: TLmxColumn;
  I, Width: Integer;
  Start: QWord;
begin
  Grid := TLmxDBGrid.Create(Form);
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
  Check('texto longo inteiro', 'Observação', Copy(LmxFieldText(Grid.SelectedField), 1, 12));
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
  Check('a borda mostra a seta de largura', Grid.CursorAt(121, 15) = lcSizeWE);
  Check('fora dela, a comum', Grid.CursorAt(60, 15) = lcArrow);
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

procedure TestStream;
var
  Stream: TMemoryStream;
  Other: TLmxDBGrid;
begin
  Grid.Columns.Add.FieldName := 'nome';
  Grid.Columns[0].Title := 'Ação';
  Grid.Columns[0].Width := 90;
  Grid.Columns[0].ReadOnly := True;
  Stream := TMemoryStream.Create;
  Other := TLmxDBGrid.Create(nil);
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
  Form := TLmxForm.Create(nil);
  try
    Form.SetBounds(-3000, 0, 580, 420);
    Form.Show;
    try
      TestText;
      CreateData;
      TestGrid;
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
