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
    property OnDblClick;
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

  TLMXButton = class(TLMXFocusControl)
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
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); override;
    procedure MouseMove(AX, AY: Single); override;
    procedure MouseUp(AX, AY: Single); override;
    procedure MouseLeave; override;
    function TakesDblClick: Boolean; override;
    procedure MouseCancel; override;
    procedure KeyDown(AKey: TLMXKey; AExtend: Boolean); override;
    procedure KeyText(const AText: UnicodeString); override;
  published
    property Caption;
    /// <summary>A linha por dentro do botão quando ele tem o foco.</summary>
    property FocusLine: TLMXFocusLine read FFocusLine write SetFocusLine;
  end;

  TLMXLineSide = (lsLeft, lsTop, lsRight, lsBottom);
  TLMXLineSides = set of TLMXLineSide;

const
  AllLineSides = [lsLeft, lsTop, lsRight, lsBottom];

type
  { TLMXBorderLine }

  /// <summary>Uma linha em volta do controle, ou só em alguns lados.</summary>
  TLMXBorderLine = class(TPersistent)
  private
    FVisible: Boolean;
    FColor: TColor;
    FWidth, FUsualWidth: Integer;
    FSides: TLMXLineSides;
    FOnChange: TNotifyEvent;
    procedure SetVisible(AValue: Boolean);
    procedure SetColor(AValue: TColor);
    procedure SetWidth(AValue: Integer);
    procedure SetSides(AValue: TLMXLineSides);
    function IsWidthStored: Boolean;
  public
    constructor Create(AOnChange: TNotifyEvent; AWidth: Integer);
    procedure Assign(ASource: TPersistent); override;
    // Aparece em algum lado
    function Shown: Boolean;
    procedure Paint(const ACanvas: ILMXCanvas; const AShape: TLMXRect; ARadius: Single; AUsual: TLMXColor);
  published
    /// <summary>Desligado, a linha não aparece.</summary>
    property Visible: Boolean read FVisible write SetVisible default True;
    /// <summary>clDefault é a cor de sempre.</summary>
    property Color: TColor read FColor write SetColor default clDefault;
    /// <summary>A espessura, em pixels.</summary>
    property Width: Integer read FWidth write SetWidth stored IsWidthStored;
    /// <summary>Os lados em que a linha aparece. Só lsBottom a deixa embaixo do texto.</summary>
    property Sides: TLMXLineSides read FSides write SetSides default AllLineSides;
  end;

  // Os nomes são os da LCL
  TEditCharCase = (ecNormal, ecUppercase, ecLowerCase);

  { TLMXEdit }

  TLMXEdit = class(TLMXFocusControl)
  private
    FText: UnicodeString;
    FCaret, FAnchor: Integer; // letras antes do cursor e da outra ponta da seleção
    FScroll: Single;
    FSelecting: Boolean;
    FMaxLength: Integer;
    FOnChange: TNotifyEvent;
    FFocusLine, FBorder: TLMXBorderLine;
    FAlignment: TAlignment;
    FTextHint: String;
    FReadOnly, FNumbersOnly, FAutoSelect: Boolean;
    FPasswordChar: Char;
    FCharCase: TEditCharCase;
    FOnEditingDone: TNotifyEvent;
    procedure LineChanged(ASender: TObject);
    procedure SetFocusLine(AValue: TLMXBorderLine);
    procedure SetBorder(AValue: TLMXBorderLine);
    function GetCornerRadius: Integer;
    procedure SetCornerRadius(AValue: Integer);
    procedure SetAlignment(AValue: TAlignment);
    procedure SetTextHint(const AValue: String);
    procedure SetPasswordChar(AValue: Char);
    procedure SetCharCase(AValue: TEditCharCase);
    function InCase(const AText: UnicodeString): UnicodeString;
    // O texto como aparece, que com o PasswordChar é outro
    function ShownText: UnicodeString;
    // O espaço entre o lado do controle e o texto
    function Inset: Integer;
    // Onde o texto começa. Sem caber, ele rola, e a posição é a da esquerda
    function TextLeft(const ACanvas: ILMXCanvas): Single;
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
    destructor Destroy; override;
    procedure DoEnter; override;
    procedure DoExit; override;
    procedure SelectAll;
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); override;
    procedure MouseMove(AX, AY: Single); override;
    procedure MouseUp(AX, AY: Single); override;
    procedure MouseCancel; override;
    procedure KeyDown(AKey: TLMXKey; AExtend: Boolean); override;
    procedure KeyText(const AText: UnicodeString); override;
    function CursorAt(AX, AY: Single): TCursor; override;
    property Selected: UnicodeString read GetSelected;
    property Caret: Integer read FCaret;
  published
    /// <summary>A linha em volta quando o campo tem o foco.</summary>
    property FocusLine: TLMXBorderLine read FFocusLine write SetFocusLine;
    /// <summary>A linha em volta do campo. Com o foco, só aparece onde a FocusLine não está.</summary>
    property Border: TLMXBorderLine read FBorder write SetBorder;
    /// <summary>O arredondado dos cantos, em pixels. 0 deixa os cantos retos.</summary>
    property CornerRadius: Integer read GetCornerRadius write SetCornerRadius default 6;
    property Alignment: TAlignment read FAlignment write SetAlignment default taLeftJustify;
    /// <summary>O texto apagado que aparece enquanto o campo está vazio.</summary>
    property TextHint: String read FTextHint write SetTextHint;
    /// <summary>Quantas letras se pode digitar. 0: sem limite.</summary>
    property MaxLength: Integer read FMaxLength write FMaxLength default 0;
    /// <summary>O texto pode ser selecionado e copiado, e não mudado.</summary>
    property ReadOnly: Boolean read FReadOnly write FReadOnly default False;
    /// <summary>Aparece no lugar de cada letra, como em uma senha. #0 mostra o texto.</summary>
    property PasswordChar: Char read FPasswordChar write SetPasswordChar default #0;
    /// <summary>Deixa o texto todo em maiúsculas ou em minúsculas.</summary>
    property CharCase: TEditCharCase read FCharCase write SetCharCase default ecNormal;
    /// <summary>Só entram algarismos, sem sinal nem vírgula.</summary>
    property NumbersOnly: Boolean read FNumbersOnly write FNumbersOnly default False;
    /// <summary>Seleciona o texto todo quando o campo recebe o teclado com o Tab.</summary>
    property AutoSelect: Boolean read FAutoSelect write FAutoSelect default True;
    property Text: String read GetText write SetText;
    property OnChange: TNotifyEvent read FOnChange write FOnChange;
    /// <summary>A pessoa terminou: apertou o Enter ou saiu do campo.</summary>
    property OnEditingDone: TNotifyEvent read FOnEditingDone write FOnEditingDone;
    property OnDblClick;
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

function TLMXButton.TakesDblClick: Boolean;
begin
  Result := False;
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
  if Focused and FocusLine.Visible and (FocusLine.Width > 0)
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
begin
  MouseMove(AX, AY);
  FPressed := False;
  Invalidate;
end;

procedure TLMXButton.MouseCancel;
begin
  MouseLeave;
end;

procedure TLMXButton.MouseLeave;
begin
  FHover := False;
  FPressed := False;
  Invalidate;
end;

procedure TLMXButton.KeyDown(AKey: TLMXKey; AExtend: Boolean);
begin
  if AKey = lkEnter then
    Click;
end;

procedure TLMXButton.KeyText(const AText: UnicodeString);
begin
  if AText = ' ' then
    Click;
end;

{ TLMXBorderLine }

constructor TLMXBorderLine.Create(AOnChange: TNotifyEvent; AWidth: Integer);
begin
  inherited Create;
  FVisible := True;
  FColor := clDefault;
  FWidth := AWidth;
  FUsualWidth := AWidth;
  FSides := AllLineSides;
  FOnChange := AOnChange;
end;

procedure TLMXBorderLine.Assign(ASource: TPersistent);
begin
  if not (ASource is TLMXBorderLine) then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  FVisible := TLMXBorderLine(ASource).FVisible;
  FColor := TLMXBorderLine(ASource).FColor;
  FWidth := TLMXBorderLine(ASource).FWidth;
  FSides := TLMXBorderLine(ASource).FSides;
  FOnChange(Self);
end;

procedure TLMXBorderLine.SetVisible(AValue: Boolean);
begin
  FVisible := AValue;
  FOnChange(Self);
end;

procedure TLMXBorderLine.SetColor(AValue: TColor);
begin
  FColor := AValue;
  FOnChange(Self);
end;

procedure TLMXBorderLine.SetWidth(AValue: Integer);
begin
  FWidth := Max(AValue, 0);
  FOnChange(Self);
end;

procedure TLMXBorderLine.SetSides(AValue: TLMXLineSides);
begin
  FSides := AValue;
  FOnChange(Self);
end;

function TLMXBorderLine.IsWidthStored: Boolean;
begin
  Result := FWidth <> FUsualWidth;
end;

function TLMXBorderLine.Shown: Boolean;
begin
  Result := FVisible and (FWidth > 0) and (FSides <> []);
end;

procedure TLMXBorderLine.Paint(const ACanvas: ILMXCanvas; const AShape: TLMXRect; ARadius: Single;
  AUsual: TLMXColor);
var
  Ink: TLMXColor;
  Thick, Corner: Single;

  { O pedaço da forma que está neste lado: as pontas acompanham os cantos }
  procedure Side(ASide: TLMXLineSide; ALeft, ATop, ARight, ABottom: Single);
  begin
    if not (ASide in FSides) then
      Exit;
    ACanvas.Save;
    ACanvas.ClipRect(LMXRect(ALeft, ATop, ARight, ABottom));
    ACanvas.FillRound(AShape, ARadius, Ink);
    ACanvas.Restore;
  end;

  { A curva entre dois lados que aparecem }
  procedure Curve(ASides: TLMXLineSides; ALeft, ATop: Single);
  begin
    if not (ASides <= FSides) then
      Exit;
    ACanvas.Save;
    ACanvas.ClipRect(LMXRect(ALeft, ATop, ALeft + Corner, ATop + Corner));
    ACanvas.StrokeRound(AShape, ARadius, Thick, Ink);
    ACanvas.Restore;
  end;

begin
  if not Shown then
    Exit;
  Ink := LMXColor(FColor, AUsual);
  with AShape do
  begin
    Thick := Min(FWidth, Min(Right - Left, Bottom - Top) / 2);
    if FSides = AllLineSides then
    begin
      ACanvas.StrokeRound(AShape, ARadius, Thick, Ink);
      Exit;
    end;
    Side(lsLeft, Left, Top, Left + Thick, Bottom);
    Side(lsTop, Left, Top, Right, Top + Thick);
    Side(lsRight, Right - Thick, Top, Right, Bottom);
    Side(lsBottom, Left, Bottom - Thick, Right, Bottom);
    Corner := Max(ARadius, Thick);
    Curve([lsLeft, lsTop], Left, Top);
    Curve([lsTop, lsRight], Right - Corner, Top);
    Curve([lsRight, lsBottom], Right - Corner, Bottom - Corner);
    Curve([lsLeft, lsBottom], Left, Bottom - Corner);
  end;
end;

{ TLMXEdit }

constructor TLMXEdit.Create(AOwner: TComponent);
begin
  FFocusLine := TLMXBorderLine.Create(@LineChanged, 2);
  FBorder := TLMXBorderLine.Create(@LineChanged, 1);
  FAutoSelect := True;
  FRadius := 6;
  inherited Create(AOwner);
  SetBounds(0, 0, 200, 32);
end;

destructor TLMXEdit.Destroy;
begin
  inherited Destroy;
  FFocusLine.Free;
  FBorder.Free;
end;

procedure TLMXEdit.LineChanged(ASender: TObject);
begin
  Invalidate;
end;

procedure TLMXEdit.SetFocusLine(AValue: TLMXBorderLine);
begin
  FFocusLine.Assign(AValue);
end;

procedure TLMXEdit.SetBorder(AValue: TLMXBorderLine);
begin
  FBorder.Assign(AValue);
end;

function TLMXEdit.GetCornerRadius: Integer;
begin
  Result := Round(FRadius);
end;

procedure TLMXEdit.SetCornerRadius(AValue: Integer);
begin
  FRadius := Max(AValue, 0);
  Invalidate;
end;

procedure TLMXEdit.SetAlignment(AValue: TAlignment);
begin
  FAlignment := AValue;
  Invalidate;
end;

procedure TLMXEdit.SetTextHint(const AValue: String);
begin
  FTextHint := AValue;
  Invalidate;
end;

procedure TLMXEdit.SetPasswordChar(AValue: Char);
begin
  FPasswordChar := AValue;
  Invalidate;
end;

procedure TLMXEdit.SetCharCase(AValue: TEditCharCase);
begin
  FCharCase := AValue;
  FText := InCase(FText);
  Invalidate;
end;

function TLMXEdit.InCase(const AText: UnicodeString): UnicodeString;
begin
  case FCharCase of
    ecUppercase: Result := UnicodeUpperCase(AText);
    ecLowerCase: Result := UnicodeLowerCase(AText);
  else
    Result := AText;
  end;
end;

function TLMXEdit.ShownText: UnicodeString;
var
  I: Integer;
begin
  Result := FText;
  if FPasswordChar <> #0 then
    for I := 1 to Length(Result) do
      Result[I] := WideChar(Ord(FPasswordChar));
end;

function TLMXEdit.Inset: Integer;
var
  Line: Integer;
begin
  // O mesmo com foco e sem, para o texto não andar
  Line := 0;
  if FocusLine.Visible then
    Line := FocusLine.Width;
  if Border.Visible then
    Line := Max(Line, Border.Width);
  Result := Max(TextInset, Line + 4);
end;

function TLMXEdit.TextLeft(const ACanvas: ILMXCanvas): Single;
var
  Room: Single;
begin
  Room := Width - 2 * Inset - WidthTo(ACanvas, Length(FText));
  Result := Inset;
  if Room <= 0 then
    Exit;
  case FAlignment of
    // O cursor fica depois da última letra, e precisa do lugar dele
    taRightJustify: Result := Result + Max(Room - 1, 0);
    taCenter: Result := Result + Room / 2;
  end;
end;

procedure TLMXEdit.SelectAll;
begin
  FAnchor := 0;
  MoveTo(Length(FText), True);
end;

procedure TLMXEdit.DoEnter;
begin
  // Um clique põe o cursor no lugar dele logo depois, e desfaz a seleção
  if FAutoSelect then
    SelectAll;
  inherited DoEnter;
end;

procedure TLMXEdit.DoExit;
begin
  if Assigned(FOnEditingDone) then
    FOnEditingDone(Self);
  inherited DoExit;
end;

function TLMXEdit.GetText: String;
begin
  Result := UTF8Encode(FText);
end;

procedure TLMXEdit.SetText(const AValue: String);
begin
  FText := InCase(UTF8Decode(AValue));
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
  Result := ACanvas.TextWidth(UTF8Encode(Copy(ShownText, 1, AIndex)), TextFont);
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
  AX := AX - TextLeft(Canvas) + FScroll;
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
  I: Integer;
begin
  if FReadOnly then
    Exit;
  Added := InCase(AText);
  if FNumbersOnly then
    for I := Length(Added) downto 1 do
      if (Added[I] < '0') or (Added[I] > '9') then
        Delete(Added, I, 1);
  // Nada do que veio serve: a seleção fica como está
  if (Added = '') and (AText <> '') then
    Exit;
  First := FCaret;
  if FAnchor < First then
    First := FAnchor;
  Delete(FText, First + 1, Abs(FCaret - FAnchor));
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

procedure TLMXEdit.MouseCancel;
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
      if FReadOnly then
        Exit;
      if FCaret = FAnchor then
        if AKey = lkBack then
          FCaret := Next(FCaret, -1)
        else
          FCaret := Next(FCaret, 1);
      if FCaret <> FAnchor then
        Replace('');
    end;
    lkAll: SelectAll;
    lkEnter:
      if Assigned(FOnEditingDone) then
        FOnEditingDone(Self);
    lkCopy, lkCut:
      // Uma senha não sai daqui
      if (FCaret <> FAnchor) and (Host <> nil) and (FPasswordChar = #0) then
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
  Position, Other, Swap, Room, Base, Ascent, Descent, Start: Single;
  Style: TLMXFontData;
  Letters, Marked: TLMXColor;
begin
  Shape := LMXRect(0, 0, Width, Height);
  Style := TextFont;
  Letters := FontColor(LMXTextColor);
  Marked := SelectionColor;
  if Color <> clDefault then
    Marked := SelectionOver;
  ACanvas.FillRound(Shape, FRadius, LMXColor(Color, $FFFFFFFF));
  if not Focused or not FocusLine.Shown or (FocusLine.Sides <> AllLineSides) then
    Border.Paint(ACanvas, Shape, FRadius, LMXLineColor);
  if Focused then
    FocusLine.Paint(ACanvas, Shape, FRadius, LMXAccent);

  Position := WidthTo(ACanvas, FCaret);
  Room := Width - 2 * Inset;
  // Apagar o fim de um texto longo traz de volta o começo
  FScroll := Max(Min(FScroll, WidthTo(ACanvas, Length(FText)) - Room + 1), 0);
  Start := TextLeft(ACanvas);
  if Position - FScroll > Room - 1 then
    FScroll := Position - Room + 1;
  if Position < FScroll then
    FScroll := Position;
  Base := Baseline(ACanvas);
  ACanvas.FontHeight(Style, Ascent, Descent);
  ACanvas.Save;
  ACanvas.ClipRect(LMXRect(Inset - 1, 0, Width - Inset + 1, Height));
  ACanvas.Translate(Start - FScroll, 0);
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
  if FText <> '' then
    ACanvas.DrawText(UTF8Encode(ShownText), 0, Base, Style, Letters)
  else if FTextHint <> '' then
  begin
    Room := Max(Room - ACanvas.TextWidth(FTextHint, Style), 0);
    case FAlignment of
      taRightJustify: Other := Inset + Room;
      taCenter: Other := Inset + Room / 2;
    else
      Other := Inset;
    end;
    // O desenho já está deslocado para onde o texto começaria
    ACanvas.DrawText(FTextHint, Other - Start, Base, Style, (Letters and $FFFFFF) or $80000000);
  end;
  if Focused and Host.CaretShown then
    ACanvas.FillRound(LMXRect(Position, Base - Ascent, Position + 1, Base + Descent), 0,
      Letters);
  ACanvas.Restore;
end;

initialization
  RegisterClasses([TLMXLabel, TLMXButton, TLMXEdit]);

end.
