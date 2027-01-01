program LMXLayoutTest;

{$mode objfpc}{$H+}
{$apptype console}

{ Confere Align, Anchors, Margins, Padding e Constraints, sem janela e em uma janela de verdade. }

uses
  Windows, Classes, SysUtils, LMX.Controls, LMX.ExtCtrls, LMX.StdCtrls, LMX.Forms;

var
  Failures: Integer = 0;
  Root: TLMXPanel;

procedure Check(const AName, AExpected: String; AControl: TLMXControl);
var
  Got: String;
begin
  Got := Format('%d,%d %dx%d', [AControl.Left, AControl.Top, AControl.Width, AControl.Height]);
  if Got = AExpected then
    WriteLn('ok     ', AName)
  else
  begin
    Inc(Failures);
    WriteLn('FALHOU ', AName, ': esperava ', AExpected, ' e veio ', Got);
  end;
end;

function Panel(AParent: TLMXControl; ALeft, ATop, AWidth, AHeight: Integer;
  AAlign: TLMXAlign = alNone): TLMXPanel;
begin
  Result := TLMXPanel.Create(AParent);
  Result.SetBounds(ALeft, ATop, AWidth, AHeight);
  Result.Parent := AParent;
  Result.Align := AAlign;
end;

procedure NewRoot;
begin
  Root.Free;
  Root := TLMXPanel.Create(nil);
  Root.SetBounds(0, 0, 400, 300);
end;

procedure TestAlign;
var
  Top, Bottom, Left, Right, Client, Second: TLMXPanel;
begin
  NewRoot;
  Client := Panel(Root, 5, 5, 50, 50, alClient);
  Check('alClient sozinho', '0,0 400x300', Client);
  Left := Panel(Root, 5, 5, 60, 50, alLeft);
  Right := Panel(Root, 300, 5, 70, 50, alRight);
  Top := Panel(Root, 5, 5, 50, 40, alTop);
  Bottom := Panel(Root, 5, 200, 50, 30, alBottom);
  Check('alTop', '0,0 400x40', Top);
  Check('alBottom', '0,270 400x30', Bottom);
  Check('alLeft entre os dois', '0,40 60x230', Left);
  Check('alRight', '330,40 70x230', Right);
  Check('alClient com o que sobra', '60,40 270x230', Client);
  Second := Panel(Root, 0, 100, 10, 20, alTop);
  Check('o segundo alTop fica embaixo', '0,40 400x20', Second);
  Second.SetBounds(0, -5, 400, 20);
  Check('arrastar muda a ordem', '0,0 400x20', Second);
  Check('e o primeiro desce', '0,20 400x40', Top);
  Root.SetBounds(0, 0, 500, 200);
  Check('o pai muda de tamanho', '60,60 370x110', Client);
  Second.Free;
  Check('um que sai devolve o lugar', '60,40 370x130', Client);
  Top.Align := alNone;
  Check('sem Align volta à largura de antes', '0,0 50x40', Top);
  Check('e o lugar dele fica livre', '60,0 370x170', Client);
  Root.SetBounds(0, 0, 10, 10);
  Check('não cabe: nada fica negativo', '60,0 1x1', Client);
  Root.SetBounds(0, 0, 400, 300);
  Check('e volta ao normal', '60,0 270x270', Client);
end;

procedure TestSpacing;
var
  Top, Client: TLMXPanel;
begin
  NewRoot;
  Root.Padding.Around := 10;
  Root.Padding.Left := 5;
  Top := Panel(Root, 0, 0, 50, 40, alTop);
  Client := Panel(Root, 0, 0, 50, 50, alClient);
  Check('Padding em cima', '15,10 375x40', Top);
  Check('Padding no resto', '15,50 375x240', Client);
  Top.Margins.Bottom := 8;
  Top.Margins.Left := 2;
  Check('Margins do alTop', '17,10 373x40', Top);
  Check('o resto respeita a margem', '15,58 375x232', Client);
  Client.Margins.Around := 3;
  Check('margem em volta', '18,61 369x226', Client);
  Client.Align := alRight;
  Client.Width := 100;
  Check('margem à direita', '287,61 100x226', Client);
end;

procedure TestAnchors;
var
  A, B, C, D, Inner: TLMXPanel;
  I: Integer;
begin
  NewRoot;
  A := Panel(Root, 300, 250, 80, 30);
  A.Anchors := [akRight, akBottom];
  B := Panel(Root, 10, 10, 380, 20);
  B.Anchors := [akLeft, akTop, akRight];
  C := Panel(Root, 150, 100, 100, 100);
  C.Anchors := [];
  D := Panel(Root, 20, 50, 50, 50);
  Root.SetBounds(0, 0, 500, 400);
  Check('preso à direita e embaixo', '400,350 80x30', A);
  Check('estica', '10,10 480x20', B);
  Check('fica no meio', '200,150 100x100', C);
  Check('o comum não anda', '20,50 50x50', D);
  Root.SetBounds(0, 0, 50, 50);
  for I := 1 to 77 do
    Root.SetBounds(0, 0, 50 + I * 3, 50 + I);
  Root.SetBounds(0, 0, 400, 300);
  Check('ida e volta sem acumular erro', '300,250 80x30', A);
  Check('o que esticou também volta', '10,10 380x20', B);
  A.Left := 200;
  Root.SetBounds(0, 0, 410, 300);
  Check('conta do lugar novo', '210,250 80x30', A);
  // Um dentro do outro
  NewRoot;
  A := Panel(Root, 0, 0, 100, 100, alClient);
  Inner := Panel(A, 340, 10, 50, 20);
  Inner.Anchors := [akTop, akRight];
  Root.SetBounds(0, 0, 450, 300);
  Check('acompanha um pai com alClient', '390,10 50x20', Inner);
end;

procedure TestConstraints;
var
  A: TLMXPanel;
begin
  NewRoot;
  A := Panel(Root, 0, 0, 100, 100);
  A.Constraints.MinWidth := 120;
  A.Constraints.MaxHeight := 60;
  Check('limites na hora', '0,0 120x60', A);
  A.SetBounds(0, 0, 10, 500);
  Check('limites ao mudar', '0,0 120x60', A);
  A.Align := alClient;
  Check('alClient respeita o máximo', '0,0 400x60', A);
end;

const
  Saved =
    'object Root: TLMXPanel'#10'  Width = 400'#10'  Height = 300'#10
    + '  object Side: TLMXPanel'#10'    Left = 300'#10'    Width = 100'#10'    Height = 300'#10'    Align = alRight'#10
    + '    object Inner: TLMXPanel'#10'      Left = 20'#10'      Top = 260'#10'      Width = 70'#10'      Height = 30'#10
    + '      Anchors = [akLeft, akRight, akBottom]'#10'    end'#10'  end'#10
    + '  object Rest: TLMXPanel'#10'    Width = 292'#10'    Height = 300'#10'    Align = alClient'#10'    Margins.Right = 8'#10
    + '  end'#10'end'#10;

procedure TestSaved;
var
  Text: TStringStream;
  Binary: TMemoryStream;
  Loaded: TLMXPanel;
  Again: String;
begin
  Text := TStringStream.Create(Saved);
  Binary := TMemoryStream.Create;
  Loaded := TLMXPanel.Create(nil);
  try
    ObjectTextToBinary(Text, Binary);
    Binary.Position := 0;
    Binary.ReadComponent(Loaded);
    Check('lido do .lfm', '0,0 292x300', Loaded.FindComponent('Rest') as TLMXControl);
    Loaded.SetBounds(0, 0, 400, 350);
    Check('os Anchors contam do que está no .lfm', '20,310 70x30', Loaded.FindComponent('Inner') as TLMXControl);
    Loaded.SetBounds(0, 0, 400, 300);
    Binary.Clear;
    Binary.WriteComponent(Loaded);
    Binary.Position := 0;
    Text.Size := 0;
    ObjectBinaryToText(Binary, Text);
    Again := Text.DataString;
    if (Pos('Margins.Right = 8', Again) = 0) or (Pos('Align = alClient', Again) = 0)
      or (Pos('Padding', Again) > 0) or (Pos('Constraints', Again) > 0)
      or (Pos('Anchors = [akLeft, akRight, akBottom]', StringReplace(Again, '  ', '', [rfReplaceAll])) = 0) then
    begin
      Inc(Failures);
      WriteLn('FALHOU grava só o que mudou:'#10, Again);
    end
    else
      WriteLn('ok     grava só o que mudou');
  finally
    Loaded.Free;
    Binary.Free;
    Text.Free;
  end;
end;

procedure TestWindow;
var
  Form: TLMXForm;
  Client: TLMXPanel;
  Frame, Inside: TRect;
  Scale: Single;

  procedure Resize(AWidth, AHeight: Integer);
  begin
    SetWindowPos(Form.Handle, 0, 0, 0, Round(AWidth * Scale) + Frame.Right, Round(AHeight * Scale) + Frame.Bottom,
      SWP_NOMOVE or SWP_NOZORDER or SWP_NOACTIVATE);
  end;

begin
  Form := TLMXForm.Create(nil);
  Form.SetBounds(-5000, 0, 400, 300);
  Client := Panel(Form, 0, 0, 10, 10, alClient);
  Form.Show;
  Scale := Form.Scale;
  Check('a janela nasce com o tamanho pedido', '-5000,0 400x300', Form);
  GetWindowRect(Form.Handle, Frame);
  GetClientRect(Form.Handle, Inside);
  Frame := Rect(0, 0, Frame.Right - Frame.Left - Inside.Right, Frame.Bottom - Frame.Top - Inside.Bottom);
  Resize(600, 420);
  Check('o formulário acompanha a janela', '-5000,0 600x420', Form);
  Check('e os controles também', '0,0 600x420', Client);
  Form.Width := 500;
  Check('mudar pelo código', '0,0 500x420', Client);
  GetClientRect(Form.Handle, Inside);
  if Inside.Right <> Round(500 * Scale) then
  begin
    Inc(Failures);
    WriteLn('FALHOU a janela não acompanhou o código: ', Inside.Right);
  end;
  Form.Constraints.MinWidth := 300;
  Form.Constraints.MaxHeight := 450;
  Resize(200, 900);
  Check('a janela respeita os limites', '-5000,0 300x450', Form);
  ShowWindow(Form.Handle, SW_SHOWMINNOACTIVE);
  Check('minimizar não muda o tamanho', '-5000,0 300x450', Form);
  Form.Free;
end;

begin
  TestAlign;
  TestSpacing;
  TestAnchors;
  TestConstraints;
  TestSaved;
  TestWindow;
  Root.Free;
  WriteLn(Failures, ' falha(s)');
  Halt(Ord(Failures > 0));
end.
