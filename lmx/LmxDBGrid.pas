unit LmxDBGrid;

{$mode objfpc}{$H+}

{
  A grade do LMX, que mostra as linhas de uma tabela ou consulta. Fica em uma unit à parte: um
  programa sem banco de dados não carrega a DB.

  As linhas na tela são as que o TDataLink guarda: a grade não copia os dados, e anda nelas
  mudando o registro atual. Quem grava a linha é a própria tabela, ao sair dela.
}

interface

uses
  Classes, SysUtils, DB, LmxCanvas, LmxControls;

type
  TLmxDBGrid = class;

  { TLmxColumn }

  TLmxColumn = class(TCollectionItem)
  private
    FFieldName, FTitle: String;
    FReadOnly: Boolean;
    FWidth: Integer;
    procedure SetFieldName(const AValue: String);
    procedure SetTitle(const AValue: String);
    procedure SetWidth(AValue: Integer);
  protected
    function GetDisplayName: String; override;
  public
    procedure Assign(ASource: TPersistent); override;
  published
    /// <summary>O campo da tabela que a coluna mostra.</summary>
    property FieldName: String read FFieldName write SetFieldName;
    /// <summary>O texto do título. Vazio: o DisplayLabel do campo.</summary>
    property Title: String read FTitle write SetTitle;
    /// <summary>A largura em pontos. Zero: escolhida pelo tamanho do campo.</summary>
    property Width: Integer read FWidth write SetWidth default 0;
    /// <summary>A coluna só mostra: não se muda na grade.</summary>
    property ReadOnly: Boolean read FReadOnly write FReadOnly default False;
  end;

  { TLmxColumns }

  TLmxColumns = class(TOwnedCollection)
  private
    function GetColumn(AIndex: Integer): TLmxColumn;
  protected
    procedure Update(AItem: TCollectionItem); override;
  public
    function Add: TLmxColumn;
    property Items[AIndex: Integer]: TLmxColumn read GetColumn; default;
  end;

  { TLmxGridLink }

  TLmxGridLink = class(TDataLink)
  private
    FGrid: TLmxDBGrid;
  protected
    procedure ActiveChanged; override;
    procedure DataSetChanged; override;
    procedure DataSetScrolled(ADistance: Integer); override;
    procedure LayoutChanged; override;
    procedure RecordChanged(AField: TField); override;
    procedure EditingChanged; override;
    procedure UpdateData; override;
  end;

  { O campo de texto que aparece na célula }
  TLmxCellEdit = class(TLmxEdit)
  private
    FGrid: TLmxDBGrid;
  public
    procedure KeyDown(AKey: TLmxKey; AExtend: Boolean); override;
    procedure KeyText(const AText: UnicodeString); override;
    function KeyTab(ABack: Boolean): Boolean; override;
    procedure FocusLeft; override;
  end;

  TLmxGridDrag = (ldNone, ldColumn, ldVertical, ldHorizontal);

  { Uma coluna como está na tela }
  TLmxShownColumn = record
    Column: TLmxColumn; // nil: veio do campo
    Field: TField;      // nil: a tabela não tem o campo, ou está fechada
    Title: String;
    Width: Integer;
  end;

  { TLmxDBGrid }

  TLmxDBGrid = class(TLmxControl)
  private
    FColumns: TLmxColumns;
    FLink: TLmxGridLink;
    FShown: array of TLmxShownColumn;
    FColumn: Integer;       // a coluna selecionada
    FScrollX: Integer;
    FDrag: TLmxGridDrag;
    FDragColumn: Integer;
    FDragFrom: Single;      // onde o mouse pegou, a partir da borda da coluna ou da barra
    FRecNo, FCount: Integer; // zero: a tabela não sabe
    FReadOnly, FConfirmDelete: Boolean;
    FEditor: TLmxCellEdit;
    FEditing: Boolean;       // a célula selecionada está aberta
    FChanged: Boolean;       // e o texto dela ainda não foi para o campo
    FStarting: Boolean;      // a tabela está entrando em edição
    function GetDataSource: TDataSource;
    procedure SetColumns(AValue: TLmxColumns);
    procedure SetDataSource(AValue: TDataSource);
    function GetSelectedField: TField;
    procedure SetSelectedColumn(AValue: Integer);
    procedure Rebuild;
    procedure ReadPosition;
    procedure UpdateRows;
    procedure ScrollToColumn;
    procedure SetScrollX(AValue: Integer);
    procedure GoToRecord(ARecord: Integer);
    procedure MoveRows(ACount: Integer);
    function TotalWidth: Integer;
    function ColumnLeft(AIndex: Integer): Integer;
    function BorderAt(AX, AY: Single): Integer;
    function HasVertical: Boolean;
    function HasHorizontal: Boolean;
    function ViewWidth: Integer;
    function BodyHeight: Integer;
    // A barra e a parte dela que se arrasta
    procedure VerticalBar(out ABar, AThumb: TLmxRect);
    procedure HorizontalBar(out ABar, AThumb: TLmxRect);
    procedure PaintCell(const ACanvas: ILmxCanvas; AField: TField; const ACell: TLmxRect);
    procedure PaintHint(const ACanvas: ILmxCanvas);
    function Accepts(const AText: UnicodeString): Boolean;
    function CanChange: Boolean;
    function CanEdit(AIndex: Integer): Boolean;
    function StartEdit: Boolean;
    function OpenEditor: Boolean;
    procedure PlaceEditor;
    procedure EditorChanged(ASender: TObject);
    procedure CommitEditor;
    procedure HideEditor;
    procedure CloseEditor;
    procedure RowsChanged;
    procedure ToggleCheck;
    procedure InsertRow;
    procedure DeleteRow;
  protected
    procedure Loaded; override;
    procedure Notification(AComponent: TComponent; AOperation: TOperation); override;
    procedure Paint(const ACanvas: ILmxCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    procedure SetBounds(ALeft, ATop, AWidth, AHeight: Integer); override;
    function CanFocus: Boolean; override;
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); override;
    procedure MouseMove(AX, AY: Single); override;
    procedure MouseUp(AX, AY: Single); override;
    function MouseWheel(ASteps: Integer): Boolean; override;
    function CursorAt(AX, AY: Single): TLmxCursor; override;
    procedure KeyDown(AKey: TLmxKey; AExtend: Boolean); override;
    procedure KeyText(const AText: UnicodeString); override;
    /// <summary>Uma célula está aberta para digitar.</summary>
    property Editing: Boolean read FEditing;
    /// <summary>Quantas linhas cabem na tela.</summary>
    function VisibleRows: Integer;
    /// <summary>Quantas colunas a grade mostra, as de Columns ou as dos campos.</summary>
    function ShownColumns: Integer;
    /// <summary>A coluna com a seleção, a partir de zero.</summary>
    property SelectedColumn: Integer read FColumn write SetSelectedColumn;
    /// <summary>O campo da coluna com a seleção, ou nil.</summary>
    property SelectedField: TField read GetSelectedField;
  published
    /// <summary>As colunas, na ordem em que aparecem. Vazia: todos os campos da tabela.</summary>
    property Columns: TLmxColumns read FColumns write SetColumns;
    /// <summary>De onde vêm as linhas: um TDataSource ligado à tabela ou à consulta.</summary>
    property DataSource: TDataSource read GetDataSource write SetDataSource;
    /// <summary>A grade só mostra: não muda, não insere e não exclui linhas.</summary>
    property ReadOnly: Boolean read FReadOnly write FReadOnly default False;
    /// <summary>Pergunta antes de excluir a linha com Ctrl+Delete.</summary>
    property ConfirmDelete: Boolean read FConfirmDelete write FConfirmDelete default True;
  end;

/// <summary>O texto de um campo como a grade o mostra. Um texto longo (memo) vem inteiro.</summary>
function LmxFieldText(AField: TField): String;

implementation

uses
  Math;

const
  Accent = $FF2C6AA0;
  TextColor = $FF303030;
  MutedColor = $FF8A8A8A;
  LineColor = $FFC4C4C4;
  RowLineColor = $FFECECEC;
  HeaderColor = $FFF3F3F3;
  // A linha atual, sem e com o foco na grade
  RowColors: array[Boolean] of TLmxColor = ($FFE6E6E6, $FFCFE4F5);
  ThumbColor = $FFB8B8B8;

  RowHeight = 26;
  HeaderHeight = 30;
  BarSize = 12;
  Padding = 8;
  MinWidth = 24;
  MaxAutoWidth = 300;
  MemoWidth = 200;
  CharWidth = 7; // um número em Segoe UI 12
  Border = 1;
  WheelRows = 3;

function CellFont(ABold: Boolean = False): TLmxFont;
begin
  Result := LmxFont('Segoe UI', 12, ABold);
end;

function LmxFieldText(AField: TField): String;
begin
  // O DisplayText de um texto longo é só "(memo)"
  if (AField.DataType in [ftMemo, ftWideMemo, ftFmtMemo]) and not Assigned(AField.OnGetText) then
    Result := AField.AsString
  else
    Result := AField.DisplayText;
end;

{ Mostrado com a caixa de marcar }
function IsCheck(AField: TField): Boolean;
begin
  Result := (AField <> nil) and (AField.DataType = ftBoolean) and not Assigned(AField.OnGetText);
end;

function CheckBox(const ACell: TLmxRect): TLmxRect;
var
  X, Y: Single;
begin
  X := Round((ACell.Left + ACell.Right) / 2) - 7;
  Y := Round((ACell.Top + ACell.Bottom) / 2) - 7;
  Result := LmxRect(X, Y, X + 14, Y + 14);
end;

{ TLmxColumn }

procedure TLmxColumn.Assign(ASource: TPersistent);
begin
  if ASource is TLmxColumn then
  begin
    FFieldName := TLmxColumn(ASource).FieldName;
    FTitle := TLmxColumn(ASource).Title;
    FWidth := TLmxColumn(ASource).Width;
    FReadOnly := TLmxColumn(ASource).ReadOnly;
    Changed(False);
  end
  else
    inherited Assign(ASource);
end;

function TLmxColumn.GetDisplayName: String;
begin
  Result := FTitle;
  if Result = '' then
    Result := FFieldName;
  if Result = '' then
    Result := 'Coluna ' + IntToStr(Index + 1);
end;

procedure TLmxColumn.SetFieldName(const AValue: String);
begin
  if AValue = FFieldName then
    Exit;
  FFieldName := AValue;
  Changed(False);
end;

procedure TLmxColumn.SetTitle(const AValue: String);
begin
  if AValue = FTitle then
    Exit;
  FTitle := AValue;
  Changed(False);
end;

procedure TLmxColumn.SetWidth(AValue: Integer);
begin
  if AValue < 0 then
    AValue := 0;
  if AValue = FWidth then
    Exit;
  FWidth := AValue;
  Changed(False);
end;

{ TLmxColumns }

function TLmxColumns.Add: TLmxColumn;
begin
  Result := TLmxColumn(inherited Add);
end;

function TLmxColumns.GetColumn(AIndex: Integer): TLmxColumn;
begin
  Result := TLmxColumn(inherited Items[AIndex]);
end;

procedure TLmxColumns.Update(AItem: TCollectionItem);
begin
  inherited Update(AItem);
  if Owner is TLmxDBGrid then
    TLmxDBGrid(Owner).Rebuild;
end;

{ TLmxGridLink }

procedure TLmxGridLink.ActiveChanged;
begin
  FGrid.Rebuild;
end;

procedure TLmxGridLink.DataSetChanged;
begin
  FGrid.RowsChanged;
end;

procedure TLmxGridLink.DataSetScrolled(ADistance: Integer);
begin
  FGrid.RowsChanged;
end;

procedure TLmxGridLink.LayoutChanged;
begin
  FGrid.Rebuild;
end;

procedure TLmxGridLink.RecordChanged(AField: TField);
begin
  FGrid.Invalidate;
end;

procedure TLmxGridLink.EditingChanged;
begin
  FGrid.RowsChanged;
end;

{ A tabela vai gravar, e quer o que ainda está sendo digitado }
procedure TLmxGridLink.UpdateData;
begin
  FGrid.CommitEditor;
end;

{ TLmxCellEdit }

procedure TLmxCellEdit.KeyDown(AKey: TLmxKey; AExtend: Boolean);
begin
  case AKey of
    lkEnter: FGrid.CloseEditor;
    lkEscape: FGrid.HideEditor;
    lkUp, lkDown, lkPageUp, lkPageDown:
    begin
      FGrid.CloseEditor;
      FGrid.KeyDown(AKey, AExtend);
    end;
  else
    inherited KeyDown(AKey, AExtend);
  end;
end;

procedure TLmxCellEdit.KeyText(const AText: UnicodeString);
begin
  // Em um número só entram algarismos e sinais
  if FGrid.Accepts(AText) then
    inherited KeyText(AText);
end;

function TLmxCellEdit.KeyTab(ABack: Boolean): Boolean;
var
  Column: Integer;
begin
  Result := True;
  FGrid.CloseEditor;
  Column := FGrid.SelectedColumn;
  if ABack then
    FGrid.SelectedColumn := Column - 1
  else
    FGrid.SelectedColumn := Column + 1;
  if FGrid.SelectedColumn <> Column then
    FGrid.OpenEditor;
end;

procedure TLmxCellEdit.FocusLeft;
begin
  FGrid.CloseEditor;
end;

{ TLmxDBGrid }

constructor TLmxDBGrid.Create(AOwner: TComponent);
begin
  FColumns := TLmxColumns.Create(Self, TLmxColumn);
  FLink := TLmxGridLink.Create;
  FLink.FGrid := Self;
  FConfirmDelete := True;
  inherited Create(AOwner);
  SetBounds(0, 0, 400, 220);
end;

destructor TLmxDBGrid.Destroy;
begin
  // Solta a tabela antes: fechar a ligação não pode desenhar uma grade pela metade
  Destroying;
  FEditing := False;
  FLink.DataSource := nil;
  FreeAndNil(FEditor);
  inherited Destroy;
  FreeAndNil(FLink);
  FreeAndNil(FColumns);
end;

procedure TLmxDBGrid.Loaded;
begin
  inherited Loaded;
  Rebuild;
end;

procedure TLmxDBGrid.Notification(AComponent: TComponent; AOperation: TOperation);
begin
  inherited Notification(AComponent, AOperation);
  if (AOperation = opRemove) and (FLink <> nil) and (AComponent = FLink.DataSource) then
    DataSource := nil;
end;

function TLmxDBGrid.GetDataSource: TDataSource;
begin
  Result := FLink.DataSource;
end;

procedure TLmxDBGrid.SetDataSource(AValue: TDataSource);
begin
  if AValue = FLink.DataSource then
    Exit;
  if FLink.DataSource <> nil then
    FLink.DataSource.RemoveFreeNotification(Self);
  FLink.DataSource := AValue;
  if AValue <> nil then
    AValue.FreeNotification(Self);
  Rebuild;
end;

procedure TLmxDBGrid.SetColumns(AValue: TLmxColumns);
begin
  FColumns.Assign(AValue);
end;

function TLmxDBGrid.ShownColumns: Integer;
begin
  Result := Length(FShown);
end;

function TLmxDBGrid.GetSelectedField: TField;
begin
  Result := nil;
  if (FColumn >= 0) and (FColumn < Length(FShown)) then
    Result := FShown[FColumn].Field;
end;

{ Monta as colunas da tela de novo. Uma largura mudada com o mouse continua }
procedure TLmxDBGrid.Rebuild;
var
  Old: array of TLmxShownColumn;

  function AutoWidth(AField: TField; const ATitle: String): Integer;
  begin
    Result := Length(UTF8Decode(ATitle));
    if AField <> nil then
      Result := Max(Result, AField.DisplayWidth);
    Result := Min(Result * CharWidth + 2 * Padding, MaxAutoWidth);
    Result := Max(Result, 48);
    // O tamanho de um texto longo não é conhecido
    if (AField <> nil) and AField.IsBlob then
      Result := Max(Result, MemoWidth);
  end;

  procedure Show(AColumn: TLmxColumn; AField: TField);
  var
    Item: TLmxShownColumn;
    I: Integer;
  begin
    Item.Column := AColumn;
    Item.Field := AField;
    Item.Title := '';
    Item.Width := 0;
    if AColumn <> nil then
    begin
      Item.Title := AColumn.Title;
      Item.Width := AColumn.Width;
    end;
    if (Item.Title = '') and (AField <> nil) then
      Item.Title := AField.DisplayLabel;
    if (Item.Title = '') and (AColumn <> nil) then
      Item.Title := AColumn.DisplayName;
    if AColumn = nil then
      for I := 0 to High(Old) do
        if (Old[I].Column = nil) and (Old[I].Field = AField) then
          Item.Width := Old[I].Width;
    if Item.Width = 0 then
      Item.Width := AutoWidth(AField, Item.Title);
    Item.Width := Max(Item.Width, MinWidth);
    Insert(Item, FShown, Length(FShown));
  end;

var
  Data: TDataSet;
  Field: TField;
  I: Integer;
begin
  if (FLink = nil) or ([csLoading, csDestroying] * ComponentState <> []) then
    Exit;
  // O campo da célula aberta pode não existir mais
  HideEditor;
  Old := FShown;
  FShown := nil;
  Data := nil;
  if FLink.Active then
    Data := FLink.DataSet;
  for I := 0 to FColumns.Count - 1 do
  begin
    Field := nil;
    if (Data <> nil) and (FColumns[I].FieldName <> '') then
      Field := Data.FindField(FColumns[I].FieldName);
    Show(FColumns[I], Field);
  end;
  if (FColumns.Count = 0) and (Data <> nil) then
    for I := 0 to Data.Fields.Count - 1 do
      if Data.Fields[I].Visible then
        Show(nil, Data.Fields[I]);
  FColumn := EnsureRange(FColumn, 0, Max(High(FShown), 0));
  ReadPosition;
  SetScrollX(FScrollX);
end;

{ O número do registro atual e o total, que só mudam quando a tabela avisa }
procedure TLmxDBGrid.ReadPosition;
begin
  if (FLink = nil) or ([csLoading, csDestroying] * ComponentState <> []) then
    Exit;
  FRecNo := 0;
  FCount := 0;
  if FLink.Active and FLink.DataSet.IsSequenced then
  begin
    FCount := Max(FLink.DataSet.RecordCount, 0);
    FRecNo := FLink.DataSet.RecNo;
  end;
  UpdateRows;
  Invalidate;
end;

{ Pede à tabela as linhas que cabem na tela }
procedure TLmxDBGrid.UpdateRows;
begin
  if (FLink <> nil) and (FLink.BufferCount <> VisibleRows) then
    FLink.BufferCount := VisibleRows;
end;

procedure TLmxDBGrid.SetBounds(ALeft, ATop, AWidth, AHeight: Integer);
begin
  inherited SetBounds(ALeft, ATop, AWidth, AHeight);
  if [csLoading, csDestroying] * ComponentState <> [] then
    Exit;
  UpdateRows;
  SetScrollX(FScrollX);
  PlaceEditor;
end;

function TLmxDBGrid.TotalWidth: Integer;
var
  I: Integer;
begin
  Result := 0;
  for I := 0 to High(FShown) do
    Inc(Result, FShown[I].Width);
end;

{ Onde a coluna começa, sem contar a rolagem }
function TLmxDBGrid.ColumnLeft(AIndex: Integer): Integer;
var
  I: Integer;
begin
  Result := 0;
  for I := 0 to AIndex - 1 do
    Inc(Result, FShown[I].Width);
end;

function TLmxDBGrid.HasHorizontal: Boolean;
begin
  // Sem contar com a barra vertical, que depende desta: o que ela cobre ainda se alcança rolando
  Result := TotalWidth > Width - 2 * Border - BarSize;
end;

function TLmxDBGrid.BodyHeight: Integer;
begin
  Result := Height - 2 * Border - HeaderHeight;
  if HasHorizontal then
    Dec(Result, BarSize);
end;

function TLmxDBGrid.VisibleRows: Integer;
begin
  Result := Max(BodyHeight div RowHeight, 1);
end;

function TLmxDBGrid.HasVertical: Boolean;
begin
  Result := FCount > VisibleRows;
end;

function TLmxDBGrid.ViewWidth: Integer;
begin
  Result := Width - 2 * Border;
  if HasVertical then
    Dec(Result, BarSize);
  Result := Max(Result, 1);
end;

procedure TLmxDBGrid.SetScrollX(AValue: Integer);
begin
  FScrollX := EnsureRange(AValue, 0, Max(TotalWidth - ViewWidth, 0));
  PlaceEditor;
  Invalidate;
end;

procedure TLmxDBGrid.ScrollToColumn;
var
  Start: Integer;
begin
  if FColumn > High(FShown) then
    Exit;
  Start := ColumnLeft(FColumn);
  if Start + FShown[FColumn].Width > FScrollX + ViewWidth then
    SetScrollX(Start + FShown[FColumn].Width - ViewWidth);
  // Depois: o começo de uma coluna mais larga que a tela é o que importa
  if Start < FScrollX then
    SetScrollX(Start);
end;

procedure TLmxDBGrid.SetSelectedColumn(AValue: Integer);
begin
  CloseEditor;
  FColumn := EnsureRange(AValue, 0, Max(High(FShown), 0));
  ScrollToColumn;
  Invalidate;
end;

procedure TLmxDBGrid.MoveRows(ACount: Integer);
begin
  if not FLink.Active or (ACount = 0) then
    Exit;
  // Uma linha nova sem nada digitado some, e a de baixo toma o lugar dela
  if (FLink.DataSet.State = dsInsert) and not FLink.DataSet.Modified and not FChanged then
  begin
    FLink.DataSet.Cancel;
    if ACount > 0 then
      Dec(ACount);
  end;
  if ACount <> 0 then
    FLink.DataSet.MoveBy(ACount);
end;

procedure TLmxDBGrid.GoToRecord(ARecord: Integer);
begin
  ARecord := EnsureRange(ARecord, 1, Max(FCount, 1));
  if FLink.Active and (FCount > 0) and (ARecord <> FRecNo) then
    FLink.DataSet.RecNo := ARecord;
end;

procedure TLmxDBGrid.VerticalBar(out ABar, AThumb: TLmxRect);
var
  Size, Position: Single;
begin
  ABar := LmxRect(Width - Border - BarSize, Border + HeaderHeight, Width - Border,
    Border + HeaderHeight + BodyHeight);
  AThumb := LmxInflate(ABar, -3, -2);
  Size := AThumb.Bottom - AThumb.Top;
  if FCount > 1 then
  begin
    Position := (EnsureRange(FRecNo, 1, FCount) - 1) / (FCount - 1);
    AThumb.Top := AThumb.Top + Position * (Size - Max(Size * VisibleRows / FCount, 20));
    AThumb.Bottom := AThumb.Top + Max(Size * VisibleRows / FCount, 20);
  end;
end;

procedure TLmxDBGrid.HorizontalBar(out ABar, AThumb: TLmxRect);
var
  Size, Thumb: Single;
begin
  ABar := LmxRect(Border, Height - Border - BarSize, Border + ViewWidth, Height - Border);
  AThumb := LmxInflate(ABar, -2, -3);
  Size := AThumb.Right - AThumb.Left;
  if TotalWidth > ViewWidth then
  begin
    Thumb := Max(Size * ViewWidth / TotalWidth, 20);
    AThumb.Left := AThumb.Left + FScrollX / (TotalWidth - ViewWidth) * (Size - Thumb);
    AThumb.Right := AThumb.Left + Thumb;
  end;
end;

{ A coluna que termina debaixo do mouse, no título, ou -1 }
function TLmxDBGrid.BorderAt(AX, AY: Single): Integer;
var
  I, Edge: Integer;
begin
  Result := -1;
  if (AY < 0) or (AY >= Border + HeaderHeight) or (AX >= Border + ViewWidth + 4) then
    Exit;
  Edge := Border - FScrollX;
  for I := 0 to High(FShown) do
  begin
    Inc(Edge, FShown[I].Width);
    if Abs(AX - Edge) <= 4 then
      Result := I;
  end;
end;

function TLmxDBGrid.CursorAt(AX, AY: Single): TLmxCursor;
begin
  if (FDrag = ldColumn) or (BorderAt(AX, AY) >= 0) then
    Result := lcSizeWE
  else
    Result := lcArrow;
end;

function TLmxDBGrid.CanFocus: Boolean;
begin
  Result := True;
end;

procedure TLmxDBGrid.MouseDown(AX, AY: Single; AExtend: Boolean);

  function Inside(const ARect: TLmxRect): Boolean;
  begin
    Result := (AX >= ARect.Left) and (AX < ARect.Right) and (AY >= ARect.Top)
      and (AY < ARect.Bottom);
  end;

var
  Bar, Thumb, Box: TLmxRect;
  I, Row: Integer;
  Hit: Boolean;
begin
  FDragColumn := BorderAt(AX, AY);
  if FDragColumn >= 0 then
  begin
    FDrag := ldColumn;
    FDragFrom := AX - FShown[FDragColumn].Width;
    Exit;
  end;
  if HasVertical then
  begin
    VerticalBar(Bar, Thumb);
    if Inside(Bar) then
    begin
      if AY < Thumb.Top then
        MoveRows(-VisibleRows)
      else if AY >= Thumb.Bottom then
        MoveRows(VisibleRows)
      else
      begin
        FDrag := ldVertical;
        FDragFrom := AY - Thumb.Top;
      end;
      Exit;
    end;
  end;
  if HasHorizontal then
  begin
    HorizontalBar(Bar, Thumb);
    if AY >= Bar.Top then
    begin
      if AX < Thumb.Left then
        SetScrollX(FScrollX - ViewWidth)
      else if AX >= Thumb.Right then
        SetScrollX(FScrollX + ViewWidth)
      else
      begin
        FDrag := ldHorizontal;
        FDragFrom := AX - Thumb.Left;
      end;
      Exit;
    end;
  end;
  if (AY < Border + HeaderHeight) or not FLink.Active then
    Exit;
  Row := Trunc(AY - Border - HeaderHeight) div RowHeight;
  if Row >= FLink.RecordCount then
    Exit;
  Hit := False;
  for I := 0 to High(FShown) do
    if (AX - Border + FScrollX >= ColumnLeft(I))
      and (AX - Border + FScrollX < ColumnLeft(I) + FShown[I].Width) then
    begin
      Box := LmxRect(AX, AY, AX, AY);
      if IsCheck(FShown[I].Field) then
        Box := LmxInflate(CheckBox(LmxRect(Border - FScrollX + ColumnLeft(I), Border + HeaderHeight
          + Row * RowHeight, Border - FScrollX + ColumnLeft(I) + FShown[I].Width, Border
          + HeaderHeight + (Row + 1) * RowHeight - 1)), 3, 3);
      Hit := Inside(Box);
      SelectedColumn := I;
      Break;
    end;
  MoveRows(Row - FLink.ActiveRecord);
  // Gravar a linha anterior pode ter mudado a ordem delas
  if Hit and (Row = FLink.ActiveRecord) then
    ToggleCheck;
end;

procedure TLmxDBGrid.MouseMove(AX, AY: Single);
var
  Bar, Thumb: TLmxRect;
  Room: Single;
begin
  case FDrag of
    ldColumn:
      if FDragColumn <= High(FShown) then
      begin
        FShown[FDragColumn].Width := Max(Round(AX - FDragFrom), MinWidth);
        if FShown[FDragColumn].Column <> nil then
          FShown[FDragColumn].Column.Width := FShown[FDragColumn].Width;
        UpdateRows;
        SetScrollX(FScrollX);
      end;
    ldVertical:
    begin
      VerticalBar(Bar, Thumb);
      Room := Bar.Bottom - Bar.Top - 4 - (Thumb.Bottom - Thumb.Top);
      if Room > 0 then
        GoToRecord(1 + Round((AY - FDragFrom - Bar.Top - 2) / Room * (FCount - 1)));
    end;
    ldHorizontal:
    begin
      HorizontalBar(Bar, Thumb);
      Room := Bar.Right - Bar.Left - 4 - (Thumb.Right - Thumb.Left);
      if Room > 0 then
        SetScrollX(Round((AX - FDragFrom - Bar.Left - 2) / Room * (TotalWidth - ViewWidth)));
    end;
  end;
end;

procedure TLmxDBGrid.MouseUp(AX, AY: Single);
begin
  FDrag := ldNone;
end;

function TLmxDBGrid.MouseWheel(ASteps: Integer): Boolean;
begin
  // No começo e no fim ela também não passa a roda adiante
  Result := FLink.Active;
  if Result then
    MoveRows(ASteps * WheelRows);
end;

procedure TLmxDBGrid.KeyDown(AKey: TLmxKey; AExtend: Boolean);
begin
  case AKey of
    lkLeft: SelectedColumn := FColumn - 1;
    lkRight: SelectedColumn := FColumn + 1;
    lkHome: SelectedColumn := 0;
    lkEnd: SelectedColumn := High(FShown);
    lkUp: MoveRows(-1);
    lkDown: MoveRows(1);
    lkPageUp: MoveRows(-VisibleRows);
    lkPageDown: MoveRows(VisibleRows);
    lkFirst: if FLink.Active then FLink.DataSet.First;
    lkLast: if FLink.Active then FLink.DataSet.Last;
    lkCopy:
      if (SelectedField <> nil) and not FLink.DataSet.IsEmpty and (Host <> nil) then
        Host.CopyText(UTF8Decode(LmxFieldText(SelectedField)));
    lkEnter, lkF2: OpenEditor;
    lkInsert: InsertRow;
    lkDeleteRow: DeleteRow;
    lkEscape:
      if FLink.Active and (FLink.DataSet.State in dsEditModes) then
        FLink.DataSet.Cancel;
  end;
end;

procedure TLmxDBGrid.KeyText(const AText: UnicodeString);
begin
  if IsCheck(SelectedField) then
  begin
    if AText = ' ' then
      ToggleCheck;
  end
  // O texto antigo está todo selecionado: o que se digita entra no lugar dele
  else if CanEdit(FColumn) and Accepts(AText) and OpenEditor then
    FEditor.KeyText(AText);
end;

{ O campo selecionado recebe esta letra }
function TLmxDBGrid.Accepts(const AText: UnicodeString): Boolean;
begin
  Result := (SelectedField <> nil) and (AText <> '');
  if Result then
    if (Length(AText) = 1) and (Ord(AText[1]) < 128) then
      Result := SelectedField.IsValidChar(Chr(Ord(AText[1])))
    else
      Result := not (SelectedField is TNumericField);
end;

{ A linha atual pode ser mudada, excluída ou ganhar outra }
function TLmxDBGrid.CanChange: Boolean;
begin
  Result := not FReadOnly and not (csDesigning in ComponentState) and FLink.Active
    and FLink.DataSet.CanModify;
end;

function TLmxDBGrid.CanEdit(AIndex: Integer): Boolean;
var
  Field: TField;
begin
  Result := False;
  if not CanChange or (FLink.RecordCount = 0) or (AIndex < 0) or (AIndex > High(FShown)) then
    Exit;
  if not (FLink.DataSet.State in dsEditModes) and not DataSource.AutoEdit then
    Exit;
  if (FShown[AIndex].Column <> nil) and FShown[AIndex].Column.ReadOnly then
    Exit;
  Field := FShown[AIndex].Field;
  if (Field = nil) or not Field.CanModify or (Field.DataType in [ftAutoInc, ftBytes, ftVarBytes]) then
    Exit;
  Result := not Field.IsBlob or (Field.DataType in [ftMemo, ftWideMemo, ftFmtMemo]);
end;

{ A tabela entra em edição. Ela pode buscar a linha de novo, e isso não fecha a célula }
function TLmxDBGrid.StartEdit: Boolean;
begin
  FStarting := True;
  try
    Result := FLink.Edit;
  finally
    FStarting := False;
  end;
end;

function TLmxDBGrid.OpenEditor: Boolean;
var
  Text: String;
begin
  Result := False;
  if FEditing or (Host = nil) or not CanEdit(FColumn) or IsCheck(SelectedField) then
    Exit;
  Text := SelectedField.Text;
  if SelectedField.IsBlob then
    Text := SelectedField.AsString;
  // A célula tem uma linha só, e estragaria um texto com várias
  if (Pos(#10, Text) > 0) or (Pos(#13, Text) > 0) then
    Exit;
  if FEditor = nil then
  begin
    FEditor := TLmxCellEdit.Create(nil);
    FEditor.FGrid := Self;
    FEditor.FRadius := 2;
    FEditor.OnChange := @EditorChanged;
  end;
  FEditor.MaxLength := 0;
  if SelectedField is TStringField then
    FEditor.MaxLength := SelectedField.Size;
  FEditor.Text := Text;
  ScrollToColumn;
  FChanged := False;
  FEditing := True;
  PlaceEditor;
  FEditor.Parent := Self;
  Host.Focus(FEditor);
  FEditor.KeyDown(lkAll, False);
  Result := True;
end;

procedure TLmxDBGrid.PlaceEditor;
var
  First, Last: Integer;
begin
  if not FEditing or (FColumn > High(FShown)) then
    Exit;
  First := ColumnLeft(FColumn) - FScrollX;
  Last := Min(First + FShown[FColumn].Width, ViewWidth);
  First := Max(First, 0);
  FEditor.SetBounds(Border + First, Border + HeaderHeight + FLink.ActiveRecord * RowHeight,
    Max(Last - First, MinWidth), RowHeight);
end;

{ A primeira mudança põe a tabela em edição, e não só abrir a célula }
procedure TLmxDBGrid.EditorChanged(ASender: TObject);
begin
  if not FEditing then
    Exit;
  FChanged := True;
  if FLink.DataSet.State in dsEditModes then
    Exit;
  try
    if not StartEdit then
      HideEditor;
  except
    HideEditor;
    raise;
  end;
end;

{ Passa o que foi digitado para o campo. Com um valor errado, a célula continua aberta }
procedure TLmxDBGrid.CommitEditor;
var
  Field: TField;
  Own: Boolean;
begin
  if not FEditing or not FChanged then
    Exit;
  Field := SelectedField;
  // Um aviso do próprio programa chega como ele o escreveu
  Own := Assigned(Field.OnSetText) or Assigned(Field.OnValidate) or Assigned(Field.OnChange);
  try
    if Field.IsBlob then
      Field.AsString := FEditor.Text
    else
      Field.Text := FEditor.Text;
  except
    on E: Exception do
      if not Own and ((E is EConvertError) or (E is EDatabaseError)) then
        raise EDatabaseError.CreateFmt('O valor "%s" não serve para %s.'#13#10'%s',
          [FEditor.Text, FShown[FColumn].Title, E.Message])
      else
        raise;
  end;
  FChanged := False;
end;

procedure TLmxDBGrid.HideEditor;
begin
  if not FEditing then
    Exit;
  FEditing := False;
  FChanged := False;
  if (Host <> nil) and (Host.Focused = FEditor) then
    Host.Focus(Self);
  FEditor.Parent := nil;
  Invalidate;
end;

procedure TLmxDBGrid.CloseEditor;
begin
  CommitEditor;
  HideEditor;
end;

{ A tabela andou, gravou, cancelou ou leu de novo }
procedure TLmxDBGrid.RowsChanged;
begin
  ReadPosition;
  if not FEditing or FStarting then
    Exit;
  if FLink.Active and (FLink.DataSet.State in dsEditModes) then
    PlaceEditor
  else
    HideEditor;
end;

procedure TLmxDBGrid.ToggleCheck;
var
  Field: TField;
begin
  Field := SelectedField;
  if IsCheck(Field) and CanEdit(FColumn) and StartEdit then
    Field.AsBoolean := Field.IsNull or not Field.AsBoolean;
end;

procedure TLmxDBGrid.InsertRow;
begin
  if CanChange then
    FLink.DataSet.Insert;
end;

procedure TLmxDBGrid.DeleteRow;
begin
  if not CanChange or (FLink.RecordCount = 0) then
    Exit;
  // Uma linha que ainda não foi gravada só some
  if FLink.DataSet.State = dsInsert then
    FLink.DataSet.Cancel
  else if not FConfirmDelete or (Host = nil) or Host.Confirm('Excluir esta linha?') then
    FLink.DataSet.Delete;
end;

procedure TLmxDBGrid.PaintCell(const ACanvas: ILmxCanvas; AField: TField; const ACell: TLmxRect);
var
  Text: String;
  X, Room, Ascent, Descent: Single;
  Box: TLmxRect;
begin
  if IsCheck(AField) then
  begin
    if AField.IsNull then
      Exit;
    Box := CheckBox(ACell);
    if AField.AsBoolean then
    begin
      ACanvas.FillRound(Box, 3, Accent);
      ACanvas.DrawText(#$E2#$9C#$93, Box.Left + 2, Box.Top + 11, LmxFont('Segoe UI Symbol', 11), $FFFFFFFF);
    end
    else
      ACanvas.StrokeRound(Box, 3, 1, LineColor);
    Exit;
  end;
  Room := ACell.Right - ACell.Left - 2 * Padding;
  Text := LmxFitText(ACanvas, LmxFieldText(AField), CellFont, Room);
  if Text = '' then
    Exit;
  X := ACell.Left + Padding;
  case AField.Alignment of
    taRightJustify: X := X + Room - ACanvas.TextWidth(Text, CellFont);
    taCenter: X := X + (Room - ACanvas.TextWidth(Text, CellFont)) / 2;
  end;
  ACanvas.FontHeight(CellFont, Ascent, Descent);
  ACanvas.DrawText(Text, X, (ACell.Top + ACell.Bottom + Ascent - Descent) / 2, CellFont, TextColor);
end;

{ No designer, o que falta para a grade mostrar os dados }
procedure TLmxDBGrid.PaintHint(const ACanvas: ILmxCanvas);
var
  Text: String;
begin
  if not (csDesigning in ComponentState) or FLink.Active then
    Exit;
  if DataSource = nil then
    Text := 'Escolha o DataSource desta grade'
  else if DataSource.DataSet = nil then
    Text := 'Escolha o DataSet do ' + DataSource.Name
  else
    Text := 'Os dados aparecem quando ' + DataSource.DataSet.Name + ' abrir';
  Text := LmxFitText(ACanvas, Text, CellFont, Width - 2 * Padding);
  ACanvas.DrawText(Text, (Width - ACanvas.TextWidth(Text, CellFont)) / 2,
    Border + HeaderHeight + 24, CellFont, MutedColor);
end;

procedure TLmxDBGrid.Paint(const ACanvas: ILmxCanvas);
var
  Shape, Bar, Thumb: TLmxRect;
  Focused: Boolean;
  I, Row, Rows, Active, ColumnX, RowY: Integer;
  X, Ascent, Descent: Single;
  Title: String;
begin
  Shape := LmxRect(0, 0, Width, Height);
  Focused := FEditing or (Host <> nil) and (Host.Focused = Self);
  ACanvas.FillRound(Shape, 4, $FFFFFFFF);
  ACanvas.Save;
  ACanvas.ClipRect(LmxInflate(Shape, -Border, -Border));
  ACanvas.FillRound(LmxRect(Border, Border, Width - Border, Border + HeaderHeight), 0, HeaderColor);

  ACanvas.Save;
  ACanvas.ClipRect(LmxRect(Border, Border, Border + ViewWidth, Border + HeaderHeight + BodyHeight));
  Rows := 0;
  Active := 0;
  if FLink.Active then
  begin
    Rows := FLink.RecordCount;
    Active := FLink.ActiveRecord;
  end;
  if Rows > 0 then
    ACanvas.FillRound(LmxRect(Border, Border + HeaderHeight + Active * RowHeight, Border + ViewWidth,
      Border + HeaderHeight + (Active + 1) * RowHeight), 0, RowColors[Focused]);
  for Row := 1 to Rows do
  begin
    RowY := Border + HeaderHeight + Row * RowHeight;
    ACanvas.FillRound(LmxRect(Border, RowY - 1, Border + ViewWidth, RowY), 0, RowLineColor);
  end;

  ACanvas.FontHeight(CellFont(True), Ascent, Descent);
  ColumnX := Border - FScrollX;
  for I := 0 to High(FShown) do
  begin
    // Só as colunas que aparecem
    if (ColumnX < Border + ViewWidth) and (ColumnX + FShown[I].Width > Border) then
    begin
      Title := LmxFitText(ACanvas, FShown[I].Title, CellFont(True), FShown[I].Width - 2 * Padding);
      X := ColumnX + Padding;
      if (FShown[I].Field <> nil) and (FShown[I].Field.Alignment = taRightJustify) then
        X := ColumnX + FShown[I].Width - Padding - ACanvas.TextWidth(Title, CellFont(True));
      ACanvas.DrawText(Title, X, Border + (HeaderHeight + Ascent - Descent) / 2, CellFont(True),
        TextColor);
      ACanvas.FillRound(LmxRect(ColumnX + FShown[I].Width - 1, Border + 6, ColumnX + FShown[I].Width,
        Border + HeaderHeight - 6), 0, LineColor);
      if FShown[I].Field <> nil then
        try
          for Row := 0 to Rows - 1 do
          begin
            // Os campos passam a valer os desta linha
            FLink.ActiveRecord := Row;
            RowY := Border + HeaderHeight + Row * RowHeight;
            PaintCell(ACanvas, FShown[I].Field,
              LmxRect(ColumnX, RowY, ColumnX + FShown[I].Width, RowY + RowHeight - 1));
          end;
        finally
          if Rows > 0 then
            FLink.ActiveRecord := Active;
        end;
      if Focused and (I = FColumn) and (Rows > 0) then
        ACanvas.StrokeRound(LmxRect(ColumnX, Border + HeaderHeight + Active * RowHeight,
          ColumnX + FShown[I].Width, Border + HeaderHeight + (Active + 1) * RowHeight - 1), 2, 1, Accent);
    end;
    Inc(ColumnX, FShown[I].Width);
  end;
  ACanvas.Restore;

  ACanvas.FillRound(LmxRect(Border, Border + HeaderHeight - 1, Width - Border,
    Border + HeaderHeight), 0, LineColor);
  PaintHint(ACanvas);
  if HasVertical then
  begin
    VerticalBar(Bar, Thumb);
    ACanvas.FillRound(Thumb, 3, ThumbColor);
  end;
  if HasHorizontal then
  begin
    HorizontalBar(Bar, Thumb);
    ACanvas.FillRound(Thumb, 3, ThumbColor);
  end;
  ACanvas.Restore;
  if Focused then
    ACanvas.StrokeRound(Shape, 4, 1, Accent)
  else
    ACanvas.StrokeRound(Shape, 4, 1, LineColor);
end;

initialization
  RegisterClass(TLmxDBGrid);

end.
