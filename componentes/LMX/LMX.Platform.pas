unit LMX.Platform;

{$mode objfpc}{$H+}

{
  O que o LMX pede ao sistema: janela, mouse, teclado, área de transferência e avisos. A
  LMX.Forms só conhece este unit. Cada sistema tem o seu: LMX.Platform.Windows e
  LMX.Platform.Linux. Posições e tamanhos da janela são em pontos da tela, já com a escala.
}

interface

uses
  Classes, SysUtils, Types, LMX.Graphics, LMX.Controls;

type
  TLMXMouseAction = (maMove, maDown, maUp);

  // ltRelease libera o formulário. ltEndModal tenta terminar o ShowModal
  TLMXTask = (ltRelease, ltEndModal);

  { Quem está dentro da janela: o formulário. Uma exceção em qualquer um deles vira um aviso }
  ILMXWindowOwner = interface
    ['{0B3E4A0D-4C5B-4E0A-9B7C-63C2A8F1D9B5}']
    // AArea precisa ser desenhada de novo em Bits. Em uma imagem nova, é ela toda
    procedure WindowPaint(const AArea: TRect);
    procedure WindowResized;
    // A escala mudou, e a janela precisa de outro tamanho
    procedure WindowScaled;
    // AHeld: ainda há um botão apertado
    procedure WindowMouse(AAction: TLMXMouseAction; AButton: TMouseButton; AShift: TShiftState;
      ADouble, AHeld: Boolean; AX, AY: Integer);
    procedure WindowWheel(ADelta: Integer; AShift: TShiftState; AX, AY: Integer);
    // O mouse saiu da janela
    procedure WindowLeave;
    // Outro programa ficou com o mouse no meio de um arrasto
    procedure WindowCancel;
    function WindowCursor(AX, AY: Integer): TCursor;
    // Falso: a tecla já foi usada. ASystem: veio com o Alt. ARepeated: ela continua apertada
    function WindowKeyDown(var AKey: Word; AShift: TShiftState; ASystem, ARepeated: Boolean): Boolean;
    function WindowKeyUp(var AKey: Word; AShift: TShiftState): Boolean;
    procedure WindowText(const AText: UnicodeString);
    procedure WindowActive(AActive: Boolean);
    procedure WindowBlink;
    procedure WindowClose;
    procedure WindowTask(ATask: TLMXTask);
    procedure WindowGone;
    // Por dentro da janela. Zero: sem limite
    procedure WindowLimits(out AMin, AMax: TPoint);
  end;

  { TLMXWindow }

  TLMXWindow = class
  protected
    FOwner: ILMXWindowOwner;
    FHandle: PtrUInt;
    FScale: Single;
    FBits: Pointer;
    FPixelWidth, FPixelHeight: Integer;
  public
    constructor Create(AOwner: ILMXWindowOwner); virtual;
    // Cria a janela, ainda escondida. ABehind: a que fica atrás dela, ou zero
    procedure Open(const ATitle: String; ALeft, ATop: Integer; ABehind: PtrUInt); virtual; abstract;
    procedure Close; virtual; abstract;
    procedure SetTitle(const ATitle: String); virtual; abstract;
    procedure SetBehind(ABehind: PtrUInt); virtual; abstract;
    procedure Show; virtual; abstract;
    procedure Hide; virtual; abstract;
    procedure Minimize; virtual; abstract;
    function Visible: Boolean; virtual; abstract;
    function Minimized: Boolean; virtual; abstract;
    // O tamanho por dentro
    function ClientSize: TSize; virtual; abstract;
    procedure Resize(AWidth, AHeight: Integer); virtual; abstract;
    // Devolve se Bits é outro, e vazio
    function NeedBits: Boolean; virtual; abstract;
    // Marca para desenhar de novo. O desenho vem depois, em WindowPaint
    procedure Redraw(const AArea: TRect); virtual; abstract;
    // O cursor de texto recomeça aceso
    procedure StartBlink; virtual; abstract;
    procedure Capture(AOn: Boolean); virtual; abstract;
    procedure Tip(const AText: String); virtual; abstract;
    // Depois dos eventos que já estão na fila
    procedure Post(ATask: TLMXTask); virtual; abstract;
    procedure PostClose; virtual; abstract;
    // Agora, com os erros virando aviso
    procedure Send(ATask: TLMXTask); virtual; abstract;
    // Zero enquanto ela não existe
    property Handle: PtrUInt read FHandle;
    property Scale: Single read FScale;
    // BGRA, de cima para baixo
    property Bits: Pointer read FBits;
    property PixelWidth: Integer read FPixelWidth;
    property PixelHeight: Integer read FPixelHeight;
  end;

  { TLMXPlatform }

  TLMXPlatform = class
  private
    FTitle: String;
  public
    function NewWindow(AOwner: ILMXWindowOwner): TLMXWindow; virtual; abstract;
    // Espera e atende um evento. Falso: o programa deve terminar
    function NextEvent: Boolean; virtual; abstract;
    procedure Quit; virtual; abstract;
    function ActiveWindow: PtrUInt; virtual; abstract;
    procedure Activate(AWindow: PtrUInt); virtual; abstract;
    // Para as outras janelas do programa. O resultado vai para ResumeWindows
    function StopWindows: TObject; virtual; abstract;
    procedure ResumeWindows(AStopped: TObject); virtual; abstract;
    procedure CopyText(AWindow: PtrUInt; const AText: UnicodeString); virtual; abstract;
    function PasteText: UnicodeString; virtual; abstract;
    procedure ShowMessage(const AText: String); virtual; abstract;
    function Confirm(AWindow: PtrUInt; const AText: String): Boolean; virtual; abstract;
    function ProgramFile: String; virtual; abstract;
    function Milliseconds: Double; virtual; abstract;
    // O nome do programa nos avisos
    property Title: String read FTitle write FTitle;
  end;

var
  LMXPlatform: TLMXPlatform;

implementation

constructor TLMXWindow.Create(AOwner: ILMXWindowOwner);
begin
  inherited Create;
  FOwner := AOwner;
  FScale := 1;
end;

finalization
  FreeAndNil(LMXPlatform);
end.
