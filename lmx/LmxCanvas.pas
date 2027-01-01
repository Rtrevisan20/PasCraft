unit LmxCanvas;

{$mode objfpc}{$H+}

{
  A interface de desenho do LMX. Nenhum tipo do Skia aparece aqui: trocar de biblioteca é
  escrever outra unit que registre a sua própria fábrica em LmxCreateSurface.

  As medidas são em pontos (96 por polegada); a superfície aplica a escala da tela.
}

interface

type
  TLmxColor = type Cardinal; // $AARRGGBB

  TLmxRect = record
    Left, Top, Right, Bottom: Single;
  end;

  TLmxFont = record
    Name: String;
    Size: Single;
    Bold: Boolean;
  end;

  ILmxCanvas = interface
    ['{5B0B5C0E-6E0B-4C6B-9F2D-3C1B7F1A9D01}']
    procedure Clear(AColor: TLmxColor);
    procedure Save;
    procedure Restore;
    procedure Translate(AX, AY: Single);
    procedure ClipRect(const ARect: TLmxRect);
    procedure FillRound(const ARect: TLmxRect; ARadius: Single; AColor: TLmxColor);
    procedure StrokeRound(const ARect: TLmxRect; ARadius, AWidth: Single; AColor: TLmxColor);
    // ARect é a forma que faz a sombra
    procedure Shadow(const ARect: TLmxRect; ARadius, ABlur: Single; AColor: TLmxColor);
    // AY é a linha de base. AText em UTF-8
    procedure DrawText(const AText: String; AX, AY: Single; const AFont: TLmxFont;
      AColor: TLmxColor);
    function TextWidth(const AText: String; const AFont: TLmxFont): Single;
    // Os dois positivos, a partir da linha de base
    procedure FontHeight(const AFont: TLmxFont; out AAscent, ADescent: Single);
  end;

  // ABits: 32 bits por ponto (BGRA), de cima para baixo. Tem que viver mais que a superfície
  TLmxSurfaceFactory = function(ABits: Pointer; AWidth, AHeight, AStride: Integer;
    AScale: Single): ILmxCanvas;

var
  LmxCreateSurface: TLmxSurfaceFactory = nil;

function LmxRect(ALeft, ATop, ARight, ABottom: Single): TLmxRect;
function LmxInflate(const ARect: TLmxRect; AX, AY: Single): TLmxRect;
function LmxOffset(const ARect: TLmxRect; AX, AY: Single): TLmxRect;
function LmxFont(const AName: String; ASize: Single; ABold: Boolean = False): TLmxFont;

{ Lê a letra que começa em AIndex e põe AIndex na seguinte. Um byte inválido vale $FFFD }
function LmxNextChar(const AText: String; var AIndex: Integer): Cardinal;
{ O texto em uma linha e dentro de AWidth, com "…" no fim se não couber inteiro }
function LmxFitText(const ACanvas: ILmxCanvas; const AText: String; const AFont: TLmxFont;
  AWidth: Single): String;

implementation

uses
  SysUtils;

function LmxRect(ALeft, ATop, ARight, ABottom: Single): TLmxRect;
begin
  Result.Left := ALeft;
  Result.Top := ATop;
  Result.Right := ARight;
  Result.Bottom := ABottom;
end;

function LmxInflate(const ARect: TLmxRect; AX, AY: Single): TLmxRect;
begin
  Result := LmxRect(ARect.Left - AX, ARect.Top - AY, ARect.Right + AX, ARect.Bottom + AY);
end;

function LmxOffset(const ARect: TLmxRect; AX, AY: Single): TLmxRect;
begin
  Result := LmxRect(ARect.Left + AX, ARect.Top + AY, ARect.Right + AX, ARect.Bottom + AY);
end;

function LmxFont(const AName: String; ASize: Single; ABold: Boolean): TLmxFont;
begin
  Result.Name := AName;
  Result.Size := ASize;
  Result.Bold := ABold;
end;

function LmxNextChar(const AText: String; var AIndex: Integer): Cardinal;
var
  First: Byte;
  Extra, I: Integer;
begin
  First := Ord(AText[AIndex]);
  Inc(AIndex);
  case First of
    $00..$7F: Exit(First);
    $C2..$DF: Extra := 1;
    $E0..$EF: Extra := 2;
    $F0..$F4: Extra := 3;
  else
    Exit($FFFD);
  end;
  Result := First and ($3F shr Extra);
  for I := 1 to Extra do
  begin
    if (AIndex > Length(AText)) or (Ord(AText[AIndex]) and $C0 <> $80) then
      Exit($FFFD);
    Result := Result shl 6 or (Ord(AText[AIndex]) and $3F);
    Inc(AIndex);
  end;
end;

{ Faz parte do desenho da letra anterior, e não pode ser separado dela }
function Joined(ACharacter: Cardinal): Boolean;
begin
  case ACharacter of
    $0300..$036F, $200D, $20D0..$20FF, $FE00..$FE0F, $1F3FB..$1F3FF: Result := True;
  else
    Result := False;
  end;
end;

function LmxFitText(const ACanvas: ILmxCanvas; const AText: String; const AFont: TLmxFont;
  AWidth: Single): String;
const
  Ellipsis = #$E2#$80#$A6; // …
var
  // Onde o texto pode ser cortado: quantos bytes ficam
  Cuts: array of Integer;
  Text: String;
  Count, I, Start, Low, High, Middle, Limit: Integer;
  Character, Before: Cardinal;
  Whole: Boolean;
begin
  if (AText = '') or (AWidth <= 0) then
    Exit('');
  // Um texto enorme não é medido inteiro: nenhuma letra é mais estreita que um ponto
  Limit := Length(AText);
  Whole := Limit <= 4 * AWidth + 64;
  if not Whole then
    Limit := Trunc(4 * AWidth + 64);
  Text := '';
  SetLength(Cuts, Limit + 1);
  Count := 0;
  Before := 0;
  I := 1;
  while I <= Limit do
  begin
    Start := I;
    Character := LmxNextChar(AText, I);
    if not Joined(Character) and (Before <> $200D) then
    begin
      Cuts[Count] := Length(Text);
      Inc(Count);
    end;
    if (Character < 32) or (Character = 127) then
    begin
      // A quebra de linha do Windows são duas letras, e vale um espaço só
      if (Character <> 10) or (Before <> 13) then
        Text := Text + ' ';
    end
    else
      Text := Text + Copy(AText, Start, I - Start);
    Before := Character;
  end;
  if Whole and (ACanvas.TextWidth(Text, AFont) <= AWidth) then
    Exit(Text);

  // O maior pedaço que cabe com o sinal no fim
  Low := 0;
  High := Count - 1;
  while Low < High do
  begin
    Middle := (Low + High + 1) div 2;
    if ACanvas.TextWidth(Copy(Text, 1, Cuts[Middle]) + Ellipsis, AFont) <= AWidth then
      Low := Middle
    else
      High := Middle - 1;
  end;
  Result := TrimRight(Copy(Text, 1, Cuts[Low])) + Ellipsis;
  if ACanvas.TextWidth(Result, AFont) > AWidth then
    Result := '';
end;

initialization
  // Os textos do LMX são em UTF-8, com qualquer idioma no Windows
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);

end.
