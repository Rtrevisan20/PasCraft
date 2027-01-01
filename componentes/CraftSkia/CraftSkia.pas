unit CraftSkia;

{$mode objfpc}{$H+}
// As contas com cores e a procura das letras contam com o estouro
{$Q-}

{
  Desenho em uma imagem na memória, todo em Pascal e sem DLL: retângulos arredondados, linhas,
  sombras, recortes, opacidade e texto com ClearType.

  O resultado segue o do Skia (https://skia.org, licença BSD), de onde vêm as contas do contraste
  das letras. O resto é próprio, feito a partir da matemática conhecida de cada forma.

  As medidas são em pontos, e a superfície aplica a escala da tela.
}

interface

uses
  SysUtils, CraftSkia.Fonts;

type
  TSkiaColor = type Cardinal; // $AARRGGBB, sem multiplicar pela opacidade

  TSkiaRect = record
    Left, Top, Right, Bottom: Single;
  end;

  TSkiaFont = record
    Name: String;
    Size: Single;
    Bold, Italic, Underline, StrikeOut: Boolean;
  end;

  { TSkiaCanvas }

  TSkiaCanvas = class
  private type
    TState = record
      X, Y: Single;
      Clip: TSkiaRect;     // em pontos da tela
      Layer: Boolean;      // o Restore junta a camada com a de baixo
    end;
    TLayer = record
      Bits: PCardinal;
      Stride, Left, Top, Width, Height: Integer; // Stride em pontos
      Opacity: Integer;
    end;
  private
    FStates: array of TState;
    FLayers: array of TLayer;
    FNow: TState;
    FTarget: TLayer;
    FScale: Single;
    function ToScreen(const ARect: TSkiaRect): TSkiaRect;
    function Bounds(const ARect: TSkiaRect; out ALeft, ATop, ARight, ABottom: Integer): Boolean;
    procedure Round_(const AOuter, AInner: TSkiaRect; AOuterRadius, AInnerRadius: Single;
      AStroke: Boolean; AColor: TSkiaColor);
    procedure Glyph(AFace: TSkiaTypeface; AGlyph: Integer; ASize, AX, AY: Single; AColor: TSkiaColor);
  public
    // ABits: 32 bits por ponto (BGRA), de cima para baixo. AStride em bytes
    constructor Create(ABits: Pointer; AWidth, AHeight, AStride: Integer; AScale: Single);
    destructor Destroy; override;
    procedure Clear(AColor: TSkiaColor);
    procedure Save;
    procedure SaveOpacity(AOpacity: Single);
    procedure Restore;
    procedure Translate(AX, AY: Single);
    procedure ClipRect(const ARect: TSkiaRect);
    procedure FillRound(const ARect: TSkiaRect; ARadius: Single; AColor: TSkiaColor);
    // A linha fica toda dentro de ARect
    procedure StrokeRound(const ARect: TSkiaRect; ARadius, AWidth: Single; AColor: TSkiaColor);
    procedure Shadow(const ARect: TSkiaRect; ARadius, ABlur: Single; AColor: TSkiaColor);
    // AY é a linha de base. AText em UTF-8
    procedure DrawText(const AText: String; AX, AY: Single; const AFont: TSkiaFont; AColor: TSkiaColor);
    function TextWidth(const AText: String; const AFont: TSkiaFont): Single;
    procedure FontHeight(const AFont: TSkiaFont; out AAscent, ADescent: Single);
  end;

function SkiaRect(ALeft, ATop, ARight, ABottom: Single): TSkiaRect;
function SkiaFont(const AName: String; ASize: Single; ABold: Boolean = False): TSkiaFont;
{ Lê a letra que começa em AIndex e põe AIndex na seguinte. Um byte inválido vale $FFFD }
function SkiaNextChar(const AText: String; var AIndex: Integer): Cardinal;

implementation

uses
  Math;

type
  TCoverage = array of Byte;

  { O desenho de uma letra em um tamanho: a cobertura de cada cor de cada ponto }
  TGlyphMask = record
    Face: TSkiaTypeface;
    Glyph: Integer;
    Size: Single;
    Step: Integer;       // a fração da posição horizontal, em quartos de ponto
    Left, Top, Width, Height: Integer;
    Bits: TCoverage;     // três por ponto: vermelho, verde e azul
    Next: Integer;
  end;

  { A letra em uma fonte: a pedida, ou outra do sistema que a tenha }
  TFontUse = record
    Font: TSkiaFont;
    Face: TSkiaTypeface;
    Spares: array of TSkiaTypeface;
    Unknown: array of Cardinal;
  end;

  TShadowMask = record
    Width, Height: Integer;
    Radius, Sigma, FractionX, FractionY: Single;
    Side: Integer;       // o quanto a sombra passa da forma
    Bits: TCoverage;
  end;

  TGammaTable = array[0..255] of Byte;

const
  MaxGlyphs = 8192;
  MaxShadows = 24;
  // O quanto as letras escuras engrossam, e a curva da tela
  TextContrast = 0.5;
  TextGamma = 2.2;
  // As passadas em cada linha de pontos, que suavizam as curvas
  Lines = 8;

var
  Masks: array of TGlyphMask;
  MaskCount: Integer = 0;
  Buckets: array[0..4095] of Integer;
  Uses_: array of TFontUse;
  Shadows: array of TShadowMask;
  NextShadow: Integer = 0;
  Gammas: array[0..15] of TGammaTable;

function SkiaRect(ALeft, ATop, ARight, ABottom: Single): TSkiaRect;
begin
  Result.Left := ALeft;
  Result.Top := ATop;
  Result.Right := ARight;
  Result.Bottom := ABottom;
end;

function SkiaFont(const AName: String; ASize: Single; ABold: Boolean): TSkiaFont;
begin
  Result := Default(TSkiaFont);
  Result.Name := AName;
  Result.Size := ASize;
  Result.Bold := ABold;
end;

function SkiaNextChar(const AText: String; var AIndex: Integer): Cardinal;
var
  First, Part: Byte;
  Count, I: Integer;
  Least: Cardinal;
begin
  First := Ord(AText[AIndex]);
  Inc(AIndex);
  if First < $80 then
    Exit(First);
  case First of
    $C2..$DF: begin Count := 1; Result := First and $1F; Least := $80; end;
    $E0..$EF: begin Count := 2; Result := First and $0F; Least := $800; end;
    $F0..$F4: begin Count := 3; Result := First and $07; Least := $10000; end;
  else
    Exit($FFFD);
  end;
  for I := 0 to Count - 1 do
  begin
    if AIndex + I > Length(AText) then
      Exit($FFFD);
    Part := Ord(AText[AIndex + I]);
    if Part and $C0 <> $80 then
      Exit($FFFD);
    Result := Result shl 6 or (Part and $3F);
  end;
  if (Result < Least) or (Result > $10FFFF) or (Result >= $D800) and (Result <= $DFFF) then
    Exit($FFFD);
  Inc(AIndex, Count);
end;

{ O quanto de AAt a AAt + 1 fica entre AFrom e ATo }
function Overlap(AAt: Integer; AFrom, ATo: Single): Single; inline;
begin
  Result := Min(AAt + 1, ATo) - Max(AAt, AFrom);
  if Result < 0 then
    Result := 0;
end;

function Div255(AValue: Cardinal): Cardinal; inline;
begin
  AValue := AValue + 128;
  Result := (AValue + AValue shr 8) shr 8;
end;

{ As quatro partes de uma cor multiplicadas por AAmount, de 0 a 256 }
function Times(AColor, AAmount: Cardinal): Cardinal; inline;
begin
  // Com o arredondamento, um fundo sem transparência continua sem ela
  Result := (((AColor and $FF00FF) * AAmount + $800080) shr 8) and $FF00FF
    or ((AColor shr 8 and $FF00FF) * AAmount + $800080) and $FF00FF00;
end;

{ A cor já multiplicada pela opacidade dela }
function Premultiply(AColor: TSkiaColor): Cardinal;
var
  Alpha: Cardinal;
begin
  Alpha := AColor shr 24;
  Result := Alpha shl 24 or Div255((AColor shr 16 and $FF) * Alpha) shl 16
    or Div255((AColor shr 8 and $FF) * Alpha) shl 8 or Div255((AColor and $FF) * Alpha);
end;

{ ASource por cima de ADest, as duas já multiplicadas }
function Over(ASource, ADest: Cardinal): Cardinal; inline;
var
  Rest: Cardinal;
begin
  Rest := 255 - ASource shr 24;
  // Com 255 de resto, o de baixo fica como está
  Result := ASource + Times(ADest, Rest + Rest shr 7);
end;

{ A mesma cor por cima de vários pontos. Em um fundo liso, a conta é feita uma vez só }
procedure OverLine(ALine: PCardinal; ACount: Integer; AColor: Cardinal);
var
  I: Integer;
  Before, After: Cardinal;
begin
  if (ACount <= 0) or (AColor = 0) then
    Exit;
  Before := ALine^;
  After := Over(AColor, Before);
  for I := 0 to ACount - 1 do
  begin
    if ALine[I] <> Before then
    begin
      Before := ALine[I];
      After := Over(AColor, Before);
    end;
    ALine[I] := After;
  end;
end;

{ O contorno de uma letra virando cobertura }

{ Soma em ATurns, em cada passada que a linha cruza, a volta que o contorno dá à direita dela }
procedure AddLine(var ATurns: array of ShortInt; AWidth, AHeight: Integer; X0, Y0, X1, Y1: Single);
var
  Way, Y, At: Integer;
  Slope, Swap: Single;
begin
  if Y0 = Y1 then
    Exit;
  Way := 1;
  if Y0 > Y1 then
  begin
    Way := -1;
    Swap := X0;
    X0 := X1;
    X1 := Swap;
    Swap := Y0;
    Y0 := Y1;
    Y1 := Swap;
  end;
  Slope := (X1 - X0) / (Y1 - Y0);
  // O que conta é o centro de cada parte, tanto na vertical como na horizontal
  for Y := Max(Ceil(Y0 - 0.5), 0) to Min(Ceil(Y1 - 0.5), AHeight) - 1 do
  begin
    At := EnsureRange(Ceil(X0 + (Y + 0.5 - Y0) * Slope - 0.5), 0, AWidth - 1);
    Inc(ATurns[Y * AWidth + At], Way);
  end;
end;

{ A letra com três vezes a largura, para dar a cobertura de cada cor, e Lines passadas por linha.
  As hastes ficam inteiras e fortes, como no ClearType do Windows }
procedure BuildMask(var AMask: TGlyphMask);
var
  Outline: TSkiaOutline;
  Turns: array of ShortInt;
  Shift, MinX, MinY, MaxX, MaxY: Single;
  I, J, X, Y, Wide, At, Turn: Integer;
  Thirds: array of Integer;
  A, B: TSkiaPoint;
begin
  Outline := AMask.Face.Outline(AMask.Glyph, AMask.Size);
  if Outline = nil then
    Exit;
  Shift := AMask.Step / 4;
  MinX := MaxInt;
  MinY := MaxInt;
  MaxX := -MaxInt;
  MaxY := -MaxInt;
  for I := 0 to High(Outline) do
    for J := 0 to High(Outline[I]) do
    begin
      Outline[I][J].X := Outline[I][J].X + Shift;
      Outline[I][J].Y := -Outline[I][J].Y;
      MinX := Min(MinX, Outline[I][J].X);
      MaxX := Max(MaxX, Outline[I][J].X);
      MinY := Min(MinY, Outline[I][J].Y);
      MaxY := Max(MaxY, Outline[I][J].Y);
    end;
  // Um ponto a mais de cada lado, para onde o filtro espalha
  AMask.Left := Floor(MinX) - 1;
  AMask.Top := Floor(MinY);
  AMask.Width := Ceil(MaxX) + 1 - AMask.Left;
  AMask.Height := Ceil(MaxY) - AMask.Top;
  if (AMask.Width > 4096) or (AMask.Height > 4096) or (AMask.Height <= 0) then
  begin
    AMask.Width := 0;
    Exit;
  end;
  Wide := AMask.Width * 3 + 2;
  Turns := nil;
  SetLength(Turns, Wide * AMask.Height * Lines);
  for I := 0 to High(Outline) do
    for J := 0 to High(Outline[I]) do
    begin
      A := Outline[I][J];
      B := Outline[I][(J + 1) mod Length(Outline[I])];
      AddLine(Turns, Wide, AMask.Height * Lines, (A.X - AMask.Left) * 3, (A.Y - AMask.Top) * Lines,
        (B.X - AMask.Left) * 3, (B.Y - AMask.Top) * Lines);
    end;
  SetLength(AMask.Bits, AMask.Width * 3 * AMask.Height);
  Thirds := nil;
  SetLength(Thirds, Wide + 2);
  for Y := 0 to AMask.Height - 1 do
  begin
    FillChar(Thirds[0], Length(Thirds) * SizeOf(Integer), 0);
    for I := 0 to Lines - 1 do
    begin
      At := (Y * Lines + I) * Wide;
      Turn := 0;
      for X := 0 to AMask.Width * 3 - 1 do
      begin
        Inc(Turn, Turns[At + X]);
        if Turn <> 0 then
          Inc(Thirds[X + 1]);
      end;
    end;
    At := Y * AMask.Width * 3;
    // Cada cor leva também as vizinhas, para as bordas não parecerem coloridas
    for X := 0 to AMask.Width * 3 - 1 do
      AMask.Bits[At + X] := (Thirds[X] + Thirds[X + 1] + Thirds[X + 2]) * 255 div (3 * Lines);
  end;
end;

function FindMask(AFace: TSkiaTypeface; AGlyph: Integer; ASize: Single; AStep: Integer): Integer;
var
  Bucket, I: Integer;
begin
  Bucket := Integer((PtrUInt(AFace) shr 4 + Cardinal(AGlyph) * 31 + Cardinal(Round(ASize * 64)) * 131
    + Cardinal(AStep) * 1009) and High(Buckets));
  I := Buckets[Bucket] - 1;
  while I >= 0 do
  begin
    if (Masks[I].Glyph = AGlyph) and (Masks[I].Step = AStep) and (Masks[I].Size = ASize)
      and (Masks[I].Face = AFace) then
      Exit(I);
    I := Masks[I].Next;
  end;
  // Cheio: começa de novo. Um programa usa bem menos que isto
  if MaskCount = MaxGlyphs then
  begin
    Masks := nil;
    MaskCount := 0;
    FillChar(Buckets, SizeOf(Buckets), 0);
  end;
  if MaskCount = Length(Masks) then
    SetLength(Masks, MaskCount * 2 + 64);
  Result := MaskCount;
  Masks[Result] := Default(TGlyphMask);
  Masks[Result].Face := AFace;
  Masks[Result].Glyph := AGlyph;
  Masks[Result].Size := ASize;
  Masks[Result].Step := AStep;
  BuildMask(Masks[Result]);
  Masks[Result].Next := Buckets[Bucket] - 1;
  Buckets[Bucket] := Result + 1;
  Inc(MaskCount);
end;

{ O contraste das letras, como no Skia: sem ele, as escuras parecem finas e as claras, grossas }
procedure BuildGammas;
var
  I, J: Integer;
  Source, Dest, LinearSource, LinearDest, Contrast, Alpha, Output: Single;
begin
  for I := 0 to High(Gammas) do
  begin
    Source := I / High(Gammas);
    Dest := 1 - Source;
    LinearSource := Power(Source, TextGamma);
    LinearDest := Power(Dest, TextGamma);
    Contrast := TextContrast * LinearDest;
    for J := 0 to 255 do
    begin
      Alpha := J / 255;
      Alpha := Alpha + (1 - Alpha) * Contrast * Alpha;
      if Abs(Dest - Source) > 1 / 256 then
      begin
        Output := Power(LinearSource * Alpha + LinearDest * (1 - Alpha), 1 / TextGamma);
        Alpha := (Output - Dest) / (Source - Dest);
      end;
      Gammas[I][J] := EnsureRange(Round(Alpha * 255), 0, 255);
    end;
  end;
end;

{ As fontes }

function UseOf(const AFont: TSkiaFont): Integer;
var
  I: Integer;
begin
  for I := 0 to High(Uses_) do
    if (Uses_[I].Font.Bold = AFont.Bold) and (Uses_[I].Font.Italic = AFont.Italic)
      and (Uses_[I].Font.Name = AFont.Name) then
      Exit(I);
  Result := Length(Uses_);
  SetLength(Uses_, Result + 1);
  Uses_[Result].Font := AFont;
  Uses_[Result].Face := SkiaMatchFamily(AFont.Name, AFont.Bold, AFont.Italic);
  if Uses_[Result].Face = nil then
    Uses_[Result].Face := SkiaDefaultTypeface(AFont.Bold, AFont.Italic);
  if Uses_[Result].Face = nil then
  begin
    SetLength(Uses_, Result);
    raise Exception.Create('Não achei nenhuma fonte TrueType neste sistema.');
  end;
end;

function FaceFor(AUse: Integer; ACharacter: Cardinal; out AGlyph: Integer): TSkiaTypeface;
var
  Face: TSkiaTypeface;
  I: Integer;
begin
  Result := Uses_[AUse].Face;
  AGlyph := Result.GlyphOf(ACharacter);
  if (AGlyph <> 0) or (ACharacter < 32) then
    Exit;
  for Face in Uses_[AUse].Spares do
  begin
    AGlyph := Face.GlyphOf(ACharacter);
    if AGlyph <> 0 then
      Exit(Face);
  end;
  for I := 0 to High(Uses_[AUse].Unknown) do
    if Uses_[AUse].Unknown[I] = ACharacter then
      Exit;
  Face := SkiaMatchCharacter(ACharacter, Uses_[AUse].Font.Bold, Uses_[AUse].Font.Italic);
  if Face = nil then
  begin
    Insert(ACharacter, Uses_[AUse].Unknown, Length(Uses_[AUse].Unknown));
    Exit;
  end;
  Insert(Face, Uses_[AUse].Spares, Length(Uses_[AUse].Spares));
  AGlyph := Face.GlyphOf(ACharacter);
  Result := Face;
end;

{ Estes não têm desenho: só mudam a letra ao lado }
function IsInvisible(ACharacter: Cardinal): Boolean; inline;
begin
  Result := (ACharacter = $200D) or (ACharacter >= $FE00) and (ACharacter <= $FE0F);
end;

{ TSkiaCanvas }

constructor TSkiaCanvas.Create(ABits: Pointer; AWidth, AHeight, AStride: Integer; AScale: Single);
begin
  inherited Create;
  if (ABits = nil) or (AWidth <= 0) or (AHeight <= 0) then
    raise Exception.Create('A superfície de desenho não tem tamanho.');
  FTarget.Bits := ABits;
  FTarget.Stride := AStride div 4;
  FTarget.Width := AWidth;
  FTarget.Height := AHeight;
  FScale := AScale;
  FNow.Clip := SkiaRect(0, 0, AWidth, AHeight);
end;

destructor TSkiaCanvas.Destroy;
begin
  while Length(FStates) > 0 do
    Restore;
  inherited Destroy;
end;

function TSkiaCanvas.ToScreen(const ARect: TSkiaRect): TSkiaRect;
begin
  Result.Left := (ARect.Left + FNow.X) * FScale;
  Result.Top := (ARect.Top + FNow.Y) * FScale;
  Result.Right := (ARect.Right + FNow.X) * FScale;
  Result.Bottom := (ARect.Bottom + FNow.Y) * FScale;
end;

{ Os pontos da tela que ARect toca, dentro do recorte. Falso: nenhum }
function TSkiaCanvas.Bounds(const ARect: TSkiaRect; out ALeft, ATop, ARight, ABottom: Integer): Boolean;
var
  L, T, R, B: Single;
begin
  L := Max(ARect.Left, FNow.Clip.Left);
  T := Max(ARect.Top, FNow.Clip.Top);
  R := Min(ARect.Right, FNow.Clip.Right);
  B := Min(ARect.Bottom, FNow.Clip.Bottom);
  Result := (L < R) and (T < B);
  if not Result then
    Exit;
  ALeft := Floor(L);
  ATop := Floor(T);
  ARight := Ceil(R) - 1;
  ABottom := Ceil(B) - 1;
end;

procedure TSkiaCanvas.Clear(AColor: TSkiaColor);
var
  Left, Top, Right, Bottom, Y: Integer;
  Color: Cardinal;
begin
  if not Bounds(FNow.Clip, Left, Top, Right, Bottom) then
    Exit;
  Color := Premultiply(AColor);
  for Y := Top to Bottom do
    FillDWord(FTarget.Bits[(Y - FTarget.Top) * FTarget.Stride + Left - FTarget.Left], Right - Left + 1,
      Color);
end;

procedure TSkiaCanvas.Save;
begin
  SetLength(FStates, Length(FStates) + 1);
  FStates[High(FStates)] := FNow;
  FNow.Layer := False;
end;

procedure TSkiaCanvas.SaveOpacity(AOpacity: Single);
var
  Left, Top, Right, Bottom: Integer;
begin
  Save;
  FNow.Layer := True;
  SetLength(FLayers, Length(FLayers) + 1);
  FLayers[High(FLayers)] := FTarget;
  if not Bounds(FNow.Clip, Left, Top, Right, Bottom) then
  begin
    Left := 0;
    Top := 0;
    Right := 0;
    Bottom := 0;
  end;
  FTarget.Left := Left;
  FTarget.Top := Top;
  FTarget.Width := Right - Left + 1;
  FTarget.Height := Bottom - Top + 1;
  FTarget.Stride := FTarget.Width;
  FTarget.Opacity := Round(EnsureRange(AOpacity, 0, 1) * 256);
  FTarget.Bits := AllocMem(SizeInt(FTarget.Width) * FTarget.Height * 4);
end;

procedure TSkiaCanvas.Restore;
var
  Above: TLayer;
  X, Y: Integer;
  Source, Dest: PCardinal;
begin
  if FStates = nil then
    Exit;
  if FNow.Layer then
  begin
    Above := FTarget;
    FTarget := FLayers[High(FLayers)];
    SetLength(FLayers, Length(FLayers) - 1);
    Source := Above.Bits;
    for Y := 0 to Above.Height - 1 do
    begin
      Dest := FTarget.Bits + (Y + Above.Top - FTarget.Top) * FTarget.Stride + Above.Left - FTarget.Left;
      for X := 0 to Above.Width - 1 do
      begin
        if Source^ <> 0 then
          Dest^ := Over(Times(Source^, Above.Opacity), Dest^);
        Inc(Source);
        Inc(Dest);
      end;
    end;
    FreeMem(Above.Bits);
  end;
  FNow := FStates[High(FStates)];
  SetLength(FStates, Length(FStates) - 1);
end;

procedure TSkiaCanvas.Translate(AX, AY: Single);
begin
  FNow.X := FNow.X + AX;
  FNow.Y := FNow.Y + AY;
end;

procedure TSkiaCanvas.ClipRect(const ARect: TSkiaRect);
var
  Rect: TSkiaRect;
begin
  Rect := ToScreen(ARect);
  FNow.Clip.Left := Max(FNow.Clip.Left, Rect.Left);
  FNow.Clip.Top := Max(FNow.Clip.Top, Rect.Top);
  FNow.Clip.Right := Max(Min(FNow.Clip.Right, Rect.Right), FNow.Clip.Left);
  FNow.Clip.Bottom := Max(Min(FNow.Clip.Bottom, Rect.Bottom), FNow.Clip.Top);
end;

{ O quanto o ponto fica dentro do retângulo arredondado, de 0 a 1 }
function Inside(const ARect: TSkiaRect; ARadius: Single; AX, AY: Integer): Single;
var
  DX, DY: Single;
begin
  Result := Overlap(AX, ARect.Left, ARect.Right) * Overlap(AY, ARect.Top, ARect.Bottom);
  if (ARadius <= 0) or (Result = 0) then
    Exit;
  DX := Max(ARect.Left + ARadius - AX - 0.5, AX + 0.5 - ARect.Right + ARadius);
  DY := Max(ARect.Top + ARadius - AY - 0.5, AY + 0.5 - ARect.Bottom + ARadius);
  // Nos cantos, a distância até a curva
  if (DX > 0) and (DY > 0) then
    Result := Min(Result, EnsureRange(ARadius - Sqrt(DX * DX + DY * DY) + 0.5, 0, 1));
end;

{ Preenche AOuter ou, com AStroke, o que fica entre ele e AInner }
procedure TSkiaCanvas.Round_(const AOuter, AInner: TSkiaRect; AOuterRadius, AInnerRadius: Single;
  AStroke: Boolean; AColor: TSkiaColor);
var
  Left, Top, Right, Bottom, X, Y, SolidFrom, SolidTo: Integer;
  Color: Cardinal;
  Line: PCardinal;
  Amount, Vertical: Single;
  Corner, Hollow: Boolean;
begin
  Color := Premultiply(AColor);
  if (Color = 0) or not Bounds(AOuter, Left, Top, Right, Bottom) then
    Exit;
  for Y := Top to Bottom do
  begin
    Line := FTarget.Bits + (Y - FTarget.Top) * FTarget.Stride - FTarget.Left;
    Vertical := Overlap(Y, FNow.Clip.Top, FNow.Clip.Bottom);
    Corner := (AOuterRadius > 0)
      and ((Y < AOuter.Top + AOuterRadius) or (Y + 1 > AOuter.Bottom - AOuterRadius));
    // O meio da linha, onde todos os pontos são iguais
    SolidFrom := Ceil(Max(AOuter.Left, FNow.Clip.Left));
    SolidTo := Floor(Min(AOuter.Right, FNow.Clip.Right)) - 1;
    if Corner then
    begin
      SolidFrom := Max(SolidFrom, Ceil(AOuter.Left + AOuterRadius));
      SolidTo := Min(SolidTo, Floor(AOuter.Right - AOuterRadius) - 1);
    end;
    Hollow := False;
    if AStroke and (Y + 1 > AInner.Top) and (Y < AInner.Bottom) then
    begin
      SolidFrom := Max(SolidFrom, Ceil(AInner.Left + Max(AInnerRadius, 0)));
      SolidTo := Min(SolidTo, Floor(AInner.Right - Max(AInnerRadius, 0)) - 1);
      Hollow := (Y >= AInner.Top) and (Y + 1 <= AInner.Bottom);
    end;
    X := Left;
    while X <= Right do
    begin
      if (X = SolidFrom) and (SolidTo >= SolidFrom) then
      begin
        Amount := Vertical * Overlap(Y, AOuter.Top, AOuter.Bottom);
        if AStroke then
          Amount := Amount - Vertical * Overlap(Y, AInner.Top, AInner.Bottom);
        if not Hollow and (Amount > 0.001) then
        begin
          if (Amount > 0.998) and (Color shr 24 = 255) then
            FillDWord(Line[X], SolidTo - X + 1, Color)
          else
            OverLine(@Line[X], SolidTo - X + 1, Times(Color, Round(Amount * 256)));
        end;
        X := SolidTo + 1;
        Continue;
      end;
      Amount := Inside(AOuter, AOuterRadius, X, Y);
      if AStroke then
        Amount := Amount - Inside(AInner, AInnerRadius, X, Y);
      if Amount > 0 then
      begin
        Amount := Amount * Vertical * Overlap(X, FNow.Clip.Left, FNow.Clip.Right);
        Line[X] := Over(Times(Color, Round(Amount * 256)), Line[X]);
      end;
      Inc(X);
    end;
  end;
end;

function FitRadius(const ARect: TSkiaRect; ARadius: Single): Single;
begin
  Result := Max(Min(ARadius, Min(ARect.Right - ARect.Left, ARect.Bottom - ARect.Top) / 2), 0);
end;

procedure TSkiaCanvas.FillRound(const ARect: TSkiaRect; ARadius: Single; AColor: TSkiaColor);
var
  Rect: TSkiaRect;
begin
  Rect := ToScreen(ARect);
  Round_(Rect, Rect, FitRadius(Rect, ARadius * FScale), 0, False, AColor);
end;

procedure TSkiaCanvas.StrokeRound(const ARect: TSkiaRect; ARadius, AWidth: Single; AColor: TSkiaColor);
var
  Outer, Inner: TSkiaRect;
  Radius, Line: Single;
begin
  Outer := ToScreen(ARect);
  Line := AWidth * FScale;
  Inner := SkiaRect(Outer.Left + Line, Outer.Top + Line, Outer.Right - Line, Outer.Bottom - Line);
  Radius := FitRadius(Outer, ARadius * FScale);
  if Line > 0 then
    Round_(Outer, Inner, Radius, Max(Radius - Line, 0), (Inner.Left < Inner.Right)
      and (Inner.Top < Inner.Bottom), AColor);
end;

{ A sombra de uma forma pequena com os mesmos cantos. As bordas de uma grande são iguais }
function ShadowFor(AWidth, AHeight: Integer; ARadius, ASigma, AFractionX, AFractionY: Single): Integer;
var
  I, X, Y, K, Side: Integer;
  Kernel, Source, Middle: array of Single;
  Rect: TSkiaRect;
  Sum: Single;
begin
  for I := 0 to High(Shadows) do
    with Shadows[I] do
      if (Width = AWidth) and (Height = AHeight) and (Radius = ARadius) and (Sigma = ASigma)
        and (FractionX = AFractionX) and (FractionY = AFractionY) then
        Exit(I);
  if Length(Shadows) < MaxShadows then
    SetLength(Shadows, Length(Shadows) + 1);
  Result := NextShadow mod MaxShadows;
  Inc(NextShadow);
  Side := Ceil(ASigma * 3);
  Shadows[Result].Width := AWidth;
  Shadows[Result].Height := AHeight;
  Shadows[Result].Radius := ARadius;
  Shadows[Result].Sigma := ASigma;
  Shadows[Result].FractionX := AFractionX;
  Shadows[Result].FractionY := AFractionY;
  Shadows[Result].Side := Side;
  Kernel := nil;
  SetLength(Kernel, Side * 2 + 1);
  Sum := 0;
  for I := -Side to Side do
  begin
    Kernel[I + Side] := Exp(-I * I / (2 * ASigma * ASigma));
    Sum := Sum + Kernel[I + Side];
  end;
  for I := 0 to High(Kernel) do
    Kernel[I] := Kernel[I] / Sum;
  Rect := SkiaRect(AFractionX, AFractionY, AWidth - 1 + AFractionX, AHeight - 1 + AFractionY);
  Source := nil;
  SetLength(Source, AWidth * AHeight);
  for Y := 0 to AHeight - 1 do
    for X := 0 to AWidth - 1 do
      Source[Y * AWidth + X] := Inside(Rect, ARadius, X, Y);
  // Primeiro na horizontal, e depois na vertical
  Middle := nil;
  SetLength(Middle, (AWidth + 2 * Side) * AHeight);
  for Y := 0 to AHeight - 1 do
    for X := 0 to AWidth + 2 * Side - 1 do
    begin
      Sum := 0;
      for K := Max(X - 2 * Side, 0) to Min(X, AWidth - 1) do
        Sum := Sum + Source[Y * AWidth + K] * Kernel[X - K];
      Middle[Y * (AWidth + 2 * Side) + X] := Sum;
    end;
  SetLength(Shadows[Result].Bits, (AWidth + 2 * Side) * (AHeight + 2 * Side));
  for X := 0 to AWidth + 2 * Side - 1 do
    for Y := 0 to AHeight + 2 * Side - 1 do
    begin
      Sum := 0;
      for K := Max(Y - 2 * Side, 0) to Min(Y, AHeight - 1) do
        Sum := Sum + Middle[K * (AWidth + 2 * Side) + X] * Kernel[Y - K];
      Shadows[Result].Bits[Y * (AWidth + 2 * Side) + X] := EnsureRange(Round(Sum * 255), 0, 255);
    end;
end;

procedure TSkiaCanvas.Shadow(const ARect: TSkiaRect; ARadius, ABlur: Single; AColor: TSkiaColor);
var
  Rect, Wide: TSkiaRect;
  Sigma, Radius: Single;
  Left, Top, Right, Bottom, X, Y, Width, Height, SmallWidth, SmallHeight, Corner, Index, Side, FromX,
    FromY, StartX, StartY, FlatFrom, FlatTo: Integer;
  Color, Amount: Cardinal;
  Line: PCardinal;
  Row: PByte;
  Tones: array[0..255] of Cardinal;
begin
  Rect := ToScreen(ARect);
  Sigma := ABlur / 2 * FScale;
  if Sigma < 0.1 then
  begin
    FillRound(ARect, ARadius, AColor);
    Exit;
  end;
  Radius := FitRadius(Rect, ARadius * FScale);
  Side := Ceil(Sigma * 3);
  Wide := SkiaRect(Floor(Rect.Left) - Side, Floor(Rect.Top) - Side, Ceil(Rect.Right) + Side,
    Ceil(Rect.Bottom) + Side);
  Color := Premultiply(AColor);
  if (Color = 0) or not Bounds(Wide, Left, Top, Right, Bottom) then
    Exit;
  StartX := Floor(Rect.Left);
  StartY := Floor(Rect.Top);
  Width := Round(Rect.Right - Rect.Left) + 1;
  Height := Round(Rect.Bottom - Rect.Top) + 1;
  // A partir daqui o meio não muda mais
  Corner := Ceil(Radius) + 2 * Side + 1;
  SmallWidth := Min(Width, 2 * Corner + 1);
  SmallHeight := Min(Height, 2 * Corner + 1);
  Index := ShadowFor(SmallWidth, SmallHeight, Radius, Sigma, Rect.Left - StartX, Rect.Top - StartY);
  for X := 0 to 255 do
    Tones[X] := Times(Color, X + X shr 7);
  // O meio da linha, onde a sombra é a mesma em todos os pontos
  FlatFrom := Max(StartX + SmallWidth div 2, Left);
  FlatTo := Min(StartX + SmallWidth div 2 + Width - SmallWidth, Right);
  for Y := Top to Bottom do
  begin
    FromY := Y - StartY + Side;
    if FromY > Side + SmallHeight div 2 then
      FromY := Max(Side + SmallHeight div 2, FromY - (Height - SmallHeight));
    if FromY >= SmallHeight + 2 * Side then
      Continue;
    Row := @Shadows[Index].Bits[FromY * (SmallWidth + 2 * Side)];
    Line := FTarget.Bits + (Y - FTarget.Top) * FTarget.Stride - FTarget.Left;
    X := Left;
    while X <= Right do
    begin
      if (X = FlatFrom) and (FlatTo >= FlatFrom) then
      begin
        OverLine(@Line[X], FlatTo - X + 1, Tones[Row[Side + SmallWidth div 2]]);
        X := FlatTo + 1;
        Continue;
      end;
      FromX := X - StartX + Side;
      if FromX > Side + SmallWidth div 2 then
      begin
        FromX := Max(Side + SmallWidth div 2, FromX - (Width - SmallWidth));
        if FromX >= SmallWidth + 2 * Side then
          Break;
      end;
      Amount := Tones[Row[FromX]];
      if Amount <> 0 then
        Line[X] := Over(Amount, Line[X]);
      Inc(X);
    end;
  end;
end;

{ AX e AY em pontos da tela }
procedure TSkiaCanvas.Glyph(AFace: TSkiaTypeface; AGlyph: Integer; ASize, AX, AY: Single;
  AColor: TSkiaColor);
var
  Index, Step, StartX, StartY, X, Y: Integer;
  Alpha, R, G, B, CR, CG, CB, D: Cardinal;
  Source: PByte;
  Line: PCardinal;
  TableR, TableG, TableB: ^TGammaTable;
  Lcd: Boolean;
begin
  Step := Floor(Frac(AX - Floor(AX)) * 4 + 0.5);
  StartX := Floor(AX);
  if Step = 4 then
  begin
    Step := 0;
    Inc(StartX);
  end;
  // As letras ficam sempre em uma linha inteira: no meio de duas, sairiam borradas
  StartY := Floor(AY + 0.5);
  Index := FindMask(AFace, AGlyph, ASize, Step);
  if Masks[Index].Width = 0 then
    Exit;
  Inc(StartX, Masks[Index].Left);
  Inc(StartY, Masks[Index].Top);
  CR := AColor shr 16 and $FF;
  CG := AColor shr 8 and $FF;
  CB := AColor and $FF;
  TableR := @Gammas[CR shr 4];
  TableG := @Gammas[CG shr 4];
  TableB := @Gammas[CB shr 4];
  Alpha := AColor shr 24;
  Alpha := Alpha + Alpha shr 7;
  // Em uma camada ainda sem fundo, as cores do ClearType não teriam com o que se misturar
  Lcd := FLayers = nil;
  for Y := Max(StartY, Floor(FNow.Clip.Top + 0.5)) to Min(StartY + Masks[Index].Height,
    Floor(FNow.Clip.Bottom + 0.5)) - 1 do
  begin
    Line := FTarget.Bits + (Y - FTarget.Top) * FTarget.Stride - FTarget.Left;
    X := Max(StartX, Floor(FNow.Clip.Left + 0.5));
    // A letra toda fica antes do recorte
    if X >= StartX + Masks[Index].Width then
      Exit;
    Source := @Masks[Index].Bits[((Y - StartY) * Masks[Index].Width + X - StartX) * 3];
    for X := X to Min(StartX + Masks[Index].Width, Floor(FNow.Clip.Right + 0.5)) - 1 do
    begin
      if PWord(Source)^ or Source[2] <> 0 then
        if Lcd then
        begin
          R := TableR^[Source[0]] * Alpha shr 8;
          G := TableG^[Source[1]] * Alpha shr 8;
          B := TableB^[Source[2]] * Alpha shr 8;
          D := Line[X];
          Line[X] := D and $FF000000
            or Div255(CR * R + (D shr 16 and $FF) * (255 - R)) shl 16
            or Div255(CG * G + (D shr 8 and $FF) * (255 - G)) shl 8
            or Div255(CB * B + (D and $FF) * (255 - B));
        end
        else
        begin
          G := TableG^[(Source[0] + Source[1] + Source[2]) div 3] * Alpha shr 8;
          Line[X] := Over(G shl 24 or Div255(CR * G) shl 16 or Div255(CG * G) shl 8 or Div255(CB * G),
            Line[X]);
        end;
      Inc(Source, 3);
    end;
  end;
end;

procedure TSkiaCanvas.DrawText(const AText: String; AX, AY: Single; const AFont: TSkiaFont;
  AColor: TSkiaColor);
var
  Use, I, Index, Layer: Integer;
  Character, Color: Cardinal;
  Face: TSkiaTypeface;
  Size, X, First, Y: Single;
  Layers: TSkiaGlyphLayers;

  { AUp e AThickness em unidades da fonte, a partir da linha de base }
  procedure Line(AUp, AThickness: Integer);
  var
    Tall, At: Single;
    Rect: TSkiaRect;
  begin
    Tall := Max(Round(AThickness * Size / Uses_[Use].Face.UnitsPerEm), 1);
    // Em pontos inteiros da tela, para não sair borrada
    At := Round(Y - AUp * Size / Uses_[Use].Face.UnitsPerEm);
    Rect := SkiaRect(First, At, X, At + Tall);
    Round_(Rect, Rect, 0, 0, False, AColor);
  end;

begin
  if (AText = '') or (AFont.Size <= 0) then
    Exit;
  Use := UseOf(AFont);
  Size := AFont.Size * FScale;
  X := (AX + FNow.X) * FScale;
  Y := (AY + FNow.Y) * FScale;
  First := X;
  I := 1;
  while I <= Length(AText) do
  begin
    Character := SkiaNextChar(AText, I);
    if IsInvisible(Character) then
      Continue;
    Face := FaceFor(Use, Character, Index);
    // Fora do recorte, só anda
    if (X < FNow.Clip.Right + Size) and (X + 3 * Size > FNow.Clip.Left) then
    begin
      Layers := Face.Layers(Index);
      if Layers = nil then
        Glyph(Face, Index, Size, X, Y, AColor)
      else
        for Layer := 0 to High(Layers) do
        begin
          Color := Layers[Layer].Color;
          if Layers[Layer].Own then
            Color := AColor
          else
            Color := Color and $FFFFFF or Div255((Color shr 24) * (AColor shr 24)) shl 24;
          Glyph(Face, Layers[Layer].Glyph, Size, X, Y, Color);
        end;
    end;
    X := X + Face.Advance(Index) * Size / Face.UnitsPerEm;
  end;
  if AFont.Underline then
    Line(Uses_[Use].Face.UnderlinePosition, Uses_[Use].Face.UnderlineThickness);
  if AFont.StrikeOut then
    Line(Uses_[Use].Face.StrikeoutPosition, Uses_[Use].Face.StrikeoutThickness);
end;

function TSkiaCanvas.TextWidth(const AText: String; const AFont: TSkiaFont): Single;
var
  Use, I, Index: Integer;
  Character: Cardinal;
  Face: TSkiaTypeface;
begin
  Result := 0;
  if AText = '' then
    Exit;
  Use := UseOf(AFont);
  I := 1;
  while I <= Length(AText) do
  begin
    Character := SkiaNextChar(AText, I);
    if IsInvisible(Character) then
      Continue;
    Face := FaceFor(Use, Character, Index);
    Result := Result + Face.Advance(Index) * AFont.Size / Face.UnitsPerEm;
  end;
end;

procedure TSkiaCanvas.FontHeight(const AFont: TSkiaFont; out AAscent, ADescent: Single);
var
  Face: TSkiaTypeface;
  Use: Integer;
begin
  // À parte: UseOf pode mudar a lista de lugar
  Use := UseOf(AFont);
  Face := Uses_[Use].Face;
  AAscent := Face.Ascent * AFont.Size / Face.UnitsPerEm;
  ADescent := Face.Descent * AFont.Size / Face.UnitsPerEm;
end;

initialization
  BuildGammas;

end.
