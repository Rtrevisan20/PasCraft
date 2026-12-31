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

implementation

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

initialization
  // Os textos do LMX são em UTF-8, com qualquer idioma no Windows
  SetMultiByteConversionCodePage(CP_UTF8);
  SetMultiByteRTLFileSystemCodePage(CP_UTF8);

end.
