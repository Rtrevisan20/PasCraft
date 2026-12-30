unit PasCraftDBDriver;

{$mode objfpc}{$H+}

{
  Model: o que muda de um banco para outro.

  Os componentes só conhecem TPcDriver. Hoje cada driver usa um conector do SQLdb, que vem com o
  Free Pascal; se um banco precisar de mais, troca-se só o driver dele.

  Nada aqui depende da LCL.
}

interface

uses
  Classes, SysUtils, DB, sqldb;

type
  TPcErrorKind = (
    ekUnknown,
    ekLibrary,      // a DLL do banco não foi encontrada
    ekConnection,   // não abriu, ou o arquivo não é um banco
    ekOption,       // propriedade com valor que não serve
    ekSQL,          // comando errado, tabela ou campo que não existe
    ekUniqueKey,
    ekForeignKey,
    ekRequired,     // campo obrigatório vazio
    ekCheck,
    ekBusy,         // outro programa está usando
    ekReadOnly,
    ekTransaction,
    ekConflict);    // outra pessoa mudou o registro

  { EPcDatabaseError }

  EPcDatabaseError = class(EDatabaseError)
  private
    FKind: TPcErrorKind;
    FNativeCode: Integer;
    FNativeMessage: String;
    FSQL: String;
  public
    constructor Create(AKind: TPcErrorKind; const AMessage: String; ANativeCode: Integer = 0;
      const ANativeMessage: String = ''; const ASQL: String = '');
    // Para gerar o mesmo erro de novo, fora do lugar onde ele aconteceu
    function Copy: EPcDatabaseError; virtual;
    property Kind: TPcErrorKind read FKind;
    // O código e a mensagem do próprio banco. O código é 0 quando o erro não veio dele.
    property NativeCode: Integer read FNativeCode;
    property NativeMessage: String read FNativeMessage;
    property SQL: String read FSQL;
  end;

  // Um campo que outra pessoa mudou: o que eu li, o que eu quero gravar e o que está no banco
  TPcFieldConflict = record
    FieldName: String;
    Original, Mine, Theirs: Variant;
  end;

  TPcFieldConflicts = array of TPcFieldConflict;

  { EPcConflictError }

  EPcConflictError = class(EPcDatabaseError)
  private
    FFields: TPcFieldConflicts;
    FRecordDeleted: Boolean;
  public
    constructor Create(const ATable: String; const AFields: TPcFieldConflicts;
      ARecordDeleted: Boolean);
    function Copy: EPcDatabaseError; override;
    property Fields: TPcFieldConflicts read FFields;
    property RecordDeleted: Boolean read FRecordDeleted;
  end;

  TPcSettings = record
    DatabaseName, HostName, UserName, Password: String;
    Port: Integer;
  end;

  { TPcDriver }

  TPcDriver = class
  public
    function CreateNative(AOwner: TComponent): TSQLConnection; virtual; abstract;
    // Antes de abrir: acha a DLL, confere as opções e as passa ao conector.
    procedure Prepare(ANative: TSQLConnection; const ASettings: TPcSettings); virtual; abstract;
    // Depois de abrir: confirma que há mesmo um banco do outro lado.
    procedure Opened(ANative: TSQLConnection); virtual; abstract;
    procedure Ping(ANative: TSQLConnection); virtual; abstract;
    // O que vai no fim de um SELECT para segurar o registro até o Commit
    function LockClause: String; virtual;
    function Translate(ANative: TSQLConnection; E: Exception; const ASQL: String): EPcDatabaseError;
      virtual; abstract;
  end;

// Diz se há outro comando depois do primeiro. O SQLdb só executaria o primeiro, sem avisar.
function PcHasSecondCommand(const ASQL: String): Boolean;

implementation

function PcHasSecondCommand(const ASQL: String): Boolean;
var
  I, N: Integer;
  Ended: Boolean;
  Words: String;

  procedure SkipTo(const AEnd: String);
  begin
    while (I <= N) and (Copy(ASQL, I, Length(AEnd)) <> AEnd) do
      Inc(I);
    Inc(I, Length(AEnd));
  end;

begin
  Result := False;
  Ended := False;
  Words := '';
  N := Length(ASQL);
  I := 1;
  while I <= N do
  begin
    if ASQL[I] <= ' ' then
    begin
      if (Words <> '') and (Words[Length(Words)] <> ' ') then
        Words := Words + ' ';
      Inc(I);
    end
    else if Copy(ASQL, I, 2) = '--' then
      SkipTo(#10)
    else if Copy(ASQL, I, 2) = '/*' then
    begin
      Inc(I, 2);
      SkipTo('*/');
    end
    else if ASQL[I] = ';' then
    begin
      Ended := True;
      Inc(I);
    end
    else
    begin
      if Ended then
        Exit(True);
      // O corpo de um gatilho tem vários ";" e é um comando só
      if Length(Words) < 40 then
      begin
        Words := Words + UpCase(ASQL[I]);
        if (Pos('CREATE TRIGGER', Words) = 1) or (Pos('CREATE TEMP TRIGGER', Words) = 1)
          or (Pos('CREATE TEMPORARY TRIGGER', Words) = 1) then
          Exit(False);
      end;
      case ASQL[I] of
        '''', '"', '`':
          begin
            Inc(I);
            SkipTo(ASQL[I - 1]);
          end;
        '[':
          SkipTo(']');
      else
        Inc(I);
      end;
    end;
  end;
end;

{ EPcDatabaseError }

constructor EPcDatabaseError.Create(AKind: TPcErrorKind; const AMessage: String;
  ANativeCode: Integer; const ANativeMessage: String; const ASQL: String);
begin
  inherited Create(AMessage);
  FKind := AKind;
  FNativeCode := ANativeCode;
  FNativeMessage := ANativeMessage;
  FSQL := ASQL;
end;

function EPcDatabaseError.Copy: EPcDatabaseError;
begin
  Result := EPcDatabaseError.Create(FKind, Message, FNativeCode, FNativeMessage, FSQL);
end;

{ EPcConflictError }

function EPcConflictError.Copy: EPcDatabaseError;
begin
  Result := EPcConflictError.Create('', FFields, FRecordDeleted);
  Result.Message := Message;
end;

constructor EPcConflictError.Create(const ATable: String; const AFields: TPcFieldConflicts;
  ARecordDeleted: Boolean);
var
  I: Integer;
  Names: String;
begin
  Names := '';
  for I := 0 to High(AFields) do
  begin
    if I > 0 then
      Names := Names + ', ';
    Names := Names + AFields[I].FieldName;
  end;
  if ARecordDeleted then
    inherited Create(ekConflict, 'Outra pessoa excluiu este registro de ' + ATable)
  else
    inherited Create(ekConflict, 'Outra pessoa mudou este registro de ' + ATable + ': ' + Names);
  FFields := AFields;
  FRecordDeleted := ARecordDeleted;
end;

{ TPcDriver }

function TPcDriver.LockClause: String;
begin
  Result := '';
end;

end.
