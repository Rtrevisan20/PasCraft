program LMXLinuxTest;

{$mode objfpc}{$H+}
{$R-}

{
  A janela do LMX no Linux. O mouse e as teclas vêm de uma segunda conexão com o servidor
  gráfico, e a imagem conferida é a que ele mostra. Uso: LMXLinuxTest [pasta das imagens]
}

uses
  BaseUnix, Classes, SysUtils, Types, LMX.Graphics, LMX.Controls, LMX.StdCtrls, LMX.ExtCtrls,
  LMX.Platform, LMX.Platform.Linux, LMX.X11, LMX.Keys, LMX.Forms;

type
  TProbe = class
    Clicks, Doubles, Wheels, Shown, Closed, Enters, Actives: Integer;
    Keys, Pressed: String;
    Answer: Integer;
    procedure Click(Sender: TObject);
    procedure DblClick(Sender: TObject);
    procedure Wheel(Sender: TObject; Shift: TShiftState; WheelDelta: Integer; MousePos: TPoint;
      var Handled: Boolean);
    procedure KeyDown(Sender: TObject; var Key: Word; Shift: TShiftState);
    procedure KeyPress(Sender: TObject; var Key: Char);
    procedure Show(Sender: TObject);
    procedure Close(Sender: TObject; var CloseAction: TCloseAction);
    procedure Fail(Sender: TObject);
    procedure Active(Sender: TObject);
  end;

var
  Form, Second: TLMXForm;
  Edit: TLMXEdit;
  Button: TLMXButton;
  Hinted: TLMXLabel;
  Probe: TProbe;
  Other: TX11;
  Failures: Integer = 0;
  Codes: array of Cardinal;
  CodeWidth: Integer;

procedure TProbe.Click(Sender: TObject); begin Inc(Clicks); end;
procedure TProbe.DblClick(Sender: TObject); begin Inc(Doubles); end;
procedure TProbe.Show(Sender: TObject); begin Inc(Shown); end;
procedure TProbe.Active(Sender: TObject); begin Inc(Actives); end;
procedure TProbe.Fail(Sender: TObject); begin raise Exception.Create('Um erro de propósito, com acentuação'); end;

procedure TProbe.Wheel(Sender: TObject; Shift: TShiftState; WheelDelta: Integer; MousePos: TPoint;
  var Handled: Boolean);
begin
  Inc(Wheels, WheelDelta);
end;

procedure TProbe.KeyDown(Sender: TObject; var Key: Word; Shift: TShiftState);
begin
  Keys := Keys + IntToStr(Key) + ' ';
end;

procedure TProbe.KeyPress(Sender: TObject; var Key: Char);
begin
  Pressed := Pressed + IntToStr(Ord(Key)) + ' ';
end;

procedure TProbe.Close(Sender: TObject; var CloseAction: TCloseAction);
begin
  Inc(Closed);
end;

procedure Check(AOk: Boolean; const AWhat: String);
begin
  if AOk then
    WriteLn('ok     ', AWhat)
  else
  begin
    WriteLn('FALHOU ', AWhat);
    Inc(Failures);
  end;
  Flush(Output);
end;

{ Atende os eventos por um tempo. Falso: o programa terminou }
function Run(ATime: Integer): Boolean;
var
  Limit: QWord;
begin
  Limit := GetTickCount64 + ATime;
  Result := True;
  while Result and (GetTickCount64 < Limit) do
    Result := LMXPlatform.NextEvent;
end;

{ Os eventos do teclado e do mouse têm o mesmo formato }
procedure Send(AWindow: PtrUInt; ACode, ADetail: Byte; AState, AX, AY: Integer; ATime: Cardinal);
begin
  Other.Start(xSendEvent);
  Other.Put32(AWindow);
  Other.Put32(0);
  Other.Put8(ACode);
  Other.Put8(ADetail);
  Other.Put16(0);
  Other.Put32(ATime);
  Other.Put32(Other.Root);
  Other.Put32(AWindow);
  Other.Put32(0);
  Other.Put16(AX);
  Other.Put16(AY);
  Other.Put16(AX);
  Other.Put16(AY);
  Other.Put16(AState);
  Other.Put16(1);
  Other.Finish;
  Other.Flush;
end;

var
  Clock: Cardinal = 100000;

{ A tecla que tem o símbolo, na primeira ou na segunda posição }
procedure Press(AWindow: PtrUInt; ASymbol: Cardinal; AState: Integer = 0);
var
  I, Code: Integer;
begin
  Code := 0;
  for I := 0 to High(Codes) do
    if (Codes[I] = ASymbol) and (I mod CodeWidth < 2) then
    begin
      Code := Other.FirstKey + I div CodeWidth;
      if I mod CodeWidth = 1 then
        AState := AState or 1;
      Break;
    end;
  if Code = 0 then
  begin
    Check(False, 'o teclado tem o símbolo ' + IntToHex(ASymbol, 4));
    Exit;
  end;
  Inc(Clock, 50);
  Send(AWindow, xKeyPress, Code, AState, 1, 1, Clock);
  Inc(Clock, 30);
  Send(AWindow, xKeyRelease, Code, AState, 1, 1, Clock);
end;

procedure TypeText(AWindow: PtrUInt; const AText: String);
var
  C: Char;
begin
  for C in AText do
    Press(AWindow, Ord(C));
end;

procedure Click(AWindow: PtrUInt; AX, AY: Integer; AButton: Integer = 1);
begin
  Inc(Clock, 30);
  Send(AWindow, xMotionNotify, 0, 0, AX, AY, Clock);
  Send(AWindow, xButtonPress, AButton, 0, AX, AY, Clock);
  Inc(Clock, 30);
  Send(AWindow, xButtonRelease, AButton, $80 shl AButton, AX, AY, Clock);
end;

function At_(AControl: TLMXControl; AX, AY: Integer): TPoint;
begin
  Result := Point(Round((AControl.Left + AX) * Form.Scale), Round((AControl.Top + AY) * Form.Scale));
end;

{ A imagem que o servidor mostra }
function Screen(AWindow: PtrUInt; AWidth, AHeight: Integer; out APixels: TBytes): Boolean;
var
  Answer: TX11Event;
begin
  Other.Start(xGetImage, 2);
  Other.Put32(AWindow);
  Other.Put16(0);
  Other.Put16(0);
  Other.Put16(AWidth);
  Other.Put16(AHeight);
  Other.Put32($FFFFFFFF);
  Other.Finish;
  Result := Other.Reply(Answer, APixels) and (Length(APixels) >= AWidth * AHeight * 4);
end;

procedure SaveBmp(const AName: String; const APixels: TBytes; AWidth, AHeight: Integer);
var
  Stream: TFileStream;
  Head: array[0..53] of Byte;

  procedure Put(AAt, AValue: Integer);
  begin
    Move(AValue, Head[AAt], 4);
  end;

begin
  if ParamCount = 0 then
    Exit;
  FillChar(Head, SizeOf(Head), 0);
  Head[0] := Ord('B');
  Head[1] := Ord('M');
  Put(2, 54 + AWidth * AHeight * 4);
  Put(10, 54);
  Put(14, 40);
  Put(18, AWidth);
  Put(22, -AHeight);
  Head[26] := 1;
  Head[28] := 32;
  Stream := TFileStream.Create(ParamStr(1) + '/' + AName, fmCreate);
  Stream.WriteBuffer(Head, 54);
  Stream.WriteBuffer(APixels[0], AWidth * AHeight * 4);
  Stream.Free;
end;

procedure CheckScreen(const AWhat, AFile: String);
var
  Pixels: TBytes;
  I, Bad: Integer;
begin
  // Uma pergunta: quando a resposta chega, o servidor já desenhou o que veio antes
  LMXServer.Atom('UTF8_STRING');
  if not Screen(Form.Handle, Form.PixelWidth, Form.PixelHeight, Pixels) then
  begin
    Check(False, AWhat + ': o servidor não deu a imagem');
    Exit;
  end;
  Bad := 0;
  for I := 0 to Form.PixelWidth * Form.PixelHeight - 1 do
    if PCardinal(@Pixels[I * 4])^ and $FFFFFF <> PCardinal(Form.Bits)[I] and $FFFFFF then
      Inc(Bad);
  Check(Bad = 0, Format('%s: a tela mostra o desenho (%d x %d, %d pontos diferentes)',
    [AWhat, Form.PixelWidth, Form.PixelHeight, Bad]));
  SaveBmp(AFile, Pixels, Form.PixelWidth, Form.PixelHeight);
end;

{ Em outro processo: dá um texto grande, em pedaços, a quem colar }
procedure ServeClipboard(const AText: RawByteString);
var
  X: TX11;
  Id, Clipboard, Utf8, Incr: Cardinal;
  Event, Later: TX11Event;
  At__, Count, Size: Integer;
begin
  X := TX11.Create;
  Clipboard := X.Atom('CLIPBOARD');
  Utf8 := X.Atom('UTF8_STRING');
  Incr := X.Atom('INCR');
  Id := X.NewId;
  X.Start(xCreateWindow, 0);
  X.Put32(Id);
  X.Put32(X.Root);
  X.Put16(0);
  X.Put16(0);
  X.Put16(1);
  X.Put16(1);
  X.Put16(0);
  X.Put16(2);
  X.Put32(0);
  X.Put32(0);
  X.Finish;
  X.Start(xSetSelectionOwner);
  X.Put32(Id);
  X.Put32(Clipboard);
  X.Put32(0);
  X.Finish;
  while X.Next(Event, 6000) do
    if (Event.Bytes[0] and $7F = xSelectionRequest) and (Event.Longs[5] = Utf8) then
    begin
      // Os avisos de quando cada pedaço foi lido
      X.Start(xChangeWindowAttributes);
      X.Put32(Event.Longs[3]);
      X.Put32($800);
      X.Put32($400000);
      X.Finish;
      Size := Length(AText);
      X.SetProperty(Event.Longs[3], Event.Longs[6], Incr, 32, Size, 1);
      X.Start(xSendEvent);
      X.Put32(Event.Longs[3]);
      X.Put32(0);
      X.Put8(xSelectionNotify);
      X.Put8(0);
      X.Put16(0);
      X.Put32(Event.Longs[1]);
      X.Put32(Event.Longs[3]);
      X.Put32(Event.Longs[4]);
      X.Put32(Event.Longs[5]);
      X.Put32(Event.Longs[6]);
      X.Put32(0);
      X.Put32(0);
      X.Finish;
      At__ := 1;
      repeat
        repeat
          if not X.WaitFor(xPropertyNotify, Event.Longs[3], 3000, Later) then
            Exit;
        until (Later.Longs[2] = Event.Longs[6]) and (Later.Bytes[16] = 1);
        Count := Length(AText) - At__ + 1;
        if Count > 100000 then
          Count := 100000;
        X.SetText(Event.Longs[3], Event.Longs[6], Utf8, Copy(AText, At__, Count));
        Inc(At__, Count);
      until Count = 0;
      X.Flush;
      X.Next(Later, 300);
      Exit;
    end;
end;

procedure TestClipboard;
var
  Event: TX11Event;
  Window, Clipboard, Utf8, Place, Kind: Cardinal;
  Large: RawByteString;
  Child: TPid;
  Status, I: Integer;
begin
  LMXPlatform.CopyText(Form.Handle, UTF8Decode('Ação é útil € 😀'));
  Check(UTF8Encode(LMXPlatform.PasteText) = 'Ação é útil € 😀', 'cola o que ele mesmo copiou');
  Clipboard := Other.Atom('CLIPBOARD');
  Utf8 := Other.Atom('UTF8_STRING');
  Place := Other.Atom('LMX_TESTE');
  Window := Other.NewId;
  Other.Start(xCreateWindow, 0);
  Other.Put32(Window);
  Other.Put32(Other.Root);
  Other.Put16(0);
  Other.Put16(0);
  Other.Put16(1);
  Other.Put16(1);
  Other.Put16(0);
  Other.Put16(2);
  Other.Put32(0);
  Other.Put32(0);
  Other.Finish;
  Other.Start(xConvertSelection);
  Other.Put32(Window);
  Other.Put32(Clipboard);
  Other.Put32(Utf8);
  Other.Put32(Place);
  Other.Put32(0);
  Other.Finish;
  Other.Flush;
  Run(150);
  Check(Other.WaitFor(xSelectionNotify, Window, 1000, Event)
    and (Other.GetProperty(Window, Place, True, Kind) = 'Ação é útil € 😀'), 'outro programa cola o que ele copiou');
  Large := '';
  for I := 1 to 25000 do
    Large := Large + 'maçã ' + IntToStr(I) + #10;
  Child := fpFork;
  if Child = 0 then
  begin
    try
      ServeClipboard(Large);
    except
    end;
    fpKill(fpGetPid, SIGKILL);
  end;
  Run(700);
  Check(UTF8Encode(LMXPlatform.PasteText) = Large, Format('cola %d bytes em pedaços, de outro programa', [Length(Large)]));
  Status := 0;
  fpKill(Child, SIGKILL);
  fpWaitPid(Child, Status, 0);
end;

{ Em outro processo, e daqui a pouco: aperta uma tecla na janela que estiver com o teclado }
procedure SendLater(ASymbol: Cardinal);
var
  Answer: TX11Event;
  Extra: TBytes;
begin
  if fpFork <> 0 then
    Exit;
  try
    Other := TX11.Create;
    Sleep(700);
    // Quem tem o foco
    Other.Start(43);
    Other.Finish;
    if Other.Reply(Answer, Extra) then
      Press(Answer.Longs[2], ASymbol);
    Other.Flush;
    Sleep(200);
  except
  end;
  fpKill(fpGetPid, SIGKILL);
end;

procedure ReadCodes;
var
  Answer: TX11Event;
  Extra: TBytes;
begin
  Other.Start(xGetKeyboardMapping);
  Other.Put8(Other.FirstKey);
  Other.Put8(Other.LastKey - Other.FirstKey + 1);
  Other.Finish;
  if not Other.Reply(Answer, Extra) then
    Exit;
  CodeWidth := Answer.Bytes[1];
  SetLength(Codes, Length(Extra) div 4);
  Move(Extra[0], Codes[0], Length(Extra));
end;

procedure Main;
var
  P: TPoint;
  Panel: TLMXPanel;
  Start: QWord;
  Old: Integer;
  Cancel: TLMXButton;
begin
  Application.CreateForm(TLMXForm, Form);
  Form.Caption := 'Teste do LMX: ação';
  Form.SetBounds(120, 90, 520, 340);
  Form.ShowHint := True;
  Form.KeyPreview := True;
  Form.OnShow := @Probe.Show;
  Form.OnActivate := @Probe.Active;
  Panel := TLMXPanel.Create(Form);
  Panel.Parent := Form;
  Panel.SetBounds(20, 20, 480, 300);
  Panel.ShadowBlur := 14;
  Panel.CornerRadius := 10;
  Edit := TLMXEdit.Create(Form);
  Edit.Parent := Form;
  Edit.SetBounds(40, 40, 260, 32);
  Edit.OnKeyDown := @Probe.KeyDown;
  Edit.OnKeyPress := @Probe.KeyPress;
  Button := TLMXButton.Create(Form);
  Button.Parent := Form;
  Button.SetBounds(40, 90, 120, 36);
  Button.Caption := 'Botão';
  Button.Cursor := crHandPoint;
  Button.OnClick := @Probe.Click;
  Button.OnMouseWheel := @Probe.Wheel;
  Hinted := TLMXLabel.Create(Form);
  Hinted.Parent := Form;
  Hinted.SetBounds(40, 150, 300, 24);
  Hinted.Caption := 'Ação, coração e pão no Linux';
  Hinted.OnDblClick := @Probe.DblClick;
  Hinted.Hint := 'Uma dica com' + LineEnding + 'duas linhas';
  Application.Initialize;
  Check(Application.Title = 'LMXLinuxTest', 'o nome do programa: ' + Application.Title);
  Form.Show;
  Run(700);
  Check(Probe.Shown = 1, 'o OnShow');
  CheckScreen('ao abrir', 'abrir.bmp');
  Check(Form.ActiveControl = Edit, 'o foco começa no campo');
  Check(Form.Color = clDefault, 'a cor do fundo');

  TypeText(Form.Handle, 'abc XYZ 12');
  Run(150);
  Check(Edit.Text = 'abc XYZ 12', 'escreve: ' + Edit.Text);
  Press(Form.Handle, $FF08);
  Press(Form.Handle, $FF50);
  Press(Form.Handle, $FFFF);
  Run(150);
  Check(Edit.Text = 'bc XYZ 1', 'Backspace, Home e Delete: ' + Edit.Text);
  Check(Pos('65 66 67 32', Probe.Keys) = 1, 'os números das teclas: ' + Probe.Keys);
  Check(Pos('97 98 99 32', Probe.Pressed) = 1, 'o OnKeyPress: ' + Probe.Pressed);
  Press(Form.Handle, Ord('a'), 4);
  Press(Form.Handle, Ord('c'), 4);
  Press(Form.Handle, $FF57);
  Press(Form.Handle, Ord('v'), 4);
  Run(150);
  Check(Edit.Text = 'bc XYZ 1bc XYZ 1', 'Ctrl+A, Ctrl+C e Ctrl+V: ' + Edit.Text);
  CheckScreen('depois de escrever', 'escrever.bmp');

  P := At_(Button, 20, 15);
  Click(Form.Handle, P.X, P.Y);
  Run(150);
  Check((Probe.Clicks = 1) and (Form.ActiveControl = Button), 'o clique, e o foco no botão');
  Press(Form.Handle, Ord(' '));
  Run(100);
  Old := Probe.Clicks;
  Click(Form.Handle, P.X, P.Y);
  Click(Form.Handle, At_(Hinted, 20, 10).X, At_(Hinted, 20, 10).Y);
  Click(Form.Handle, At_(Hinted, 20, 10).X, At_(Hinted, 20, 10).Y);
  Run(100);
  Check((Probe.Doubles = 1) and (Probe.Clicks > Old), 'os dois cliques');
  Click(Form.Handle, P.X, P.Y, 4);
  Click(Form.Handle, P.X, P.Y, 5);
  Click(Form.Handle, P.X, P.Y, 5);
  Run(100);
  Check(Probe.Wheels = -120, 'a roda do mouse: ' + IntToStr(Probe.Wheels));
  CheckScreen('o botão com o mouse', 'botao.bmp');

  P := At_(Hinted, 20, 10);
  Send(Form.Handle, xMotionNotify, 0, 0, P.X, P.Y, Clock);
  Run(900);
  Press(Form.Handle, $FF09);
  Run(100);
  Check(Form.ActiveControl = Edit, 'o Tab');

  Form.SetBounds(Form.Left, Form.Top, 640, 400);
  Run(300);
  Check((Form.Width = 640) and (Form.Height = 400), Format('o tamanho novo: %d x %d', [Form.Width, Form.Height]));
  CheckScreen('no tamanho novo', 'maior.bmp');

  TestClipboard;

  Second := TLMXForm.Create(Application);
  Second.SetBounds(200, 160, 300, 160);
  Second.Caption := 'Modal';
  Second.OnClose := @Probe.Close;
  Cancel := TLMXButton.Create(Second);
  Cancel.Parent := Second;
  Cancel.SetBounds(20, 20, 100, 30);
  Cancel.Caption := 'OK';
  Cancel.ModalResult := mrOk;
  Cancel.Default := True;
  SendLater($FF0D);
  Start := GetTickCount64;
  Old := Second.ShowModal;
  Check((Old = mrOk) and (GetTickCount64 - Start < 5000), 'o ShowModal com o Enter: ' + IntToStr(Old));
  Check((Probe.Closed = 1) and (Second.Handle <> 0), 'o OnClose, e a janela só se esconde');
  Run(300);
  Second.Release;
  Run(100);
  Check(Application.ComponentCount = 1, 'o Release libera o formulário');

  SendLater($FF0D);
  Check(LMXPlatform.Confirm(Form.Handle, 'Apagar o registro "São João"?'), 'a pergunta com o Enter: sim');
  SendLater($FF1B);
  Check(not LMXPlatform.Confirm(Form.Handle, 'Apagar?'), 'a pergunta com o Esc: não');
  Run(200);
  Button.OnClick := @Probe.Fail;
  SendLater($FF0D);
  P := At_(Button, 20, 15);
  Click(Form.Handle, P.X, P.Y);
  Run(1500);
  Check(Form.Handle <> 0, 'um erro em um evento vira aviso, e o programa continua');
  CheckScreen('depois dos avisos', 'avisos.bmp');

  Check(LMXCompose($FE51, Ord('a')) = WideChar($E1), 'acento agudo');
  Check(LMXCompose($FE53, Ord('o')) = WideChar($F5), 'til');
  Check(LMXCompose($FE51, Ord('c')) = WideChar($E7), 'agudo com o c: ç');
  Check(LMXCompose($FE52, $20) = '^', 'acento com o espaço');
  Check(Length(LMXCompose($FE53, Ord('k'))) = 2, 'acento em uma letra que não o aceita');

  Check(LMXServer.Errors = 0, 'o servidor aceitou todos os pedidos: ' + LMXServer.LastError);
  Form.Close;
  Check(not Run(1000), 'fechar a janela termina o programa');
end;

begin
  DefaultSystemCodePage := CP_UTF8;
  Other := TX11.Create;
  Probe := TProbe.Create;
  ReadCodes;
  try
    Main;
  except
    on E: Exception do
    begin
      WriteLn('FALHOU ', E.ClassName, ': ', E.Message);
      DumpExceptionBackTrace(Output);
      Inc(Failures);
    end;
  end;
  Probe.Free;
  Other.Free;
  WriteLn(Failures, ' falha(s)');
  ExitCode := Ord(Failures > 0);
end.
