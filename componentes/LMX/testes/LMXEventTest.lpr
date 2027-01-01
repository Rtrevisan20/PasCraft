program LMXEventTest;

{$mode objfpc}{$H+}
{$apptype console}

{ Confere TabOrder, TabStop e os eventos do foco, do mouse, das teclas e do formulário, com as
  mensagens que o Windows manda. }

uses
  Windows, Messages, Classes, SysUtils, LMX.Controls, LMX.ExtCtrls, LMX.StdCtrls, LMX.Forms;

type
  // Escreve cada evento em Log, com o nome de quem o recebeu
  TSpy = class
    procedure Click(Sender: TObject);
    procedure DblClick(Sender: TObject);
    procedure Enter(Sender: TObject);
    procedure Leave(Sender: TObject);
    procedure Resize(Sender: TObject);
    procedure Down(Sender: TObject; Button: TMouseButton; Shift: TShiftState; X, Y: Integer);
    procedure Move(Sender: TObject; Shift: TShiftState; X, Y: Integer);
    procedure Up(Sender: TObject; Button: TMouseButton; Shift: TShiftState; X, Y: Integer);
    procedure MouseIn(Sender: TObject);
    procedure MouseOut(Sender: TObject);
    procedure Wheel(Sender: TObject; Shift: TShiftState; WheelDelta: Integer; MousePos: TPoint;
      var Handled: Boolean);
    procedure KeyDown(Sender: TObject; var Key: Word; Shift: TShiftState);
    procedure KeyPress(Sender: TObject; var Key: Char);
    procedure Letter(Sender: TObject; var UTF8Key: TUTF8Char);
    procedure KeyUp(Sender: TObject; var Key: Word; Shift: TShiftState);
    procedure FormShow(Sender: TObject);
    procedure Hide(Sender: TObject);
    procedure CloseQuery(Sender: TObject; var CanClose: Boolean);
    procedure Close(Sender: TObject; var CloseAction: TCloseAction);
    procedure FreeIt(Sender: TObject);
  end;

var
  Failures: Integer = 0;
  Log: String;
  Spy: TSpy;
  Form, Other: TLMXForm;
  A, B, C: TLMXEdit;
  Panel: TLMXPanel;
  Button: TLMXButton;
  Note: TLMXLabel;
  BackTo: TLMXControl;       // o OnExit devolve o foco para ele
  Refuse: Boolean;           // o OnExit dá erro
  NewKey: Integer = -1;      // o OnKeyDown troca a tecla por esta
  Handle: Boolean;           // o OnMouseWheel fica com a roda
  CanClose: Boolean = True;
  Action: TCloseAction = caHide;
  Freed: Boolean;

procedure Add(ASender: TObject; const AText: String);
begin
  if Log <> '' then
    Log := Log + ' ';
  Log := Log + TComponent(ASender).Name + '.' + AText;
end;

function Keys(AShift: TShiftState): String;
begin
  Result := '';
  if ssShift in AShift then
    Result := Result + '+shift';
  if ssLeft in AShift then
    Result := Result + '+left';
  if ssRight in AShift then
    Result := Result + '+right';
  if ssDouble in AShift then
    Result := Result + '+double';
end;

procedure TSpy.Click(Sender: TObject);
begin
  Add(Sender, 'click');
end;

procedure TSpy.DblClick(Sender: TObject);
begin
  Add(Sender, 'dbl');
end;

procedure TSpy.Enter(Sender: TObject);
begin
  Add(Sender, 'enter');
end;

procedure TSpy.Leave(Sender: TObject);
begin
  Add(Sender, 'exit');
  if Refuse then
    Abort;
  if BackTo <> nil then
    BackTo.SetFocus;
end;

procedure TSpy.Resize(Sender: TObject);
begin
  Add(Sender, Format('resize(%d,%d)', [TLMXControl(Sender).Width, TLMXControl(Sender).Height]));
end;

procedure TSpy.Down(Sender: TObject; Button: TMouseButton; Shift: TShiftState; X, Y: Integer);
begin
  Add(Sender, Format('down%d%s(%d,%d)', [Ord(Button), Keys(Shift), X, Y]));
end;

procedure TSpy.Move(Sender: TObject; Shift: TShiftState; X, Y: Integer);
begin
  Add(Sender, Format('move%s(%d,%d)', [Keys(Shift), X, Y]));
end;

procedure TSpy.Up(Sender: TObject; Button: TMouseButton; Shift: TShiftState; X, Y: Integer);
begin
  Add(Sender, Format('up%d%s(%d,%d)', [Ord(Button), Keys(Shift), X, Y]));
end;

procedure TSpy.MouseIn(Sender: TObject);
begin
  Add(Sender, 'in');
end;

procedure TSpy.MouseOut(Sender: TObject);
begin
  Add(Sender, 'out');
end;

procedure TSpy.Wheel(Sender: TObject; Shift: TShiftState; WheelDelta: Integer; MousePos: TPoint;
  var Handled: Boolean);
begin
  Add(Sender, Format('wheel%d(%d,%d)', [WheelDelta, MousePos.X, MousePos.Y]));
  Handled := Handle;
end;

procedure TSpy.KeyDown(Sender: TObject; var Key: Word; Shift: TShiftState);
begin
  Add(Sender, Format('key%d%s', [Key, Keys(Shift)]));
  if NewKey >= 0 then
    Key := NewKey;
end;

procedure TSpy.KeyPress(Sender: TObject; var Key: Char);
begin
  Add(Sender, Format('press%d', [Ord(Key)]));
  if Key = 'x' then
    Key := #0
  else
    Key := UpCase(Key);
end;

procedure TSpy.Letter(Sender: TObject; var UTF8Key: TUTF8Char);
begin
  Add(Sender, 'letter' + IntToStr(Length(UTF8Key)));
  if UTF8Key = 'ç' then
    UTF8Key := ''
  else if UTF8Key = 'ã' then
    UTF8Key := 'Ã';
end;

procedure TSpy.KeyUp(Sender: TObject; var Key: Word; Shift: TShiftState);
begin
  Add(Sender, Format('keyup%d', [Key]));
end;

procedure TSpy.FormShow(Sender: TObject);
begin
  Add(Sender, 'show');
end;

procedure TSpy.Hide(Sender: TObject);
begin
  Add(Sender, 'hide');
end;

procedure TSpy.CloseQuery(Sender: TObject; var CanClose: Boolean);
begin
  Add(Sender, 'query');
  CanClose := LMXEventTest.CanClose;
end;

procedure TSpy.Close(Sender: TObject; var CloseAction: TCloseAction);
begin
  Add(Sender, Format('close%d', [Ord(CloseAction)]));
  CloseAction := Action;
end;

procedure TSpy.FreeIt(Sender: TObject);
begin
  Freed := True;
  Sender.Free;
end;

procedure Check(const AName, AExpected, AGot: String);
begin
  if AExpected = AGot then
    WriteLn('ok     ', AName)
  else
  begin
    Inc(Failures);
    WriteLn('FALHOU ', AName);
    WriteLn('  esperava: ', AExpected);
    WriteLn('  veio:     ', AGot);
  end;
end;

{ Confere os eventos desde a última vez }
procedure CheckLog(const AName, AExpected: String);
begin
  Check(AName, AExpected, Log);
  Log := '';
end;

procedure Mouse(AMessage: UINT; AKeys: WPARAM; AX, AY: Integer);
begin
  SendMessageW(Form.Handle, AMessage, AKeys,
    MakeLParam(Round(AX * Form.Scale), Round(AY * Form.Scale)));
end;

procedure PressKey(ACode: WPARAM; AChar: WPARAM = 0);
begin
  SendMessageW(Form.Handle, WM_KEYDOWN, ACode, 0);
  if AChar <> 0 then
    SendMessageW(Form.Handle, WM_CHAR, AChar, 0);
  SendMessageW(Form.Handle, WM_KEYUP, ACode, 0);
end;

procedure SetShift(ADown: Boolean);
var
  State: TKeyboardState;
begin
  GetKeyboardState(State);
  State[VK_SHIFT] := Ord(ADown) * $80;
  SetKeyboardState(State);
end;

{ As mensagens que ficaram na fila, como a do Close }
procedure Pump;
var
  Message: TMsg;
begin
  while PeekMessageW(@Message, 0, 0, 0, PM_REMOVE) do
    DispatchMessageW(Message);
end;

function FocusedName: String;
begin
  Result := 'ninguém';
  if Form.ActiveControl <> nil then
    Result := Form.ActiveControl.Name;
end;

{ A volta do Tab, a partir de quem está com o foco }
function TabRound(ACount: Integer): String;
var
  I: Integer;
begin
  Result := FocusedName;
  for I := 2 to ACount do
  begin
    PressKey(VK_TAB);
    Result := Result + ' ' + FocusedName;
  end;
  Log := '';
end;

procedure Place(AControl: TLMXControl; const AName: String; AParent: TLMXControl; ALeft, ATop: Integer);
begin
  AControl.Name := AName;
  AControl.SetBounds(ALeft, ATop, 80, 30);
  AControl.Parent := AParent;
end;

procedure TestTabs;
begin
  Check('o primeiro começa com o foco', 'A', FocusedName);
  Check('sem escolher, a ordem é a de criação', 'A B C Button A', TabRound(5));
  Check('TabOrder começa em 0 em cada lugar', '0 1 2 0 1', Format('%d %d %d %d %d', [A.TabOrder,
    B.TabOrder, Panel.TabOrder, C.TabOrder, Button.TabOrder]));
  B.TabOrder := 0;
  Check('os outros se ajeitam', '1 0 2', Format('%d %d %d', [A.TabOrder, B.TabOrder, Panel.TabOrder]));
  Check('e o Tab segue', 'A C Button B A', TabRound(5));
  Panel.TabOrder := 0;
  Check('o painel leva os de dentro', 'A C Button B A', TabRound(5));
  Check('o painel é o primeiro', '0 1 2', Format('%d %d %d', [Panel.TabOrder, B.TabOrder, A.TabOrder]));
  A.TabOrder := 0;
  B.TabOrder := 1;
  SetShift(True);
  Check('com o Shift, para trás', 'A Button C B A', TabRound(5));
  SetShift(False);
  B.TabStop := False;
  Check('TabStop desligado: o Tab passa direto', 'A C Button A', TabRound(4));
  Mouse(WM_LBUTTONDOWN, MK_LBUTTON, B.Left + 5, B.Top + 5);
  Mouse(WM_LBUTTONUP, 0, B.Left + 5, B.Top + 5);
  Check('mas o clique dá o foco', 'B C', TabRound(2));
  B.TabStop := True;
  A.SetFocus;
  Log := '';
end;

procedure TestFocus;
begin
  B.SetFocus;
  CheckLog('OnExit e OnEnter', 'A.exit B.enter');
  Check('Focused', 'TRUE FALSE', BoolToStr(B.Focused, 'TRUE', 'FALSE') + ' ' + BoolToStr(A.Focused, 'TRUE', 'FALSE'));
  C.SetFocus;
  CheckLog('entrar no painel', 'B.exit Panel.enter C.enter');
  Button.SetFocus;
  CheckLog('andar dentro dele', 'C.exit');
  A.SetFocus;
  CheckLog('e sair', 'Panel.exit A.enter');
  A.SetFocus;
  CheckLog('o mesmo de novo não chama nada', '');
  // A validação que mais se usa: o OnExit devolve o foco
  BackTo := A;
  B.SetFocus;
  BackTo := nil;
  CheckLog('o OnExit pode voltar, e o outro nem fica sabendo', 'A.exit A.enter');
  Check('e o foco ficou', 'A', FocusedName);
  Refuse := True;
  PressKey(VK_TAB);
  Refuse := False;
  Check('uma exceção no OnExit segura o foco', 'A', FocusedName);
  Log := '';
  B.SetFocus;
  CheckLog('e depois ele sai normalmente', 'A.exit B.enter');
  B.Visible := False;
  CheckLog('esconder também passa o foco adiante', 'B.exit Panel.enter C.enter');
  B.Visible := True;
  A.SetFocus;
  Log := '';
end;

procedure TestMouse;
begin
  Mouse(WM_MOUSEMOVE, 0, 2, 2);
  Log := '';
  Mouse(WM_MOUSEMOVE, 0, Note.Left + 3, Note.Top + 4);
  CheckLog('o mouse entra e anda', 'Form.out Note.in Note.move(3,4)');
  Mouse(WM_LBUTTONDOWN, MK_LBUTTON, Note.Left + 3, Note.Top + 4);
  Mouse(WM_LBUTTONUP, 0, Note.Left + 3, Note.Top + 4);
  CheckLog('um clique', 'Note.down0+left(3,4) Note.click Note.up0(3,4)');
  Mouse(WM_LBUTTONDBLCLK, MK_LBUTTON, Note.Left + 3, Note.Top + 4);
  Mouse(WM_LBUTTONUP, 0, Note.Left + 3, Note.Top + 4);
  CheckLog('o segundo clique vira o duplo', 'Note.down0+left+double(3,4) Note.dbl Note.up0(3,4)');
  Mouse(WM_RBUTTONDOWN, MK_RBUTTON, Note.Left + 3, Note.Top + 4);
  Mouse(WM_RBUTTONUP, 0, Note.Left + 3, Note.Top + 4);
  CheckLog('o direito não clica', 'Note.down1+right(3,4) Note.up1(3,4)');
  Mouse(WM_LBUTTONDOWN, MK_LBUTTON, Note.Left + 3, Note.Top + 4);
  Mouse(WM_MOUSEMOVE, MK_LBUTTON, Note.Left - 5, Note.Top + 4);
  Mouse(WM_LBUTTONUP, 0, Note.Left - 5, Note.Top + 4);
  CheckLog('soltar fora não é clique, e o mouse continua dele',
    'Note.down0+left(3,4) Note.move+left(-5,4) Note.up0(-5,4)');
  Mouse(WM_MOUSEMOVE, 0, Panel.Left + Button.Left + 2, Panel.Top + Button.Top + 2);
  Log := '';
  Mouse(WM_LBUTTONDOWN, MK_LBUTTON, Panel.Left + Button.Left + 2, Panel.Top + Button.Top + 2);
  Mouse(WM_LBUTTONUP, 0, Panel.Left + Button.Left + 2, Panel.Top + Button.Top + 2);
  Mouse(WM_LBUTTONDBLCLK, MK_LBUTTON, Panel.Left + Button.Left + 2, Panel.Top + Button.Top + 2);
  Mouse(WM_LBUTTONUP, 0, Panel.Left + Button.Left + 2, Panel.Top + Button.Top + 2);
  CheckLog('dois cliques rápidos no botão são dois cliques', 'A.exit Panel.enter Button.click Button.click');
  Button.Click;
  CheckLog('Click pelo programa', 'Button.click');
  Mouse(WM_LBUTTONDOWN, MK_LBUTTON, 2, 2);
  Mouse(WM_LBUTTONUP, 0, 2, 2);
  CheckLog('no formulário', 'Form.in Form.click');
  Note.Enabled := False;
  Mouse(WM_LBUTTONDOWN, MK_LBUTTON, Note.Left + 3, Note.Top + 4);
  Mouse(WM_LBUTTONUP, 0, Note.Left + 3, Note.Top + 4);
  CheckLog('um desabilitado não passa o clique para trás', '');
  Note.Enabled := True;
  // Uma mensagem aberta no meio do clique leva o mouse embora
  Mouse(WM_LBUTTONDOWN, MK_LBUTTON, Note.Left + 3, Note.Top + 4);
  ReleaseCapture;
  Mouse(WM_LBUTTONUP, 0, Note.Left + 3, Note.Top + 4);
  CheckLog('perder o mouse desiste do clique', 'Form.out Note.in Note.down0+left(3,4) Note.up0(3,4)');
  A.SetFocus;
  Log := '';
end;

procedure TestWheel;

  procedure Turn(ADelta: Integer);
  var
    P: TPoint;
  begin
    P.X := Round((Panel.Left + Button.Left + 4) * Form.Scale);
    P.Y := Round((Panel.Top + Button.Top + 5) * Form.Scale);
    ClientToScreen(Form.Handle, P);
    SendMessageW(Form.Handle, WM_MOUSEWHEEL, WPARAM(DWORD(Word(SmallInt(ADelta))) shl 16),
      MakeLParam(Word(SmallInt(P.X)), Word(SmallInt(P.Y))));
  end;

begin
  Turn(-120);
  CheckLog('a roda vai do controle para fora', Format('Button.wheel-120(4,5) Panel.wheel-120(%d,%d)',
    [Button.Left + 4, Button.Top + 5]));
  Turn(40);
  CheckLog('um pedaço do passo também vem', Format('Button.wheel40(4,5) Panel.wheel40(%d,%d)',
    [Button.Left + 4, Button.Top + 5]));
  Handle := True;
  Turn(120);
  Handle := False;
  CheckLog('e Handled a segura', 'Button.wheel120(4,5)');
end;

procedure TestKeys;
begin
  A.Text := '';
  PressKey(Ord('B'), Ord('b'));
  CheckLog('uma letra', 'A.key66 A.letter1 A.press98 A.keyup66');
  Check('o OnKeyPress trocou a letra', 'B', A.Text);
  PressKey(Ord('X'), Ord('x'));
  Check('ou a recusou', 'B', A.Text);
  Log := '';
  PressKey(Ord('A'), $E3);
  CheckLog('uma letra com acento não cabe no OnKeyPress', 'A.key65 A.letter2 A.keyup65');
  PressKey(Ord('C'), $E7);
  Check('OnUTF8KeyPress troca e recusa', 'BÃ', A.Text);
  Log := '';
  SetShift(True);
  PressKey(VK_LEFT);
  SetShift(False);
  CheckLog('com o Shift', 'A.key37+shift A.keyup37');
  Check('e a seta ainda seleciona', 'Ã', UTF8Encode(A.Selected));
  NewKey := 0;
  PressKey(VK_DELETE);
  PressKey(Ord('Z'), Ord('z'));
  Check('Key := 0 cancela a tecla e a letra', 'BÃ', A.Text);
  // O Enter que anda como o Tab
  NewKey := VK_TAB;
  Log := '';
  PressKey(VK_RETURN, 13);
  NewKey := -1;
  Check('Enter no lugar do Tab', 'B', FocusedName);
  CheckLog('sem sobrar um Enter para o outro', 'A.key13 A.exit B.enter B.keyup13');
  Form.KeyPreview := True;
  PressKey(Ord('Q'), Ord('q'));
  CheckLog('KeyPreview: o formulário vê antes', 'Form.key81 B.key81 Form.press113 B.letter1 B.press81 Form.keyup81 B.keyup81');
  Form.KeyPreview := False;
  Form.ActiveControl := nil;
  Log := '';
  PressKey(VK_F5);
  CheckLog('sem um controle, a tecla é do formulário', 'Form.key116 Form.keyup116');
  Button.SetFocus;
  Log := '';
  PressKey(VK_RETURN, 13);
  CheckLog('o Enter clica no botão', 'Button.click');
  PressKey(VK_SPACE, 32);
  CheckLog('e o espaço', 'Button.click');
  A.SetFocus;
  Log := '';
end;

procedure TestResize;
begin
  A.Width := 90;
  CheckLog('OnResize', 'A.resize(90,30)');
  A.Left := 30;
  CheckLog('mudar de lugar não é mudar de tamanho', '');
  Form.SetBounds(Form.Left, Form.Top, 500, 340);
  CheckLog('o do formulário', 'Form.resize(500,340)');
end;

procedure TestFree;
var
  Gone: TLMXLabel;
begin
  Gone := TLMXLabel.Create(Form);
  Place(Gone, 'Gone', Form, 300, 200);
  Gone.OnClick := @Spy.FreeIt;
  Gone.OnMouseUp := @Spy.Up;
  Mouse(WM_LBUTTONDOWN, MK_LBUTTON, 305, 205);
  Mouse(WM_LBUTTONUP, 0, 305, 205);
  Check('um controle pode se liberar no próprio clique', 'TRUE', BoolToStr(Freed, 'TRUE', 'FALSE'));
  Log := '';
end;

procedure TestClose;
begin
  CanClose := False;
  Form.Close;
  Pump;
  CheckLog('OnCloseQuery não deixa', 'Form.query');
  CanClose := True;
  Action := caNone;
  Form.Close;
  Pump;
  CheckLog('caNone desiste', 'Form.query Form.close1');
  Check('e continua aberto', 'TRUE', BoolToStr(IsWindowVisible(Form.Handle), 'TRUE', 'FALSE'));
  Action := caHide;
  Form.Close;
  Pump;
  CheckLog('caHide esconde', 'Form.query Form.close1 Form.hide');
  Form.Show;
  CheckLog('e ele volta', 'Form.show');
  Other := TLMXForm.Create(nil);
  Other.Name := 'Other';
  Other.OnClose := @Spy.Close;
  Other.OnDestroy := @Spy.Hide;
  Other.Show;
  Action := caFree;
  Other.Close;
  Pump;
  CheckLog('caFree libera', 'Other.close1 Other.hide');
end;

begin
  Spy := TSpy.Create;
  Form := TLMXForm.Create(nil);
  Form.Name := 'Form';
  Form.SetBounds(50, 50, 480, 320);
  A := TLMXEdit.Create(Form);
  Place(A, 'A', Form, 20, 20);
  B := TLMXEdit.Create(Form);
  Place(B, 'B', Form, 20, 60);
  Note := TLMXLabel.Create(Form);
  Place(Note, 'Note', Form, 20, 100);
  Panel := TLMXPanel.Create(Form);
  Place(Panel, 'Panel', Form, 200, 20);
  Panel.SetBounds(200, 20, 200, 120);
  C := TLMXEdit.Create(Form);
  Place(C, 'C', Panel, 10, 10);
  Button := TLMXButton.Create(Form);
  Place(Button, 'Button', Panel, 10, 50);
  A.OnEnter := @Spy.Enter;
  A.OnExit := @Spy.Leave;
  B.OnEnter := @Spy.Enter;
  B.OnExit := @Spy.Leave;
  C.OnEnter := @Spy.Enter;
  C.OnExit := @Spy.Leave;
  Panel.OnEnter := @Spy.Enter;
  Panel.OnExit := @Spy.Leave;
  A.OnResize := @Spy.Resize;
  Form.OnResize := @Spy.Resize;
  Form.OnShow := @Spy.FormShow;
  Form.Show;
  CheckLog('ao aparecer', 'Form.resize(480,320) A.resize(80,30) Form.show A.enter');
  TestTabs;
  TestFocus;
  Note.OnClick := @Spy.Click;
  Note.OnDblClick := @Spy.DblClick;
  Note.OnMouseDown := @Spy.Down;
  Note.OnMouseMove := @Spy.Move;
  Note.OnMouseUp := @Spy.Up;
  Note.OnMouseEnter := @Spy.MouseIn;
  Note.OnMouseLeave := @Spy.MouseOut;
  Button.OnClick := @Spy.Click;
  Form.OnClick := @Spy.Click;
  Form.OnMouseEnter := @Spy.MouseIn;
  Form.OnMouseLeave := @Spy.MouseOut;
  TestMouse;
  Form.OnMouseEnter := nil;
  Form.OnMouseLeave := nil;
  Button.OnMouseWheel := @Spy.Wheel;
  Panel.OnMouseWheel := @Spy.Wheel;
  TestWheel;
  A.OnKeyDown := @Spy.KeyDown;
  A.OnKeyPress := @Spy.KeyPress;
  A.OnUTF8KeyPress := @Spy.Letter;
  A.OnKeyUp := @Spy.KeyUp;
  B.OnKeyDown := @Spy.KeyDown;
  B.OnKeyPress := @Spy.KeyPress;
  B.OnUTF8KeyPress := @Spy.Letter;
  B.OnKeyUp := @Spy.KeyUp;
  Form.OnKeyDown := @Spy.KeyDown;
  Form.OnKeyPress := @Spy.KeyPress;
  Form.OnKeyUp := @Spy.KeyUp;
  TestKeys;
  TestResize;
  TestFree;
  Form.OnCloseQuery := @Spy.CloseQuery;
  Form.OnClose := @Spy.Close;
  Form.OnHide := @Spy.Hide;
  TestClose;
  Form.Free;
  Spy.Free;
  WriteLn(Failures, ' falha(s)');
  Halt(Failures);
end.
