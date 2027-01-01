unit CraftDAC.Monitor;

{$mode objfpc}{$H+}

{
  TCDMonitor: mostra o que o programa manda para o banco, com os valores e o tempo de cada comando.

    procedure TForm1.CDMonitor1Command(Sender: TObject; const ACommand: TCDMonitorCommand);
    begin
      Memo1.Lines.Add(ACommand.Text);
    end;

  Para achar só o que está lento, use MinTime. Para olhar depois, informe FileName. Os valores podem
  ter dados das pessoas, como nomes e senhas: com ShowValues desligado, eles não aparecem.
}

interface

uses
  Classes, SysUtils, CraftDAC.Driver, CraftDAC.Trace, CraftDAC.DB;

const
  mkCommand = CraftDAC.Trace.mkCommand;
  mkStart = CraftDAC.Trace.mkStart;
  mkCommit = CraftDAC.Trace.mkCommit;
  mkRollback = CraftDAC.Trace.mkRollback;
  mkInternal = CraftDAC.Trace.mkInternal;

type
  /// <summary>Um comando que foi para o banco: o texto, os valores, o tempo e o erro.</summary>
  TCDMonitorCommand = CraftDAC.Trace.TCDMonitorCommand;
  /// <summary>O que foi: um comando, o começo ou o fim de uma transação, ou uma pergunta do próprio
  /// SQLdb.</summary>
  TCDMonitorKind = CraftDAC.Trace.TCDMonitorKind;
  /// <summary>Recebe cada comando que o TCDMonitor mostra.</summary>
  TCDMonitorEvent = procedure(Sender: TObject; const ACommand: TCDMonitorCommand) of object;

  { TCDMonitor }

  /// <summary>Mostra o que o programa manda para o banco, com os valores e o tempo de cada comando.
  /// Para achar só o que está lento, use MinTime. Para olhar depois, informe FileName.</summary>
  TCDMonitor = class(TCDCommandListener)
  private
    FActive, FBusy, FShowInternal, FShowTransactions, FShowValues: Boolean;
    FConnection: TCDConnection;
    FFile: TFileStream;
    FFileName: String;
    FLines: TStringList;
    FMaxLines, FMinTime: Integer;
    FOnCommand: TCDMonitorEvent;
    function GetLines: TStrings;
    procedure SetActive(AValue: Boolean);
    procedure SetConnection(AValue: TCDConnection);
    procedure SetFileName(const AValue: String);
    procedure Update;
    procedure WriteFile(const AText: String);
  protected
    procedure CommandDone(const ACommand: TCDMonitorCommand); override;
    procedure Loaded; override;
    procedure Notification(AComponent: TComponent; Operation: TOperation); override;
  public
    constructor Create(AOwner: TComponent); override;
    destructor Destroy; override;
    /// <summary>Esvazia Lines. O arquivo de FileName não muda.</summary>
    procedure Clear;
    /// <summary>Os últimos comandos, um por linha. MaxLines diz quantos ficam.</summary>
    property Lines: TStrings read GetLines;
  published
    /// <summary>Liga e desliga o acompanhamento. No designer nada é executado.</summary>
    property Active: Boolean read FActive write SetActive default True;
    /// <summary>A conexão que é acompanhada.</summary>
    property Connection: TCDConnection read FConnection write SetConnection;
    /// <summary>Junta os comandos no fim deste arquivo. Vazio não grava.</summary>
    property FileName: String read FFileName write SetFileName;
    /// <summary>Quantos comandos ficam em Lines. Os mais antigos saem.</summary>
    property MaxLines: Integer read FMaxLines write FMaxLines default 1000;
    /// <summary>Mostra só os que demoram pelo menos este tempo, em milésimos de segundo. Um erro
    /// aparece sempre.</summary>
    property MinTime: Integer read FMinTime write FMinTime default 0;
    /// <summary>Mostra também as perguntas que o SQLdb faz sozinho, como quais são as chaves de uma
    /// tabela.</summary>
    property ShowInternal: Boolean read FShowInternal write FShowInternal default False;
    /// <summary>Mostra também o começo e o fim das transações.</summary>
    property ShowTransactions: Boolean read FShowTransactions write FShowTransactions default True;
    /// <summary>Mostra os valores dos parâmetros. Eles podem ter dados das pessoas, como nomes e
    /// senhas.</summary>
    property ShowValues: Boolean read FShowValues write FShowValues default True;
    /// <summary>Chamado a cada comando mostrado. ACommand.Text traz tudo em uma linha.</summary>
    property OnCommand: TCDMonitorEvent read FOnCommand write FOnCommand;
  end;

implementation

{ TCDMonitor }

constructor TCDMonitor.Create(AOwner: TComponent);
begin
  FLines := TStringList.Create;
  FActive := True;
  FMaxLines := 1000;
  FShowTransactions := True;
  FShowValues := True;
  inherited Create(AOwner);
end;

destructor TCDMonitor.Destroy;
begin
  if FConnection <> nil then
    FConnection.RemoveListener(Self);
  FFile.Free;
  FLines.Free;
  inherited Destroy;
end;

function TCDMonitor.GetLines: TStrings;
begin
  Result := FLines;
end;

procedure TCDMonitor.Clear;
begin
  FLines.Clear;
end;

procedure TCDMonitor.Loaded;
begin
  inherited Loaded;
  Update;
end;

procedure TCDMonitor.Notification(AComponent: TComponent; Operation: TOperation);
begin
  inherited Notification(AComponent, Operation);
  if (Operation = opRemove) and (AComponent = FConnection) then
    FConnection := nil;
end;

procedure TCDMonitor.SetActive(AValue: Boolean);
begin
  FActive := AValue;
  Update;
end;

procedure TCDMonitor.SetConnection(AValue: TCDConnection);
begin
  if AValue = FConnection then
    Exit;
  if FConnection <> nil then
  begin
    FConnection.RemoveListener(Self);
    FConnection.RemoveFreeNotification(Self);
  end;
  FConnection := AValue;
  if FConnection <> nil then
    FConnection.FreeNotification(Self);
  Update;
end;

procedure TCDMonitor.SetFileName(const AValue: String);
begin
  if AValue = FFileName then
    Exit;
  FFileName := AValue;
  FreeAndNil(FFile);
  Update;
end;

// Começa ou para de acompanhar. No designer nada é executado
procedure TCDMonitor.Update;
var
  Mode: Word;
begin
  if [csDesigning, csLoading] * ComponentState <> [] then
    Exit;
  if FConnection <> nil then
    if FActive then
      FConnection.AddListener(Self)
    else
      FConnection.RemoveListener(Self);
  if not FActive then
    FreeAndNil(FFile)
  else if (FFile = nil) and (FFileName <> '') then
  begin
    Mode := fmCreate;
    if FileExists(FFileName) then
      Mode := fmOpenWrite;
    try
      FFile := TFileStream.Create(FFileName, Mode or fmShareDenyWrite);
      FFile.Seek(0, soEnd);
    except
      on E: Exception do
        raise ECDDatabaseError.Create(ekOption, 'O monitor não conseguiu gravar em ' + FFileName, 0,
          E.Message);
    end;
  end;
end;

procedure TCDMonitor.WriteFile(const AText: String);
var
  Line: String;
begin
  if FFile = nil then
    Exit;
  Line := AText + LineEnding;
  try
    FFile.WriteBuffer(Line[1], Length(Line));
  except
    // Com o disco cheio, o programa continua, só que sem o arquivo
    FreeAndNil(FFile);
  end;
end;

procedure TCDMonitor.CommandDone(const ACommand: TCDMonitorCommand);
var
  Command: TCDMonitorCommand;
  Text: String;
begin
  // FBusy: o evento pode usar o banco, e isso não pode chamar o evento de novo
  if FBusy or not FActive then
    Exit;
  if ACommand.Error = '' then
  begin
    if ACommand.Elapsed < FMinTime then
      Exit;
    case ACommand.Kind of
      mkInternal: if not FShowInternal then Exit;
      mkStart, mkCommit, mkRollback: if not FShowTransactions then Exit;
    end;
  end;
  Command := ACommand;
  if not FShowValues then
    Command.Values := '';
  FBusy := True;
  try
    Text := Command.Text;
    FLines.Add(Text);
    while (FLines.Count > FMaxLines) and (FLines.Count > 0) do
      FLines.Delete(0);
    WriteFile(Text);
    if Assigned(FOnCommand) then
      try
        FOnCommand(Self, Command);
      except
        // Um erro no evento não pode parecer um erro do comando, que já foi executado
        if Assigned(ApplicationHandleException) then
          ApplicationHandleException(Self);
      end;
  finally
    FBusy := False;
  end;
end;

end.
