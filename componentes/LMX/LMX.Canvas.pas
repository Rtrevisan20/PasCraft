unit LMX.Canvas;

{$mode objfpc}{$H+}

{
  A interface de desenho do LMX. Nenhum tipo do Skia aparece aqui: trocar de biblioteca é
  escrever outra unit que registre a sua própria fábrica em LMXCreateSurface.

  As medidas são em pontos (96 por polegada); a superfície aplica a escala da tela.
}

interface

uses
  SysUtils;

type
  TLMXColor = type Cardinal; // $AARRGGBB

  TLMXRect = record
    Left, Top, Right, Bottom: Single;
  end;

  // A fonte de um desenho, com o tamanho em pontos da tela. A propriedade Font é TLMXFont
  TLMXFontData = record
    Name: String;
    Size: Single;
    Bold, Italic, Underline, StrikeOut: Boolean;
  end;

  ILMXCanvas = interface
    ['{5B0B5C0E-6E0B-4C6B-9F2D-3C1B7F1A9D01}']
    procedure Clear(AColor: TLMXColor);
    procedure Save;
    // O que vier até o Restore sai com esta opacidade, de 0 a 1
    procedure SaveOpacity(AOpacity: Single);
    procedure Restore;
    procedure Translate(AX, AY: Single);
    procedure ClipRect(const ARect: TLMXRect);
    procedure FillRound(const ARect: TLMXRect; ARadius: Single; AColor: TLMXColor);
    procedure StrokeRound(const ARect: TLMXRect; ARadius, AWidth: Single; AColor: TLMXColor);
    // ARect é a forma que faz a sombra
    procedure Shadow(const ARect: TLMXRect; ARadius, ABlur: Single; AColor: TLMXColor);
    // AY é a linha de base. AText em UTF-8
    procedure DrawText(const AText: String; AX, AY: Single; const AFont: TLMXFontData;
      AColor: TLMXColor);
    function TextWidth(const AText: String; const AFont: TLMXFontData): Single;
    // Os dois positivos, a partir da linha de base
    procedure FontHeight(const AFont: TLMXFontData; out AAscent, ADescent: Single);
  end;

  // ABits: 32 bits por ponto (BGRA), de cima para baixo. Tem que viver mais que a superfície
  TLMXSurfaceFactory = function(ABits: Pointer; AWidth, AHeight, AStride: Integer;
    AScale: Single): ILMXCanvas;

var
  LMXCreateSurface: TLMXSurfaceFactory = nil;

function LMXRect(ALeft, ATop, ARight, ABottom: Single): TLMXRect;
function LMXInflate(const ARect: TLMXRect; AX, AY: Single): TLMXRect;
function LMXOffset(const ARect: TLMXRect; AX, AY: Single): TLMXRect;
function LMXFont(const AName: String; ASize: Single; ABold: Boolean = False): TLMXFontData;

{ Lê a letra que começa em AIndex e põe AIndex na seguinte. Um byte inválido vale $FFFD }
function LMXNextChar(const AText: String; var AIndex: Integer): Cardinal;
{ O texto em uma linha e dentro de AWidth, com "…" no fim se não couber inteiro }
function LMXFitText(const ACanvas: ILMXCanvas; const AText: String; const AFont: TLMXFontData;
  AWidth: Single): String;
{ O texto em linhas. AWidth: quebra entre as palavras o que não couber, ou 0 para só seguir as
  quebras do texto }
function LMXBreakText(const ACanvas: ILMXCanvas; const AText: String; const AFont: TLMXFontData;
  AWidth: Single): TStringArray;

implementation

function LMXRect(ALeft, ATop, ARight, ABottom: Single): TLMXRect;
begin
  Result.Left := ALeft;
  Result.Top := ATop;
  Result.Right := ARight;
  Result.Bottom := ABottom;
end;

function LMXInflate(const ARect: TLMXRect; AX, AY: Single): TLMXRect;
begin
  Result := LMXRect(ARect.Left - AX, ARect.Top - AY, ARect.Right + AX, ARect.Bottom + AY);
end;

function LMXOffset(const ARect: TLMXRect; AX, AY: Single): TLMXRect;
begin
  Result := LMXRect(ARect.Left + AX, ARect.Top + AY, ARect.Right + AX, ARect.Bottom + AY);
end;

function LMXBreakText(const ACanvas: ILMXCanvas; const AText: String; const AFont: TLMXFontData;
  AWidth: Single): TStringArray;

  procedure Add(const ALine: String);
  begin
    SetLength(Result, Length(Result) + 1);
    Result[High(Result)] := ALine;
  end;

  function Fits(const ALine: String): Boolean;
  begin
    Result := ACanvas.TextWidth(ALine, AFont) <= AWidth;
  end;

  { Uma palavra maior que a linha é cortada entre as letras. Devolve o que sobrou }
  function Cut(AWord: String): String;
  var
    At, Next: Integer;
  begin
    while not Fits(AWord) do
    begin
      At := 1;
      LMXNextChar(AWord, At);
      // Pelo menos uma letra em cada linha
      while At <= Length(AWord) do
      begin
        Next := At;
        LMXNextChar(AWord, Next);
        if not Fits(Copy(AWord, 1, Next - 1)) then
          Break;
        At := Next;
      end;
      if At > Length(AWord) then
        Break;
      Add(Copy(AWord, 1, At - 1));
      Delete(AWord, 1, At - 1);
    end;
    Result := AWord;
  end;

var
  Part, Word, Line: String;
  First: Boolean;
begin
  Result := nil;
  for Part in AText.Replace(#13#10, #10).Replace(#13, #10).Split([#10]) do
  begin
    if (AWidth <= 0) or Fits(Part) then
    begin
      Add(Part);
      Continue;
    end;
    First := True;
    Line := '';
    for Word in Part.Split([' ']) do
      if First then
      begin
        Line := Cut(Word);
        First := False;
      end
      else if Fits(Line + ' ' + Word) then
        Line := Line + ' ' + Word
      else
      begin
        Add(Line);
        Line := Cut(Word);
      end;
    Add(Line);
  end;
  if Result = nil then
    Add('');
end;

function LMXFont(const AName: String; ASize: Single; ABold: Boolean): TLMXFontData;
begin
  Result := Default(TLMXFontData);
  Result.Name := AName;
  Result.Size := ASize;
  Result.Bold := ABold;
end;

function LMXNextChar(const AText: String; var AIndex: Integer): Cardinal;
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

function LMXFitText(const ACanvas: ILMXCanvas; const AText: String; const AFont: TLMXFontData;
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
    Character := LMXNextChar(AText, I);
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
