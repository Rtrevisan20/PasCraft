program TesteCraftSkia;

{$mode objfpc}{$H+}{$codepage utf8}

{
  Confere o CraftSkia em qualquer sistema, sem janela. Com uma pasta no primeiro parâmetro, salva
  nela um desenho, em desenho.bmp.
}

uses
  Classes, SysUtils, Math, CraftSkia, CraftSkia.Fonts;

const
  Width = 240;
  Height = 120;

var
  Bits: array[0..Width * Height - 1] of Cardinal;
  // Ninguém pode escrever fora da imagem
  Guard: array[0..Width * 8] of Cardinal;
  Canvas: TSkiaCanvas;
  Failures: Integer = 0;

procedure Check(const AWhat: String; AOk: Boolean);
begin
  if AOk then
    WriteLn('ok     ', AWhat)
  else
  begin
    WriteLn('FALHOU ', AWhat);
    Inc(Failures);
  end;
end;

procedure CheckColor(const AWhat: String; AX, AY: Integer; AColor: Cardinal; ANear: Integer = 1);
var
  Found: Cardinal;
  I: Integer;
  Ok: Boolean;
begin
  Found := Bits[AY * Width + AX];
  Ok := True;
  for I := 0 to 2 do
    Ok := Ok and (Abs(Integer(Found shr (I * 8) and 255) - Integer(AColor shr (I * 8) and 255)) <= ANear);
  Check(AWhat + ' ' + IntToHex(Found, 8), Ok);
end;

{ Quantos pontos do retângulo não são brancos }
function Inked(ALeft, ATop, ARight, ABottom: Integer): Integer;
var
  X, Y: Integer;
begin
  Result := 0;
  for Y := ATop to ABottom - 1 do
    for X := ALeft to ARight - 1 do
      if Bits[Y * Width + X] <> $FFFFFFFF then
        Inc(Result);
end;

procedure TestShapes;
begin
  Canvas.Clear($FFFFFFFF);
  Canvas.FillRound(SkiaRect(10, 10, 50, 30), 0, $FF112233);
  CheckColor('o retângulo começa no ponto certo', 10, 10, $FF112233);
  CheckColor('e termina no ponto certo', 49, 29, $FF112233);
  CheckColor('sem passar dele', 50, 29, $FFFFFFFF);
  Canvas.Clear($FFFFFFFF);
  Canvas.FillRound(SkiaRect(10.5, 10, 20, 20), 0, $FF000000);
  CheckColor('meio ponto sai pela metade', 10, 15, $FF7F7F7F, 2);
  Canvas.Clear($FFFFFFFF);
  Canvas.FillRound(SkiaRect(10, 10, 50, 50), 999, $FF000000);
  CheckColor('o raio grande demais faz um círculo', 11, 11, $FFFFFFFF);
  CheckColor('cheio no meio', 30, 30, $FF000000);
  Canvas.Clear($FFFFFFFF);
  Canvas.FillRound(SkiaRect(10, 10, 50, 50), 0, $80000000);
  CheckColor('a cor com opacidade se mistura', 30, 30, $FF7F7F7F, 2);
  Canvas.Clear($FFFFFFFF);
  Canvas.StrokeRound(SkiaRect(10, 10, 50, 50), 6, 2, $FFFF0000);
  CheckColor('a linha fica dentro', 11, 30, $FFFF0000);
  CheckColor('tem a espessura pedida', 12, 30, $FFFFFFFF);
  CheckColor('e não preenche', 30, 30, $FFFFFFFF);
  Canvas.Clear($FFFFFFFF);
  Canvas.StrokeRound(SkiaRect(10, 10, 14, 14), 0, 9, $FFFF0000);
  Check('uma linha grossa demais só preenche', Inked(0, 0, Width, Height) = 16);
end;

procedure TestState;
begin
  Canvas.Clear($FFFFFFFF);
  Canvas.Save;
  Canvas.Translate(20, 20);
  Canvas.ClipRect(SkiaRect(0, 0, 10, 10));
  Canvas.FillRound(SkiaRect(-50, -50, 90, 90), 0, $FF000000);
  Canvas.DrawText('cortado cortado', -10, 20, SkiaFont('Arial', 30), $FF000000);
  Canvas.Shadow(SkiaRect(0, 0, 60, 60), 4, 8, $FF000000);
  Canvas.Restore;
  Check('nada sai do recorte', Inked(0, 0, Width, Height) = 100);
  Canvas.FillRound(SkiaRect(0, 0, 5, 5), 0, $FF000000);
  CheckColor('o Restore volta ao lugar de antes', 0, 0, $FF000000);

  Canvas.Clear($FFFFFFFF);
  Canvas.SaveOpacity(0.5);
  Canvas.FillRound(SkiaRect(10, 10, 50, 50), 0, $FF000000);
  Canvas.FillRound(SkiaRect(20, 20, 40, 40), 0, $FF000000);
  Canvas.Restore;
  CheckColor('a opacidade vale para o conjunto', 15, 15, $FF7F7F7F, 2);
  CheckColor('e não soma onde há dois', 30, 30, $FF7F7F7F, 2);

  Canvas.Save;
  Canvas.ClipRect(SkiaRect(5.5, 5.5, 5.5, 5.5));
  Canvas.SaveOpacity(0.5);
  Canvas.Clear($FF00FF00);
  Canvas.SaveOpacity(0.5);
  Canvas.FillRound(SkiaRect(0, 0, 200, 200), 3, $FF000000);
  Canvas.Restore;
  Canvas.Restore;
  Canvas.Restore;
  CheckColor('um recorte vazio não desenha nada', 5, 5, $FFFFFFFF);
  Canvas.Restore;
  Canvas.Restore;
  Check('um Restore a mais não faz nada', True);
end;

procedure TestShadow;
begin
  Canvas.Clear($FFFFFFFF);
  Canvas.Shadow(SkiaRect(40, 40, 200, 80), 6, 12, $FF000000);
  Check('o fundo continua sem transparência', Bits[60 * Width + 40] shr 24 = 255);
  CheckColor('a sombra é cheia no meio', 120, 60, $FF000000, 2);
  CheckColor('metade na borda', 40, 60, $FF777777, 4);
  CheckColor('e some longe', 15, 60, $FFFFFFFF);
  Check('igual dos dois lados', (Bits[60 * Width + 36] = Bits[60 * Width + 203])
    and (Bits[36 * Width + 120] = Bits[83 * Width + 120]));
end;

procedure TestText;
var
  Font: TSkiaFont;
  Ascent, Descent, Wide: Single;
  Index: Integer;
begin
  Font := SkiaFont('Uma fonte que não existe', 20);
  Canvas.Clear($FFFFFFFF);
  Canvas.DrawText('Ação', 10, 40, Font, $FF000000);
  Wide := Canvas.TextWidth('Ação', Font);
  Canvas.FontHeight(Font, Ascent, Descent);
  Check(Format('sem a fonte pedida, usa outra: %.2f %.2f %.2f', [Wide, Ascent, Descent]), (Wide > 25) and (Ascent > 10) and (Descent > 2));
  Check('o texto aparece', Inked(10, 20, 10 + Ceil(Wide), 48) > 60);
  Check('e só no lugar dele', Inked(0, 0, Width, Height) = Inked(8, 18, 12 + Ceil(Wide), 48));
  Check('a largura soma', SameValue(Canvas.TextWidth('AçãoAção', Font), Wide * 2, 0.01));
  Check('o vazio não tem largura', Canvas.TextWidth('', Font) = 0);
  Index := 1;
  Check('um byte inválido vira um sinal', (SkiaNextChar(#$C3'a', Index) = $FFFD) and (Index = 2));
  Canvas.DrawText(#$C3#$FF'a'#$F0#$9F, 10, 80, Font, $FF000000);
  Font.Underline := True;
  Font.Size := 0;
  Canvas.DrawText('sem tamanho', 10, 80, Font, $FF000000);
  Font.Size := 400;
  Canvas.DrawText('Wg', -100, 90, Font, $FF000000);
  Check('uma letra maior que a imagem', Inked(0, 0, Width, Height) > 100);
end;

{ Um arquivo de fonte com defeito não pode derrubar nem prender o programa }
procedure TestBrokenFonts(const AFile: String);
var
  Data: TMemoryStream;
  Copy_: String;
  Face: TSkiaTypeface;
  Round_, I: Integer;
  Opened, Glyph: Integer;
begin
  if not FileExists(AFile) then
  begin
    WriteLn('sem a fonte ', AFile, ': não testei as com defeito');
    Exit;
  end;
  Copy_ := GetTempFileName;
  Opened := 0;
  RandSeed := 7;
  Data := TMemoryStream.Create;
  try
    for Round_ := 1 to 60 do
    begin
      Data.LoadFromFile(AFile);
      for I := 1 to 400 do
        PByte(Data.Memory)[Random(Integer(Data.Size) - 400) + 400] := Random(256);
      if Round_ mod 5 = 0 then
        Data.Size := Data.Size div 2;
      Data.SaveToFile(Copy_);
      try
        Face := TSkiaTypeface.Create(Copy_, 0);
        try
          Inc(Opened);
          for I := 32 to 255 do
          begin
            Glyph := Face.GlyphOf(I);
            Face.Advance(Glyph);
            Face.Layers(Glyph);
            Face.Outline(Glyph, 12);
          end;
        finally
          Face.Free;
        end;
      except
        on E: EAccessViolation do
          raise;
        on E: ERangeError do
          raise;
        // Recusar o arquivo é uma boa resposta
        on E: Exception do ;
      end;
    end;
  finally
    Data.Free;
    DeleteFile(Copy_);
  end;
  Check(Format('fontes com defeito: %d abertas de 60', [Opened]), Opened > 0);
end;

procedure SavePicture(const AFolder: String);
var
  Stream: TFileStream;
  Font: TSkiaFont;
begin
  Canvas.Clear($FFF3F3F3);
  Canvas.Shadow(SkiaRect(12, 15, 228, 108), 8, 10, $50000000);
  Canvas.FillRound(SkiaRect(12, 12, 228, 105), 8, $FFFFFFFF);
  Canvas.StrokeRound(SkiaRect(12, 12, 228, 105), 8, 1, $FFDCDCDC);
  Font := SkiaFont('Segoe UI', 12);
  Canvas.DrawText('João da Conceição, 123', 24, 38, Font, $FF202020);
  Font.Bold := True;
  Canvas.DrawText('Sem nenhuma DLL', 24, 58, Font, $FF2C6AA0);
  Canvas.FillRound(SkiaRect(24, 70, 110, 94), 6, $FF2C6AA0);
  Canvas.DrawText('Gravar', 48, 86, SkiaFont('Segoe UI', 12), $FFFFFFFF);
  Stream := TFileStream.Create(IncludeTrailingPathDelimiter(AFolder) + 'desenho.bmp', fmCreate);
  try
    Stream.WriteWord($4D42);
    Stream.WriteDWord(54 + SizeOf(Bits));
    Stream.WriteDWord(0);
    Stream.WriteDWord(54);
    Stream.WriteDWord(40);
    Stream.WriteDWord(Width);
    Stream.WriteDWord(Cardinal(-Height)); // de cima para baixo
    Stream.WriteDWord(1 or 32 shl 16);
    Stream.WriteDWord(0);
    Stream.WriteDWord(SizeOf(Bits));
    Stream.WriteDWord(0);
    Stream.WriteDWord(0);
    Stream.WriteQWord(0);
    Stream.WriteBuffer(Bits, SizeOf(Bits));
  finally
    Stream.Free;
  end;
end;

var
  I: Integer;
  Untouched: Boolean;
begin
  FillDWord(Guard, Length(Guard), $5A5A5A5A);
  Canvas := TSkiaCanvas.Create(@Bits, Width, Height, Width * 4, 1);
  try
    TestShapes;
    TestState;
    TestShadow;
    TestText;
    {$IFDEF WINDOWS}
    TestBrokenFonts(GetEnvironmentVariable('SystemRoot') + '\Fonts\arial.ttf');
    {$ELSE}
    TestBrokenFonts('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf');
    {$ENDIF}
    if ParamCount > 0 then
      SavePicture(ParamStr(1));
  finally
    Canvas.Free;
  end;
  Untouched := True;
  for I := 0 to High(Guard) do
    Untouched := Untouched and (Guard[I] = $5A5A5A5A);
  Check('nada foi escrito fora da imagem', Untouched);
  WriteLn(Failures, ' falha(s)');
  ExitCode := Ord(Failures > 0);
end.
