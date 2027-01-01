program LMXLookTest;

{$mode objfpc}{$H+}
{$apptype console}

{ Confere Color, Font, Opacity, Visible, Enabled, Cursor e Hint em uma janela de verdade. }

uses
  Windows, Classes, SysUtils, TypInfo, LMX.Canvas, LMX.Graphics, LMX.Controls, LMX.ExtCtrls,
  LMX.StdCtrls, LMX.Forms;

type
  // Como o TFont da LCL: os mesmos nomes, com tipos próprios
  TOtherStyle = (fsBold, fsItalic, fsUnderline, fsStrikeOut);
  TOtherStyles = set of TOtherStyle;

  TOtherFont = class(TPersistent)
  private
    FColor, FHeight: Integer;
    FName: String;
    FStyle: TOtherStyles;
  published
    property Color: Integer read FColor write FColor;
    property Height: Integer read FHeight write FHeight;
    property Name: String read FName write FName;
    property Style: TOtherStyles read FStyle write FStyle;
  end;

  TClicks = class
    Count: Integer;
    procedure Click(ASender: TObject);
  end;

var
  Failures: Integer = 0;
  Form: TLMXForm;
  Panel: TLMXPanel;
  First, Second: TLMXButton;
  Edit: TLMXEdit;
  Name: TLMXLabel;
  Clicks: TClicks;

procedure TClicks.Click(ASender: TObject);
begin
  Inc(Count);
end;

procedure Check(const AName: String; AOk: Boolean; const AGot: String = '');
begin
  if AOk then
    WriteLn('ok     ', AName)
  else
  begin
    Inc(Failures);
    WriteLn('FALHOU ', AName, ' ', AGot);
  end;
end;

procedure Draw;
begin
  InvalidateRect(Form.Handle, nil, False);
  UpdateWindow(Form.Handle);
end;

{ A cor em pontos da janela, $RRGGBB }
function Pixel(AX, AY: Integer): Cardinal;
begin
  Result := PCardinal(Form.Bits)[Round(AY * Form.Scale) * Form.PixelWidth + Round(AX * Form.Scale)] and $FFFFFF;
end;

procedure CheckPixel(const AName: String; AX, AY: Integer; AColor: Cardinal);
var
  Got: Cardinal;
  Shift: Integer;
  Near: Boolean;
begin
  Draw;
  Got := Pixel(AX, AY);
  Near := True;
  for Shift := 0 to 2 do
    Near := Near and (Abs(Integer((Got shr (Shift * 8)) and $FF) - Integer((AColor shr (Shift * 8)) and $FF)) <= 2);
  Check(AName, Near, 'esperava ' + IntToHex(AColor, 6) + ' e veio ' + IntToHex(Got, 6));
end;

{ Quantos pontos de AControl têm a cor exata }
function CountColor(AControl: TLMXControl; AColor: Cardinal): Integer;
var
  X, Y, L, T: Integer;
begin
  Draw;
  Result := 0;
  L := AControl.Left;
  T := AControl.Top;
  if AControl.Parent <> Form then
  begin
    Inc(L, AControl.Parent.Left);
    Inc(T, AControl.Parent.Top);
  end;
  for Y := Round(T * Form.Scale) to Round((T + AControl.Height) * Form.Scale) - 1 do
    for X := Round(L * Form.Scale) to Round((L + AControl.Width) * Form.Scale) - 1 do
      if PCardinal(Form.Bits)[Y * Form.PixelWidth + X] and $FFFFFF = AColor then
        Inc(Result);
end;

procedure Mouse(AMessage: UINT; AX, AY: Integer);
begin
  SendMessageW(Form.Handle, AMessage, 0,
    MakeLParam(Round(AX * Form.Scale), Round(AY * Form.Scale)));
end;

procedure Click(AX, AY: Integer);
begin
  Mouse(WM_MOUSEMOVE, AX, AY);
  Mouse(WM_LBUTTONDOWN, AX, AY);
  Mouse(WM_LBUTTONUP, AX, AY);
end;

function FocusedName: String;
begin
  Result := '';
  if (Form as ILMXHost).Focused <> nil then
    Result := (Form as ILMXHost).Focused.Name;
end;

procedure TestColors;
begin
  CheckPixel('o fundo de sempre', 5, 5, $F3F3F3);
  Form.Color := clSkyBlue;
  CheckPixel('Color do formulário', 5, 5, $A6CAF0);
  Form.Color := clBtnFace;
  CheckPixel('uma cor do Windows', 5, 5, ((GetSysColor(COLOR_BTNFACE) and $FF) shl 16)
    or (GetSysColor(COLOR_BTNFACE) and $FF00) or ((GetSysColor(COLOR_BTNFACE) shr 16) and $FF));
  Form.Color := clDefault;
  Panel.Color := RGBToColor($10, $20, $30);
  CheckPixel('Color do painel', Panel.Left + 60, Panel.Top + 90, $102030);
  Panel.Color := clNone;
  CheckPixel('clNone não desenha o fundo', Panel.Left + 60, Panel.Top + 90, $F3F3F3);
  Panel.Color := clDefault;
  First.Color := clGreen;
  CheckPixel('Color do botão', First.Left + 8, First.Top + 5, $008000);
  Mouse(WM_MOUSEMOVE, First.Left + 8, First.Top + 5);
  Draw;
  Check('o mouse em cima clareia a cor', Pixel(First.Left + 8, First.Top + 5) <> $008000);
  Mouse(WM_MOUSEMOVE, 5, 5);
  First.Color := clDefault;
  Name.Color := clYellow;
  CheckPixel('Color do rótulo', Name.Left + Name.Width - 2, Name.Top + 2, $FFFF00);
  Name.Color := clDefault;
end;

procedure TestFocusLine;
var
  Y: Integer;
begin
  Form.FocusControl(First);
  Mouse(WM_MOUSEMOVE, 5, 5);
  Y := First.Top + First.Height div 2;
  First.Caption := '';
  CheckPixel('a linha do foco, como sempre foi', First.Left + 2, Y, $FFFFFF);
  First.FocusLine.Color := clRed;
  First.FocusLine.Width := 3;
  First.FocusLine.Spacing := 5;
  CheckPixel('o espaço até a linha', First.Left + 3, Y, $2C6AA0);
  CheckPixel('a cor dela', First.Left + 6, Y, $FF0000);
  CheckPixel('e a espessura', First.Left + 9, Y, $2C6AA0);
  First.FocusLine.Spacing := 0;
  CheckPixel('encostada na borda', First.Left + 1, Y, $FF0000);
  First.FocusLine.Spacing := 90;
  CheckPixel('a que não cabe não aparece', First.Left + 20, Y, $2C6AA0);
  First.FocusLine.Spacing := 5;
  First.FocusLine.Visible := False;
  CheckPixel('desligada', First.Left + 6, Y, $2C6AA0);
  First.FocusLine.Visible := True;
  Form.FocusControl(Edit);
  CheckPixel('sem o foco, nenhuma', First.Left + 6, Y, $2C6AA0);
end;

procedure TestFonts;
var
  Plain, Bold: Integer;
  Other: TOtherFont;
  Font: TLMXFont;
  Style: TLMXFontData;
begin
  Check('sem escolher, Size é o de sempre', (Form.Font.Size = 9) and (Name.Font.Size = 9));
  Form.Font.Size := 15;
  Check('e no controle é o do formulário', Name.Font.Size = 15, IntToStr(Name.Font.Size));
  Check('Size em pontos', Form.Font.Height = -20, IntToStr(Form.Font.Height));
  Check('o controle usa a fonte do formulário', Name.TextFont.Size = 20);
  Form.Font.Style := [LMX.Graphics.fsBold];
  Name.Font.Color := clRed;
  Check('mudar a fonte desliga o ParentFont', not Name.ParentFont);
  Check('e o resto continua como no pai', (Name.TextFont.Size = 20) and Name.TextFont.Bold);
  Name.Font.Style := [];
  Check('o estilo pode voltar ao normal', not Name.TextFont.Bold);
  Plain := CountColor(Name, $FF0000);
  Name.Font.Style := [LMX.Graphics.fsUnderline];
  Bold := CountColor(Name, $FF0000);
  Check('a cor da fonte', Plain > 0);
  Check('sublinhado', Bold > Plain + 20, Format('%d %d', [Plain, Bold]));
  Name.Font.Style := [LMX.Graphics.fsStrikeOut];
  Check('riscado', CountColor(Name, $FF0000) > Plain + 20);
  Name.ParentFont := True;
  Check('ParentFont volta à fonte do pai', Name.TextFont.Bold and (Name.Font.Color = clDefault));

  Form.Font.Color := clRed;
  Check('a cor do formulário chega ao rótulo', Name.FontColor(0) = $FFFF0000);
  Check('e não a quem tem fundo próprio', (Edit.FontColor(1) = 1) and (First.FontColor(1) = 1));
  Form.Font.Color := clDefault;
  Form.Font.Size := 0;
  Form.Font.Style := [];
  Form.Font.Name := 'Consolas';
  Check('Name', Edit.TextFont.Name = 'Consolas');
  Form.Font.Name := 'default';
  Check('default é a de sempre', Edit.TextFont.Name = 'Segoe UI');

  Other := TOtherFont.Create;
  Font := TLMXFont.Create(nil);
  Other.Color := clBlue;
  Other.Height := -18;
  Other.Name := 'Arial';
  Other.Style := [TOtherStyle.fsItalic, TOtherStyle.fsStrikeOut];
  Font.Assign(Other);
  Style := Font.Over(LMXTextFont);
  Check('copia uma fonte como a da LCL', (Style.Name = 'Arial') and (Style.Size = 18) and Style.Italic
    and Style.StrikeOut and not Style.Bold and (Font.Color = clBlue));
  Font.Free;
  Other.Free;
end;

procedure TestOpacity;
begin
  Panel.Color := clBlack;
  Panel.ShadowBlur := 0;
  Panel.Opacity := 0.5;
  CheckPixel('metade da opacidade', Panel.Left + 60, Panel.Top + 90, $7A7A7A);
  Second.Color := clWhite;
  CheckPixel('vale para os de dentro', Panel.Left + Second.Left + 8, Panel.Top + Second.Top + 5, $F9F9F9);
  Panel.Opacity := 0;
  CheckPixel('zero some', Panel.Left + 60, Panel.Top + 90, $F3F3F3);
  Panel.Opacity := 7;
  Check('não passa de 1', Panel.Opacity = 1);
  Panel.Color := clDefault;
  Second.Color := clDefault;
end;

procedure TestEnabled;
var
  Key: WPARAM;
begin
  Clicks.Count := 0;
  Click(First.Left + 10, First.Top + 10);
  Check('o clique chega', Clicks.Count = 1);
  Check('o foco é dele', FocusedName = 'First', FocusedName);
  First.Enabled := False;
  Check('desabilitar passa o foco adiante', FocusedName = 'Edit', FocusedName);
  Click(First.Left + 10, First.Top + 10);
  Check('desabilitado não recebe o clique', (Clicks.Count = 1) and (FocusedName = 'Edit'), FocusedName);
  CheckPixel('e fica apagado', First.Left + 8, First.Top + 5, $8FAECA);
  Panel.Enabled := False;
  Click(Panel.Left + Second.Left + 10, Panel.Top + Second.Top + 10);
  Check('nem os que estão dentro', (Clicks.Count = 1) and not Second.IsEnabled);
  Key := VK_TAB;
  SendMessageW(Form.Handle, WM_KEYDOWN, Key, 0);
  Check('o Tab pula os desabilitados', FocusedName = 'Edit', FocusedName);
  Form.FocusControl(Second);
  Check('FocusControl também', FocusedName = 'Edit', FocusedName);
  Edit.Enabled := False;
  Check('sem ninguém, o foco fica vazio', FocusedName = '', FocusedName);
  First.Enabled := True;
  Panel.Enabled := True;
  Edit.Enabled := True;
  Mouse(WM_MOUSEMOVE, 5, 5);
end;

procedure TestVisible;
var
  Top, Rest: TLMXPanel;
begin
  Form.FocusControl(First);
  First.Visible := False;
  Check('esconder passa o foco adiante', FocusedName = 'Edit', FocusedName);
  CheckPixel('escondido não aparece', First.Left + 8, First.Top + 5, $F3F3F3);
  Clicks.Count := 0;
  Click(First.Left + 10, First.Top + 10);
  Check('nem recebe o clique', Clicks.Count = 0);
  First.Visible := True;
  Top := TLMXPanel.Create(Form);
  Top.Height := 40;
  Top.Parent := Panel;
  Top.Align := alTop;
  Rest := TLMXPanel.Create(Form);
  Rest.Parent := Panel;
  Rest.Align := alClient;
  Check('o alClient fica com o resto', Rest.Top = 40, IntToStr(Rest.Top));
  Top.Visible := False;
  Check('um escondido não ocupa lugar', Rest.Top = 0, IntToStr(Rest.Top));
  Top.Visible := True;
  Check('e volta para o dele', Rest.Top = 40, IntToStr(Rest.Top));
  Top.Free;
  Rest.Free;
end;

{ A dica que o Windows vai mostrar }
function TipText: String;
type
  TInfo = record
    Size, Flags: UINT;
    Window: HWND;
    Id: PtrUInt;
    Area: TRect;
    Instance: HINST;
    Text: PWideChar;
    Param: LPARAM;
  end;
var
  Tip: HWND;
  Info: TInfo;
  Buffer: array[0..255] of WideChar;
  Owner: DWORD;
begin
  Result := '(sem janela)';
  Tip := 0;
  repeat
    Tip := FindWindowExW(0, Tip, 'tooltips_class32', nil);
    Owner := 0;
    if Tip <> 0 then
      GetWindowThreadProcessId(Tip, @Owner);
  until (Tip = 0) or (Owner = GetCurrentProcessId);
  if Tip = 0 then
    Exit;
  Info := Default(TInfo);
  Buffer[0] := #0;
  Info.Size := SizeOf(Info);
  Info.Window := Form.Handle;
  Info.Id := Form.Handle;
  Info.Text := Buffer;
  SendMessageW(Tip, WM_USER + 56, 256, LPARAM(@Info)); // TTM_GETTEXTW
  Result := UTF8Encode(UnicodeString(PWideChar(@Buffer[0])));
end;

procedure TestHintAndCursor;
begin
  First.Hint := 'Grava a ficha|O texto longo';
  Mouse(WM_MOUSEMOVE, First.Left + 10, First.Top + 10);
  Check('sem ShowHint não há dica', First.ShownHint = '');
  Form.ShowHint := True;
  Mouse(WM_MOUSEMOVE, First.Left + 11, First.Top + 10);
  Check('o ShowHint do formulário vale', TipText = 'Grava a ficha', TipText);
  Panel.Hint := 'Endereço';
  Mouse(WM_MOUSEMOVE, Panel.Left + Second.Left + 10, Panel.Top + Second.Top + 10);
  Check('quem não tem dica mostra a de quem está em volta', TipText = 'Endereço', TipText);
  Mouse(WM_MOUSEMOVE, 5, 5);
  Check('fora dele, nenhuma', TipText = '', TipText);
  First.ShowHint := False;
  Check('ShowHint próprio', (First.ShownHint = '') and not First.ParentShowHint);

  Check('o campo tem o cursor de texto', Edit.CursorAt(1, 1) = crIBeam);
  Panel.Cursor := crHandPoint;
  Check('crDefault usa o do pai', Second.CursorAt(1, 1) = crHandPoint);
  Second.Cursor := crNo;
  Check('o próprio vem antes', Second.CursorAt(1, 1) = crNo);
end;

{ O que vai para o .lfm e volta }
procedure TestStreaming;
var
  Stream, Text: TMemoryStream;
  Copy: TLMXButton;
  Source: String;
  Saved: TLMXButton;
begin
  Saved := TLMXButton.Create(nil);
  Stream := TMemoryStream.Create;
  Text := TMemoryStream.Create;
  Stream.WriteComponent(Saved);
  Stream.Position := 0;
  ObjectBinaryToText(Stream, Text);
  SetString(Source, PChar(Text.Memory), Text.Size);
  Check('o que não foi mudado não é gravado', (Pos('Color', Source) = 0) and (Pos('Font', Source) = 0)
    and (Pos('Opacity', Source) = 0) and (Pos('Hint', Source) = 0) and (Pos('Enabled', Source) = 0)
    and (Pos('FocusLine', Source) = 0), Source);
  Saved.Color := clRed;
  Saved.Font.Size := 12;
  Saved.Font.Style := [LMX.Graphics.fsBold];
  Saved.Opacity := 0.3;
  Saved.Cursor := crHandPoint;
  Saved.ShowHint := True;
  Saved.Enabled := False;
  Stream.Clear;
  Text.Clear;
  Stream.WriteComponent(Saved);
  Stream.Position := 0;
  ObjectBinaryToText(Stream, Text);
  SetString(Source, PChar(Text.Memory), Text.Size);
  Check('os nomes da LCL', (Pos('Color = clRed', Source) > 0) and (Pos('Font.Height = -16', Source) > 0)
    and (Pos('Font.Style = [fsBold]', Source) > 0) and (Pos('Cursor = crHandPoint', Source) > 0)
    and (Pos('ParentFont = False', Source) > 0), Source);
  Stream.Position := 0;
  Copy := TLMXButton(Stream.ReadComponent(nil));
  Check('a leitura', (Copy.Color = clRed) and (Copy.Font.Size = 12) and Copy.TextFont.Bold
    and (Abs(Copy.Opacity - 0.3) < 1e-9) and (Copy.Cursor = crHandPoint) and Copy.ShowHint and not Copy.Enabled
    and not Copy.ParentFont);
  Copy.Free;
  Saved.Free;
  Stream.Free;
  Text.Free;
end;

begin
  Clicks := TClicks.Create;
  Form := TLMXForm.Create(nil);
  Form.SetBounds(50, 50, 480, 320);
  First := TLMXButton.Create(Form);
  First.Name := 'First';
  First.SetBounds(20, 20, 96, 32);
  First.Parent := Form;
  First.OnClick := @Clicks.Click;
  Edit := TLMXEdit.Create(Form);
  Edit.Name := 'Edit';
  Edit.SetBounds(20, 70, 160, 32);
  Edit.Parent := Form;
  Name := TLMXLabel.Create(Form);
  Name.SetBounds(20, 120, 160, 28);
  Name.Caption := 'Nome completo';
  Name.Parent := Form;
  Panel := TLMXPanel.Create(Form);
  Panel.SetBounds(220, 20, 200, 120);
  Panel.Parent := Form;
  Second := TLMXButton.Create(Form);
  Second.Name := 'Second';
  Second.SetBounds(20, 20, 96, 32);
  Second.Parent := Panel;
  Second.OnClick := @Clicks.Click;
  Form.Show;
  TestColors;
  TestFocusLine;
  TestFonts;
  TestOpacity;
  TestEnabled;
  TestVisible;
  TestHintAndCursor;
  TestStreaming;
  Form.Free;
  Clicks.Free;
  WriteLn(Failures, ' falha(s)');
  Halt(Failures);
end.
