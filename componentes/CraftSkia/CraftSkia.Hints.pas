unit CraftSkia.Hints;

{$mode objfpc}{$H+}
{$Q-}

{
  Executa as instruções que as fontes TrueType trazem para encaixar as letras nos pontos da tela.
  Sem elas, as letras pequenas saem borradas.

  Segue a especificação do OpenType, da Microsoft. Como no ClearType, só vale o ajuste vertical: as
  letras não mudam de largura. As regras desse modo são as documentadas pelo projeto FreeType.

  As medidas são em 1/64 de ponto.
}

interface

uses
  SysUtils;

type
  TSkiaIntegers = array of Integer;

  { Os pontos de uma letra: na fonte, já na escala, e depois do ajuste }
  TSkiaZone = class
  public
    Count: Integer;
    UnitX, UnitY, FromX, FromY, X, Y, Ends: TSkiaIntegers;
    Touched, OnLine: array of Byte; // Touched: 1 na horizontal e 2 na vertical
    procedure SetCount(ACount: Integer);
  end;

  { TSkiaHinter: uma fonte em um tamanho }

  TSkiaHinter = class
  private type
    TState = record
      PX, PY, DX, DY, FX, FY: Double; // projeção, projeção do original, e movimento
      Ref: array[0..2] of Integer;
      Zone: array[0..2] of Integer;
      Loop, MinDistance, CutIn, SingleCutIn, SingleWidth, DeltaBase, DeltaShift, Rounding: Integer;
      Period, Phase, Threshold, Control: Integer;
      AutoFlip: Boolean;
    end;
    TFunction = record
      Code: TBytes;
      First: Integer;
    end;
  private
    FFunctions: array of TFunction;
    FStack, FStorage, FCvt, FStartCvt, FStartStorage: TSkiaIntegers;
    FTop, FSteps, FDepth, FPixels: Integer;
    FNow, FStart: TState;
    FZones: array[0..1] of TSkiaZone;
    FScale, FUnitScale: Double;
    FWorks, FGlyph, FComposite, FDoneX, FDoneY: Boolean;
    procedure Push(AValue: Integer);
    function Pop: Integer;
    function Zone(AIndex: Integer): TSkiaZone; inline;
    function Has(AZone: TSkiaZone; APoint: Integer): Boolean; inline;
    function Project(AX, AY: Integer): Integer; inline;
    function ProjectOld(AX, AY: Double): Integer; inline;
    function Current(AZone: TSkiaZone; APoint: Integer): Integer;
    function OldDistance(AZone: TSkiaZone; APoint: Integer; ABase: TSkiaZone; ABasePoint: Integer;
      ATwilight: Boolean): Integer;
    function Grid(AValue: Integer): Integer;
    procedure SuperRound(AValue: Integer; AGrid: Double);
    function Frozen: Boolean;
    procedure Move(AZone: TSkiaZone; APoint, ADistance: Integer);
    procedure Shift(APoint, ADY: Integer; ATouch: Boolean);
    function Along(ADistance: Integer; AComponent: Double): Integer;
    procedure SetAxis(AHorizontal, AProjection, AFreedom: Boolean);
    function LineVector(AFirst, ASecond: Integer; AOld, ATurn: Boolean; out AX, AY: Double): Boolean;
    function Skip(const ACode: TBytes; AAt: Integer): Integer;
    procedure Run(const ACode: TBytes; AAt: Integer);
    procedure Interpolate(AHorizontal: Boolean);
    procedure Relative(AOpcode: Integer);
    procedure RelativeCvt(AOpcode: Integer);
    procedure Delta(AOpcode: Integer);
    procedure Points(AOpcode: Integer);
    function Info(AWanted: Integer): Integer;
    procedure Begin_;
  public
    // AScale: de unidades da fonte para 1/64 de ponto. AControl: tabela cvt
    constructor Create(const AFontCode, ASizeCode: TBytes; const AControl: TSkiaIntegers;
      AScale: Double; APixels, AFunctions, AStorage, AStack, ATwilight: Integer);
    destructor Destroy; override;
    // Falso: a fonte tem um defeito, e a letra deve sair sem ajuste
    function Hint(AZone: TSkiaZone; const ACode: TBytes; AComposite: Boolean): Boolean;
    property Works: Boolean read FWorks;
  end;

implementation

uses
  Math;

type
  EHint = class(Exception);

const
  MaxSteps = 1000000;
  RoundHalf = 0;
  RoundGrid = 1;
  RoundDouble = 2;
  RoundDown = 3;
  RoundUp = 4;
  RoundOff = 5;
  RoundSuper = 6;

procedure TSkiaZone.SetCount(ACount: Integer);
begin
  Count := ACount;
  SetLength(UnitX, ACount);
  SetLength(UnitY, ACount);
  SetLength(FromX, ACount);
  SetLength(FromY, ACount);
  SetLength(X, ACount);
  SetLength(Y, ACount);
  SetLength(Touched, ACount);
  SetLength(OnLine, ACount);
end;

{ TSkiaHinter }

constructor TSkiaHinter.Create(const AFontCode, ASizeCode: TBytes; const AControl: TSkiaIntegers;
  AScale: Double; APixels, AFunctions, AStorage, AStack, ATwilight: Integer);
var
  I: Integer;
begin
  inherited Create;
  FScale := AScale;
  FUnitScale := AScale;
  FPixels := APixels;
  SetLength(FFunctions, AFunctions + 1);
  SetLength(FStorage, AStorage + 1);
  SetLength(FStack, AStack + 64);
  FZones[0] := TSkiaZone.Create;
  FZones[0].SetCount(ATwilight + 4);
  SetLength(FCvt, Length(AControl));
  for I := 0 to High(FCvt) do
    FCvt[I] := Round(AControl[I] * AScale);
  FStart := Default(TState);
  FStart.MinDistance := 64;
  FStart.CutIn := 68; // 17/16 de ponto
  FStart.DeltaBase := 9;
  FStart.DeltaShift := 3;
  FStart.Rounding := RoundGrid;
  FStart.AutoFlip := True;
  try
    Begin_;
    Run(AFontCode, 0);
    Begin_;
    Run(ASizeCode, 0);
    FWorks := FNow.Control and 1 = 0;
    if FNow.Control and 2 = 0 then
      FStart := FNow
    else
      FStart.Control := FNow.Control;
  except
    on E: Exception do
      FWorks := False;
  end;
  FStartCvt := Copy(FCvt);
  FStartStorage := Copy(FStorage);
end;

destructor TSkiaHinter.Destroy;
begin
  FZones[0].Free;
  inherited Destroy;
end;

{ Cada programa começa com os vetores e as referências no padrão }
procedure TSkiaHinter.Begin_;
var
  I: Integer;
begin
  FNow := FStart;
  FNow.Loop := 1;
  for I := 0 to 2 do
  begin
    FNow.Ref[I] := 0;
    FNow.Zone[I] := 1;
  end;
  SetAxis(True, True, True);
  FTop := 0;
  FSteps := 0;
  FDepth := 0;
  FDoneX := False;
  FDoneY := False;
end;

function TSkiaHinter.Hint(AZone: TSkiaZone; const ACode: TBytes; AComposite: Boolean): Boolean;
begin
  Result := False;
  if not FWorks then
    Exit;
  // Uma letra não muda as medidas das outras
  FCvt := Copy(FStartCvt);
  FStorage := Copy(FStartStorage);
  FZones[1] := AZone;
  FComposite := AComposite;
  FGlyph := True;
  FUnitScale := FScale;
  // As partes de uma letra composta já estão na escala
  if AComposite then
    FUnitScale := 1;
  try
    Begin_;
    if AComposite then
      FNow.Rounding := RoundGrid;
    Run(ACode, 0);
    Result := True;
  except
    on E: Exception do
      Result := False;
  end;
  FGlyph := False;
  FZones[1] := nil;
end;

procedure TSkiaHinter.Push(AValue: Integer);
begin
  if FTop > High(FStack) then
    raise EHint.Create('pilha cheia');
  FStack[FTop] := AValue;
  Inc(FTop);
end;

function TSkiaHinter.Pop: Integer;
begin
  Result := 0;
  if FTop = 0 then
    Exit;
  Dec(FTop);
  Result := FStack[FTop];
end;

function TSkiaHinter.Zone(AIndex: Integer): TSkiaZone;
begin
  Result := FZones[FNow.Zone[AIndex]];
end;

function TSkiaHinter.Has(AZone: TSkiaZone; APoint: Integer): Boolean;
begin
  Result := (AZone <> nil) and (APoint >= 0) and (APoint < AZone.Count);
end;

function TSkiaHinter.Project(AX, AY: Integer): Integer;
begin
  Result := Round(AX * FNow.PX + AY * FNow.PY);
end;

function TSkiaHinter.ProjectOld(AX, AY: Double): Integer;
begin
  Result := Round(AX * FNow.DX + AY * FNow.DY);
end;

function TSkiaHinter.Current(AZone: TSkiaZone; APoint: Integer): Integer;
begin
  Result := 0;
  if Has(AZone, APoint) then
    Result := Project(AZone.X[APoint], AZone.Y[APoint]);
end;

{ A distância antes do ajuste. As unidades da fonte são mais exatas que os pontos na escala }
function TSkiaHinter.OldDistance(AZone: TSkiaZone; APoint: Integer; ABase: TSkiaZone;
  ABasePoint: Integer; ATwilight: Boolean): Integer;
begin
  Result := 0;
  if not Has(AZone, APoint) or not Has(ABase, ABasePoint) then
    Exit;
  if ATwilight then
    Result := ProjectOld(AZone.FromX[APoint] - ABase.FromX[ABasePoint],
      AZone.FromY[APoint] - ABase.FromY[ABasePoint])
  else
    Result := ProjectOld((AZone.UnitX[APoint] - ABase.UnitX[ABasePoint]) * FUnitScale,
      (AZone.UnitY[APoint] - ABase.UnitY[ABasePoint]) * FUnitScale);
end;

function TSkiaHinter.Grid(AValue: Integer): Integer;
var
  Size: Integer;
begin
  Size := Abs(AValue);
  case FNow.Rounding of
    RoundHalf: Size := Size and not 63 + 32;
    RoundGrid: Size := (Size + 32) and not 63;
    RoundDouble: Size := (Size + 16) and not 31;
    RoundDown: Size := Size and not 63;
    RoundUp: Size := (Size + 63) and not 63;
    RoundSuper:
      begin
        Size := Floor((Size - FNow.Phase + FNow.Threshold) / FNow.Period) * FNow.Period + FNow.Phase;
        if Size < 0 then
          Size := FNow.Phase;
      end;
  end;
  if AValue < 0 then
    Result := -Size
  else
    Result := Size;
end;

procedure TSkiaHinter.SuperRound(AValue: Integer; AGrid: Double);
var
  Period: Double;
begin
  case AValue and $C0 of
    0: Period := AGrid / 2;
    $80: Period := AGrid * 2;
  else
    Period := AGrid;
  end;
  FNow.Phase := Trunc(Period * (AValue and $30 shr 4) / 4);
  if AValue and $F = 0 then
    FNow.Threshold := Trunc(Period) - 1
  else
    FNow.Threshold := Trunc((AValue and $F - 4) * Period / 8);
  FNow.Period := Max(Trunc(Period), 1);
  FNow.Rounding := RoundSuper;
end;

{ As fontes antigas ainda mexem nos pontos depois do IUP, para telas sem ClearType. Não vale aqui }
function TSkiaHinter.Frozen: Boolean;
begin
  Result := (FNow.Control and 4 = 0) and FDoneX and FDoneY;
end;

{ O quanto um componente anda para a projeção andar ADistance }
function TSkiaHinter.Along(ADistance: Integer; AComponent: Double): Integer;
var
  Dot: Double;
begin
  Dot := FNow.PX * FNow.FX + FNow.PY * FNow.FY;
  if Abs(Dot) < 1 / 16 then
    Dot := 1;
  Result := Round(ADistance * AComponent / Dot);
end;

procedure TSkiaHinter.Move(AZone: TSkiaZone; APoint, ADistance: Integer);
begin
  if not Has(AZone, APoint) then
    Exit;
  if FNow.FX <> 0 then
  begin
    // No crepúsculo ficam medidas, e não partes da letra
    if AZone = FZones[0] then
      Inc(AZone.X[APoint], Along(ADistance, FNow.FX));
    AZone.Touched[APoint] := AZone.Touched[APoint] or 1;
  end;
  if FNow.FY <> 0 then
  begin
    if not Frozen then
      Inc(AZone.Y[APoint], Along(ADistance, FNow.FY));
    AZone.Touched[APoint] := AZone.Touched[APoint] or 2;
  end;
end;

procedure TSkiaHinter.Shift(APoint, ADY: Integer; ATouch: Boolean);
var
  Points_: TSkiaZone;
begin
  Points_ := Zone(2);
  if not Has(Points_, APoint) then
    Exit;
  if (FNow.FX <> 0) and ATouch then
    Points_.Touched[APoint] := Points_.Touched[APoint] or 1;
  if FNow.FY <> 0 then
  begin
    if not Frozen then
      Inc(Points_.Y[APoint], ADY);
    if ATouch then
      Points_.Touched[APoint] := Points_.Touched[APoint] or 2;
  end;
end;

procedure TSkiaHinter.SetAxis(AHorizontal, AProjection, AFreedom: Boolean);
begin
  if AProjection then
  begin
    FNow.PX := Ord(AHorizontal);
    FNow.PY := Ord(not AHorizontal);
    FNow.DX := FNow.PX;
    FNow.DY := FNow.PY;
  end;
  if AFreedom then
  begin
    FNow.FX := Ord(AHorizontal);
    FNow.FY := Ord(not AHorizontal);
  end;
end;

{ A direção da linha de ASecond, na zona 2, até AFirst, na zona 1. ATurn: a perpendicular }
function TSkiaHinter.LineVector(AFirst, ASecond: Integer; AOld, ATurn: Boolean;
  out AX, AY: Double): Boolean;
var
  Size, Old: Double;
begin
  AX := 1;
  AY := 0;
  Result := Has(Zone(1), AFirst) and Has(Zone(2), ASecond);
  if not Result then
    Exit;
  if AOld then
  begin
    AX := Zone(1).FromX[AFirst] - Zone(2).FromX[ASecond];
    AY := Zone(1).FromY[AFirst] - Zone(2).FromY[ASecond];
  end
  else
  begin
    AX := Zone(1).X[AFirst] - Zone(2).X[ASecond];
    AY := Zone(1).Y[AFirst] - Zone(2).Y[ASecond];
  end;
  Size := Sqrt(AX * AX + AY * AY);
  if Size = 0 then
  begin
    AX := 1;
    AY := 0;
    Exit;
  end;
  AX := AX / Size;
  AY := AY / Size;
  if ATurn then
  begin
    Old := AY;
    AY := AX;
    AX := -Old;
  end;
end;

{ Onde começa a instrução seguinte }
function TSkiaHinter.Skip(const ACode: TBytes; AAt: Integer): Integer;
var
  Count: Integer;
begin
  Result := AAt + 1;
  Count := 0;
  if AAt + 1 < Length(ACode) then
    Count := ACode[AAt + 1];
  case ACode[AAt] of
    $40: Inc(Result, 1 + Count);
    $41: Inc(Result, 1 + Count * 2);
    $B0..$B7: Inc(Result, ACode[AAt] - $AF);
    $B8..$BF: Inc(Result, (ACode[AAt] - $B7) * 2);
  end;
end;

{ Leva os pontos que não foram ajustados junto com os vizinhos deles }
procedure TSkiaHinter.Interpolate(AHorizontal: Boolean);
var
  Points_: TSkiaZone;
  Contour, First, Last, I, FirstTouched, LastTouched: Integer;

  procedure Between(AFrom, ATo, ARefA, ARefB: Integer);
  var
    N, Low_, High_, Swap, DeltaLow, DeltaHigh: Integer;
  begin
    Low_ := ARefA;
    High_ := ARefB;
    if Points_.UnitY[Low_] > Points_.UnitY[High_] then
    begin
      Swap := Low_;
      Low_ := High_;
      High_ := Swap;
    end;
    DeltaLow := Points_.Y[Low_] - Points_.FromY[Low_];
    DeltaHigh := Points_.Y[High_] - Points_.FromY[High_];
    for N := AFrom to ATo do
      if Points_.UnitY[N] <= Points_.UnitY[Low_] then
        Points_.Y[N] := Points_.FromY[N] + DeltaLow
      else if Points_.UnitY[N] >= Points_.UnitY[High_] then
        Points_.Y[N] := Points_.FromY[N] + DeltaHigh
      else
        Points_.Y[N] := Points_.Y[Low_] + Round((Points_.UnitY[N] - Points_.UnitY[Low_])
          * (Points_.Y[High_] - Points_.Y[Low_]) / (Points_.UnitY[High_] - Points_.UnitY[Low_]));
  end;

begin
  if Frozen then
    Exit;
  if AHorizontal then
  begin
    // Na horizontal, nenhum ponto sai do lugar
    FDoneX := True;
    Exit;
  end;
  FDoneY := True;
  Points_ := FZones[1];
  if Points_ = nil then
    Exit;
  First := 0;
  for Contour := 0 to High(Points_.Ends) do
  begin
    Last := Points_.Ends[Contour];
    FirstTouched := -1;
    LastTouched := -1;
    for I := First to Last do
      if Points_.Touched[I] and 2 <> 0 then
      begin
        if FirstTouched < 0 then
          FirstTouched := I
        else
          Between(LastTouched + 1, I - 1, LastTouched, I);
        LastTouched := I;
      end;
    if FirstTouched >= 0 then
      if FirstTouched = LastTouched then
      begin
        for I := First to Last do
          if I <> FirstTouched then
            Inc(Points_.Y[I], Points_.Y[FirstTouched] - Points_.FromY[FirstTouched]);
      end
      else
      begin
        Between(LastTouched + 1, Last, LastTouched, FirstTouched);
        Between(First, FirstTouched - 1, LastTouched, FirstTouched);
      end;
    First := Last + 1;
  end;
end;

{ MDRP: põe um ponto à mesma distância da referência que ele tinha }
procedure TSkiaHinter.Relative(AOpcode: Integer);
var
  Point, Old, Distance: Integer;
begin
  Point := Pop;
  if Has(Zone(1), Point) and Has(Zone(0), FNow.Ref[0]) then
  begin
    Old := OldDistance(Zone(1), Point, Zone(0), FNow.Ref[0], (FNow.Zone[0] = 0) or (FNow.Zone[1] = 0));
    if Abs(Abs(Old) - FNow.SingleWidth) < FNow.SingleCutIn then
      Old := IfThen(Old >= 0, FNow.SingleWidth, -FNow.SingleWidth);
    Distance := Old;
    if AOpcode and 4 <> 0 then
      Distance := Grid(Old);
    if AOpcode and 8 <> 0 then
      if Old >= 0 then
        Distance := Max(Distance, FNow.MinDistance)
      else
        Distance := Min(Distance, -FNow.MinDistance);
    Move(Zone(1), Point, Distance - (Current(Zone(1), Point) - Current(Zone(0), FNow.Ref[0])));
  end;
  FNow.Ref[1] := FNow.Ref[0];
  FNow.Ref[2] := Point;
  if AOpcode and 16 <> 0 then
    FNow.Ref[0] := Point;
end;

{ MIRP: o mesmo, com a distância que a fonte guarda para todas as letras }
procedure TSkiaHinter.RelativeCvt(AOpcode: Integer);
var
  Point, Entry, Old, Wanted, Distance: Integer;
  One, Base: TSkiaZone;
begin
  Entry := Pop;
  Point := Pop;
  One := Zone(1);
  Base := Zone(0);
  if Has(One, Point) and Has(Base, FNow.Ref[0]) and (Entry >= -1) and (Entry < Length(FCvt)) then
  begin
    Wanted := 0;
    if Entry >= 0 then
      Wanted := FCvt[Entry];
    if Abs(Abs(Wanted) - FNow.SingleWidth) < FNow.SingleCutIn then
      Wanted := IfThen(Wanted >= 0, FNow.SingleWidth, -FNow.SingleWidth);
    if FNow.Zone[1] = 0 then
    begin
      One.FromX[Point] := Base.FromX[FNow.Ref[0]] + Round(Wanted * FNow.FX);
      One.FromY[Point] := Base.FromY[FNow.Ref[0]] + Round(Wanted * FNow.FY);
      One.X[Point] := One.FromX[Point];
      One.Y[Point] := One.FromY[Point];
    end;
    Old := OldDistance(One, Point, Base, FNow.Ref[0], True);
    if FNow.AutoFlip and ((Old xor Wanted) < 0) then
      Wanted := -Wanted;
    Distance := Wanted;
    if AOpcode and 4 <> 0 then
    begin
      if (FNow.Zone[0] = FNow.Zone[1]) and (Abs(Wanted - Old) > FNow.CutIn) then
        Distance := Old;
      Distance := Grid(Distance);
    end;
    if AOpcode and 8 <> 0 then
      if Old >= 0 then
        Distance := Max(Distance, FNow.MinDistance)
      else
        Distance := Min(Distance, -FNow.MinDistance);
    Move(One, Point, Distance - (Current(One, Point) - Current(Base, FNow.Ref[0])));
  end;
  FNow.Ref[1] := FNow.Ref[0];
  if AOpcode and 16 <> 0 then
    FNow.Ref[0] := Point;
  FNow.Ref[2] := Point;
end;

{ Os acertos que só valem em um tamanho }
procedure TSkiaHinter.Delta(AOpcode: Integer);
var
  I, Target, Value, Size, Amount: Integer;
  Points_: TSkiaZone;
begin
  for I := 1 to Min(Pop, Length(FStack)) do
  begin
    Target := Pop;
    Value := Pop;
    Size := Value and $F0 shr 4 + FNow.DeltaBase;
    case AOpcode of
      $71, $74: Inc(Size, 16);
      $72, $75: Inc(Size, 32);
    end;
    if Size <> FPixels then
      Continue;
    Amount := Value and $F - 8;
    if Amount >= 0 then
      Inc(Amount);
    Amount := Amount * (1 shl Max(6 - FNow.DeltaShift, 0));
    if AOpcode in [$73..$75] then
    begin
      if (Target >= 0) and (Target < Length(FCvt)) then
        Inc(FCvt[Target], Amount);
      Continue;
    end;
    Points_ := Zone(0);
    if not Has(Points_, Target) then
      Continue;
    if (FNow.Control and 4 <> 0) or not Frozen and (FComposite and (FNow.FY <> 0)
      or (Points_.Touched[Target] and 2 <> 0)) then
      Move(Points_, Target, Amount);
  end;
end;

{ As instruções que valem para vários pontos, tantos quantos o SLOOP disser }
procedure TSkiaHinter.Points(AOpcode: Integer);
var
  Point, Base, Count, Old, OldRange, Range, Amount, DY: Integer;
  Source, Points_: TSkiaZone;
  Twilight: Boolean;
begin
  Count := FNow.Loop;
  FNow.Loop := 1;
  Amount := 0;
  DY := 0;
  Range := 0;
  OldRange := 0;
  Source := nil;
  Base := 0;
  Twilight := (FNow.Zone[0] = 0) or (FNow.Zone[1] = 0) or (FNow.Zone[2] = 0);
  case AOpcode of
    $32, $33:
      begin
        Source := Zone(Ord(AOpcode = $32));
        Base := FNow.Ref[2 - AOpcode and 1];
        if Has(Source, Base) then
          DY := Along(Project(Source.X[Base] - Source.FromX[Base], Source.Y[Base] - Source.FromY[Base]),
            FNow.FY);
      end;
    $38: Amount := Pop;
    $39:
      begin
        OldRange := OldDistance(Zone(1), FNow.Ref[2], Zone(0), FNow.Ref[1], Twilight);
        Range := Current(Zone(1), FNow.Ref[2]) - Current(Zone(0), FNow.Ref[1]);
      end;
  end;
  while (Count > 0) and (FTop > 0) do
  begin
    Dec(Count);
    Point := Pop;
    case AOpcode of
      $32, $33: Shift(Point, DY, True);
      $38:
        begin
          Points_ := Zone(2);
          if Has(Points_, Point) and ((FNow.Control and 4 <> 0) or Twilight or not Frozen
            and (FComposite and (FNow.FY <> 0) or (Points_.Touched[Point] and 2 <> 0))) then
            Shift(Point, Round(Amount * FNow.FY), True);
        end;
      $39:
        if Has(Zone(2), Point) then
        begin
          Old := OldDistance(Zone(2), Point, Zone(0), FNow.Ref[1], Twilight);
          if OldRange <> 0 then
            Old := Round(Old * (Range / OldRange));
          Move(Zone(2), Point, Old - (Current(Zone(2), Point) - Current(Zone(0), FNow.Ref[1])));
        end;
      $3C:
        if Has(Zone(1), Point) and Has(Zone(0), FNow.Ref[0]) then
          Move(Zone(1), Point, Current(Zone(0), FNow.Ref[0]) - Current(Zone(1), Point));
      $80:
        if Has(FZones[1], Point) and not Frozen then
          FZones[1].OnLine[Point] := FZones[1].OnLine[Point] xor 1;
    end;
  end;
end;

{ O que as fontes perguntam sobre quem as desenha: um ClearType, com a posição em frações }
function TSkiaHinter.Info(AWanted: Integer): Integer;
begin
  Result := 0;
  if AWanted and 1 <> 0 then
    Result := 40;
  if AWanted and 64 <> 0 then
    Result := Result or 1 shl 13;
  if AWanted and 1024 <> 0 then
    Result := Result or 1 shl 17;
  if AWanted and 2048 <> 0 then
    Result := Result or 1 shl 18;
end;

procedure TSkiaHinter.Run(const ACode: TBytes; AAt: Integer);
var
  Opcode, Next, A, B, C, D, I, Depth, First: Integer;
  VX, VY: Double;
  One, Two: TSkiaZone;

  function Word_(AOffset: Integer): Integer;
  begin
    Result := 0;
    if AOffset + 1 < Length(ACode) then
      Result := SmallInt(ACode[AOffset] shl 8 or ACode[AOffset + 1]);
  end;

  { Passa do IF para depois do ELSE ou do EIF dele }
  procedure Leave(AStopAtElse: Boolean);
  begin
    Depth := 1;
    while Next < Length(ACode) do
    begin
      I := ACode[Next];
      Next := Skip(ACode, Next);
      case I of
        $58: Inc(Depth);
        $59:
          begin
            Dec(Depth);
            if Depth = 0 then
              Exit;
          end;
        $1B:
          if AStopAtElse and (Depth = 1) then
            Exit;
      end;
    end;
  end;

begin
  Inc(FDepth);
  if FDepth > 64 then
    raise EHint.Create('chamadas demais');
  while AAt < Length(ACode) do
  begin
    Inc(FSteps);
    if FSteps > MaxSteps then
      raise EHint.Create('não termina');
    Opcode := ACode[AAt];
    Next := Skip(ACode, AAt);
    case Opcode of
      $00..$05: SetAxis(Odd(Opcode), Opcode < 4, (Opcode < 2) or (Opcode > 3));
      $06..$09:
        begin
          A := Pop;
          B := Pop;
          if LineVector(B, A, False, Odd(Opcode), VX, VY) then
            if Opcode < 8 then
            begin
              FNow.PX := VX;
              FNow.PY := VY;
              FNow.DX := VX;
              FNow.DY := VY;
            end
            else
            begin
              FNow.FX := VX;
              FNow.FY := VY;
            end;
        end;
      $0A, $0B:
        begin
          VY := SmallInt(Pop and $FFFF);
          VX := SmallInt(Pop and $FFFF);
          if (VX <> 0) or (VY <> 0) then
          begin
            A := Round(Sqrt(VX * VX + VY * VY));
            if Opcode = $0A then
            begin
              FNow.PX := VX / A;
              FNow.PY := VY / A;
              FNow.DX := FNow.PX;
              FNow.DY := FNow.PY;
            end
            else
            begin
              FNow.FX := VX / A;
              FNow.FY := VY / A;
            end;
          end;
        end;
      $0C:
        begin
          Push(Round(FNow.PX * 16384));
          Push(Round(FNow.PY * 16384));
        end;
      $0D:
        begin
          Push(Round(FNow.FX * 16384));
          Push(Round(FNow.FY * 16384));
        end;
      $0E:
        begin
          FNow.FX := FNow.PX;
          FNow.FY := FNow.PY;
        end;
      $0F:
        begin
          // O ponto onde duas linhas se cruzam
          D := Pop;
          C := Pop;
          B := Pop;
          A := Pop;
          I := Pop;
          One := Zone(1);
          Two := Zone(0);
          if Has(One, A) and Has(One, B) and Has(Two, C) and Has(Two, D) and Has(Zone(2), I) then
          begin
            VX := Double(One.X[B] - One.X[A]) * (Two.Y[D] - Two.Y[C])
              - Double(One.Y[B] - One.Y[A]) * (Two.X[D] - Two.X[C]);
            if Abs(VX) > 1e-6 then
            begin
              VY := (Double(Two.X[C] - One.X[A]) * (Two.Y[D] - Two.Y[C])
                - Double(Two.Y[C] - One.Y[A]) * (Two.X[D] - Two.X[C])) / VX;
              VX := One.X[A] + VY * (One.X[B] - One.X[A]);
              VY := One.Y[A] + VY * (One.Y[B] - One.Y[A]);
            end
            else
            begin
              VX := (One.X[A] + One.X[B] + Two.X[C] + Two.X[D]) / 4;
              VY := (One.Y[A] + One.Y[B] + Two.Y[C] + Two.Y[D]) / 4;
            end;
            if FNow.Zone[2] = 0 then
              Zone(2).X[I] := Round(VX);
            if not Frozen then
              Zone(2).Y[I] := Round(VY);
            Zone(2).Touched[I] := 3;
          end;
        end;
      $10..$12: FNow.Ref[Opcode - $10] := Pop;
      $13..$16:
        begin
          A := Pop;
          if (A <> 0) and (A <> 1) then
            raise EHint.Create('zona inválida');
          for I := 0 to 2 do
            if (Opcode = $16) or (I = Opcode - $13) then
              FNow.Zone[I] := A;
        end;
      $17: FNow.Loop := EnsureRange(Pop, 0, $FFFF);
      $18: FNow.Rounding := RoundGrid;
      $19: FNow.Rounding := RoundHalf;
      $1A: FNow.MinDistance := Pop;
      $1B: Leave(False);
      $1C: Next := AAt + Pop;
      $1D: FNow.CutIn := Pop;
      $1E: FNow.SingleCutIn := Pop;
      $1F: FNow.SingleWidth := Round(Pop * FScale);
      $20:
        begin
          A := Pop;
          Push(A);
          Push(A);
        end;
      $21: Pop;
      $22: FTop := 0;
      $23:
        begin
          A := Pop;
          B := Pop;
          Push(A);
          Push(B);
        end;
      $24: Push(FTop);
      $25, $26:
        begin
          A := Pop;
          if (A <= 0) or (A > FTop) then
            raise EHint.Create('fora da pilha');
          B := FStack[FTop - A];
          if Opcode = $26 then
          begin
            for I := FTop - A to FTop - 2 do
              FStack[I] := FStack[I + 1];
            Dec(FTop);
          end;
          Push(B);
        end;
      $27:
        begin
          B := Pop;
          A := Pop;
          if Has(Zone(1), A) and Has(Zone(0), B) then
          begin
            C := (Current(Zone(0), B) - Current(Zone(1), A)) div 2;
            Move(Zone(1), A, C);
            Move(Zone(0), B, -C);
          end;
        end;
      $29:
        begin
          A := Pop;
          if Has(Zone(0), A) then
          begin
            if FNow.FX <> 0 then
              Zone(0).Touched[A] := Zone(0).Touched[A] and not 1;
            if FNow.FY <> 0 then
              Zone(0).Touched[A] := Zone(0).Touched[A] and not 2;
          end;
        end;
      $2A, $2B:
        begin
          A := Pop;
          B := 1;
          if Opcode = $2A then
            B := Pop;
          if (A < 0) or (A >= Length(FFunctions)) or (FFunctions[A].Code = nil) then
            raise EHint.Create('função inválida');
          for I := 1 to B do
            Run(FFunctions[A].Code, FFunctions[A].First);
        end;
      $2C, $89:
        begin
          A := Pop;
          if (Opcode = $2C) and (A >= 0) and (A < Length(FFunctions)) then
          begin
            FFunctions[A].Code := ACode;
            FFunctions[A].First := Next;
          end;
          while (Next < Length(ACode)) and (ACode[Next] <> $2D) do
            Next := Skip(ACode, Next);
          Inc(Next);
        end;
      $2D: Break;
      $2E, $2F:
        begin
          A := Pop;
          B := Current(Zone(0), A);
          if Odd(Opcode) then
            Move(Zone(0), A, Grid(B) - B)
          else
            Move(Zone(0), A, 0);
          FNow.Ref[0] := A;
          FNow.Ref[1] := A;
        end;
      $30, $31: Interpolate(Odd(Opcode));
      $32, $33, $38, $39, $3C, $80: Points(Opcode);
      $34..$37:
        begin
          // SHC leva um contorno junto, e SHZ, todos
          A := Pop;
          One := Zone(Ord(not Odd(Opcode)));
          B := FNow.Ref[2 - Opcode and 1];
          if Has(One, B) and (Zone(2) <> nil) then
          begin
            C := Along(Project(One.X[B] - One.FromX[B], One.Y[B] - One.FromY[B]), FNow.FY);
            First := 0;
            D := -1;
            if Opcode >= $36 then
            begin
              D := Zone(2).Count - 1;
              if FNow.Zone[2] = 1 then
                Dec(D, 4);
            end
            else if (A >= 0) and (A < Length(Zone(2).Ends)) then
            begin
              if A > 0 then
                First := Zone(2).Ends[A - 1] + 1;
              D := Zone(2).Ends[A];
            end;
            for I := First to D do
              if (I <> B) or (One <> Zone(2)) then
                Shift(I, C, Opcode < $36);
          end;
        end;
      $3A, $3B:
        begin
          B := Pop;
          A := Pop;
          One := Zone(1);
          Two := Zone(0);
          if Has(One, A) and Has(Two, FNow.Ref[0]) then
          begin
            if FNow.Zone[1] = 0 then
            begin
              One.FromX[A] := Two.FromX[FNow.Ref[0]] + Along(B, FNow.FX);
              One.FromY[A] := Two.FromY[FNow.Ref[0]] + Along(B, FNow.FY);
              One.X[A] := One.FromX[A];
              One.Y[A] := One.FromY[A];
            end;
            Move(One, A, B - (Current(One, A) - Current(Two, FNow.Ref[0])));
          end;
          FNow.Ref[1] := FNow.Ref[0];
          FNow.Ref[2] := A;
          if Odd(Opcode) then
            FNow.Ref[0] := A;
        end;
      $3D: FNow.Rounding := RoundDouble;
      $3E, $3F:
        begin
          B := Pop;
          A := Pop;
          if Has(Zone(0), A) and (B >= 0) and (B < Length(FCvt)) then
          begin
            C := FCvt[B];
            One := Zone(0);
            if FNow.Zone[0] = 0 then
            begin
              One.FromX[A] := Round(C * FNow.FX);
              One.FromY[A] := Round(C * FNow.FY);
              One.X[A] := One.FromX[A];
              One.Y[A] := One.FromY[A];
            end;
            D := Current(One, A);
            if Odd(Opcode) then
            begin
              if Abs(C - D) > FNow.CutIn then
                C := D;
              C := Grid(C);
            end;
            Move(One, A, C - D);
          end;
          FNow.Ref[0] := A;
          FNow.Ref[1] := A;
        end;
      $40, $B0..$B7:
        begin
          First := AAt + 1 + Ord(Opcode = $40);
          for I := First to Next - 1 do
            if I < Length(ACode) then
              Push(ACode[I]);
        end;
      $41, $B8..$BF:
        begin
          First := AAt + 1 + Ord(Opcode = $41);
          for I := 0 to (Next - First) div 2 - 1 do
            Push(Word_(First + I * 2));
        end;
      $42:
        begin
          B := Pop;
          A := Pop;
          if (A >= 0) and (A < Length(FStorage)) then
            FStorage[A] := B;
        end;
      $43:
        begin
          A := Pop;
          if (A >= 0) and (A < Length(FStorage)) then
            Push(FStorage[A])
          else
            Push(0);
        end;
      $44, $70:
        begin
          B := Pop;
          A := Pop;
          if (A >= 0) and (A < Length(FCvt)) then
            if Opcode = $44 then
              FCvt[A] := B
            else
              FCvt[A] := Round(B * FScale);
        end;
      $45:
        begin
          A := Pop;
          if (A >= 0) and (A < Length(FCvt)) then
            Push(FCvt[A])
          else
            Push(0);
        end;
      $46: Push(Current(Zone(2), Pop));
      $47:
        begin
          A := Pop;
          if Has(Zone(2), A) then
            Push(ProjectOld(Zone(2).FromX[A], Zone(2).FromY[A]))
          else
            Push(0);
        end;
      $48:
        begin
          B := Pop;
          A := Pop;
          if Has(Zone(2), A) then
          begin
            Move(Zone(2), A, B - Current(Zone(2), A));
            if FNow.Zone[2] = 0 then
            begin
              Zone(2).FromX[A] := Zone(2).X[A];
              Zone(2).FromY[A] := Zone(2).Y[A];
            end;
          end;
        end;
      $49, $4A:
        begin
          B := Pop;
          A := Pop;
          if Odd(Opcode) then
            Push(Current(Zone(0), A) - Current(Zone(1), B))
          else
            Push(OldDistance(Zone(0), A, Zone(1), B, (FNow.Zone[0] = 0) or (FNow.Zone[1] = 0)));
        end;
      $4B, $4C: Push(FPixels);
      $4D: FNow.AutoFlip := True;
      $4E: FNow.AutoFlip := False;
      $50..$55, $5A, $5B, $60..$63, $8B, $8C:
        begin
          B := Pop;
          A := Pop;
          case Opcode of
            $50: A := Ord(A < B);
            $51: A := Ord(A <= B);
            $52: A := Ord(A > B);
            $53: A := Ord(A >= B);
            $54: A := Ord(A = B);
            $55: A := Ord(A <> B);
            $5A: A := Ord((A <> 0) and (B <> 0));
            $5B: A := Ord((A <> 0) or (B <> 0));
            $60: A := Integer(Int64(A) + B);
            $61: A := Integer(Int64(A) - B);
            $62:
              if B = 0 then
                raise EHint.Create('divisão por zero')
              else
                A := Integer(Int64(A) * 64 div B);
            $63: A := Integer(SarInt64(Int64(A) * B + 32, 6));
            $8B: A := Max(A, B);
            $8C: A := Min(A, B);
          end;
          Push(A);
        end;
      $56, $57: Push(Ord(Odd(Grid(Pop) div 64) = (Opcode = $56)));
      $58:
        if Pop = 0 then
          Leave(True);
      $5C: Push(Ord(Pop = 0));
      $5D, $71..$75: Delta(Opcode);
      $5E: FNow.DeltaBase := Pop;
      $5F: FNow.DeltaShift := EnsureRange(Pop, 0, 6);
      $64: Push(Abs(Pop));
      $65: Push(-Pop);
      $66: Push(Pop and not 63);
      $67: Push((Pop + 63) and not 63);
      $68..$6B: Push(Grid(Pop));
      $6C..$6F: ;
      $76: SuperRound(Pop, 64);
      $77: SuperRound(Pop, 64 / Sqrt(2));
      $78, $79:
        begin
          B := Pop;
          A := Pop;
          if (B <> 0) = (Opcode = $78) then
            Next := AAt + A;
        end;
      $7A: FNow.Rounding := RoundOff;
      $7C: FNow.Rounding := RoundUp;
      $7D: FNow.Rounding := RoundDown;
      $7E, $7F, $85, $8D, $4F: Pop;
      $81, $82:
        begin
          B := Pop;
          A := Pop;
          if not Frozen then
            for I := Max(A, 0) to B do
              if Has(FZones[1], I) then
                FZones[1].OnLine[I] := Ord(Opcode = $81);
        end;
      $86, $87:
        begin
          A := Pop;
          B := Pop;
          if LineVector(B, A, True, Odd(Opcode), VX, VY) then
          begin
            FNow.DX := VX;
            FNow.DY := VY;
            LineVector(B, A, False, Odd(Opcode), VX, VY);
            FNow.PX := VX;
            FNow.PY := VY;
          end;
        end;
      $88: Push(Info(Pop));
      $8A:
        begin
          A := Pop;
          B := Pop;
          C := Pop;
          Push(B);
          Push(A);
          Push(C);
        end;
      $8E:
        begin
          A := Pop;
          B := Pop;
          if A in [1..3] then
          begin
            A := 1 shl (A - 1);
            // Os dois primeiros só valem para a fonte toda
            if not FGlyph or (A = 4) then
              if B = A then
                FNow.Control := FNow.Control or A
              else
                FNow.Control := FNow.Control and not A;
          end;
        end;
      $C0..$DF: Relative(Opcode);
      $E0..$FF: RelativeCvt(Opcode);
    end;
    if Next < 0 then
      raise EHint.Create('salto inválido');
    AAt := Next;
  end;
  Dec(FDepth);
end;

end.
