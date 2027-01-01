program LMXSharp;

{$mode objfpc}{$H+}
{$apptype console}
{$R LMXDemo.rc}

{
  Compara a nitidez do texto do LMX com a do Windows (GDI com ClearType), no mesmo tamanho.
  Nitidez: a soma das diferenças entre pontos vizinhos, na linha, dividida pela tinta. Um
  texto borrado espalha a mesma tinta em degraus menores, e o número cai.
}

uses
  Windows, SysUtils, LMX.Canvas, LMX.Skia.Canvas;

const
  W = 900;
  H = 60;
  ClearType = 5; // CLEARTYPE_QUALITY
  Sample: UnicodeString = 'Nome (ação, coração, você, pingüim): João Conceição';

var
  Bits: Pointer;
  DC: HDC;

function Luma(X, Y: Integer): Double;
var
  P: PByte;
begin
  P := PByte(Bits) + (Y * W + X) * 4;
  Result := 0.114 * P[0] + 0.587 * P[1] + 0.299 * P[2];
end;

procedure Report(const AName: String);
var
  X, Y: Integer;
  Steps, Ink, Darkest: Double;
begin
  Steps := 0;
  Ink := 0;
  Darkest := 255;
  for Y := 0 to H - 1 do
    for X := 1 to W - 1 do
    begin
      Steps := Steps + Abs(Luma(X, Y) - Luma(X - 1, Y));
      Ink := Ink + 255 - Luma(X, Y);
      if Luma(X, Y) < Darkest then
        Darkest := Luma(X, Y);
    end;
  WriteLn(Format('%-24s nitidez %.3f   ponto mais escuro %3.0f', [AName, Steps / Ink, Darkest]));
end;

procedure Compare(AScale: Single);
var
  Font: HFONT;
  Canvas: ILMXCanvas;
begin
  Canvas := LMXCreateSurface(Bits, W, H, W * 4, AScale);
  Canvas.Clear($FFFFFFFF);
  Canvas.DrawText(UTF8Encode(Sample), 8, 24, LMXFont('Segoe UI', 12), $FF000000);
  Report(Format('LMX %.0f%%', [AScale * 100]));
  FillChar(Bits^, W * H * 4, 255);
  Font := CreateFontW(-Round(12 * AScale), 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0,
    ClearType, 0, 'Segoe UI');
  Font := SelectObject(DC, Font);
  TextOutW(DC, 12, 12, PWideChar(Sample), Length(Sample));
  GdiFlush;
  DeleteObject(SelectObject(DC, Font));
  Report(Format('Windows %.0f%%', [AScale * 100]));
end;

var
  Info: Windows.TBitmapInfo;
begin
  Info := Default(Windows.TBitmapInfo);
  Info.bmiHeader.biSize := SizeOf(Info.bmiHeader);
  Info.bmiHeader.biWidth := W;
  Info.bmiHeader.biHeight := -H;
  Info.bmiHeader.biPlanes := 1;
  Info.bmiHeader.biBitCount := 32;
  DC := CreateCompatibleDC(0);
  SelectObject(DC, CreateDIBSection(DC, Info, DIB_RGB_COLORS, Bits, 0, 0));
  Compare(1);
  Compare(1.5);
  DeleteDC(DC);
end.
