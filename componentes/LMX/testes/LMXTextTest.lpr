program LMXTextTest;

{$mode objfpc}{$H+}
{$apptype console}

{ Confere o texto do rótulo, do botão e do painel, as bordas deles, os botões Default e Cancel e o
  ShowModal, em uma janela de verdade. }

uses
  Windows, Messages, Classes, SysUtils, LMX.Canvas, LMX.Graphics, LMX.Controls, LMX.ExtCtrls,
  LMX.StdCtrls, LMX.Forms;

type
  TEvents = class
    Log: String;
    procedure Click(Sender: TObject);
    procedure GiveUp(Sender: TObject);
    procedure SendKey(Sender: TObject);
    procedure Close(Sender: TObject; var CloseAction: TCloseAction);
    procedure Query(Sender: TObject; var CanClose: Boolean);
  end;

var
  Failures: Integer = 0;
  Form, Dialog: TLMXForm;
  Note: TLMXLabel;
  Button, Ok, No: TLMXButton;
  Panel: TLMXPanel;
  Edit: TLMXEdit;
  Events: TEvents;
  Send: array of WPARAM;     // as teclas que o formulário manda para ele mesmo ao aparecer
  Refusals: Integer;         // quantas vezes o OnCloseQuery ainda recusa
  MainStopped: Boolean;
  Action: TCloseAction = caHide;

procedure TEvents.Click(Sender: TObject);
begin
  Log := Log + TComponent(Sender).Name + ' ';
end;

procedure TEvents.GiveUp(Sender: TObject);
begin
  Click(Sender);
  Dialog.ModalResult := mrNone;
end;

procedure TEvents.SendKey(Sender: TObject);
var
  Key: WPARAM;
begin
  MainStopped := not IsWindowEnabled(Form.Handle);
  for Key in Send do
    if Key = 0 then
      Dialog.Close
    else
      PostMessageW(Dialog.Handle, WM_KEYDOWN, Key, 0);
end;

procedure TEvents.Close(Sender: TObject; var CloseAction: TCloseAction);
begin
  Log := Log + 'close ';
  CloseAction := Action;
end;

procedure TEvents.Query(Sender: TObject; var CanClose: Boolean);
begin
  CanClose := Refusals = 0;
  if Refusals > 0 then
  begin
    Dec(Refusals);
    PostMessageW(Dialog.Handle, WM_KEYDOWN, VK_ESCAPE, 0);
  end;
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

function Pixel(AX, AY: Integer): Cardinal;
begin
  Result := PCardinal(Form.Bits)[Round((AY + 0.5) * Form.Scale - 0.5) * Form.PixelWidth
    + Round((AX + 0.5) * Form.Scale - 0.5)] and $FFFFFF;
end;

{ Onde há letras dentro do controle, tirando a borda }
function Ink(AControl: TLMXControl; AInset: Integer = 0): TRect;
var
  X, Y: Integer;
  Back: Cardinal;
begin
  Draw;
  Result := Rect(MaxInt, MaxInt, -1, -1);
  Back := Pixel(AControl.Left + AInset, AControl.Top + AInset);
  for Y := AInset to AControl.Height - 1 - AInset do
    for X := AInset to AControl.Width - 1 - AInset do
      if Pixel(AControl.Left + X, AControl.Top + Y) <> Back then
      begin
        if X < Result.Left then Result.Left := X;
        if Y < Result.Top then Result.Top := Y;
        if X > Result.Right then Result.Right := X;
        if Y > Result.Bottom then Result.Bottom := Y;
      end;
end;

function Str(const ARect: TRect): String;
begin
  Result := Format('%d %d %d %d', [ARect.Left, ARect.Top, ARect.Right, ARect.Bottom]);
end;

procedure Key(ACode: WPARAM; AParam: LPARAM = 0);
begin
  SendMessageW(Form.Handle, WM_KEYDOWN, ACode, AParam);
end;

procedure SavePng(const AName: String);
var
  Header: TBitmapFileHeader;
  Info: TBitmapInfoHeader;
  Stream: TFileStream;
begin
  Draw;
  Info := Default(TBitmapInfoHeader);
  Info.biSize := SizeOf(Info);
  Info.biWidth := Form.PixelWidth;
  Info.biHeight := -Form.PixelHeight;
  Info.biPlanes := 1;
  Info.biBitCount := 32;
  Header := Default(TBitmapFileHeader);
  Header.bfType := $4D42;
  Header.bfOffBits := SizeOf(Header) + SizeOf(Info);
  Header.bfSize := Header.bfOffBits + DWORD(Form.PixelWidth * Form.PixelHeight * 4);
  Stream := TFileStream.Create(AName, fmCreate);
  Stream.Write(Header, SizeOf(Header));
  Stream.Write(Info, SizeOf(Info));
  Stream.Write(Form.Bits^, Form.PixelWidth * Form.PixelHeight * 4);
  Stream.Free;
end;

procedure TestLabel;
var
  R: TRect;
  One: Integer;
begin
  Note.SetBounds(20, 20, 200, 60);
  Note.Caption := 'Nome';
  R := Ink(Note);
  Check('nasce à esquerda e no meio', (R.Left < 4) and (Abs((R.Top + R.Bottom) div 2 - 30) < 5), Str(R));
  Note.Alignment := taRightJustify;
  Note.Layout := tlTop;
  R := Ink(Note);
  Check('à direita e em cima', (R.Right > 194) and (R.Bottom < 20), Str(R));
  Note.Alignment := taCenter;
  Note.Layout := tlBottom;
  R := Ink(Note);
  Check('no centro e embaixo', (Abs((R.Left + R.Right) div 2 - 100) < 3) and (R.Top > 40), Str(R));
  Note.Alignment := taLeftJustify;
  Note.Layout := tlTop;
  Note.Caption := 'uma'#13#10'duas';
  R := Ink(Note);
  Check('uma quebra no texto é outra linha', (R.Bottom > 20) and (R.Right < 60), Str(R));
  Note.Caption := 'Um texto bem comprido, que não cabe em uma linha só deste rótulo';
  Check('sem o WordWrap passa direto', Ink(Note).Bottom < 20);
  Note.WordWrap := True;
  R := Ink(Note);
  Check('com ele, quebra', (R.Bottom > 20) and (R.Right < 200), Str(R));

  Note.WordWrap := False;
  Note.Caption := 'Nome';
  Note.AutoSize := True;
  One := Note.Height;
  Check('AutoSize', (Note.Width > 20) and (Note.Width < 60) and (One > 10) and (One < 24),
    Format('%d x %d', [Note.Width, One]));
  Note.Caption := 'Nome completo';
  Check('acompanha o texto', Note.Width > 60, IntToStr(Note.Width));
  Form.Font.Size := 18;
  Check('e a fonte do formulário', Note.Height > One + 8, IntToStr(Note.Height));
  Form.Font.Size := 9;
  Note.WordWrap := True;
  Note.SetBounds(20, 20, 64, 5);
  Check('com o WordWrap a largura fica, e a altura muda', (Note.Width = 64) and (Note.Height = 2 * One),
    Format('%d x %d', [Note.Width, Note.Height]));
  Note.SetBounds(20, 20, 200, 5);
  Check('e volta a uma linha', Note.Height = One, IntToStr(Note.Height));
  Note.Caption := 'Palavramuitocompridasemespaço';
  Note.SetBounds(20, 20, 50, 5);
  Check('uma palavra maior que a linha é cortada', Note.Height > 2 * One, IntToStr(Note.Height));
  Note.Caption := 'Um texto bem comprido, que no topo do formulário ocupa só o que precisa de altura, e quebra '
    + 'quando o formulário fica estreito';
  Panel.Visible := False;
  Note.Align := alTop;
  Check('com o alTop, a largura é do formulário', Note.Width = Form.Width, IntToStr(Note.Width));
  One := Note.Height;
  Form.Width := 250;
  Check('e a altura acompanha', Note.Height > One, IntToStr(Note.Height));
  Form.Width := 480;
  Check('nos dois sentidos', Note.Height = One, IntToStr(Note.Height));
  Note.Align := alNone;
  Panel.Visible := True;
  Note.AutoSize := False;
  Note.WordWrap := False;
  Note.Caption := 'Nome';
  Note.SetBounds(20, 20, 100, 20);
end;

procedure TestButton;
var
  R: TRect;
begin
  Form.ActiveControl := nil;
  Button.Caption := 'Ok';
  R := Ink(Button, 4);
  Check('o texto no centro', Abs((R.Left + R.Right) div 2 - (Button.Width div 2 - 4) - 4) < 4, Str(R));
  Button.Alignment := taLeftJustify;
  Check('à esquerda', Ink(Button, 4).Left < 14, Str(Ink(Button, 4)));
  Button.Alignment := taCenter;
  Check('nasce sem borda', not Button.Border.Visible and (Pixel(Button.Left + 50, Button.Top) = $2C6AA0));
  Button.Border.Color := clRed;
  Button.Border.Width := 3;
  Draw;
  Check('escolher a cor a liga', Button.Border.Visible and (Pixel(Button.Left + 50, Button.Top + 2) = $FF0000)
    and (Pixel(Button.Left + 50, Button.Top + 3) = $2C6AA0));
  Button.SetFocus;
  Draw;
  Check('a linha do foco fica para dentro dela', Pixel(Button.Left + 50, Button.Top + 5) = $FFFFFF,
    IntToHex(Pixel(Button.Left + 50, Button.Top + 5), 6));
  Button.CornerRadius := 0;
  Draw;
  Check('cantos retos', Pixel(Button.Left, Button.Top) = $FF0000);
  Button.CornerRadius := 6;
  Button.Border.Visible := False;
  Button.AutoSize := True;
  Button.Caption := 'Um botão com um texto grande';
  Check('AutoSize', Button.Width > 150, IntToStr(Button.Width));
  Button.AutoSize := False;
  Button.WordWrap := True;
  Button.SetBounds(20, 60, 100, 60);
  Form.ActiveControl := nil;
  R := Ink(Button, 4);
  Check('WordWrap', (R.Bottom - R.Top > 20) and (R.Left >= 4), Str(R));
  SavePng('texto.bmp');
  Button.WordWrap := False;
  Button.Caption := 'Ok';
  Button.SetBounds(20, 60, 100, 32);
end;

procedure TestPanel;
var
  R: TRect;
begin
  Check('nasce sem texto', Panel.Caption = '', Panel.Caption);
  Check('a borda de sempre', Pixel(Panel.Left + 90, Panel.Top) = $DCDCDC);
  Panel.Caption := 'Total';
  R := Ink(Panel, 10);
  Check('no meio do painel', (Abs((R.Left + R.Right) div 2 - 100) < 5) and (Abs((R.Top + R.Bottom) div 2 - 60) < 5), Str(R));
  Panel.Alignment := taLeftJustify;
  Panel.VerticalAlignment := taAlignTop;
  Panel.Padding.Around := 12;
  R := Ink(Panel, 10);
  Check('em cima, à esquerda e dentro do Padding', (R.Left in [11..15]) and (R.Top in [12..20]), Str(R));
  Panel.VerticalAlignment := taAlignBottom;
  Check('embaixo', Ink(Panel, 10).Top > 80);
  Panel.Border.Color := clGreen;
  Panel.Border.Sides := [lsTop];
  Panel.Border.Width := 4;
  Draw;
  Check('a borda só em cima', (Pixel(Panel.Left + 90, Panel.Top + 3) = $008000)
    and (Pixel(Panel.Left, Panel.Top + 60) = $FFFFFF));
  Panel.Border.Visible := False;
  Draw;
  Check('e desligada', Pixel(Panel.Left + 90, Panel.Top + 1) = $FFFFFF);
  Panel.Caption := '';
end;

procedure TestAnswers;
begin
  Ok.Default := True;
  No.Cancel := True;
  Edit.SetFocus;
  Events.Log := '';
  Key(VK_RETURN);
  Key(VK_ESCAPE);
  Check('o Enter e o Esc no campo de texto', Events.Log = 'Ok No ', Events.Log);
  Events.Log := '';
  Button.SetFocus;
  Key(VK_RETURN);
  Check('em outro botão, o Enter é dele', Events.Log = 'Button ', Events.Log);
  Events.Log := '';
  Edit.SetFocus;
  Key(VK_RETURN, $40000000);
  Check('segurar a tecla não repete', Events.Log = '', Events.Log);
  Ok.Enabled := False;
  Key(VK_RETURN);
  Check('desabilitado não responde', Events.Log = '', Events.Log);
  Ok.Enabled := True;
  Form.ActiveControl := nil;
  Key(VK_RETURN);
  Check('sem ninguém com o foco', Events.Log = 'Ok ', Events.Log);
end;

procedure TestModal;
var
  Field: TLMXEdit;
  Yes, Out_: TLMXButton;
  Got: Integer;
begin
  Dialog := TLMXForm.Create(nil);
  Dialog.Name := 'Dialog';
  Dialog.SetBounds(100, 100, 300, 120);
  Field := TLMXEdit.Create(Dialog);
  Field.Parent := Dialog;
  Yes := TLMXButton.Create(Dialog);
  Yes.Name := 'Yes';
  Yes.SetBounds(10, 60, 90, 32);
  Yes.Parent := Dialog;
  Yes.Default := True;
  Yes.ModalResult := mrYes;
  Yes.OnClick := @Events.Click;
  Out_ := TLMXButton.Create(Dialog);
  Out_.Name := 'Out';
  Out_.SetBounds(110, 60, 90, 32);
  Out_.Parent := Dialog;
  Out_.Cancel := True;
  Out_.ModalResult := mrCancel;
  Dialog.OnShow := @Events.SendKey;
  Dialog.OnClose := @Events.Close;

  Events.Log := '';
  Send := [VK_RETURN];
  Got := Dialog.ShowModal;
  Check('o Enter termina com o valor do botão', Got = mrYes, IntToStr(Got));
  Check('depois do OnClick e do OnClose', Events.Log = 'Yes close ', Events.Log);
  Check('os outros ficaram parados', MainStopped);
  Check('e voltaram', IsWindowEnabled(Form.Handle) and not IsWindowVisible(Dialog.Handle));
  Send := [VK_ESCAPE];
  Got := Dialog.ShowModal;
  Check('abrir de novo, e o Esc', Got = mrCancel, IntToStr(Got));
  Send := [0];
  Got := Dialog.ShowModal;
  Check('fechar a janela é mrCancel', Got = mrCancel, IntToStr(Got));
  Yes.OnClick := @Events.GiveUp;
  Send := [VK_RETURN, VK_ESCAPE];
  Got := Dialog.ShowModal;
  Check('o OnClick pode desistir', Got = mrCancel, IntToStr(Got));
  Yes.OnClick := nil;
  Dialog.OnCloseQuery := @Events.Query;
  Refusals := 1;
  Send := [VK_RETURN];
  Got := Dialog.ShowModal;
  Check('e o OnCloseQuery também', (Got = mrCancel) and (Refusals = 0), IntToStr(Got));
  Dialog.OnCloseQuery := nil;
  // O Free no fim do uso é o que mais se faz
  Dialog.Free;
  Draw;
  Check('o formulário principal continua', IsWindowVisible(Form.Handle));
end;

procedure TestStreaming;
var
  Stream: TMemoryStream;
  Text: TStringStream;
  Copy: TLMXButton;
begin
  Button.AutoSize := False;
  Button.Border.Assign(Ok.Border);
  Button.Border.Width := 1;
  Button.Border.Color := clRed;
  Button.Border.Visible := False;
  Button.ModalResult := mrOK;
  Stream := TMemoryStream.Create;
  Text := TStringStream.Create('');
  Stream.WriteComponent(Button);
  Stream.Position := 0;
  ObjectBinaryToText(Stream, Text);
  Check('ModalResult é gravado como número, igual à LCL', Pos('ModalResult = 1', Text.DataString) > 0, Text.DataString);
  Stream.Position := 0;
  Copy := TLMXButton.Create(nil);
  Stream.ReadComponent(Copy);
  Check('ler a cor não liga a borda desligada', (Copy.Border.Color = clRed) and not Copy.Border.Visible);
  Copy.Free;
  Text.Free;
  Stream.Free;
end;

function Add(AControl: TLMXControl; const AName: String; ALeft, ATop, AWidth, AHeight: Integer): TLMXControl;
begin
  AControl.Name := AName;
  AControl.SetBounds(ALeft, ATop, AWidth, AHeight);
  AControl.Parent := Form;
  Result := AControl;
end;

begin
  Events := TEvents.Create;
  Form := TLMXForm.Create(nil);
  Form.SetBounds(50, 50, 480, 320);
  Note := Add(TLMXLabel.Create(Form), 'Note', 20, 20, 200, 60) as TLMXLabel;
  Button := Add(TLMXButton.Create(Form), 'Button', 20, 60, 100, 32) as TLMXButton;
  Button.OnClick := @Events.Click;
  Panel := Add(TLMXPanel.Create(Form), 'Panel', 240, 20, 200, 120) as TLMXPanel;
  Panel.ShadowBlur := 0;
  Edit := Add(TLMXEdit.Create(Form), 'Edit', 20, 150, 200, 32) as TLMXEdit;
  Ok := Add(TLMXButton.Create(Form), 'Ok', 20, 200, 96, 32) as TLMXButton;
  Ok.OnClick := @Events.Click;
  No := Add(TLMXButton.Create(Form), 'No', 130, 200, 96, 32) as TLMXButton;
  No.OnClick := @Events.Click;
  Button.Visible := False;
  Form.Show;
  TestLabel;
  Button.Visible := True;
  TestButton;
  TestPanel;
  TestAnswers;
  TestModal;
  TestStreaming;
  Form.Free;
  Events.Free;
  WriteLn(Failures, ' falha(s)');
  Halt(Failures);
end.
