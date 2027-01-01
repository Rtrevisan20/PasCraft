program LMXEditTest;

{$mode objfpc}{$H+}
{$apptype console}

{ Confere as linhas em volta do campo de texto e as propriedades dele, em uma janela de verdade. }

uses
  Windows, Messages, Classes, SysUtils, LMX.Graphics, LMX.Controls, LMX.StdCtrls, LMX.Forms;

type
  TCounter = class
    Count: Integer;
    procedure Done(ASender: TObject);
  end;

var
  Failures: Integer = 0;
  Form: TLMXForm;
  Edit, Other: TLMXEdit;
  Counter: TCounter;

procedure TCounter.Done(ASender: TObject);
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

{ A cor em um ponto do campo, $RRGGBB }
function Pixel(AX, AY: Integer): Cardinal;
begin
  Result := PCardinal(Form.Bits)[Round((Edit.Top + AY + 0.5) * Form.Scale - 0.5) * Form.PixelWidth
    + Round((Edit.Left + AX + 0.5) * Form.Scale - 0.5)] and $FFFFFF;
end;

{ No meio de cada lado, as cores de fora para dentro: esquerda, cima, direita e baixo }
function Sides(ADepth: Integer = 0): String;
var
  X, Y: Integer;
begin
  Draw;
  X := Edit.Width div 2;
  Y := Edit.Height div 2;
  Result := IntToHex(Pixel(ADepth, Y), 6) + ' ' + IntToHex(Pixel(X, ADepth), 6) + ' '
    + IntToHex(Pixel(Edit.Width - 1 - ADepth, Y), 6) + ' ' + IntToHex(Pixel(X, Edit.Height - 1 - ADepth), 6);
end;

procedure CheckSides(const AName, AExpected: String; ADepth: Integer = 0);
var
  Got: String;
begin
  Got := Sides(ADepth);
  Check(AName, Got = AExpected, 'esperava ' + AExpected + ' e veio ' + Got);
end;

procedure CheckText(const AName, AExpected: String);
begin
  Check(AName, Edit.Text = AExpected, 'esperava "' + AExpected + '" e veio "' + Edit.Text + '"');
end;

{ A primeira e a última coluna com alguma letra }
procedure Written(out AFirst, ALast: Integer);
var
  X, Y: Integer;
begin
  Draw;
  AFirst := -1;
  ALast := -1;
  for X := 5 to Edit.Width - 6 do
    for Y := 5 to Edit.Height - 6 do
      if Pixel(X, Y) <> $FFFFFF then
      begin
        if AFirst < 0 then
          AFirst := X;
        ALast := X;
      end;
end;

procedure Key(ACode: WPARAM);
begin
  SendMessageW(Form.Handle, WM_KEYDOWN, ACode, 0);
end;

procedure TypeText(const AText: String);
var
  Letter: WideChar;
begin
  for Letter in UTF8Decode(AText) do
    SendMessageW(Form.Handle, WM_CHAR, Ord(Letter), 0);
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

procedure TestLines;
begin
  Edit.SetFocus;
  CheckSides('com o foco, a linha de sempre', '2C6AA0 2C6AA0 2C6AA0 2C6AA0');
  CheckSides('com 2 pixels', '2C6AA0 2C6AA0 2C6AA0 2C6AA0', 1);
  CheckSides('e não 3', 'FFFFFF FFFFFF FFFFFF FFFFFF', 2);
  Edit.FocusLine.Color := clRed;
  Edit.FocusLine.Width := 4;
  CheckSides('outra cor e espessura', 'FF0000 FF0000 FF0000 FF0000', 3);
  Edit.FocusLine.Sides := [lsBottom];
  CheckSides('só embaixo: nos outros fica a borda', 'C4C4C4 C4C4C4 C4C4C4 FF0000');
  Edit.Border.Visible := False;
  CheckSides('e sem ela, nada', 'FFFFFF FFFFFF FFFFFF FF0000');
  Edit.FocusLine.Sides := [lsLeft];
  CheckSides('só na esquerda', 'FF0000 FFFFFF FFFFFF FFFFFF');
  Edit.FocusLine.Sides := [lsLeft, lsBottom];
  CheckSides('em dois lados', 'FF0000 FFFFFF FFFFFF FF0000');
  // No canto arredondado, a curva liga os dois
  Check('com a curva entre eles', Pixel(2, Edit.Height - 3) = $FF0000, IntToHex(Pixel(2, Edit.Height - 3), 6));
  SavePng('edit-dois-lados.bmp');
  Edit.FocusLine.Visible := False;
  CheckSides('desligada', 'FFFFFF FFFFFF FFFFFF FFFFFF');
  Edit.Border.Visible := True;
  CheckSides('desligada, com a borda', 'C4C4C4 C4C4C4 C4C4C4 C4C4C4');
  Other.SetFocus;
  Edit.FocusLine.Visible := True;
  Edit.Border.Color := clGreen;
  Edit.Border.Sides := [lsBottom];
  CheckSides('a borda sem o foco também muda', 'FFFFFF FFFFFF FFFFFF 008000');
  Edit.CornerRadius := 0;
  Edit.Border.Sides := AllLineSides;
  Draw;
  Check('cantos retos', Pixel(0, 0) = $008000, IntToHex(Pixel(0, 0), 6));
  Edit.CornerRadius := 6;
  Edit.Border.Color := clDefault;
  Edit.FocusLine.Color := clDefault;
  Edit.FocusLine.Width := 2;
  Edit.FocusLine.Sides := AllLineSides;
end;

procedure TestText;
var
  First, Last, Middle: Integer;
begin
  Other.SetFocus;
  Edit.Text := 'iii';
  Written(First, Last);
  Check('à esquerda', First < 14, IntToStr(First));
  Edit.Alignment := taRightJustify;
  Written(First, Last);
  Check('à direita', (First > 150) and (Last > Edit.Width - 16), IntToStr(First));
  SendMessageW(Form.Handle, WM_LBUTTONDOWN, 0, MakeLParam(Round((Edit.Left + 20) * Form.Scale), Round((Edit.Top + 15) * Form.Scale)));
  SendMessageW(Form.Handle, WM_LBUTTONUP, 0, MakeLParam(Round((Edit.Left + 20) * Form.Scale), Round((Edit.Top + 15) * Form.Scale)));
  Check('o clique antes do texto', Edit.Caret = 0, IntToStr(Edit.Caret));
  Other.SetFocus;
  Edit.Alignment := taCenter;
  Written(First, Last);
  Middle := (First + Last) div 2;
  Check('no meio', Abs(Middle - Edit.Width div 2) < 4, IntToStr(Middle));
  Edit.Text := '';
  Edit.Alignment := taLeftJustify;
  Written(First, Last);
  Check('vazio', First = -1);
  Edit.TextHint := 'Seu nome';
  Written(First, Last);
  Check('a dica à esquerda', (First >= 8) and (First < 14), IntToStr(First));
  Edit.Alignment := taRightJustify;
  Written(First, Last);
  Check('a dica à direita', (First > 100) and (Last > Edit.Width - 16), IntToStr(First));
  Edit.Alignment := taLeftJustify;
  Edit.Text := 'x';
  Written(First, Last);
  Check('some com um texto', Last < 20, IntToStr(Last));
  Edit.TextHint := '';
end;

procedure TestTyping;
begin
  Edit.Text := 'abc';
  Edit.SetFocus;
  Check('AutoSelect', UTF8Encode(Edit.Selected) = 'abc');
  Other.SetFocus;
  Edit.Text := 'abc';
  Edit.AutoSelect := False;
  Edit.SetFocus;
  Check('sem o AutoSelect', Edit.Selected = '');
  Edit.AutoSelect := True;

  Edit.ReadOnly := True;
  TypeText('d');
  Key(VK_BACK);
  Key(VK_DELETE);
  CheckText('ReadOnly não muda', 'abc');
  Check('nem mexe no cursor', (Edit.Caret = 3) and (Edit.Selected = ''), IntToStr(Edit.Caret));
  Edit.ReadOnly := False;

  Edit.CharCase := ecUppercase;
  CheckText('maiúsculas no que já havia', 'ABC');
  TypeText('ção');
  CheckText('e no que se digita', 'ABCÇÃO');
  Edit.Text := 'Maçã';
  CheckText('e pelo programa', 'MAÇÃ');
  Edit.CharCase := ecLowerCase;
  CheckText('minúsculas', 'maçã');
  Edit.CharCase := ecNormal;

  Edit.NumbersOnly := True;
  Edit.Text := '';
  TypeText('1a2-3,4');
  CheckText('NumbersOnly', '1234');
  Edit.SelectAll;
  TypeText('x');
  CheckText('uma letra recusada não apaga a seleção', '1234');
  Edit.NumbersOnly := False;

  Edit.Text := '';
  Edit.MaxLength := 3;
  TypeText('abcdef');
  CheckText('MaxLength', 'abc');
  Edit.MaxLength := 0;

  Counter := TCounter.Create;
  Edit.OnEditingDone := @Counter.Done;
  Key(VK_RETURN);
  Check('OnEditingDone com o Enter', Counter.Count = 1);
  Other.SetFocus;
  Check('e na saída', Counter.Count = 2);
  Edit.OnEditingDone := nil;
  Counter.Free;
end;

{ Com o PasswordChar, duas senhas do mesmo tamanho têm o mesmo desenho }
procedure TestPassword;
var
  First, Last, Wide: Integer;
begin
  Edit.Text := 'iiii';
  Edit.PasswordChar := '*';
  Written(First, Last);
  Edit.Text := 'WWWW';
  Written(First, Wide);
  Check('a senha não aparece', Last = Wide, IntToStr(Last) + ' ' + IntToStr(Wide));
  CheckText('e o texto é o de verdade', 'WWWW');
  Edit.PasswordChar := #0;
  Written(First, Wide);
  Check('e volta', Last <> Wide);
end;

procedure TestStreaming;
var
  Stream: TMemoryStream;
  Text: TStringStream;
  Copy: TLMXEdit;
begin
  Edit.Text := '';
  Stream := TMemoryStream.Create;
  Text := TStringStream.Create('');
  Stream.WriteComponent(Edit);
  Stream.Position := 0;
  ObjectBinaryToText(Stream, Text);
  Check('nada a gravar do que não mudou', (Pos('Line', Text.DataString) = 0) and (Pos('Border', Text.DataString) = 0)
    and (Pos('CornerRadius', Text.DataString) = 0) and (Pos('PasswordChar', Text.DataString) = 0), Text.DataString);
  Edit.FocusLine.Color := clPurple;
  Edit.FocusLine.Sides := [lsLeft, lsBottom];
  Edit.Border.Width := 3;
  Edit.PasswordChar := '#';
  Edit.Alignment := taCenter;
  Stream.Clear;
  Stream.WriteComponent(Edit);
  Stream.Position := 0;
  Copy := TLMXEdit.Create(nil);
  Stream.ReadComponent(Copy);
  Check('grava e lê', (Copy.FocusLine.Color = clPurple) and (Copy.FocusLine.Sides = [lsLeft, lsBottom])
    and (Copy.Border.Width = 3) and (Copy.PasswordChar = '#') and (Copy.Alignment = taCenter));
  Copy.Free;
  Text.Free;
  Stream.Free;
end;

begin
  Form := TLMXForm.Create(nil);
  Form.SetBounds(50, 50, 300, 160);
  Other := TLMXEdit.Create(Form);
  Other.SetBounds(20, 80, 200, 32);
  Other.Parent := Form;
  Edit := TLMXEdit.Create(Form);
  Edit.SetBounds(20, 20, 200, 32);
  Edit.Parent := Form;
  Form.Show;
  TestLines;
  TestText;
  TestTyping;
  TestPassword;
  TestStreaming;
  Form.Free;
  WriteLn(Failures, ' falha(s)');
  Halt(Failures);
end.
