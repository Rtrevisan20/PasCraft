unit LMX.StdCtrls;

{$mode objfpc}{$H+}

{ Os controles da StdCtrls da LCL: rótulo, botão e campo de texto }

interface

uses
  Classes, SysUtils, LMX.Canvas, LMX.Graphics, LMX.Controls;

type
  { TLMXLabel }

  TLMXLabel = class(TLMXVisualControl)
  protected
    procedure Paint(const ACanvas: ILMXCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
  published
    property Caption;
  end;

  { TLMXFocusLine }

  /// <summary>A linha por dentro do botão que tem o foco.</summary>
  TLMXFocusLine = class(TPersistent)
  private
    FVisible: Boolean;
    FColor: TColor;
    FWidth, FSpacing: Integer;
    FOnChange: TNotifyEvent;
    procedure SetVisible(AValue: Boolean);
    procedure SetColor(AValue: TColor);
    procedure SetWidth(AValue: Integer);
    procedure SetSpacing(AValue: Integer);
  public
    constructor Create(AOnChange: TNotifyEvent);
    procedure Assign(ASource: TPersistent); override;
  published
    property Visible: Boolean read FVisible write SetVisible default True;
    /// <summary>clDefault é a cor do texto do botão.</summary>
    property Color: TColor read FColor write SetColor default clDefault;
    /// <summary>A espessura, em pixels.</summary>
    property Width: Integer read FWidth write SetWidth default 1;
    /// <summary>O espaço entre a borda do botão e a linha, em pixels.</summary>
    property Spacing: Integer read FSpacing write SetSpacing default 2;
  end;

  { TLMXButton }

  TLMXButton = class(TLMXVisualControl)
  private
    FHover, FPressed: Boolean;
    FFocusLine: TLMXFocusLine;
    procedure SetFocusLine(AValue: TLMXFocusLine);
    procedure FocusLineChanged(ASender: TObject);
  protected
    function CoversParent: Boolean; override;
    procedure Paint(const ACanvas: ILMXCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    function CanFocus: Boolean; override;
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); override;
    procedure MouseMove(AX, AY: Single); override;
    procedure MouseUp(AX, AY: Single); override;
    procedure MouseLeave; override;
    procedure KeyDown(AKey: TLMXKey; AExtend: Boolean); override;
    procedure KeyText(const AText: UnicodeString); override;
  published
    property Caption;
    /// <summary>A linha por dentro do botão quando ele tem o foco.</summary>
    property FocusLine: TLMXFocusLine read FFocusLine write SetFocusLine;
    property OnClick;
  end;

  { TLMXEdit }

  TLMXEdit = class(TLMXVisualControl)
  private
    FText: UnicodeString;
    FCaret, FAnchor: Integer; // letras antes do cursor e da outra ponta da seleção
    FScroll: Single;
    FSelecting: Boolean;
    FMaxLength: Integer;
    FOnChange: TNotifyEvent;
    function GetText: String;
    procedure SetText(const AValue: String);
    function Next(AIndex, AStep: Integer): Integer;
    function WidthTo(const ACanvas: ILMXCanvas; AIndex: Integer): Single;
    function IndexAt(AX: Single): Integer;
    procedure MoveTo(AIndex: Integer; AExtend: Boolean);
    procedure Replace(const AText: UnicodeString);
    function GetSelected: UnicodeString;
  protected
    FRadius: Single;
    function CoversParent: Boolean; override;
    procedure Paint(const ACanvas: ILMXCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
    function CanFocus: Boolean; override;
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); override;
    procedure MouseMove(AX, AY: Single); override;
    procedure MouseUp(AX, AY: Single); override;
    procedure KeyDown(AKey: TLMXKey; AExtend: Boolean); override;
    procedure KeyText(const AText: UnicodeString); override;
    function CursorAt(AX, AY: Single): TCursor; override;
    property Selected: UnicodeString read GetSelected;
    property Caret: Integer read FCaret;
    // Quantas letras se pode digitar. Zero: sem limite
    property MaxLength: Integer read FMaxLength write FMaxLength;
  published
    property Text: String read GetText write SetText;
    property OnChange: TNotifyEvent read FOnChange write FOnChange;
  end;

implementation

uses
  Math;

const
  AccentHover = $FF3B7DB6;
  AccentPressed = $FF225A8A;
  SelectionColor = $FFB7D6EF;
  // Sobre uma cor escolhida, que pode ser escura
  SelectionOver = $602C6AA0;
  TextInset = 8;
  ButtonRadius = 6;

{ TLMXLabel }

constructor TLMXLabel.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  SetBounds(0, 0, 160, 20);
end;

procedure TLMXLabel.Paint(const ACanvas: ILMXCanvas);
begin
  ACanvas.FillRound(LMXRect(0, 0, Width, Height), 0, LMXColor(Color, 0));
  ACanvas.DrawText(Caption, 0, Baseline(ACanvas), TextFont, FontColor(LMXTextColor));
end;

{ TLMXFocusLine }

constructor TLMXFocusLine.Create(AOnChange: TNotifyEvent);
begin
  inherited Create;
  FVisible := True;
  FColor := clDefault;
  FWidth := 1;
  FSpacing := 2;
  FOnChange := AOnChange;
end;

procedure TLMXFocusLine.Assign(ASource: TPersistent);
begin
  if not (ASource is TLMXFocusLine) then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  FVisible := TLMXFocusLine(ASource).FVisible;
  FColor := TLMXFocusLine(ASource).FColor;
  FWidth := TLMXFocusLine(ASource).FWidth;
  FSpacing := TLMXFocusLine(ASource).FSpacing;
  FOnChange(Self);
end;

procedure TLMXFocusLine.SetVisible(AValue: Boolean);
begin
  FVisible := AValue;
  FOnChange(Self);
end;

procedure TLMXFocusLine.SetColor(AValue: TColor);
begin
  FColor := AValue;
  FOnChange(Self);
end;

procedure TLMXFocusLine.SetWidth(AValue: Integer);
begin
  FWidth := Max(AValue, 0);
  FOnChange(Self);
end;

procedure TLMXFocusLine.SetSpacing(AValue: Integer);
begin
  FSpacing := Max(AValue, 0);
  FOnChange(Self);
end;

{ TLMXButton }

destructor TLMXButton.Destroy;
begin
  inherited Destroy;
  FFocusLine.Free;
end;

procedure TLMXButton.SetFocusLine(AValue: TLMXFocusLine);
begin
  FFocusLine.Assign(AValue);
end;

procedure TLMXButton.FocusLineChanged(ASender: TObject);
begin
  Invalidate;
end;

constructor TLMXButton.Create(AOwner: TComponent);
begin
  FFocusLine := TLMXFocusLine.Create(@FocusLineChanged);
  inherited Create(AOwner);
  SetBounds(0, 0, 96, 32);
end;

function TLMXButton.CanFocus: Boolean;
begin
  Result := True;
end;

function TLMXButton.CoversParent: Boolean;
begin
  Result := Color <> clNone;
end;

procedure TLMXButton.Paint(const ACanvas: ILMXCanvas);
var
  Shape: TLMXRect;
  Fill, Letters: TLMXColor;
  Style: TLMXFontData;
begin
  Shape := LMXRect(0, 0, Width, Height);
  Fill := LMXColor(Color, LMXAccent);
  if FPressed and FHover then
  begin
    if Color = clDefault then
      Fill := AccentPressed
    else
      Fill := LMXMix(Fill, $FF000000, 0.15);
  end
  else if FHover then
    if Color = clDefault then
      Fill := AccentHover
    else
      Fill := LMXMix(Fill, $FFFFFFFF, 0.15);
  Letters := FontColor($FFFFFFFF);
  Style := TextFont;
  ACanvas.FillRound(Shape, ButtonRadius, Fill);
  // Com um espaço grande demais, a linha não cabe no botão
  if (Host <> nil) and (Host.Focused = Self) and FocusLine.Visible and (FocusLine.Width > 0)
    and (Min(Width, Height) > 2 * (FocusLine.Spacing + FocusLine.Width)) then
    ACanvas.StrokeRound(LMXInflate(Shape, -FocusLine.Spacing, -FocusLine.Spacing),
      Max(ButtonRadius - FocusLine.Spacing, FocusLine.Width / 2), FocusLine.Width,
      LMXColor(FocusLine.Color, Letters));
  ACanvas.DrawText(Caption, (Width - ACanvas.TextWidth(Caption, Style)) / 2,
    Baseline(ACanvas), Style, Letters);
end;

procedure TLMXButton.MouseDown(AX, AY: Single; AExtend: Boolean);
begin
  FPressed := True;
  Invalidate;
end;

procedure TLMXButton.MouseMove(AX, AY: Single);
var
  Inside: Boolean;
begin
  Inside := (AX >= 0) and (AY >= 0) and (AX < Width) and (AY < Height);
  if Inside = FHover then
    Exit;
  FHover := Inside;
  Invalidate;
end;

procedure TLMXButton.MouseUp(AX, AY: Single);
var
  Click: Boolean;
begin
  MouseMove(AX, AY);
  Click := FPressed and FHover;
  FPressed := False;
  Invalidate;
  if Click and Assigned(OnClick) then
    OnClick(Self);
end;

procedure TLMXButton.MouseLeave;
begin
  FHover := False;
  FPressed := False;
  Invalidate;
end;

procedure TLMXButton.KeyDown(AKey: TLMXKey; AExtend: Boolean);
begin
  if (AKey = lkEnter) and Assigned(OnClick) then
    OnClick(Self);
end;

procedure TLMXButton.KeyText(const AText: UnicodeString);
begin
  if (AText = ' ') and Assigned(OnClick) then
    OnClick(Self);
end;

{ TLMXEdit }

constructor TLMXEdit.Create(AOwner: TComponent);
begin
  inherited Create(AOwner);
  FRadius := 6;
  SetBounds(0, 0, 200, 32);
end;

function TLMXEdit.CanFocus: Boolean;
begin
  Result := True;
end;

function TLMXEdit.GetText: String;
begin
  Result := UTF8Encode(FText);
end;

procedure TLMXEdit.SetText(const AValue: String);
begin
  FText := UTF8Decode(AValue);
  FCaret := Length(FText);
  FAnchor := FCaret;
  Invalidate;
end;

function TLMXEdit.GetSelected: UnicodeString;
begin
  if FAnchor < FCaret then
    Result := Copy(FText, FAnchor + 1, FCaret - FAnchor)
  else
    Result := Copy(FText, FCaret + 1, FAnchor - FCaret);
end;

{ A posição ao lado. Pula de uma vez os símbolos de duas partes }
function TLMXEdit.Next(AIndex, AStep: Integer): Integer;
begin
  Result := AIndex + AStep;
  if (Result > 0) and (Result < Length(FText)) and (Ord(FText[Result + 1]) >= $DC00)
    and (Ord(FText[Result + 1]) <= $DFFF) then
    Inc(Result, AStep);
  if Result < 0 then
    Result := 0;
  if Result > Length(FText) then
    Result := Length(FText);
end;

function TLMXEdit.WidthTo(const ACanvas: ILMXCanvas; AIndex: Integer): Single;
begin
  Result := ACanvas.TextWidth(UTF8Encode(Copy(FText, 1, AIndex)), TextFont);
end;

function TLMXEdit.IndexAt(AX: Single): Integer;
var
  Canvas: ILMXCanvas;
  Before, After: Single;
  Following: Integer;
begin
  Result := 0;
  if Host = nil then
    Exit;
  Canvas := Host.Measure;
  AX := AX - TextInset + FScroll;
  Before := 0;
  while Result < Length(FText) do
  begin
    Following := Next(Result, 1);
    After := WidthTo(Canvas, Following);
    if AX < (Before + After) / 2 then
      Exit;
    Before := After;
    Result := Following;
  end;
end;

procedure TLMXEdit.MoveTo(AIndex: Integer; AExtend: Boolean);
begin
  FCaret := AIndex;
  if not AExtend then
    FAnchor := AIndex;
  Invalidate;
end;

procedure TLMXEdit.Replace(const AText: UnicodeString);
var
  First, Room: Integer;
  Added: UnicodeString;
begin
  First := FCaret;
  if FAnchor < First then
    First := FAnchor;
  Delete(FText, First + 1, Abs(FCaret - FAnchor));
  Added := AText;
  Room := FMaxLength - Length(FText);
  if (FMaxLength > 0) and (Length(Added) > Room) then
  begin
    if Room < 0 then
      Room := 0;
    // Um símbolo de duas partes não entra pela metade
    if (Room > 0) and (Ord(Added[Room]) >= $D800) and (Ord(Added[Room]) <= $DBFF) then
      Dec(Room);
    SetLength(Added, Room);
  end;
  Insert(Added, FText, First + 1);
  MoveTo(First + Length(Added), False);
  if Assigned(FOnChange) then
    FOnChange(Self);
end;

procedure TLMXEdit.MouseDown(AX, AY: Single; AExtend: Boolean);
begin
  FSelecting := True;
  MoveTo(IndexAt(AX), AExtend);
end;

procedure TLMXEdit.MouseMove(AX, AY: Single);
begin
  if FSelecting then
    MoveTo(IndexAt(AX), True);
end;

procedure TLMXEdit.MouseUp(AX, AY: Single);
begin
  FSelecting := False;
end;

procedure TLMXEdit.KeyDown(AKey: TLMXKey; AExtend: Boolean);
var
  Pasted: UnicodeString;
  I: Integer;
begin
  case AKey of
    lkLeft: MoveTo(Next(FCaret, -1), AExtend);
    lkRight: MoveTo(Next(FCaret, 1), AExtend);
    lkHome, lkFirst: MoveTo(0, AExtend);
    lkEnd, lkLast: MoveTo(Length(FText), AExtend);
    lkBack, lkDelete, lkDeleteRow:
    begin
      if FCaret = FAnchor then
        if AKey = lkBack then
          FCaret := Next(FCaret, -1)
        else
          FCaret := Next(FCaret, 1);
      if FCaret <> FAnchor then
        Replace('');
    end;
    lkAll:
    begin
      FAnchor := 0;
      MoveTo(Length(FText), True);
    end;
    lkCopy, lkCut:
      if (FCaret <> FAnchor) and (Host <> nil) then
      begin
        Host.CopyText(Selected);
        if AKey = lkCut then
          Replace('');
      end;
    lkPaste:
      if Host <> nil then
      begin
        Pasted := Host.PasteText;
        // Uma linha só
        for I := 1 to Length(Pasted) do
          if Ord(Pasted[I]) < 32 then
            Pasted[I] := ' ';
        if Pasted <> '' then
          Replace(Pasted);
      end;
  end;
end;

procedure TLMXEdit.KeyText(const AText: UnicodeString);
begin
  Replace(AText);
end;

function TLMXEdit.CursorAt(AX, AY: Single): TCursor;
begin
  Result := Cursor;
  if Result = crDefault then
    Result := crIBeam;
end;

function TLMXEdit.CoversParent: Boolean;
begin
  Result := Color <> clNone;
end;

procedure TLMXEdit.Paint(const ACanvas: ILMXCanvas);
var
  Shape: TLMXRect;
  Focused: Boolean;
  Position, Other, Swap, Room, Base, Ascent, Descent: Single;
  Style: TLMXFontData;
  Letters, Marked: TLMXColor;
begin
  Focused := (Host <> nil) and (Host.Focused = Self);
  Shape := LMXRect(0, 0, Width, Height);
  Style := TextFont;
  Letters := FontColor(LMXTextColor);
  Marked := SelectionColor;
  if Color <> clDefault then
    Marked := SelectionOver;
  ACanvas.FillRound(Shape, FRadius, LMXColor(Color, $FFFFFFFF));
  if Focused then
    ACanvas.StrokeRound(Shape, FRadius, 2, LMXAccent)
  else
    ACanvas.StrokeRound(Shape, FRadius, 1, LMXLineColor);

  Position := WidthTo(ACanvas, FCaret);
  Room := Width - 2 * TextInset;
  if Position - FScroll > Room - 1 then
    FScroll := Position - Room + 1;
  if Position < FScroll then
    FScroll := Position;
  Base := Baseline(ACanvas);
  ACanvas.FontHeight(Style, Ascent, Descent);
  ACanvas.Save;
  ACanvas.ClipRect(LMXRect(TextInset - 1, 0, Width - TextInset + 1, Height));
  ACanvas.Translate(TextInset - FScroll, 0);
  if Focused and (FCaret <> FAnchor) then
  begin
    Other := WidthTo(ACanvas, FAnchor);
    Swap := Position;
    if Other < Swap then
    begin
      Swap := Other;
      Other := Position;
    end;
    ACanvas.FillRound(LMXRect(Swap, Base - Ascent, Other, Base + Descent), 0, Marked);
  end;
  ACanvas.DrawText(Text, 0, Base, Style, Letters);
  if Focused and Host.CaretShown then
    ACanvas.FillRound(LMXRect(Position, Base - Ascent, Position + 1, Base + Descent), 0,
      Letters);
  ACanvas.Restore;
end;

initialization
  RegisterClasses([TLMXLabel, TLMXButton, TLMXEdit]);

end.
