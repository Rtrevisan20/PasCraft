unit LMX.DBGrids;

{$mode objfpc}{$H+}

{
  A grade do LMX, que mostra as linhas de uma tabela ou consulta. Fica em uma unit à parte: um
  programa sem banco de dados não carrega a DB.

  As linhas na tela são as que o TDataLink guarda: a grade não copia os dados, e anda nelas
  mudando o registro atual. Quem grava a linha é a própria tabela, ao sair dela.
}

interface

uses
  Classes, SysUtils, DB, LMX.Canvas, LMX.Graphics, LMX.Controls, LMX.StdCtrls;

type
  TLMXDBGrid = class;

  { TLMXColumn }

  TLMXColumn = class(TCollectionItem)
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

  { TLMXColumns }

  TLMXColumns = class(TOwnedCollection)
  private
    function GetColumn(AIndex: Integer): TLMXColumn;
  protected
    procedure Update(AItem: TCollectionItem); override;
  public
    function Add: TLMXColumn;
    property Items[AIndex: Integer]: TLMXColumn read GetColumn; default;
  end;

  { TLMXGridLink }

  TLMXGridLink = class(TDataLink)
  private
    FGrid: TLMXDBGrid;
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
  TLMXCellEdit = class(TLMXEdit)
  private
    FGrid: TLMXDBGrid;
  public
    procedure KeyDown(AKey: TLMXKey; AExtend: Boolean); override;
    procedure KeyText(const AText: UnicodeString); override;
    function KeyTab(ABack: Boolean): Boolean; override;
    procedure FocusLeft; override;
    function KeyTarget: TLMXControl; override;
    function WantsKey(AKey: TLMXKey): Boolean; override;
  end;

  TLMXGridDrag = (ldNone, ldColumn, ldVertical, ldHorizontal);

  { Uma coluna como está na tela }
  TLMXShownColumn = record
    Column: TLMXColumn; // nil: veio do campo
    Field: TField;      // nil: a tabela não tem o campo, ou está fechada
    Title: String;
    Width: Integer;
  end;

  { TLMXGridAppearance }

  /// <summary>As cores da grade e a fonte dos títulos. Em clDefault, cada cor é a de sempre.</summary>
  TLMXGridAppearance = class(TPersistent)
  private
    FGrid: TLMXDBGrid;
    FAlternateRows: Boolean;
    FAlternateColor, FFixedColor, FSelectedColor, FSelectedFontColor: TColor;
    FTitleFont: TLMXFont;
    procedure SetAlternateRows(AValue: Boolean);
    procedure SetColor(AIndex: Integer; AValue: TColor);
    function GetColor(AIndex: Integer): TColor;
    procedure SetTitleFont(AValue: TLMXFont);
    procedure TitleFontChanged(ASender: TObject);
    function TitleBase: TLMXFontData;
    // A dos contornos, que sai da SelectedColor. clDefault: a de sempre
    function MarkColor: TColor;
  public
    constructor Create(AGrid: TLMXDBGrid);
    destructor Destroy; override;
    procedure Assign(ASource: TPersistent); override;
  published
    /// <summary>Linha sim, linha não, com a cor de AlternateColor.</summary>
    property AlternateRows: Boolean read FAlternateRows write SetAlternateRows default False;
    /// <summary>A outra cor das linhas. Escolher uma liga o AlternateRows.</summary>
    property AlternateColor: TColor index 0 read GetColor write SetColor default clDefault;
    /// <summary>O fundo dos títulos das colunas.</summary>
    property FixedColor: TColor index 1 read GetColor write SetColor default clDefault;
    /// <summary>A linha selecionada. Sem o foco na grade, ela fica mais clara. O contorno da célula e o da
    /// grade saem desta cor.</summary>
    property SelectedColor: TColor index 2 read GetColor write SetColor default clDefault;
    /// <summary>O texto da linha selecionada. Em clDefault, fica branco sobre um SelectedColor escuro.</summary>
    property SelectedFontColor: TColor index 3 read GetColor write SetColor default clDefault;
    /// <summary>A fonte dos títulos. O nome, o tamanho e a cor que não forem escolhidos são os da
    /// grade.</summary>
    property TitleFont: TLMXFont read FTitleFont write SetTitleFont;
  end;

  { TLMXDBGrid }

  TLMXDBGrid = class(TLMXFocusControl)
  private
    FColumns: TLMXColumns;
    FLink: TLMXGridLink;
    FShown: array of TLMXShownColumn;
    FColumn: Integer;       // a coluna selecionada
    FScrollX: Integer;
    FDrag: TLMXGridDrag;
    FDragColumn: Integer;
    FDragFrom: Single;      // onde o mouse pegou, a partir da borda da coluna ou da barra
    FRecNo, FCount: Integer; // zero: a tabela não sabe
    FReadOnly, FConfirmDelete: Boolean;
    FOnRow: Boolean;         // o último clique foi em uma linha
    FAppearance: TLMXGridAppearance;
    FOldName: String;        // a propriedade solta que está sendo lida
    FEditor: TLMXCellEdit;
    FEditing: Boolean;       // a célula selecionada está aberta
    FChanged: Boolean;       // e o texto dela ainda não foi para o campo
    FStarting: Boolean;      // a tabela está entrando em edição
    function GetDataSource: TDataSource;
    procedure SetColumns(AValue: TLMXColumns);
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
    procedure VerticalBar(out ABar, AThumb: TLMXRect);
    procedure HorizontalBar(out ABar, AThumb: TLMXRect);
    procedure SetAppearance(AValue: TLMXGridAppearance);
    procedure ReadOld(AReader: TReader);
    function GetTitleFont: TLMXFont;
    procedure SetTitleFont(AValue: TLMXFont);
    // A fonte dos títulos, com o que vem da grade
    function TitleText: TLMXFontData;
    function RowHeight: Integer;
    function HeaderHeight: Integer;
    procedure PaintCell(const ACanvas: ILMXCanvas; AField: TField; const ACell: TLMXRect;
      ALetters, AMark: TLMXColor);
    procedure PaintHint(const ACanvas: ILMXCanvas);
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
    function CoversParent: Boolean; override;
    procedure TextFontChanged; override;
    // Lê o que já foi uma propriedade solta e hoje está em Appearance
    procedure DefineProperties(AFiler: TFiler); override;
    procedure Paint(const ACanvas: ILMXCanvas); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    procedure SetBounds(ALeft, ATop, AWidth, AHeight: Integer); override;
    // Só sobre uma linha: as barras e os títulos não contam
    function Clickable: Boolean; override;
    function WantsKey(AKey: TLMXKey): Boolean; override;
    procedure MouseCancel; override;
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); override;
    procedure MouseMove(AX, AY: Single); override;
    procedure MouseUp(AX, AY: Single); override;
    function MouseWheel(ASteps: Integer): Boolean; override;
    function CursorAt(AX, AY: Single): TCursor; override;
    procedure KeyDown(AKey: TLMXKey; AExtend: Boolean); override;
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
    property Columns: TLMXColumns read FColumns write SetColumns;
    /// <summary>De onde vêm as linhas: um TDataSource ligado à tabela ou à consulta.</summary>
    property DataSource: TDataSource read GetDataSource write SetDataSource;
    /// <summary>A grade só mostra: não muda, não insere e não exclui linhas.</summary>
    property ReadOnly: Boolean read FReadOnly write FReadOnly default False;
    /// <summary>Pergunta antes de excluir a linha com Ctrl+Delete.</summary>
    property ConfirmDelete: Boolean read FConfirmDelete write FConfirmDelete default True;
    /// <summary>Dois cliques em uma linha. Os títulos e as barras não contam.</summary>
    property OnDblClick;
    /// <summary>O zebrado, a cor da seleção e a dos títulos das colunas.</summary>
    property Appearance: TLMXGridAppearance read FAppearance write SetAppearance;
    /// <summary>A mesma de Appearance.TitleFont, com o nome da LCL. O inspetor mostra só aquela.</summary>
    property TitleFont: TLMXFont read GetTitleFont write SetTitleFont stored False;
  end;

/// <summary>O texto de um campo como a grade o mostra. Um texto longo (memo) vem inteiro.</summary>
function LMXFieldText(AField: TField): String;

implementation

uses
  Math, TypInfo;

const
  Accent = $FF2C6AA0;
  MutedColor = $FF8A8A8A;
  LineColor = $FFC4C4C4;
  RowLineColor = $FFECECEC;
  HeaderColor = $FFF3F3F3;
  // A linha atual, sem e com o foco na grade
  RowColors: array[Boolean] of TLMXColor = ($FFE6E6E6, $FFCFE4F5);
  ThumbColor = $FFB8B8B8;

  // Sobre uma cor escolhida, que pode ser escura
  RowOver: array[Boolean] of TLMXColor = ($30808080, $402C6AA0);
  LineOver = $26808080;
  AlternateUsual = $FFF6F8FA;
  AlternateOver = $18808080;

  MinRowHeight = 26;
  BarSize = 12;
  TextInset = 8;
  MinWidth = 24;
  MaxAutoWidth = 300;
  MemoWidth = 200;
  CharWidth = 7; // um número em Segoe UI 12
  Border = 1;
  WheelRows = 3;

function LMXFieldText(AField: TField): String;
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

function CheckBox(const ACell: TLMXRect): TLMXRect;
var
  X, Y: Single;
begin
  X := Round((ACell.Left + ACell.Right) / 2) - 7;
  Y := Round((ACell.Top + ACell.Bottom) / 2) - 7;
  Result := LMXRect(X, Y, X + 14, Y + 14);
end;

{ TLMXColumn }

procedure TLMXColumn.Assign(ASource: TPersistent);
begin
  if ASource is TLMXColumn then
  begin
    FFieldName := TLMXColumn(ASource).FieldName;
    FTitle := TLMXColumn(ASource).Title;
    FWidth := TLMXColumn(ASource).Width;
    FReadOnly := TLMXColumn(ASource).ReadOnly;
    Changed(False);
  end
  else
    inherited Assign(ASource);
end;

function TLMXColumn.GetDisplayName: String;
begin
  Result := FTitle;
  if Result = '' then
    Result := FFieldName;
  if Result = '' then
    Result := 'Coluna ' + IntToStr(Index + 1);
end;

procedure TLMXColumn.SetFieldName(const AValue: String);
begin
  if AValue = FFieldName then
    Exit;
  FFieldName := AValue;
  Changed(False);
end;

procedure TLMXColumn.SetTitle(const AValue: String);
begin
  if AValue = FTitle then
    Exit;
  FTitle := AValue;
  Changed(False);
end;

procedure TLMXColumn.SetWidth(AValue: Integer);
begin
  if AValue < 0 then
    AValue := 0;
  if AValue = FWidth then
    Exit;
  FWidth := AValue;
  Changed(False);
end;

{ TLMXColumns }

function TLMXColumns.Add: TLMXColumn;
begin
  Result := TLMXColumn(inherited Add);
end;

function TLMXColumns.GetColumn(AIndex: Integer): TLMXColumn;
begin
  Result := TLMXColumn(inherited Items[AIndex]);
end;

procedure TLMXColumns.Update(AItem: TCollectionItem);
begin
  inherited Update(AItem);
  if Owner is TLMXDBGrid then
    TLMXDBGrid(Owner).Rebuild;
end;

{ TLMXGridLink }

procedure TLMXGridLink.ActiveChanged;
begin
  FGrid.Rebuild;
end;

procedure TLMXGridLink.DataSetChanged;
begin
  FGrid.RowsChanged;
end;

procedure TLMXGridLink.DataSetScrolled(ADistance: Integer);
begin
  FGrid.RowsChanged;
end;

procedure TLMXGridLink.LayoutChanged;
begin
  FGrid.Rebuild;
end;

procedure TLMXGridLink.RecordChanged(AField: TField);
begin
  FGrid.Invalidate;
end;

procedure TLMXGridLink.EditingChanged;
begin
  FGrid.RowsChanged;
end;

{ A tabela vai gravar, e quer o que ainda está sendo digitado }
procedure TLMXGridLink.UpdateData;
begin
  FGrid.CommitEditor;
end;

{ TLMXCellEdit }

procedure TLMXCellEdit.KeyDown(AKey: TLMXKey; AExtend: Boolean);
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

procedure TLMXCellEdit.KeyText(const AText: UnicodeString);
begin
  // Em um número só entram algarismos e sinais
  if FGrid.Accepts(AText) then
    inherited KeyText(AText);
end;

function TLMXCellEdit.KeyTab(ABack: Boolean): Boolean;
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

{ O Enter e o Esc fecham a célula }
function TLMXCellEdit.WantsKey(AKey: TLMXKey): Boolean;
begin
  Result := AKey in [lkEnter, lkEscape];
end;

{ As teclas da célula são da grade, como na LCL }
function TLMXCellEdit.KeyTarget: TLMXControl;
begin
  Result := FGrid;
end;

procedure TLMXCellEdit.FocusLeft;
begin
  FGrid.CloseEditor;
end;

{ TLMXDBGrid }

constructor TLMXDBGrid.Create(AOwner: TComponent);
begin
  FColumns := TLMXColumns.Create(Self, TLMXColumn);
  FLink := TLMXGridLink.Create;
  FLink.FGrid := Self;
  FConfirmDelete := True;
  FAppearance := TLMXGridAppearance.Create(Self);
  inherited Create(AOwner);
  SetBounds(0, 0, 400, 220);
end;

destructor TLMXDBGrid.Destroy;
begin
  // Solta a tabela antes: fechar a ligação não pode desenhar uma grade pela metade
  Destroying;
  FEditing := False;
  FLink.DataSource := nil;
  FreeAndNil(FEditor);
  inherited Destroy;
  FreeAndNil(FLink);
  FreeAndNil(FColumns);
  FreeAndNil(FAppearance);
end;

procedure TLMXDBGrid.SetAppearance(AValue: TLMXGridAppearance);
begin
  FAppearance.Assign(AValue);
end;

procedure TLMXDBGrid.DefineProperties(AFiler: TFiler);
const
  Old: array[0..2] of String = ('AlternateRows', 'AlternateColor', 'FixedColor');
var
  Item: String;
begin
  inherited DefineProperties(AFiler);
  for Item in Old do
  begin
    // ReadOld é chamado aqui dentro, só para a que está no arquivo
    FOldName := Item;
    AFiler.DefineProperty(Item, @ReadOld, nil, False);
  end;
end;

procedure TLMXDBGrid.ReadOld(AReader: TReader);
var
  Number: LongInt;
begin
  if FOldName = 'AlternateRows' then
    FAppearance.AlternateRows := AReader.ReadBoolean
  else
  begin
    Number := clDefault;
    if AReader.NextValue = vaIdent then
      IdentToColor(AReader.ReadIdent, Number)
    else
      Number := AReader.ReadInteger;
    SetOrdProp(FAppearance, FOldName, Number);
  end;
end;

function TLMXDBGrid.GetTitleFont: TLMXFont;
begin
  Result := FAppearance.TitleFont;
end;

procedure TLMXDBGrid.SetTitleFont(AValue: TLMXFont);
begin
  FAppearance.TitleFont := AValue;
end;

{ TLMXGridAppearance }

constructor TLMXGridAppearance.Create(AGrid: TLMXDBGrid);
begin
  inherited Create;
  FGrid := AGrid;
  FAlternateColor := clDefault;
  FFixedColor := clDefault;
  FSelectedColor := clDefault;
  FSelectedFontColor := clDefault;
  FTitleFont := TLMXFont.Create(@TitleFontChanged, @TitleBase, [fsBold]);
end;

destructor TLMXGridAppearance.Destroy;
begin
  FTitleFont.Free;
  inherited Destroy;
end;

procedure TLMXGridAppearance.Assign(ASource: TPersistent);
var
  Source: TLMXGridAppearance;
begin
  if not (ASource is TLMXGridAppearance) then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  Source := TLMXGridAppearance(ASource);
  FAlternateRows := Source.FAlternateRows;
  FAlternateColor := Source.FAlternateColor;
  FFixedColor := Source.FFixedColor;
  FSelectedColor := Source.FSelectedColor;
  FSelectedFontColor := Source.FSelectedFontColor;
  TitleFont := Source.TitleFont;
end;

procedure TLMXGridAppearance.SetAlternateRows(AValue: Boolean);
begin
  FAlternateRows := AValue;
  FGrid.Invalidate;
end;

function TLMXGridAppearance.GetColor(AIndex: Integer): TColor;
begin
  case AIndex of
    0: Result := FAlternateColor;
    1: Result := FFixedColor;
    2: Result := FSelectedColor;
  else
    Result := FSelectedFontColor;
  end;
end;

procedure TLMXGridAppearance.SetColor(AIndex: Integer; AValue: TColor);
begin
  case AIndex of
    0:
    begin
      FAlternateColor := AValue;
      if (AValue <> clDefault) and not (csLoading in FGrid.ComponentState) then
        FAlternateRows := True;
    end;
    1: FFixedColor := AValue;
    2: FSelectedColor := AValue;
  else
    FSelectedFontColor := AValue;
  end;
  FGrid.Invalidate;
end;

procedure TLMXGridAppearance.SetTitleFont(AValue: TLMXFont);
begin
  FTitleFont.Assign(AValue);
end;

procedure TLMXGridAppearance.TitleFontChanged(ASender: TObject);
begin
  FGrid.TextFontChanged;
  FGrid.Invalidate;
end;

function TLMXGridAppearance.MarkColor: TColor;
var
  Mark: TLMXColor;
begin
  if (FSelectedColor = clDefault) or (FSelectedColor = clNone) then
    Exit(clDefault);
  Mark := LMXMix(LMXColor(FSelectedColor, 0), $FF000000, 0.35);
  Result := RGBToColor((Mark shr 16) and $FF, (Mark shr 8) and $FF, Mark and $FF);
end;

function TLMXGridAppearance.TitleBase: TLMXFontData;
begin
  Result := FGrid.TextFont;
end;

{ A altura das linhas acompanha a fonte, e com ela quantas cabem }
procedure TLMXDBGrid.TextFontChanged;
begin
  inherited TextFontChanged;
  if [csLoading, csDestroying] * ComponentState = [] then
    UpdateRows;
end;

procedure TLMXDBGrid.Loaded;
begin
  inherited Loaded;
  Rebuild;
end;

procedure TLMXDBGrid.Notification(AComponent: TComponent; AOperation: TOperation);
begin
  inherited Notification(AComponent, AOperation);
  if (AOperation = opRemove) and (FLink <> nil) and (AComponent = FLink.DataSource) then
    DataSource := nil;
end;

function TLMXDBGrid.GetDataSource: TDataSource;
begin
  Result := FLink.DataSource;
end;

procedure TLMXDBGrid.SetDataSource(AValue: TDataSource);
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

procedure TLMXDBGrid.SetColumns(AValue: TLMXColumns);
begin
  FColumns.Assign(AValue);
end;

function TLMXDBGrid.ShownColumns: Integer;
begin
  Result := Length(FShown);
end;

function TLMXDBGrid.GetSelectedField: TField;
begin
  Result := nil;
  if (FColumn >= 0) and (FColumn < Length(FShown)) then
    Result := FShown[FColumn].Field;
end;

{ Monta as colunas da tela de novo. Uma largura mudada com o mouse continua }
procedure TLMXDBGrid.Rebuild;
var
  Old: array of TLMXShownColumn;

  function AutoWidth(AField: TField; const ATitle: String): Integer;
  begin
    Result := Length(UTF8Decode(ATitle));
    if AField <> nil then
      Result := Max(Result, AField.DisplayWidth);
    Result := Min(Result * CharWidth + 2 * TextInset, MaxAutoWidth);
    Result := Max(Result, 48);
    // O tamanho de um texto longo não é conhecido
    if (AField <> nil) and AField.IsBlob then
      Result := Max(Result, MemoWidth);
  end;

  procedure Show(AColumn: TLMXColumn; AField: TField);
  var
    Item: TLMXShownColumn;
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
procedure TLMXDBGrid.ReadPosition;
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
procedure TLMXDBGrid.UpdateRows;
begin
  if (FLink <> nil) and (FLink.BufferCount <> VisibleRows) then
    FLink.BufferCount := VisibleRows;
end;

procedure TLMXDBGrid.SetBounds(ALeft, ATop, AWidth, AHeight: Integer);
begin
  inherited SetBounds(ALeft, ATop, AWidth, AHeight);
  if [csLoading, csDestroying] * ComponentState <> [] then
    Exit;
  UpdateRows;
  SetScrollX(FScrollX);
  PlaceEditor;
end;

function TLMXDBGrid.TotalWidth: Integer;
var
  I: Integer;
begin
  Result := 0;
  for I := 0 to High(FShown) do
    Inc(Result, FShown[I].Width);
end;

{ Onde a coluna começa, sem contar a rolagem }
function TLMXDBGrid.ColumnLeft(AIndex: Integer): Integer;
var
  I: Integer;
begin
  Result := 0;
  for I := 0 to AIndex - 1 do
    Inc(Result, FShown[I].Width);
end;

function TLMXDBGrid.HasHorizontal: Boolean;
begin
  // Sem contar com a barra vertical, que depende desta: o que ela cobre ainda se alcança rolando
  Result := TotalWidth > Width - 2 * Border - BarSize;
end;

function TLMXDBGrid.BodyHeight: Integer;
begin
  Result := Height - 2 * Border - HeaderHeight;
  if HasHorizontal then
    Dec(Result, BarSize);
end;

function TLMXDBGrid.VisibleRows: Integer;
begin
  Result := Max(BodyHeight div RowHeight, 1);
end;

function TLMXDBGrid.HasVertical: Boolean;
begin
  Result := FCount > VisibleRows;
end;

function TLMXDBGrid.ViewWidth: Integer;
begin
  Result := Width - 2 * Border;
  if HasVertical then
    Dec(Result, BarSize);
  Result := Max(Result, 1);
end;

procedure TLMXDBGrid.SetScrollX(AValue: Integer);
begin
  FScrollX := EnsureRange(AValue, 0, Max(TotalWidth - ViewWidth, 0));
  PlaceEditor;
  Invalidate;
end;

procedure TLMXDBGrid.ScrollToColumn;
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

procedure TLMXDBGrid.SetSelectedColumn(AValue: Integer);
begin
  CloseEditor;
  FColumn := EnsureRange(AValue, 0, Max(High(FShown), 0));
  ScrollToColumn;
  Invalidate;
end;

procedure TLMXDBGrid.MoveRows(ACount: Integer);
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

procedure TLMXDBGrid.GoToRecord(ARecord: Integer);
begin
  ARecord := EnsureRange(ARecord, 1, Max(FCount, 1));
  if FLink.Active and (FCount > 0) and (ARecord <> FRecNo) then
    FLink.DataSet.RecNo := ARecord;
end;

procedure TLMXDBGrid.VerticalBar(out ABar, AThumb: TLMXRect);
var
  Size, Position: Single;
begin
  ABar := LMXRect(Width - Border - BarSize, Border + HeaderHeight, Width - Border,
    Border + HeaderHeight + BodyHeight);
  AThumb := LMXInflate(ABar, -3, -2);
  Size := AThumb.Bottom - AThumb.Top;
  if FCount > 1 then
  begin
    Position := (EnsureRange(FRecNo, 1, FCount) - 1) / (FCount - 1);
    AThumb.Top := AThumb.Top + Position * (Size - Max(Size * VisibleRows / FCount, 20));
    AThumb.Bottom := AThumb.Top + Max(Size * VisibleRows / FCount, 20);
  end;
end;

procedure TLMXDBGrid.HorizontalBar(out ABar, AThumb: TLMXRect);
var
  Size, Thumb: Single;
begin
  ABar := LMXRect(Border, Height - Border - BarSize, Border + ViewWidth, Height - Border);
  AThumb := LMXInflate(ABar, -2, -3);
  Size := AThumb.Right - AThumb.Left;
  if TotalWidth > ViewWidth then
  begin
    Thumb := Max(Size * ViewWidth / TotalWidth, 20);
    AThumb.Left := AThumb.Left + FScrollX / (TotalWidth - ViewWidth) * (Size - Thumb);
    AThumb.Right := AThumb.Left + Thumb;
  end;
end;

{ A coluna que termina debaixo do mouse, no título, ou -1 }
function TLMXDBGrid.BorderAt(AX, AY: Single): Integer;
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

function TLMXDBGrid.CursorAt(AX, AY: Single): TCursor;
begin
  if (FDrag = ldColumn) or (BorderAt(AX, AY) >= 0) then
    Result := crSizeWE
  else
    Result := inherited CursorAt(AX, AY);
end;

function TLMXDBGrid.TitleText: TLMXFontData;
begin
  Result := FAppearance.TitleFont.Over(TextFont);
end;

{ Cresce com a fonte }
function TLMXDBGrid.RowHeight: Integer;
begin
  Result := Max(MinRowHeight, Round(TextFont.Size * 4 / 3) + 10);
end;

function TLMXDBGrid.HeaderHeight: Integer;
begin
  Result := Max(RowHeight, Round(TitleText.Size * 4 / 3) + 10) + 4;
end;

function TLMXDBGrid.Clickable: Boolean;
begin
  Result := FOnRow;
end;

{ O Enter abre a célula, e o Esc desiste do que foi mudado na linha }
function TLMXDBGrid.WantsKey(AKey: TLMXKey): Boolean;
begin
  Result := (AKey = lkEnter)
    or (AKey = lkEscape) and FLink.Active and (FLink.DataSet.State in dsEditModes);
end;

procedure TLMXDBGrid.MouseCancel;
begin
  FDrag := ldNone;
end;

procedure TLMXDBGrid.MouseDown(AX, AY: Single; AExtend: Boolean);

  function Inside(const ARect: TLMXRect): Boolean;
  begin
    Result := (AX >= ARect.Left) and (AX < ARect.Right) and (AY >= ARect.Top)
      and (AY < ARect.Bottom);
  end;

var
  Bar, Thumb, Box: TLMXRect;
  I, Row: Integer;
  Hit: Boolean;
begin
  FOnRow := False;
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
  FOnRow := True;
  Hit := False;
  for I := 0 to High(FShown) do
    if (AX - Border + FScrollX >= ColumnLeft(I))
      and (AX - Border + FScrollX < ColumnLeft(I) + FShown[I].Width) then
    begin
      Box := LMXRect(AX, AY, AX, AY);
      if IsCheck(FShown[I].Field) then
        Box := LMXInflate(CheckBox(LMXRect(Border - FScrollX + ColumnLeft(I), Border + HeaderHeight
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

procedure TLMXDBGrid.MouseMove(AX, AY: Single);
var
  Bar, Thumb: TLMXRect;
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

procedure TLMXDBGrid.MouseUp(AX, AY: Single);
begin
  FDrag := ldNone;
end;

function TLMXDBGrid.MouseWheel(ASteps: Integer): Boolean;
begin
  // No começo e no fim ela também não passa a roda adiante
  Result := FLink.Active;
  if Result then
    MoveRows(ASteps * WheelRows);
end;

procedure TLMXDBGrid.KeyDown(AKey: TLMXKey; AExtend: Boolean);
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
        Host.CopyText(UTF8Decode(LMXFieldText(SelectedField)));
    lkEnter, lkF2: OpenEditor;
    lkInsert: InsertRow;
    lkDeleteRow: DeleteRow;
    lkEscape:
      if FLink.Active and (FLink.DataSet.State in dsEditModes) then
        FLink.DataSet.Cancel;
  end;
end;

procedure TLMXDBGrid.KeyText(const AText: UnicodeString);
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
function TLMXDBGrid.Accepts(const AText: UnicodeString): Boolean;
begin
  Result := (SelectedField <> nil) and (AText <> '');
  if Result then
    if (Length(AText) = 1) and (Ord(AText[1]) < 128) then
      Result := SelectedField.IsValidChar(Chr(Ord(AText[1])))
    else
      Result := not (SelectedField is TNumericField);
end;

{ A linha atual pode ser mudada, excluída ou ganhar outra }
function TLMXDBGrid.CanChange: Boolean;
begin
  Result := not FReadOnly and not (csDesigning in ComponentState) and FLink.Active
    and FLink.DataSet.CanModify;
end;

function TLMXDBGrid.CanEdit(AIndex: Integer): Boolean;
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
function TLMXDBGrid.StartEdit: Boolean;
begin
  FStarting := True;
  try
    Result := FLink.Edit;
  finally
    FStarting := False;
  end;
end;

function TLMXDBGrid.OpenEditor: Boolean;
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
    FEditor := TLMXCellEdit.Create(nil);
    FEditor.FGrid := Self;
    FEditor.FRadius := 2;
    FEditor.OnChange := @EditorChanged;
  end;
  // O texto dele já tem a cor e a fonte da grade
  FEditor.Color := Color;
  FEditor.Font.Color := Font.Color;
  FEditor.FocusLine.Color := FAppearance.MarkColor;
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

procedure TLMXDBGrid.PlaceEditor;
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
procedure TLMXDBGrid.EditorChanged(ASender: TObject);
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
procedure TLMXDBGrid.CommitEditor;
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

procedure TLMXDBGrid.HideEditor;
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

procedure TLMXDBGrid.CloseEditor;
begin
  CommitEditor;
  HideEditor;
end;

{ A tabela andou, gravou, cancelou ou leu de novo }
procedure TLMXDBGrid.RowsChanged;
begin
  ReadPosition;
  if not FEditing or FStarting then
    Exit;
  if FLink.Active and (FLink.DataSet.State in dsEditModes) then
    PlaceEditor
  else
    HideEditor;
end;

procedure TLMXDBGrid.ToggleCheck;
var
  Field: TField;
begin
  Field := SelectedField;
  if IsCheck(Field) and CanEdit(FColumn) and StartEdit then
    Field.AsBoolean := Field.IsNull or not Field.AsBoolean;
end;

procedure TLMXDBGrid.InsertRow;
begin
  if CanChange then
    FLink.DataSet.Insert;
end;

procedure TLMXDBGrid.DeleteRow;
begin
  if not CanChange or (FLink.RecordCount = 0) then
    Exit;
  // Uma linha que ainda não foi gravada só some
  if FLink.DataSet.State = dsInsert then
    FLink.DataSet.Cancel
  else if not FConfirmDelete or (Host = nil) or Host.Confirm('Excluir esta linha?') then
    FLink.DataSet.Delete;
end;

procedure TLMXDBGrid.PaintCell(const ACanvas: ILMXCanvas; AField: TField; const ACell: TLMXRect;
  ALetters, AMark: TLMXColor);
var
  Text: String;
  X, Room, Ascent, Descent: Single;
  Box: TLMXRect;
begin
  if IsCheck(AField) then
  begin
    if AField.IsNull then
      Exit;
    Box := CheckBox(ACell);
    if AField.AsBoolean then
    begin
      ACanvas.FillRound(Box, 3, AMark);
      ACanvas.DrawText(#$E2#$9C#$93, Box.Left + 2, Box.Top + 11, LMXFont('Segoe UI Symbol', 11), $FFFFFFFF);
    end
    else
      ACanvas.StrokeRound(Box, 3, 1, LineColor);
    Exit;
  end;
  Room := ACell.Right - ACell.Left - 2 * TextInset;
  Text := LMXFitText(ACanvas, LMXFieldText(AField), TextFont, Room);
  if Text = '' then
    Exit;
  X := ACell.Left + TextInset;
  case AField.Alignment of
    taRightJustify: X := X + Room - ACanvas.TextWidth(Text, TextFont);
    taCenter: X := X + (Room - ACanvas.TextWidth(Text, TextFont)) / 2;
  end;
  ACanvas.FontHeight(TextFont, Ascent, Descent);
  ACanvas.DrawText(Text, X, (ACell.Top + ACell.Bottom + Ascent - Descent) / 2, TextFont,
    ALetters);
end;

{ No designer, o que falta para a grade mostrar os dados }
procedure TLMXDBGrid.PaintHint(const ACanvas: ILMXCanvas);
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
  Text := LMXFitText(ACanvas, Text, TextFont, Width - 2 * TextInset);
  ACanvas.DrawText(Text, (Width - ACanvas.TextWidth(Text, TextFont)) / 2,
    Border + HeaderHeight + 24, TextFont, MutedColor);
end;

function TLMXDBGrid.CoversParent: Boolean;
begin
  Result := Color <> clNone;
end;

{ Um texto claro se lê melhor sobre ela }
function IsDark(AColor: TLMXColor): Boolean;
begin
  Result := ((AColor shr 16) and $FF) * 299 + ((AColor shr 8) and $FF) * 587 + (AColor and $FF) * 114 < 140000;
end;

procedure TLMXDBGrid.Paint(const ACanvas: ILMXCanvas);
var
  Shape, Bar, Thumb: TLMXRect;
  InUse: Boolean;
  I, Row, Rows, Active, ColumnX, RowY, First: Integer;
  X, Ascent, Descent: Single;
  Title: String;
  Back, Selection, Header, Line, Other, Mark: TLMXColor;
  Letters: array[Boolean] of TLMXColor; // as da linha selecionada em True
begin
  Shape := LMXRect(0, 0, Width, Height);
  InUse := FEditing or Focused;
  Selection := RowColors[InUse];
  Header := HeaderColor;
  Line := RowLineColor;
  Other := AlternateUsual;
  if Color <> clDefault then
  begin
    Selection := RowOver[InUse];
    Header := LineOver;
    Line := LineOver;
    Other := AlternateOver;
  end;
  Header := LMXColor(FAppearance.FixedColor, Header);
  Other := LMXColor(FAppearance.AlternateColor, Other);
  Back := LMXColor(Color, $FFFFFFFF);
  Letters[False] := FontColor(LMXTextColor);
  Letters[True] := Letters[False];
  Mark := Accent;
  if (FAppearance.SelectedColor <> clDefault) and (FAppearance.SelectedColor <> clNone) then
  begin
    Selection := LMXColor(FAppearance.SelectedColor, 0);
    Mark := LMXColor(FAppearance.MarkColor, Accent);
    if not InUse then
      Selection := LMXMix(Selection, $FF000000 or Back, 0.5);
    if IsDark(Selection) then
      Letters[True] := $FFFFFFFF
    else
      Letters[True] := LMXTextColor;
  end;
  Letters[True] := LMXColor(FAppearance.SelectedFontColor, Letters[True]);
  ACanvas.FillRound(Shape, 4, Back);
  ACanvas.Save;
  ACanvas.ClipRect(LMXInflate(Shape, -Border, -Border));
  ACanvas.FillRound(LMXRect(Border, Border, Width - Border, Border + HeaderHeight), 0, Header);

  ACanvas.Save;
  ACanvas.ClipRect(LMXRect(Border, Border, Border + ViewWidth, Border + HeaderHeight + BodyHeight));
  Rows := 0;
  Active := 0;
  if FLink.Active then
  begin
    Rows := FLink.RecordCount;
    Active := FLink.ActiveRecord;
  end;
  if FAppearance.AlternateRows then
  begin
    // Pela posição na tabela, para a cor andar com a linha quando a grade rola
    First := Max(FRecNo - Active, 1);
    for Row := 0 to Rows - 1 do
      if not Odd(First + Row) and (Row <> Active) then
      begin
        RowY := Border + HeaderHeight + Row * RowHeight;
        ACanvas.FillRound(LMXRect(Border, RowY, Border + ViewWidth, RowY + RowHeight), 0, Other);
      end;
  end;
  if Rows > 0 then
    ACanvas.FillRound(LMXRect(Border, Border + HeaderHeight + Active * RowHeight, Border + ViewWidth,
      Border + HeaderHeight + (Active + 1) * RowHeight), 0, Selection);
  for Row := 1 to Rows do
  begin
    RowY := Border + HeaderHeight + Row * RowHeight;
    ACanvas.FillRound(LMXRect(Border, RowY - 1, Border + ViewWidth, RowY), 0, Line);
  end;

  ACanvas.FontHeight(TitleText, Ascent, Descent);
  ColumnX := Border - FScrollX;
  for I := 0 to High(FShown) do
  begin
    // Só as colunas que aparecem
    if (ColumnX < Border + ViewWidth) and (ColumnX + FShown[I].Width > Border) then
    begin
      Title := LMXFitText(ACanvas, FShown[I].Title, TitleText, FShown[I].Width - 2 * TextInset);
      X := ColumnX + TextInset;
      if (FShown[I].Field <> nil) and (FShown[I].Field.Alignment = taRightJustify) then
        X := ColumnX + FShown[I].Width - TextInset - ACanvas.TextWidth(Title, TitleText);
      ACanvas.DrawText(Title, X, Border + (HeaderHeight + Ascent - Descent) / 2, TitleText,
        LMXColor(FAppearance.TitleFont.Color, Letters[False]));
      ACanvas.FillRound(LMXRect(ColumnX + FShown[I].Width - 1, Border + 6, ColumnX + FShown[I].Width,
        Border + HeaderHeight - 6), 0, LineColor);
      if FShown[I].Field <> nil then
        try
          for Row := 0 to Rows - 1 do
          begin
            // Os campos passam a valer os desta linha
            FLink.ActiveRecord := Row;
            RowY := Border + HeaderHeight + Row * RowHeight;
            PaintCell(ACanvas, FShown[I].Field,
              LMXRect(ColumnX, RowY, ColumnX + FShown[I].Width, RowY + RowHeight - 1),
              Letters[Row = Active], Mark);
          end;
        finally
          if Rows > 0 then
            FLink.ActiveRecord := Active;
        end;
      if InUse and (I = FColumn) and (Rows > 0) then
        ACanvas.StrokeRound(LMXRect(ColumnX, Border + HeaderHeight + Active * RowHeight,
          ColumnX + FShown[I].Width, Border + HeaderHeight + (Active + 1) * RowHeight - 1), 2, 1, Mark);
    end;
    Inc(ColumnX, FShown[I].Width);
  end;
  ACanvas.Restore;

  ACanvas.FillRound(LMXRect(Border, Border + HeaderHeight - 1, Width - Border,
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
  if InUse then
    ACanvas.StrokeRound(Shape, 4, 1, Mark)
  else
    ACanvas.StrokeRound(Shape, 4, 1, LineColor);
end;

initialization
  RegisterClass(TLMXDBGrid);

end.
