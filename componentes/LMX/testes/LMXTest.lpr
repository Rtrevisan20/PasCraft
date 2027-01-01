program LMXTest;

{$mode objfpc}{$H+}
{$apptype console}
{$R LMXDemo.rc}

{
  Confere a janela de demonstração sozinho: digita com as teclas de acento do teclado ABNT2,
  copia, cola, clica, e grava em PNG o que apareceu em 100% e em 150%.
  Uso: LMXTest pasta. As mensagens vão só para a janela dele, sem mexer no resto do Windows.
}

uses
  Windows, Messages, SysUtils, Classes, FPImage, FPWritePNG,
  LMX.Canvas, LMX.Skia.Canvas, LMX.Controls, LMX.ExtCtrls, LMX.StdCtrls, LMX.Forms, LMXDemoForm;

const
  Abnt2 = '00010416';

var
  Form: TDemoForm;
  Failures: Integer = 0;

procedure Pump;
var
  Message: TMsg;
  I: Integer;
begin
  // Com limite: o relógio do cursor nunca deixa a fila vazia para sempre
  for I := 1 to 200 do
  begin
    if not PeekMessageW(@Message, 0, 0, 0, PM_REMOVE) then
      Exit;
    TranslateMessage(Message);
    DispatchMessageW(Message);
  end;
end;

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

procedure Press(AKey: Word; AShift: Boolean = False; AControl: Boolean = False);
var
  State: TKeyboardState;
  Scan: LPARAM;
begin
  FillChar(State, SizeOf(State), 0);
  if AShift then
    State[VK_SHIFT] := $80;
  if AControl then
    State[VK_CONTROL] := $80;
  SetKeyboardState(State);
  Scan := LPARAM(MapVirtualKeyEx(AKey, 0, GetKeyboardLayout(0))) shl 16 or 1;
  PostMessageW(Form.Handle, WM_KEYDOWN, AKey, Scan);
  Pump;
  PostMessageW(Form.Handle, WM_KEYUP, AKey, Scan or LPARAM($C0000000));
  Pump;
  FillChar(State, SizeOf(State), 0);
  SetKeyboardState(State);
end;

{ A tecla que dá este sinal no teclado atual, e depois a letra }
procedure Accent(ASign, ALetter: WideChar);
var
  Code: SmallInt;
begin
  Code := VkKeyScanExW(ASign, GetKeyboardLayout(0));
  Press(Lo(Word(Code)), Hi(Word(Code)) and 1 <> 0);
  Code := VkKeyScanExW(ALetter, GetKeyboardLayout(0));
  Press(Lo(Word(Code)), Hi(Word(Code)) and 1 <> 0);
end;

procedure SavePng(const AFile: String);
var
  Image: TFPMemoryImage;
  Writer: TFPWriterPNG;
  X, Y: Integer;
  P: PByte;
begin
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
    Image.SaveToFile(AFile, Writer);
  finally
    Writer.Free;
    Image.Free;
  end;
end;

procedure Shot(ADpi: Integer; const AFile: String);
var
  Frame: TRect;
begin
  GetWindowRect(Form.Handle, Frame);
  // É o que o Windows manda quando a janela vai para uma tela com outra escala
  SendMessageW(Form.Handle, WM_DPICHANGED, WPARAM(ADpi or ADpi shl 16), LPARAM(@Frame));
  UpdateWindow(Form.Handle);
  WriteLn(Format('%d%%: %dx%d pontos, %.2f ms para desenhar', [Round(Form.Scale * 100),
    Form.PixelWidth, Form.PixelHeight, Form.FrameMs]));
  SavePng(IncludeTrailingPathDelimiter(ParamStr(1)) + AFile);
end;

procedure ClickAt(AControl: TLMXControl);
var
  X, Y: Integer;
  Up: TLMXControl;
begin
  X := AControl.Width div 2;
  Y := AControl.Height div 2;
  Up := AControl;
  while (Up <> nil) and (Up <> Form) do
  begin
    Inc(X, Up.Left);
    Inc(Y, Up.Top);
    Up := Up.Parent;
  end;
  X := Round(X * Form.Scale);
  Y := Round(Y * Form.Scale);
  SendMessageW(Form.Handle, WM_LBUTTONDOWN, MK_LBUTTON, LPARAM(Y shl 16 or X));
  SendMessageW(Form.Handle, WM_LBUTTONUP, 0, LPARAM(Y shl 16 or X));
  Pump;
end;

procedure TypeAccents(const AName: String);
var
  Cedilla: SmallInt;
  Acute, Umlaut: WideChar;
begin
  // O internacional usa a aspa simples como acento agudo
  Acute := '´';
  Umlaut := '¨';
  if Hi(Word(VkKeyScanExW(Acute, GetKeyboardLayout(0)))) <> 0 then
  begin
    Acute := '''';
    Umlaut := '"';
  end;
  Form.EditName.Text := '';
  Form.FocusControl(Form.EditName);
  Accent('~', 'a');
  Accent(Acute, 'e');
  Accent('^', 'o');
  Accent('`', 'a');
  Accent(Umlaut, 'u');
  Cedilla := VkKeyScanExW('ç', GetKeyboardLayout(0));
  if Hi(Word(Cedilla)) = 0 then
    Press(Lo(Word(Cedilla)))
  else
    // No teclado internacional o ç sai do acento agudo com o c
    Accent('''', 'c');
  Accent('~', 'O');
  Check(AName, 'ãéôàüçÕ', Form.EditName.Text);
end;

procedure TypeAndCheck;
var
  Layouts: array[0..31] of HKL;
  Layout: HKL;
  I, Count: Integer;
  Had: Boolean;
  Before: UnicodeString;
begin
  TypeAccents('acentos no teclado do usuário');
  Count := GetKeyboardLayoutList(Length(Layouts), Layouts);
  Layout := LoadKeyboardLayout(Abnt2, KLF_NOTELLSHELL);
  Had := False;
  for I := 0 to Count - 1 do
    Had := Had or (Layouts[I] = Layout);
  ActivateKeyboardLayout(Layout, 0);
  WriteLn('escala da tela: ', Round(Form.Scale * 100), '%   teclado: ',
    IntToHex(PtrUInt(Layout) and $FFFFFFFF, 8), '   já instalado: ', Had);

  TypeAccents('acentos no ABNT2');

  Press(VK_BACK);
  Press(VK_LEFT);
  Press(VK_LEFT, True);
  Check('seleção', 'ü', UTF8Encode(Form.EditName.Selected));
  Press(VK_DELETE);
  Check('apagar', 'ãéôàç', Form.EditName.Text);

  // Área de transferência: guarda o texto que o usuário tinha e devolve no fim
  Before := (Form as ILMXHost).PasteText;
  Press(Ord('A'), False, True);
  Press(Ord('X'), False, True);
  Check('recortar', '', Form.EditName.Text);
  Press(Ord('V'), False, True);
  Press(Ord('V'), False, True);
  Check('colar', 'ãéôàçãéôàç', Form.EditName.Text);
  if Before <> '' then
    (Form as ILMXHost).CopyText(Before);

  Form.EditName.Text := '';
  // Um símbolo de duas partes entra e sai inteiro
  SendMessageW(Form.Handle, WM_CHAR, $D83D, 1);
  SendMessageW(Form.Handle, WM_CHAR, $DE00, 1);
  Check('símbolo de duas partes', #$F0#$9F#$98#$80, Form.EditName.Text);
  Press(VK_BACK);
  Check('apagar o símbolo', '', Form.EditName.Text);
  if not Had then
    UnloadKeyboardLayout(Layout);

  Form.EditName.Text := 'João Conceição';
  ClickAt(Form.ButtonOk);
  Check('clique no botão', 'Olá, João Conceição!', Form.LabelResult.Caption);
end;

begin
  SetConsoleOutputCP(CP_UTF8);
  SetTextCodePage(Output, CP_UTF8);
  Form := TDemoForm.Create(nil);
  try
    Form.Show;
    Pump;
    TypeAndCheck;
    Shot(96, 'texto-100.png');
    Shot(144, 'texto-150.png');
    ClickAt(Form.EditName);
    Check('clique em 150% põe o cursor no fim', '14', IntToStr(Form.EditName.Caret));
    Shot(144, 'campo-150.png');
  finally
    Form.Free;
  end;
  WriteLn(Failures, ' falha(s)');
  Halt(Ord(Failures > 0));
end.
