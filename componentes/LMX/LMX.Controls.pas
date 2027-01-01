unit LMX.Controls;

{$mode objfpc}{$H+}

{
  Os controles do LMX. Não são janelas do Windows nem usam a LCL: formam uma árvore, e a raiz
  (TLMXForm, ou o designer) manda desenhar tudo em uma superfície só.
}

interface

uses
  Classes, SysUtils, System.UITypes, LMX.Canvas, LMX.Design, LMX.Graphics;

type
  TLMXControl = class;

  TModalResult = System.UITypes.TModalResult;

  { O que os controles pedem a quem os mostra. No designer não há ninguém }
  ILMXHost = interface
    ['{0C4B0B0B-5F0A-4C0E-8C55-1F1E6C9A7A02}']
    procedure Redraw;
    // Só o lugar de AControl, que não desenha fora dele
    procedure RedrawControl(AControl: TLMXControl);
    procedure Focus(AControl: TLMXControl);
    function Focused: TLMXControl;
    function CaretShown: Boolean;
    procedure CopyText(const AText: UnicodeString);
    function PasteText: UnicodeString;
    function Confirm(const AText: String): Boolean;
    // O controle e os de dentro dele deixam de receber o mouse e o teclado
    procedure Leaving(AControl: TLMXControl);
    // Medir texto fora do desenho, para achar a letra debaixo do mouse
    function Measure: ILMXCanvas;
    procedure SetModalResult(AValue: TModalResult);
  end;

  // lkFirst e lkLast: Ctrl+Home e Ctrl+End. lkDeleteRow: Ctrl+Delete
  TLMXKey = (lkLeft, lkRight, lkHome, lkEnd, lkBack, lkDelete, lkEnter, lkAll, lkCopy, lkCut,
    lkPaste, lkUp, lkDown, lkPageUp, lkPageDown, lkFirst, lkLast, lkInsert, lkDeleteRow, lkEscape,
    lkF2);

  // Os eventos do mouse e do teclado, com os nomes e os parâmetros da LCL
  TMouseButton = (mbLeft, mbRight, mbMiddle, mbExtra1, mbExtra2);
  TUTF8Char = String[7];
  TMouseEvent = procedure(Sender: TObject; Button: TMouseButton; Shift: TShiftState;
    X, Y: Integer) of object;
  TMouseMoveEvent = procedure(Sender: TObject; Shift: TShiftState; X, Y: Integer) of object;
  TMouseWheelEvent = procedure(Sender: TObject; Shift: TShiftState; WheelDelta: Integer;
    MousePos: TPoint; var Handled: Boolean) of object;
  TKeyEvent = procedure(Sender: TObject; var Key: Word; Shift: TShiftState) of object;
  TKeyPressEvent = procedure(Sender: TObject; var Key: Char) of object;
  TUTF8KeyPressEvent = procedure(Sender: TObject; var UTF8Key: TUTF8Char) of object;

  // Os números são os da LCL
  TCursor = -32768..32767;

  /// <summary>Encosta o controle em um lado do pai. Os de cima e de baixo ficam com a largura toda, e o
  /// alClient, com o que sobrar.</summary>
  TLMXAlign = (alNone, alTop, alBottom, alLeft, alRight, alClient);

  /// <summary>Os lados do pai que o controle acompanha quando ele muda de tamanho.</summary>
  TLMXAnchorKind = (akTop, akLeft, akRight, akBottom);
  TLMXAnchors = set of TLMXAnchorKind;

const
  // Como o ShowModal terminou
  mrNone = System.UITypes.mrNone;
  mrOK = System.UITypes.mrOK;
  mrCancel = System.UITypes.mrCancel;
  mrAbort = System.UITypes.mrAbort;
  mrRetry = System.UITypes.mrRetry;
  mrIgnore = System.UITypes.mrIgnore;
  mrYes = System.UITypes.mrYes;
  mrNo = System.UITypes.mrNo;
  mrAll = System.UITypes.mrAll;
  mrNoToAll = System.UITypes.mrNoToAll;
  mrYesToAll = System.UITypes.mrYesToAll;
  mrClose = System.UITypes.mrClose;

  // O do pai
  crDefault = TCursor(0);
  crNone = TCursor(-1);
  crArrow = TCursor(-2);
  crCross = TCursor(-3);
  crIBeam = TCursor(-4);
  crSizeNESW = TCursor(-6);
  crSizeNS = TCursor(-7);
  crSizeNWSE = TCursor(-8);
  crSizeWE = TCursor(-9);
  crUpArrow = TCursor(-10);
  crHourGlass = TCursor(-11);
  crDrag = TCursor(-12);
  crNoDrop = TCursor(-13);
  crHSplit = TCursor(-14);
  crVSplit = TCursor(-15);
  crMultiDrag = TCursor(-16);
  crSQLWait = TCursor(-17);
  crNo = TCursor(-18);
  crAppStart = TCursor(-19);
  crHelp = TCursor(-20);
  crHandPoint = TCursor(-21);
  crSize = TCursor(-22);
  crSizeAll = TCursor(-22);
  crSizeNW = TCursor(-23);
  crSizeN = TCursor(-24);
  crSizeNE = TCursor(-25);
  crSizeW = TCursor(-26);
  crSizeE = TCursor(-27);
  crSizeSW = TCursor(-28);
  crSizeS = TCursor(-29);
  crSizeSE = TCursor(-30);

type

  { TLMXSpacing }

  /// <summary>Um espaço em cada lado, em pixels.</summary>
  TLMXSpacing = class(TPersistent)
  private
    FLeft, FTop, FRight, FBottom, FAround: Integer;
    FOnChange: TNotifyEvent;
    procedure SetSide(AIndex, AValue: Integer);
    function GetSide(AIndex: Integer): Integer;
  public
    constructor Create(AOnChange: TNotifyEvent);
    procedure Assign(ASource: TPersistent); override;
    // ARect sem este espaço
    function Inside(const ARect: TRect): TRect;
  published
    property Left: Integer index 0 read GetSide write SetSide default 0;
    property Top: Integer index 1 read GetSide write SetSide default 0;
    property Right: Integer index 2 read GetSide write SetSide default 0;
    property Bottom: Integer index 3 read GetSide write SetSide default 0;
    /// <summary>Somado aos quatro lados.</summary>
    property Around: Integer index 4 read GetSide write SetSide default 0;
  end;

  { TLMXConstraints }

  /// <summary>O menor e o maior tamanho. 0: sem limite.</summary>
  TLMXConstraints = class(TPersistent)
  private
    FMinWidth, FMinHeight, FMaxWidth, FMaxHeight: Integer;
    FOnChange: TNotifyEvent;
    procedure SetLimit(AIndex, AValue: Integer);
    function GetLimit(AIndex: Integer): Integer;
  public
    constructor Create(AOnChange: TNotifyEvent);
    procedure Assign(ASource: TPersistent); override;
    procedure Apply(var AWidth, AHeight: Integer);
  published
    property MinWidth: Integer index 0 read GetLimit write SetLimit default 0;
    property MinHeight: Integer index 1 read GetLimit write SetLimit default 0;
    property MaxWidth: Integer index 2 read GetLimit write SetLimit default 0;
    property MaxHeight: Integer index 3 read GetLimit write SetLimit default 0;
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
    FOwner: TComponent;
    FVisible, FUsualVisible: Boolean;
    FColor: TColor;
    FWidth, FUsualWidth: Integer;
    FSides: TLMXLineSides;
    FOnChange: TNotifyEvent;
    procedure SetVisible(AValue: Boolean);
    procedure SetColor(AValue: TColor);
    procedure SetWidth(AValue: Integer);
    procedure SetSides(AValue: TLMXLineSides);
    function IsWidthStored: Boolean;
    function IsVisibleStored: Boolean;
    procedure Chosen;
  public
    // AVisible: False para uma linha que só aparece quando alguém mexe nela
    constructor Create(AOwner: TComponent; AOnChange: TNotifyEvent; AWidth: Integer; AVisible: Boolean = True);
    procedure Assign(ASource: TPersistent); override;
    // Aparece em algum lado
    function Shown: Boolean;
    procedure Paint(const ACanvas: ILMXCanvas; const AShape: TLMXRect; ARadius: Single; AUsual: TLMXColor);
  published
    /// <summary>Desligado, a linha não aparece.</summary>
    property Visible: Boolean read FVisible write SetVisible stored IsVisibleStored;
    /// <summary>clDefault é a cor de sempre.</summary>
    property Color: TColor read FColor write SetColor default clDefault;
    /// <summary>A espessura, em pixels.</summary>
    property Width: Integer read FWidth write SetWidth stored IsWidthStored;
    /// <summary>Os lados em que a linha aparece. Só lsBottom a deixa embaixo do texto.</summary>
    property Sides: TLMXLineSides read FSides write SetSides default AllLineSides;
  end;

  // Onde o texto fica na altura, com os nomes da LCL
  TTextLayout = (tlTop, tlCenter, tlBottom);

  { TLMXControl }

  TLMXControl = class(TComponent, IPasCraftDesigned)
  private
    FParent: TLMXControl;
    FChildren: TFPList;
    FLeft, FTop, FWidth, FHeight: Integer;
    FCaption: String;
    FOnClick, FOnDblClick, FOnEnter, FOnExit, FOnResize, FOnMouseEnter, FOnMouseLeave: TNotifyEvent;
    FOnMouseDown, FOnMouseUp: TMouseEvent;
    FOnMouseMove: TMouseMoveEvent;
    FOnMouseWheel: TMouseWheelEvent;
    FOnKeyDown, FOnKeyUp: TKeyEvent;
    FOnKeyPress: TKeyPressEvent;
    FOnUTF8KeyPress: TUTF8KeyPressEvent;
    FTabOrder: Integer; // -1: ninguém escolheu, e fica depois dos outros
    FTabStop: Boolean;
    FAlign: TLMXAlign;
    FAnchors: TLMXAnchors;
    FMargins, FPadding: TLMXSpacing;
    FConstraints: TLMXConstraints;
    // De onde os Anchors contam: o lugar que o programa escolheu e o tamanho do pai naquela hora, -1
    // enquanto não se sabe. Contar sempre daqui não acumula erro
    FBase: TRect;
    FBaseWidth, FBaseHeight: Integer;
    // O último tamanho escolhido, para quando o controle deixar o Align
    FFreeWidth, FFreeHeight: Integer;
    FPlacing, FAutoSize: Boolean;
    FColor: TColor;
    FFont: TLMXFont;
    FParentFont, FVisible, FEnabled, FShowHint, FParentShowHint: Boolean;
    FOpacity: Double;
    FCursor: TCursor;
    FHint: String;
    procedure SetColor(AValue: TColor);
    procedure SetFont(AValue: TLMXFont);
    procedure SetParentFont(AValue: Boolean);
    procedure FontChanged(ASender: TObject);
    // A que o controle recebe do pai
    function InheritedFont: TLMXFontData;
    procedure SetOpacity(AValue: Double);
    function IsOpacityStored: Boolean;
    procedure SetVisible(AValue: Boolean);
    procedure SetEnabled(AValue: Boolean);
    procedure SetAutoSize(AValue: Boolean);
    function GetShowHint: Boolean;
    procedure SetShowHint(AValue: Boolean);
    function IsShowHintStored: Boolean;
    procedure Leave;
    procedure PaintChild(AChild: TLMXControl; const ACanvas: ILMXCanvas);
    // Os que estão no mesmo pai ou, no designer, soltos no formulário. Quem chama libera
    function Siblings: TFPList;
    procedure SetAlign(AValue: TLMXAlign);
    procedure SetAnchors(AValue: TLMXAnchors);
    procedure SetMargins(AValue: TLMXSpacing);
    procedure SetPadding(AValue: TLMXSpacing);
    procedure SetConstraints(AValue: TLMXConstraints);
    procedure MarginsChanged(ASender: TObject);
    procedure PaddingChanged(ASender: TObject);
    procedure ConstraintsChanged(ASender: TObject);
    procedure ArrangeParent;
    procedure NeedBase(AWidth, AHeight: Integer);
    procedure Place(ALeft, ATop, AWidth, AHeight: Integer);
    function InTabOrder: Boolean;
    // Os do mesmo pai que entram na ordem do Tab, já nela. Quem chama libera
    function TabSiblings: TFPList;
    procedure RenumberTabs(AList: TFPList);
    function GetTabOrder: Integer;
    procedure SetTabOrder(AValue: Integer);
    procedure SetParent(AValue: TLMXControl);
    procedure SetLeft(AValue: Integer);
    procedure SetTop(AValue: Integer);
    procedure SetWidth(AValue: Integer);
    procedure SetHeight(AValue: Integer);
    function GetChild(AIndex: Integer): TLMXControl;
    // IPasCraftDesigned
    procedure GetDesignBounds(out ALeft, ATop, AWidth, AHeight: Integer);
    procedure SetDesignBounds(ALeft, ATop, AWidth, AHeight: Integer);
    function DesignParent: TComponent;
    function AddDesignChild(AChild: TComponent): Boolean;
    procedure LeaveDesignParent;
    procedure DesignArrange(AWidth, AHeight: Integer);
    function DesignIndex: Integer;
    function DesignSiblings: Integer;
    procedure SetDesignIndex(AIndex: Integer);
    procedure DesignPaint(ABits: Pointer; AWidth, AHeight: Integer; AFont: TPersistent);
  protected
    function AcceptsDesignChildren: Boolean; virtual;
    // Como na LCL, um texto igual ao nome acompanha o nome: é assim que um botão novo nasce
    procedure SetName(const AValue: TComponentName); override;
    procedure SetCaption(const AValue: String); virtual;
    procedure SetParentComponent(AParent: TComponent); override;
    // O TComponent guarda a posição do ícone como Left e Top; aqui eles são de verdade
    procedure DefineProperties(AFiler: TFiler); override;
    procedure Loaded; override;
    // Põe os filhos nos lugares que o Align e os Anchors deles pedem
    procedure Arrange;
    procedure Paint(const ACanvas: ILMXCanvas); virtual;
    // O tamanho que o AutoSize pede. Vem com o atual, e o que não mudar fica como está
    procedure FitSize(var AWidth, AHeight: Integer); virtual;
    // Pede o FitSize de novo: o texto ou a fonte mudou
    procedure AdjustSize;
    // O texto dentro de ARect, em uma ou mais linhas. AWrap: quebra o que não couber na largura
    procedure PaintText(const ACanvas: ILMXCanvas; const ARect: TLMXRect; const AText: String;
      AAlignment: TAlignment; ALayout: TTextLayout; AWrap: Boolean; AColor: TLMXColor);
    // O tamanho do texto. AWrap: a maior largura, ou 0 para não quebrar
    procedure MeasureText(const AText: String; AWrap: Integer; out AWidth, AHeight: Integer);
    // O fundo é dele: a cor da fonte dos pais, feita para o fundo deles, não vale aqui
    function CoversParent: Boolean; virtual;
    // A fonte com que ele escreve mudou, nele ou em um dos pais
    procedure TextFontChanged; virtual;
    function Host: ILMXHost; virtual;
    property Caption: String read FCaption write SetCaption;
    property TabOrder: Integer read GetTabOrder write SetTabOrder default -1;
    property OnClick: TNotifyEvent read FOnClick write FOnClick;
    property OnDblClick: TNotifyEvent read FOnDblClick write FOnDblClick;
    property OnEnter: TNotifyEvent read FOnEnter write FOnEnter;
    property OnExit: TNotifyEvent read FOnExit write FOnExit;
    property OnResize: TNotifyEvent read FOnResize write FOnResize;
    property OnMouseDown: TMouseEvent read FOnMouseDown write FOnMouseDown;
    property OnMouseMove: TMouseMoveEvent read FOnMouseMove write FOnMouseMove;
    property OnMouseUp: TMouseEvent read FOnMouseUp write FOnMouseUp;
    property OnMouseEnter: TNotifyEvent read FOnMouseEnter write FOnMouseEnter;
    property OnMouseLeave: TNotifyEvent read FOnMouseLeave write FOnMouseLeave;
    property OnMouseWheel: TMouseWheelEvent read FOnMouseWheel write FOnMouseWheel;
    property OnKeyDown: TKeyEvent read FOnKeyDown write FOnKeyDown;
    property OnKeyPress: TKeyPressEvent read FOnKeyPress write FOnKeyPress;
    property OnUTF8KeyPress: TUTF8KeyPressEvent read FOnUTF8KeyPress write FOnUTF8KeyPress;
    property OnKeyUp: TKeyEvent read FOnKeyUp write FOnKeyUp;
    property Align: TLMXAlign read FAlign write SetAlign default alNone;
    property Anchors: TLMXAnchors read FAnchors write SetAnchors default [akTop, akLeft];
    property Margins: TLMXSpacing read FMargins write SetMargins;
    property Padding: TLMXSpacing read FPadding write SetPadding;
    property Constraints: TLMXConstraints read FConstraints write SetConstraints;
    property AutoSize: Boolean read FAutoSize write SetAutoSize default False;
    property Color: TColor read FColor write SetColor default clDefault;
    property Font: TLMXFont read FFont write SetFont;
    property ParentFont: Boolean read FParentFont write SetParentFont default True;
    property Opacity: Double read FOpacity write SetOpacity stored IsOpacityStored;
    property Visible: Boolean read FVisible write SetVisible default True;
    property Enabled: Boolean read FEnabled write SetEnabled default True;
    property Cursor: TCursor read FCursor write FCursor default crDefault;
    property Hint: String read FHint write FHint;
    property ShowHint: Boolean read GetShowHint write SetShowHint stored IsShowHintStored;
    property ParentShowHint: Boolean read FParentShowHint write FParentShowHint default True;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    function HasParent: Boolean; override;
    function GetParentComponent: TComponent; override;
    procedure GetChildren(AProc: TGetChildProc; ARoot: TComponent); override;
    procedure SetBounds(ALeft, ATop, AWidth, AHeight: Integer); virtual;
    procedure Invalidate;
    // Como o Invalidate, para o que só muda por dentro do controle. Quem desenha fora dele, ou
    // muda os de dentro, usa o Invalidate
    procedure Refresh;
    procedure PaintTree(const ACanvas: ILMXCanvas);
    // O controle mais à frente no ponto. X e Y saem relativos a ele
    function ControlAt(var AX, AY: Single): TLMXControl;
    function ChildCount: Integer;
    // Ele e todos em volta estão visíveis, ou habilitados
    function IsVisible: Boolean;
    function IsEnabled: Boolean;
    // A fonte com que o controle escreve, já com o que vem dos pais
    function TextFont: TLMXFontData;
    // A cor da fonte dele ou dos pais. ADefault: se ninguém escolheu uma
    function FontColor(ADefault: TLMXColor): TLMXColor;
    // A linha de base que centraliza o texto na altura
    function Baseline(const ACanvas: ILMXCanvas): Single;
    // A dica dele ou, se ele não tem, a de quem está em volta. Vazio: nenhuma
    function ShownHint: String;
    function CanFocus: Boolean; virtual;
    // Leva o teclado para ele, se ele puder
    procedure SetFocus;
    function Focused: Boolean;
    // Os de dentro na ordem do Tab. Quem chama libera
    function TabChildren: TFPList;
    procedure Click; virtual;
    procedure DblClick; virtual;
    // Falso: o segundo clique é um clique comum, como em um botão
    function TakesDblClick: Boolean; virtual;
    // O último MouseDown foi em um lugar que conta como clique
    function Clickable: Boolean; virtual;
    // Quem recebe os eventos das teclas digitadas nele
    function KeyTarget: TLMXControl; virtual;
    // Chamam os eventos. É o formulário quem usa
    procedure DoEnter; virtual;
    procedure DoExit; virtual;
    procedure DoResize;
    // Ele e os de dentro, quando o formulário aparece pela primeira vez
    procedure ResizeTree;
    procedure DoMouseDown(AButton: TMouseButton; AShift: TShiftState; AX, AY: Single);
    procedure DoMouseMove(AShift: TShiftState; AX, AY: Single);
    procedure DoMouseUp(AButton: TMouseButton; AShift: TShiftState; AX, AY: Single);
    procedure DoMouseEnter;
    procedure DoMouseLeave;
    function DoMouseWheel(AShift: TShiftState; ADelta: Integer; AX, AY: Single): Boolean;
    procedure DoKeyDown(var AKey: Word; AShift: TShiftState);
    procedure DoKeyUp(var AKey: Word; AShift: TShiftState);
    // AText fica vazio se um dos eventos recusar a letra
    procedure DoKeyPress(var AText: UnicodeString);
    procedure MouseDown(AX, AY: Single; AExtend: Boolean); virtual;
    procedure MouseMove(AX, AY: Single); virtual;
    procedure MouseUp(AX, AY: Single); virtual;
    procedure MouseLeave; virtual;
    // O Windows tirou o mouse dele com o botão apertado: uma mensagem apareceu, por exemplo
    procedure MouseCancel; virtual;
    // ASteps: para baixo é positivo. Falso: quem está em volta recebe
    function MouseWheel(ASteps: Integer): Boolean; virtual;
    function CursorAt(AX, AY: Single): TCursor; virtual;
    procedure KeyDown(AKey: TLMXKey; AExtend: Boolean); virtual;
    procedure KeyText(const AText: UnicodeString); virtual;
    // A tecla é dele, e não vai para o botão Default ou Cancel do formulário
    function WantsKey(AKey: TLMXKey): Boolean; virtual;
    // É o botão que o Enter ou o Esc clica de qualquer lugar do formulário
    function Answers(AKey: TLMXKey): Boolean; virtual;
    // Falso: o Tab passa para o próximo controle
    function KeyTab(ABack: Boolean): Boolean; virtual;
    // O foco vai para outro controle. Uma exceção aqui o segura neste
    procedure FocusLeft; virtual;
    property TabStop: Boolean read FTabStop write FTabStop default True;
    property Parent: TLMXControl read FParent write SetParent;
    property Children[AIndex: Integer]: TLMXControl read GetChild;
  published
    property Left: Integer read FLeft write SetLeft default 0;
    property Top: Integer read FTop write SetTop default 0;
    property Width: Integer read FWidth write SetWidth;
    property Height: Integer read FHeight write SetHeight;
  end;

  { TLMXVisualControl }

  /// <summary>Um controle que fica dentro do formulário: mostra as propriedades que todos eles
  /// têm.</summary>
  TLMXVisualControl = class(TLMXControl)
  published
    /// <summary>Encosta em um lado do pai, ou o ocupa todo.</summary>
    property Align;
    /// <summary>Os lados do pai que o controle acompanha. Só vale com Align em alNone.</summary>
    property Anchors;
    /// <summary>O espaço em volta do controle, usado com o Align.</summary>
    property Margins;
    /// <summary>O menor e o maior tamanho do controle.</summary>
    property Constraints;
    /// <summary>A cor do fundo. clDefault é a de sempre, e clNone não desenha o fundo.</summary>
    property Color;
    /// <summary>A fonte do texto. O que não for escolhido vem do pai.</summary>
    property Font;
    /// <summary>Usa a fonte do pai. Mudar a fonte desliga esta opção.</summary>
    property ParentFont;
    /// <summary>De 0, invisível, a 1. Vale também para os controles de dentro.</summary>
    property Opacity;
    /// <summary>Mostra o controle. No designer ele aparece sempre.</summary>
    property Visible;
    /// <summary>Desligado, o controle fica apagado e não recebe o mouse nem o teclado.</summary>
    property Enabled;
    /// <summary>O ponteiro do mouse sobre o controle. crDefault é o do pai.</summary>
    property Cursor;
    /// <summary>A dica que aparece com o mouse parado sobre o controle. Precisa do ShowHint, nele ou no
    /// formulário.</summary>
    property Hint;
    /// <summary>Mostra a dica. Mudar esta opção desliga o ParentShowHint.</summary>
    property ShowHint;
    /// <summary>Usa o ShowHint do pai.</summary>
    property ParentShowHint;
    property OnClick;
    /// <summary>O controle mudou de tamanho. Vem também quando o formulário aparece.</summary>
    property OnResize;
    property OnMouseDown;
    property OnMouseMove;
    property OnMouseUp;
    property OnMouseEnter;
    property OnMouseLeave;
    /// <summary>A roda do mouse. Sem o Handled, ela segue para o controle e para quem está em
    /// volta.</summary>
    property OnMouseWheel;
  end;

  { TLMXFocusControl }

  /// <summary>Um controle que recebe o teclado.</summary>
  TLMXFocusControl = class(TLMXVisualControl)
  public
    function CanFocus: Boolean; override;
  published
    /// <summary>A vez do controle com o Tab, entre os que estão no mesmo lugar. Começa em 0.</summary>
    property TabOrder;
    /// <summary>Desligado, o Tab passa direto, e o controle só recebe o teclado com um clique.</summary>
    property TabStop;
    /// <summary>O controle recebeu o teclado.</summary>
    property OnEnter;
    /// <summary>O teclado foi para outro controle. Uma exceção aqui o segura neste.</summary>
    property OnExit;
    /// <summary>Uma tecla desceu. Key := 0 a cancela, e outro código entra no lugar dela.</summary>
    property OnKeyDown;
    /// <summary>Uma letra sem acento, ou uma tecla como o Enter. Key := #0 cancela a letra.</summary>
    property OnKeyPress;
    /// <summary>Qualquer letra, com acento também. Um texto vazio a cancela.</summary>
    property OnUTF8KeyPress;
    property OnKeyUp;
  end;

const
  // As cores de todos os controles
  LMXAccent = $FF2C6AA0;
  LMXTextColor = $FF303030;
  LMXLineColor = $FFC4C4C4;

function LMXTextFont: TLMXFontData;

implementation

uses
  Math, TypInfo;

const
  DisabledOpacity = 0.5;

  CursorNames: array[0..30] of TIdentMapEntry = (
    (Value: crDefault; Name: 'crDefault'),
    (Value: crNone; Name: 'crNone'),
    (Value: crArrow; Name: 'crArrow'),
    (Value: crCross; Name: 'crCross'),
    (Value: crIBeam; Name: 'crIBeam'),
    (Value: crSizeNESW; Name: 'crSizeNESW'),
    (Value: crSizeNS; Name: 'crSizeNS'),
    (Value: crSizeNWSE; Name: 'crSizeNWSE'),
    (Value: crSizeWE; Name: 'crSizeWE'),
    (Value: crUpArrow; Name: 'crUpArrow'),
    (Value: crHourGlass; Name: 'crHourGlass'),
    (Value: crDrag; Name: 'crDrag'),
    (Value: crNoDrop; Name: 'crNoDrop'),
    (Value: crHSplit; Name: 'crHSplit'),
    (Value: crVSplit; Name: 'crVSplit'),
    (Value: crMultiDrag; Name: 'crMultiDrag'),
    (Value: crSQLWait; Name: 'crSQLWait'),
    (Value: crNo; Name: 'crNo'),
    (Value: crAppStart; Name: 'crAppStart'),
    (Value: crHelp; Name: 'crHelp'),
    (Value: crHandPoint; Name: 'crHandPoint'),
    (Value: crSizeAll; Name: 'crSizeAll'),
    (Value: crSizeNW; Name: 'crSizeNW'),
    (Value: crSizeN; Name: 'crSizeN'),
    (Value: crSizeNE; Name: 'crSizeNE'),
    (Value: crSizeW; Name: 'crSizeW'),
    (Value: crSizeE; Name: 'crSizeE'),
    (Value: crSizeSW; Name: 'crSizeSW'),
    (Value: crSizeS; Name: 'crSizeS'),
    (Value: crSizeSE; Name: 'crSizeSE'),
    (Value: crSize; Name: 'crSize')
  );

var
  // No designer, a do formulário, que é da LCL
  DesignFont: TLMXFont = nil;

function LMXTextFont: TLMXFontData;
begin
  Result := LMXFont('Segoe UI', 12); // 9 pt, a do Windows
end;

{ TLMXSpacing }

constructor TLMXSpacing.Create(AOnChange: TNotifyEvent);
begin
  inherited Create;
  FOnChange := AOnChange;
end;

procedure TLMXSpacing.Assign(ASource: TPersistent);
begin
  if not (ASource is TLMXSpacing) then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  FLeft := TLMXSpacing(ASource).FLeft;
  FTop := TLMXSpacing(ASource).FTop;
  FRight := TLMXSpacing(ASource).FRight;
  FBottom := TLMXSpacing(ASource).FBottom;
  FAround := TLMXSpacing(ASource).FAround;
  FOnChange(Self);
end;

function TLMXSpacing.GetSide(AIndex: Integer): Integer;
begin
  case AIndex of
    0: Result := FLeft;
    1: Result := FTop;
    2: Result := FRight;
    3: Result := FBottom;
  else
    Result := FAround;
  end;
end;

procedure TLMXSpacing.SetSide(AIndex, AValue: Integer);
begin
  if AValue = GetSide(AIndex) then
    Exit;
  case AIndex of
    0: FLeft := AValue;
    1: FTop := AValue;
    2: FRight := AValue;
    3: FBottom := AValue;
  else
    FAround := AValue;
  end;
  FOnChange(Self);
end;

function TLMXSpacing.Inside(const ARect: TRect): TRect;
begin
  Result.Left := ARect.Left + FLeft + FAround;
  Result.Top := ARect.Top + FTop + FAround;
  Result.Right := ARect.Right - FRight - FAround;
  Result.Bottom := ARect.Bottom - FBottom - FAround;
end;

{ TLMXConstraints }

constructor TLMXConstraints.Create(AOnChange: TNotifyEvent);
begin
  inherited Create;
  FOnChange := AOnChange;
end;

procedure TLMXConstraints.Assign(ASource: TPersistent);
begin
  if not (ASource is TLMXConstraints) then
  begin
    inherited Assign(ASource);
    Exit;
  end;
  FMinWidth := TLMXConstraints(ASource).FMinWidth;
  FMinHeight := TLMXConstraints(ASource).FMinHeight;
  FMaxWidth := TLMXConstraints(ASource).FMaxWidth;
  FMaxHeight := TLMXConstraints(ASource).FMaxHeight;
  FOnChange(Self);
end;

function TLMXConstraints.GetLimit(AIndex: Integer): Integer;
begin
  case AIndex of
    0: Result := FMinWidth;
    1: Result := FMinHeight;
    2: Result := FMaxWidth;
  else
    Result := FMaxHeight;
  end;
end;

procedure TLMXConstraints.SetLimit(AIndex, AValue: Integer);
begin
  AValue := Max(AValue, 0);
  if AValue = GetLimit(AIndex) then
    Exit;
  case AIndex of
    0: FMinWidth := AValue;
    1: FMinHeight := AValue;
    2: FMaxWidth := AValue;
  else
    FMaxHeight := AValue;
  end;
  FOnChange(Self);
end;

{ O mínimo vale mais do que o máximo }
procedure TLMXConstraints.Apply(var AWidth, AHeight: Integer);
begin
  if FMaxWidth > 0 then
    AWidth := Min(AWidth, FMaxWidth);
  if FMaxHeight > 0 then
    AHeight := Min(AHeight, FMaxHeight);
  AWidth := Max(AWidth, FMinWidth);
  AHeight := Max(AHeight, FMinHeight);
end;

{ Põe cada controle de AControls no lugar dentro de um pai deste tamanho. APadding pode ser nil. A ordem
  é a da LCL: em cima, embaixo, à esquerda, à direita e, com o que sobrar, o alClient }
procedure ArrangeControls(AControls: TFPList; AWidth, AHeight: Integer; APadding: TLMXSpacing);
var
  Space: TRect;

  // Do lado para dentro: assim, arrastar um controle muda a ordem
  function Before(A, B: TLMXControl): Boolean;
  begin
    case A.FAlign of
      alTop: Result := A.FTop < B.FTop;
      alBottom: Result := A.FTop + A.FHeight > B.FTop + B.FHeight;
      alLeft: Result := A.FLeft < B.FLeft;
      alRight: Result := A.FLeft + A.FWidth > B.FLeft + B.FWidth;
    else
      Result := False;
    end;
  end;

  procedure Put(AControl: TLMXControl);
  var
    Room: TRect;
    W, H: Integer;
  begin
    Room := AControl.FMargins.Inside(Space);
    W := Max(Room.Right - Room.Left, 1);
    H := Max(Room.Bottom - Room.Top, 1);
    if AControl.FAlign in [alLeft, alRight] then
      W := AControl.FWidth;
    if AControl.FAlign in [alTop, alBottom] then
      H := AControl.FHeight;
    if AControl.FAutoSize then
      AControl.FitSize(W, H);
    AControl.FConstraints.Apply(W, H);
    if AControl.FAlign = alRight then
      Room.Left := Room.Right - W;
    if AControl.FAlign = alBottom then
      Room.Top := Room.Bottom - H;
    AControl.Place(Room.Left, Room.Top, W, H);
    // O que sobra começa depois do controle e da margem dele
    case AControl.FAlign of
      alTop: Inc(Space.Top, Room.Top - Space.Top + H + AControl.FMargins.Bottom + AControl.FMargins.Around);
      alBottom: Space.Bottom := Room.Top - AControl.FMargins.Top - AControl.FMargins.Around;
      alLeft: Inc(Space.Left, Room.Left - Space.Left + W + AControl.FMargins.Right + AControl.FMargins.Around);
      alRight: Space.Right := Room.Left - AControl.FMargins.Left - AControl.FMargins.Around;
    end;
  end;

  procedure Anchor(AControl: TLMXControl);
  var
    Right, Down: Integer;
    R: TRect;
  begin
    Right := AWidth - AControl.FBaseWidth;
    Down := AHeight - AControl.FBaseHeight;
    R := AControl.FBase;
    // Sem nenhum dos dois lados, o controle anda a metade e mantém o lugar em relação ao meio
    if [akLeft, akRight] * AControl.FAnchors = [] then
      Right := Right div 2;
    if [akTop, akBottom] * AControl.FAnchors = [] then
      Down := Down div 2;
    if not (akLeft in AControl.FAnchors) then
      Inc(R.Left, Right);
    if (akRight in AControl.FAnchors) or not (akLeft in AControl.FAnchors) then
      Inc(R.Right, Right);
    if not (akTop in AControl.FAnchors) then
      Inc(R.Top, Down);
    if (akBottom in AControl.FAnchors) or not (akTop in AControl.FAnchors) then
      Inc(R.Bottom, Down);
    AControl.Place(R.Left, R.Top, Max(R.Right - R.Left, 1), Max(R.Bottom - R.Top, 1));
  end;

var
  Side: TLMXAlign;
  Sorted: TFPList;
  Control: TLMXControl;
  I, J: Integer;
begin
  for I := 0 to AControls.Count - 1 do
    TLMXControl(AControls[I]).NeedBase(AWidth, AHeight);
  Space := Rect(0, 0, AWidth, AHeight);
  if APadding <> nil then
    Space := APadding.Inside(Space);
  Sorted := TFPList.Create;
  try
    for Side := alTop to alClient do
    begin
      Sorted.Clear;
      for I := 0 to AControls.Count - 1 do
      begin
        Control := TLMXControl(AControls[I]);
        // Um escondido não ocupa lugar. No designer todos aparecem
        if (Control.FAlign <> Side)
          or not (Control.FVisible or (csDesigning in Control.ComponentState)) then
          Continue;
        J := Sorted.Count;
        while (J > 0) and Before(Control, TLMXControl(Sorted[J - 1])) do
          Dec(J);
        Sorted.Insert(J, Control);
      end;
      for I := 0 to Sorted.Count - 1 do
        Put(TLMXControl(Sorted[I]));
    end;
  finally
    Sorted.Free;
  end;
  for I := 0 to AControls.Count - 1 do
    if TLMXControl(AControls[I]).FAlign = alNone then
      Anchor(TLMXControl(AControls[I]));
end;

{ TLMXBorderLine }

constructor TLMXBorderLine.Create(AOwner: TComponent; AOnChange: TNotifyEvent; AWidth: Integer;
  AVisible: Boolean);
begin
  inherited Create;
  FOwner := AOwner;
  FVisible := AVisible;
  FUsualVisible := AVisible;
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
  Chosen;
end;

procedure TLMXBorderLine.SetWidth(AValue: Integer);
begin
  FWidth := Max(AValue, 0);
  Chosen;
end;

procedure TLMXBorderLine.SetSides(AValue: TLMXLineSides);
begin
  FSides := AValue;
  Chosen;
end;

{ Escolher a cor, a espessura ou os lados de uma linha que nasce desligada a liga }
procedure TLMXBorderLine.Chosen;
begin
  if not FUsualVisible and not (csLoading in FOwner.ComponentState) then
    FVisible := True;
  FOnChange(Self);
end;

function TLMXBorderLine.IsVisibleStored: Boolean;
begin
  Result := FVisible <> FUsualVisible;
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

{ TLMXControl }

constructor TLMXControl.Create(AOwner: TComponent);
begin
  FChildren := TFPList.Create;
  FAnchors := [akTop, akLeft];
  FMargins := TLMXSpacing.Create(@MarginsChanged);
  FPadding := TLMXSpacing.Create(@PaddingChanged);
  FConstraints := TLMXConstraints.Create(@ConstraintsChanged);
  FBaseWidth := -1;
  FColor := clDefault;
  FFont := TLMXFont.Create(@FontChanged, @InheritedFont);
  FParentFont := True;
  FParentShowHint := True;
  FVisible := True;
  FEnabled := True;
  FOpacity := 1;
  FTabOrder := -1;
  FTabStop := True;
  inherited Create(AOwner);
end;

destructor TLMXControl.Destroy;
begin
  while FChildren.Count > 0 do
    Children[FChildren.Count - 1].Free;
  Parent := nil;
  inherited Destroy;
  FChildren.Free;
  FMargins.Free;
  FPadding.Free;
  FConstraints.Free;
  FFont.Free;
end;

procedure TLMXControl.Loaded;
begin
  inherited Loaded;
  AdjustSize;
  Arrange;
end;

procedure TLMXControl.SetAlign(AValue: TLMXAlign);
var
  Old: TLMXAlign;
  W, H: Integer;
begin
  if AValue = FAlign then
    Exit;
  Old := FAlign;
  FAlign := AValue;
  if csLoading in ComponentState then
    Exit;
  // O tamanho de antes do Align, e não o que ele esticou
  W := FFreeWidth;
  H := FFreeHeight;
  if ((Old in [alTop, alBottom]) and (AValue in [alLeft, alRight]) and (W = FWidth))
    or ((Old in [alLeft, alRight]) and (AValue in [alTop, alBottom]) and (H = FHeight)) then
  begin
    // Veio esticado do .lfm: a altura da faixa passa a ser a largura
    W := FHeight;
    H := FWidth;
  end;
  FBaseWidth := -1;
  Place(FLeft, FTop, W, H);
  ArrangeParent;
end;

procedure TLMXControl.SetAnchors(AValue: TLMXAnchors);
begin
  if AValue = FAnchors then
    Exit;
  FAnchors := AValue;
  // Contam do lugar em que o controle está agora
  FBaseWidth := -1;
  ArrangeParent;
end;

procedure TLMXControl.SetMargins(AValue: TLMXSpacing);
begin
  FMargins.Assign(AValue);
end;

procedure TLMXControl.SetPadding(AValue: TLMXSpacing);
begin
  FPadding.Assign(AValue);
end;

procedure TLMXControl.SetConstraints(AValue: TLMXConstraints);
begin
  FConstraints.Assign(AValue);
end;

procedure TLMXControl.MarginsChanged(ASender: TObject);
begin
  if FAlign <> alNone then
    ArrangeParent;
end;

procedure TLMXControl.PaddingChanged(ASender: TObject);
begin
  Arrange;
end;

procedure TLMXControl.ConstraintsChanged(ASender: TObject);
begin
  if not (csLoading in ComponentState) then
    SetBounds(FLeft, FTop, FWidth, FHeight);
end;

procedure TLMXControl.ArrangeParent;
begin
  // No designer, quem está solto no formulário é arranjado pelo DesignArrange
  if FParent <> nil then
    FParent.Arrange;
end;

procedure TLMXControl.Arrange;
begin
  if (FChildren.Count > 0) and (ComponentState * [csLoading, csDestroying] = []) then
    ArrangeControls(FChildren, FWidth, FHeight, FPadding);
end;

{ O lugar de onde os Anchors contam. Vai até os filhos antes de qualquer um mudar de tamanho: os
  lugares do .lfm valem para o tamanho que o pai tem nele }
procedure TLMXControl.NeedBase(AWidth, AHeight: Integer);
var
  I: Integer;
begin
  if FBaseWidth < 0 then
  begin
    FBase := Bounds(FLeft, FTop, FWidth, FHeight);
    FBaseWidth := AWidth;
    FBaseHeight := AHeight;
  end;
  for I := 0 to ChildCount - 1 do
    Children[I].NeedBase(FWidth, FHeight);
end;

{ Muda o lugar sem que ele passe a ser o escolhido pelo programa }
procedure TLMXControl.Place(ALeft, ATop, AWidth, AHeight: Integer);
begin
  if (ALeft = FLeft) and (ATop = FTop) and (AWidth = FWidth) and (AHeight = FHeight) then
    Exit;
  FPlacing := True;
  try
    SetBounds(ALeft, ATop, AWidth, AHeight);
  finally
    FPlacing := False;
  end;
end;

procedure TLMXControl.DefineProperties(AFiler: TFiler);
begin
  // Nada: ver a declaração
end;

procedure TLMXControl.GetDesignBounds(out ALeft, ATop, AWidth, AHeight: Integer);
begin
  ALeft := FLeft;
  ATop := FTop;
  AWidth := FWidth;
  AHeight := FHeight;
end;

procedure TLMXControl.SetDesignBounds(ALeft, ATop, AWidth, AHeight: Integer);
begin
  SetBounds(ALeft, ATop, AWidth, AHeight);
end;

function TLMXControl.DesignParent: TComponent;
begin
  Result := FParent;
end;

function TLMXControl.AcceptsDesignChildren: Boolean;
begin
  Result := False;
end;

function TLMXControl.AddDesignChild(AChild: TComponent): Boolean;
begin
  Result := AcceptsDesignChildren and (AChild is TLMXControl);
  if Result then
    TLMXControl(AChild).Parent := Self;
end;

procedure TLMXControl.LeaveDesignParent;
begin
  Parent := nil;
end;

{ Os que estão soltos no formulário do designer não têm pai: são os outros do mesmo dono }
function TLMXControl.Siblings: TFPList;
var
  I: Integer;
begin
  Result := TFPList.Create;
  if FParent <> nil then
    Result.Assign(FParent.FChildren)
  else
    for I := 0 to Owner.ComponentCount - 1 do
      if (Owner.Components[I] is TLMXControl) and (TLMXControl(Owner.Components[I]).FParent = nil) then
        Result.Add(Owner.Components[I]);
end;

function TLMXControl.DesignIndex: Integer;
var
  List: TFPList;
begin
  List := Siblings;
  Result := List.IndexOf(Self);
  List.Free;
end;

function TLMXControl.DesignSiblings: Integer;
var
  List: TFPList;
begin
  List := Siblings;
  Result := List.Count;
  List.Free;
end;

procedure TLMXControl.SetDesignIndex(AIndex: Integer);
var
  List: TFPList;
begin
  // A ordem do desenho não muda a do Tab
  List := TabSiblings;
  RenumberTabs(List);
  List.Free;
  List := Siblings;
  try
    // Os soltos são desenhados e gravados na ordem do dono
    if FParent = nil then
      ComponentIndex := TLMXControl(List[AIndex]).ComponentIndex
    else
      FParent.FChildren.Move(List.IndexOf(Self), AIndex);
  finally
    List.Free;
  end;
end;

procedure TLMXControl.DesignArrange(AWidth, AHeight: Integer);
var
  Roots: TFPList;
begin
  Roots := Siblings;
  try
    ArrangeControls(Roots, AWidth, AHeight, nil);
  finally
    Roots.Free;
  end;
end;

procedure TLMXControl.DesignPaint(ABits: Pointer; AWidth, AHeight: Integer; AFont: TPersistent);
var
  Canvas: ILMXCanvas;
begin
  if DesignFont = nil then
    DesignFont := TLMXFont.Create(nil);
  if AFont = nil then
    DesignFont.Reset
  else
    DesignFont.Assign(AFont);
  TextFontChanged;
  Canvas := LMXCreateSurface(ABits, AWidth, AHeight, AWidth * 4, 1);
  PaintChild(Self, Canvas);
end;

function TLMXControl.HasParent: Boolean;
begin
  Result := FParent <> nil;
end;

function TLMXControl.GetParentComponent: TComponent;
begin
  Result := FParent;
end;

procedure TLMXControl.SetParentComponent(AParent: TComponent);
begin
  // No designer a raiz é um TForm: o controle fica sem pai, solto no formulário
  if AParent is TLMXControl then
    Parent := TLMXControl(AParent);
end;

procedure TLMXControl.GetChildren(AProc: TGetChildProc; ARoot: TComponent);
var
  I: Integer;
begin
  for I := 0 to ChildCount - 1 do
    if Children[I].Owner = ARoot then
      AProc(Children[I]);
end;

procedure TLMXControl.SetParent(AValue: TLMXControl);
var
  Old: TLMXControl;
begin
  if AValue = FParent then
    Exit;
  Old := FParent;
  // Em outro lugar, ele vai para o fim da ordem do Tab
  if not (csLoading in ComponentState) and ((Old <> nil) or (csDesigning in ComponentState)) then
    FTabOrder := -1;
  if Old <> nil then
  begin
    Old.Invalidate;
    Old.FChildren.Remove(Self);
  end;
  FParent := AValue;
  FBaseWidth := -1;
  if FParent <> nil then
    FParent.FChildren.Add(Self);
  if not (csDestroying in ComponentState) then
    TextFontChanged;
  if FAlign <> alNone then
  begin
    if Old <> nil then
      Old.Arrange;
    ArrangeParent;
  end;
  Invalidate;
end;

function TLMXControl.GetChild(AIndex: Integer): TLMXControl;
begin
  Result := TLMXControl(FChildren[AIndex]);
end;

function TLMXControl.ChildCount: Integer;
begin
  Result := FChildren.Count;
end;

function TLMXControl.Host: ILMXHost;
begin
  if FParent = nil then
    Result := nil
  else
    Result := FParent.Host;
end;

procedure TLMXControl.Invalidate;
var
  Shown: ILMXHost;
begin
  Shown := Host;
  if (Shown <> nil) and not (csDestroying in ComponentState) then
    Shown.Redraw;
end;

procedure TLMXControl.Refresh;
var
  Shown: ILMXHost;
begin
  Shown := Host;
  if (Shown <> nil) and not (csDestroying in ComponentState) then
    Shown.RedrawControl(Self);
end;

procedure TLMXControl.SetBounds(ALeft, ATop, AWidth, AHeight: Integer);
var
  Resized, Chosen: Boolean;
begin
  if AWidth <= 0 then
    AWidth := FWidth;
  if AHeight <= 0 then
    AHeight := FHeight;
  if not (csLoading in ComponentState) then
  begin
    if FAutoSize then
      FitSize(AWidth, AHeight);
    FConstraints.Apply(AWidth, AHeight);
  end;
  Resized := (AWidth <> FWidth) or (AHeight <> FHeight);
  Chosen := not FPlacing;
  if Chosen then
  begin
    // O tamanho que não mudou pode ser o do Align
    if AWidth <> FWidth then
      FFreeWidth := AWidth;
    if AHeight <> FHeight then
      FFreeHeight := AHeight;
    FBaseWidth := -1;
  end;
  FLeft := ALeft;
  FTop := ATop;
  FWidth := AWidth;
  FHeight := AHeight;
  if Chosen and (FParent <> nil) and (FParent.ComponentState * [csLoading, csDestroying] = []) then
    if FAlign <> alNone then
      FParent.Arrange
    else
      NeedBase(FParent.Width, FParent.Height);
  if Resized then
    Arrange;
  Invalidate;
  if Resized then
  begin
    // Uma mudança feita no evento é escolha do programa
    FPlacing := False;
    DoResize;
  end;
end;

procedure TLMXControl.SetLeft(AValue: Integer);
begin
  SetBounds(AValue, FTop, FWidth, FHeight);
end;

procedure TLMXControl.SetTop(AValue: Integer);
begin
  SetBounds(FLeft, AValue, FWidth, FHeight);
end;

procedure TLMXControl.SetWidth(AValue: Integer);
begin
  SetBounds(FLeft, FTop, AValue, FHeight);
end;

procedure TLMXControl.SetHeight(AValue: Integer);
begin
  SetBounds(FLeft, FTop, FWidth, AValue);
end;

procedure TLMXControl.SetName(const AValue: TComponentName);
var
  Follows: Boolean;
begin
  Follows := not (csLoading in ComponentState) and (FCaption = Name)
    and IsPublishedProp(Self, 'Caption');
  inherited SetName(AValue);
  if Follows then
    Caption := AValue;
end;

procedure TLMXControl.SetCaption(const AValue: String);
begin
  FCaption := AValue;
  AdjustSize;
  Invalidate;
end;

procedure TLMXControl.SetAutoSize(AValue: Boolean);
begin
  FAutoSize := AValue;
  AdjustSize;
end;

procedure TLMXControl.FitSize(var AWidth, AHeight: Integer);
begin
end;

procedure TLMXControl.AdjustSize;
begin
  if FAutoSize and (ComponentState * [csLoading, csDestroying] = []) then
    SetBounds(FLeft, FTop, FWidth, FHeight);
end;

procedure TLMXControl.PaintText(const ACanvas: ILMXCanvas; const ARect: TLMXRect; const AText: String;
  AAlignment: TAlignment; ALayout: TTextLayout; AWrap: Boolean; AColor: TLMXColor);
var
  Style: TLMXFontData;
  Lines: TStringArray;
  Ascent, Descent, X, Y, Room: Single;
  I: Integer;
begin
  if AText = '' then
    Exit;
  Style := TextFont;
  Room := 0;
  if AWrap then
    Room := Max(ARect.Right - ARect.Left, 1);
  Lines := LMXBreakText(ACanvas, AText, Style, Room);
  ACanvas.FontHeight(Style, Ascent, Descent);
  Room := ARect.Bottom - ARect.Top - Length(Lines) * (Ascent + Descent);
  Y := ARect.Top + Ascent;
  case ALayout of
    tlCenter: Y := Y + Room / 2;
    tlBottom: Y := Y + Room;
  end;
  for I := 0 to High(Lines) do
  begin
    X := ARect.Left;
    Room := ARect.Right - ARect.Left;
    if AAlignment <> taLeftJustify then
      Room := Room - ACanvas.TextWidth(Lines[I], Style);
    case AAlignment of
      taRightJustify: X := X + Room;
      taCenter: X := X + Room / 2;
    end;
    ACanvas.DrawText(Lines[I], X, Y, Style, AColor);
    Y := Y + Ascent + Descent;
  end;
end;

procedure TLMXControl.MeasureText(const AText: String; AWrap: Integer; out AWidth, AHeight: Integer);
var
  Canvas: ILMXCanvas;
  Dot: LongWord;
  Lines: TStringArray;
  Style: TLMXFontData;
  Ascent, Descent, Widest: Single;
  I: Integer;
begin
  // O texto também é medido no designer, e antes de a janela existir
  Dot := 0;
  Canvas := LMXCreateSurface(@Dot, 1, 1, SizeOf(Dot), 1);
  Style := TextFont;
  Lines := LMXBreakText(Canvas, AText, Style, AWrap);
  Canvas.FontHeight(Style, Ascent, Descent);
  Widest := 0;
  for I := 0 to High(Lines) do
    Widest := Max(Widest, Canvas.TextWidth(Lines[I], Style));
  AWidth := Ceil(Widest);
  AHeight := Ceil(Length(Lines) * (Ascent + Descent));
  // Antes de Dot sair da pilha
  Canvas := nil;
end;

procedure TLMXControl.Paint(const ACanvas: ILMXCanvas);
begin
end;

procedure TLMXControl.PaintTree(const ACanvas: ILMXCanvas);
var
  I: Integer;
begin
  Paint(ACanvas);
  for I := 0 to ChildCount - 1 do
    PaintChild(Children[I], ACanvas);
end;

procedure TLMXControl.PaintChild(AChild: TLMXControl; const ACanvas: ILMXCanvas);
var
  Shown: Double;
begin
  if not (AChild.FVisible or (csDesigning in AChild.ComponentState)) then
    Exit;
  Shown := AChild.FOpacity;
  // Dentro de um desabilitado, ele já sai apagado
  if not AChild.FEnabled and ((AChild.FParent = nil) or AChild.FParent.IsEnabled) then
    Shown := Shown * DisabledOpacity;
  if Shown <= 0 then
    Exit;
  if Shown < 1 then
    ACanvas.SaveOpacity(Shown)
  else
    ACanvas.Save;
  ACanvas.Translate(AChild.Left, AChild.Top);
  AChild.PaintTree(ACanvas);
  ACanvas.Restore;
end;

procedure TLMXControl.SetColor(AValue: TColor);
begin
  FColor := AValue;
  Invalidate;
end;

procedure TLMXControl.SetFont(AValue: TLMXFont);
begin
  FFont.Assign(AValue);
end;

procedure TLMXControl.FontChanged(ASender: TObject);
begin
  if FParentFont then
  begin
    // O estilo não tem um valor que queira dizer "o do pai": ao sair dele, fica o que estava valendo
    if (FFont.Style = []) and not (csLoading in ComponentState) then
      FFont.TakeStyle(LMXStyles(TextFont));
    FParentFont := False;
  end;
  TextFontChanged;
  Invalidate;
end;

procedure TLMXControl.SetParentFont(AValue: Boolean);
begin
  if AValue = FParentFont then
    Exit;
  if AValue then
    FFont.Reset
  else if not (csLoading in ComponentState) then
    FFont.TakeStyle(LMXStyles(TextFont));
  FParentFont := AValue;
  TextFontChanged;
  Invalidate;
end;

function TLMXControl.InheritedFont: TLMXFontData;
begin
  Result := LMXTextFont;
  if FParent <> nil then
    Result := FParent.TextFont
  else if (csDesigning in ComponentState) and (DesignFont <> nil) then
    Result := DesignFont.Over(Result);
end;

function TLMXControl.TextFont: TLMXFontData;
begin
  Result := InheritedFont;
  // Um formulário não tem de quem receber
  if not FParentFont or (FParent = nil) and not (csDesigning in ComponentState) then
    Result := FFont.Over(Result);
end;

function TLMXControl.FontColor(ADefault: TLMXColor): TLMXColor;
begin
  if FFont.Color <> clDefault then
    Result := LMXColor(FFont.Color, ADefault)
  else if CoversParent then
    Result := ADefault
  else if FParent <> nil then
    Result := FParent.FontColor(ADefault)
  else if (csDesigning in ComponentState) and (DesignFont <> nil) then
    Result := LMXColor(DesignFont.Color, ADefault)
  else
    Result := ADefault;
end;

procedure TLMXControl.TextFontChanged;
var
  I: Integer;
begin
  for I := 0 to ChildCount - 1 do
    Children[I].TextFontChanged;
  AdjustSize;
end;

function TLMXControl.CoversParent: Boolean;
begin
  Result := False;
end;

function TLMXControl.Baseline(const ACanvas: ILMXCanvas): Single;
var
  Ascent, Descent: Single;
begin
  ACanvas.FontHeight(TextFont, Ascent, Descent);
  Result := (Height + Ascent - Descent) / 2;
end;

procedure TLMXControl.SetOpacity(AValue: Double);
begin
  FOpacity := EnsureRange(AValue, 0, 1);
  Invalidate;
end;

function TLMXControl.IsOpacityStored: Boolean;
begin
  Result := FOpacity <> 1;
end;

{ Tira dele o foco e o mouse }
procedure TLMXControl.Leave;
var
  Shown: ILMXHost;
begin
  Shown := Host;
  if (Shown <> nil) and (ComponentState * [csLoading, csDestroying] = []) then
    Shown.Leaving(Self);
end;

procedure TLMXControl.SetVisible(AValue: Boolean);
begin
  if AValue = FVisible then
    Exit;
  FVisible := AValue;
  if FAlign <> alNone then
    ArrangeParent;
  Invalidate;
  if not AValue then
    Leave;
end;

procedure TLMXControl.SetEnabled(AValue: Boolean);
begin
  if AValue = FEnabled then
    Exit;
  FEnabled := AValue;
  Invalidate;
  if not AValue then
    Leave;
end;

function TLMXControl.IsVisible: Boolean;
begin
  Result := FVisible and ((FParent = nil) or FParent.IsVisible);
end;

function TLMXControl.IsEnabled: Boolean;
begin
  Result := FEnabled and ((FParent = nil) or FParent.IsEnabled);
end;

function TLMXControl.GetShowHint: Boolean;
begin
  if FParentShowHint and (FParent <> nil) then
    Result := FParent.ShowHint
  else
    Result := FShowHint;
end;

procedure TLMXControl.SetShowHint(AValue: Boolean);
begin
  FShowHint := AValue;
  FParentShowHint := False;
end;

function TLMXControl.IsShowHintStored: Boolean;
begin
  Result := not FParentShowHint;
end;

function TLMXControl.ShownHint: String;
begin
  if FHint = '' then
  begin
    Result := '';
    if FParent <> nil then
      Result := FParent.ShownHint;
  end
  else if ShowHint then
    // Depois da barra vem o texto longo, que na LCL vai para a barra de status
    Result := Copy(FHint, 1, Pos('|', FHint + '|') - 1)
  else
    Result := '';
end;

function TLMXControl.ControlAt(var AX, AY: Single): TLMXControl;
var
  I: Integer;
begin
  for I := ChildCount - 1 downto 0 do
    with Children[I] do
      if FVisible and (AX >= Left) and (AY >= Top) and (AX < Left + Width) and (AY < Top + Height) then
      begin
        AX := AX - Left;
        AY := AY - Top;
        Exit(ControlAt(AX, AY));
      end;
  Result := Self;
end;

function TLMXControl.CanFocus: Boolean;
begin
  Result := False;
end;

procedure TLMXControl.SetFocus;
var
  Shown: ILMXHost;
begin
  Shown := Host;
  if (Shown <> nil) and CanFocus and IsVisible and IsEnabled then
    Shown.Focus(Self);
end;

function TLMXControl.Focused: Boolean;
var
  Shown: ILMXHost;
begin
  Shown := Host;
  Result := (Shown <> nil) and (Shown.Focused = Self);
end;

{ A ordem do Tab: os que têm um número, e depois os outros, como foram criados }
procedure SortByTab(AList: TFPList);
var
  I, J: Integer;

  function Place(AIndex: Integer): Integer;
  begin
    Result := TLMXControl(AList[AIndex]).FTabOrder;
    if Result < 0 then
      Result := MaxInt;
  end;

begin
  for I := 1 to AList.Count - 1 do
  begin
    J := I;
    while (J > 0) and (Place(J - 1) > Place(J)) do
    begin
      AList.Exchange(J - 1, J);
      Dec(J);
    end;
  end;
end;

function TLMXControl.TabChildren: TFPList;
begin
  Result := TFPList.Create;
  Result.Assign(FChildren);
  SortByTab(Result);
end;

{ Um painel também tem a vez dele: a dos controles que estão dentro }
function TLMXControl.InTabOrder: Boolean;
begin
  Result := CanFocus or AcceptsDesignChildren;
end;

function TLMXControl.TabSiblings: TFPList;
var
  I: Integer;
begin
  Result := Siblings;
  for I := Result.Count - 1 downto 0 do
    if not TLMXControl(Result[I]).InTabOrder then
      Result.Delete(I);
  SortByTab(Result);
end;

procedure TLMXControl.RenumberTabs(AList: TFPList);
var
  I: Integer;
begin
  for I := 0 to AList.Count - 1 do
    TLMXControl(AList[I]).FTabOrder := I;
end;

function TLMXControl.GetTabOrder: Integer;
var
  List: TFPList;
begin
  Result := FTabOrder;
  if (FParent = nil) and ((Owner = nil) or not (csDesigning in ComponentState)) then
    Exit;
  List := TabSiblings;
  Result := List.IndexOf(Self);
  List.Free;
end;

procedure TLMXControl.SetTabOrder(AValue: Integer);
var
  List: TFPList;
begin
  if (csLoading in ComponentState)
    or (FParent = nil) and ((Owner = nil) or not (csDesigning in ComponentState)) then
  begin
    FTabOrder := AValue;
    Exit;
  end;
  List := TabSiblings;
  try
    List.Remove(Self);
    if (AValue < 0) or (AValue > List.Count) then
      AValue := List.Count;
    List.Insert(AValue, Self);
    RenumberTabs(List);
  finally
    List.Free;
  end;
end;

function TLMXControl.TakesDblClick: Boolean;
begin
  Result := True;
end;

procedure TLMXControl.Click;
begin
  if Assigned(FOnClick) then
    FOnClick(Self);
end;

procedure TLMXControl.DblClick;
begin
  if Assigned(FOnDblClick) then
    FOnDblClick(Self);
end;

function TLMXControl.Clickable: Boolean;
begin
  Result := True;
end;

function TLMXControl.KeyTarget: TLMXControl;
begin
  Result := Self;
end;

procedure TLMXControl.DoEnter;
begin
  if Assigned(FOnEnter) then
    FOnEnter(Self);
end;

procedure TLMXControl.DoExit;
begin
  if Assigned(FOnExit) then
    FOnExit(Self);
end;

procedure TLMXControl.DoResize;
begin
  if Assigned(FOnResize) and (ComponentState * [csLoading, csDestroying] = []) then
    FOnResize(Self);
end;

procedure TLMXControl.ResizeTree;
var
  I: Integer;
begin
  DoResize;
  // Um evento pode tirar um controle daqui
  for I := ChildCount - 1 downto 0 do
    if I < ChildCount then
      Children[I].ResizeTree;
end;

procedure TLMXControl.DoMouseDown(AButton: TMouseButton; AShift: TShiftState; AX, AY: Single);
begin
  if Assigned(FOnMouseDown) then
    FOnMouseDown(Self, AButton, AShift, Floor(AX), Floor(AY));
end;

procedure TLMXControl.DoMouseMove(AShift: TShiftState; AX, AY: Single);
begin
  if Assigned(FOnMouseMove) then
    FOnMouseMove(Self, AShift, Floor(AX), Floor(AY));
end;

procedure TLMXControl.DoMouseUp(AButton: TMouseButton; AShift: TShiftState; AX, AY: Single);
begin
  if Assigned(FOnMouseUp) then
    FOnMouseUp(Self, AButton, AShift, Floor(AX), Floor(AY));
end;

procedure TLMXControl.DoMouseEnter;
begin
  if Assigned(FOnMouseEnter) then
    FOnMouseEnter(Self);
end;

procedure TLMXControl.DoMouseLeave;
begin
  if Assigned(FOnMouseLeave) then
    FOnMouseLeave(Self);
end;

function TLMXControl.DoMouseWheel(AShift: TShiftState; ADelta: Integer; AX, AY: Single): Boolean;
begin
  Result := False;
  if Assigned(FOnMouseWheel) then
    FOnMouseWheel(Self, AShift, ADelta, Point(Floor(AX), Floor(AY)), Result);
end;

procedure TLMXControl.DoKeyDown(var AKey: Word; AShift: TShiftState);
begin
  if Assigned(FOnKeyDown) then
    FOnKeyDown(Self, AKey, AShift);
end;

procedure TLMXControl.DoKeyUp(var AKey: Word; AShift: TShiftState);
begin
  if Assigned(FOnKeyUp) then
    FOnKeyUp(Self, AKey, AShift);
end;

procedure TLMXControl.DoKeyPress(var AText: UnicodeString);
var
  Letter: TUTF8Char;
  Key: Char;
begin
  if (AText = '') or not (Assigned(FOnUTF8KeyPress) or Assigned(FOnKeyPress)) then
    Exit;
  Letter := UTF8Encode(AText);
  if Assigned(FOnUTF8KeyPress) then
    FOnUTF8KeyPress(Self, Letter);
  // Uma letra com acento não cabe em um Char
  if (Length(Letter) = 1) and Assigned(FOnKeyPress) then
  begin
    Key := Letter[1];
    FOnKeyPress(Self, Key);
    Letter := Key;
  end;
  if Letter = #0 then
    Letter := '';
  AText := UTF8Decode(Letter);
end;

procedure TLMXControl.MouseDown(AX, AY: Single; AExtend: Boolean);
begin
end;

procedure TLMXControl.MouseMove(AX, AY: Single);
begin
end;

procedure TLMXControl.MouseUp(AX, AY: Single);
begin
end;

procedure TLMXControl.MouseLeave;
begin
end;

procedure TLMXControl.MouseCancel;
begin
end;

function TLMXControl.MouseWheel(ASteps: Integer): Boolean;
begin
  Result := False;
end;

function TLMXControl.CursorAt(AX, AY: Single): TCursor;
begin
  Result := FCursor;
  if (Result = crDefault) and (FParent <> nil) then
    Result := FParent.CursorAt(AX + FLeft, AY + FTop);
end;

procedure TLMXControl.KeyDown(AKey: TLMXKey; AExtend: Boolean);
begin
end;

procedure TLMXControl.KeyText(const AText: UnicodeString);
begin
end;

function TLMXControl.WantsKey(AKey: TLMXKey): Boolean;
begin
  Result := False;
end;

function TLMXControl.Answers(AKey: TLMXKey): Boolean;
begin
  Result := False;
end;

function TLMXControl.KeyTab(ABack: Boolean): Boolean;
begin
  Result := False;
end;

procedure TLMXControl.FocusLeft;
begin
end;

{ TLMXFocusControl }

function TLMXFocusControl.CanFocus: Boolean;
begin
  Result := True;
end;

function CursorToIdent(AValue: LongInt; var AIdent: String): Boolean;
begin
  Result := IntToIdent(AValue, AIdent, CursorNames);
end;

function IdentToCursor(const AIdent: String; var AValue: LongInt): Boolean;
begin
  Result := IdentToInt(AIdent, AValue, CursorNames);
end;

initialization
  RegisterIntegerConsts(TypeInfo(TCursor), @IdentToCursor, @CursorToIdent);

finalization
  DesignFont.Free;

end.
