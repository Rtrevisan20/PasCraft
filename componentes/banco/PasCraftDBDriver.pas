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
    FSQLState: String;
  public
    constructor Create(AKind: TPcErrorKind; const AMessage: String; ANativeCode: Integer = 0;
      const ANativeMessage: String = ''; const ASQL: String = ''; const ASQLState: String = '');
    // Para gerar o mesmo erro de novo, fora do lugar onde ele aconteceu
    function Copy: EPcDatabaseError; virtual;
    property Kind: TPcErrorKind read FKind;
    // O código e a mensagem do próprio banco. O código é 0 quando o erro não veio dele.
    property NativeCode: Integer read FNativeCode;
    property NativeMessage: String read FNativeMessage;
    property SQL: String read FSQL;
    // O código padronizado de 5 letras, nos bancos que têm
    property SQLState: String read FSQLState;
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
    procedure PrepareTransaction(ATransaction: TSQLTransaction); virtual;
    // Depois de abrir: confirma que há mesmo um banco do outro lado.
    procedure Opened(ANative: TSQLConnection); virtual;
    // O que executar logo depois de abrir, ou vazio
    function OpenSQL: String; virtual;
    // A consulta mais barata, para saber se o banco ainda responde
    function PingSQL: String; virtual;
    // Os registros já vieram todos: solta o que a consulta aberta ainda prende no servidor
    procedure Release(ANative: TSQLConnection; ACursor: TSQLCursor); virtual;
    // A barra invertida protege uma aspa dentro do texto
    function BackslashEscapes: Boolean; virtual;
    // O que vai no fim de um SELECT para segurar o registro até o Commit
    function LockClause: String; virtual;
    function Translate(ANative: TSQLConnection; E: Exception; const ASQL: String): EPcDatabaseError;
      virtual; abstract;
  end;

// O erro nas palavras de quem usa o programa
function PcExplain(AKind: TPcErrorKind): String;

// Se o servidor respondeu, mas não aceitou o usuário ou a senha
function PcPasswordRefused(E: EPcDatabaseError): Boolean;

// Diz se há outro comando depois do primeiro. O SQLdb só executaria o primeiro, sem avisar.
// ABackslash: a barra invertida protege uma aspa dentro do texto, como no MySQL.
function PcHasSecondCommand(const ASQL: String; ABackslash: Boolean = False): Boolean;

implementation

// O FPC esquece esta opção ao compilar as units do "uses": ela vem depois dele.
// Um método que outra classe ou um evento define nem sempre usa todos os parâmetros
{$WARN 5024 OFF}

function PcExplain(AKind: TPcErrorKind): String;
begin
  case AKind of
    ekConnection: Result := 'Não foi possível falar com o banco';
    ekSQL: Result := 'O banco não aceitou o comando';
    ekUniqueKey: Result := 'Já existe um registro com esse valor';
    ekForeignKey: Result := 'O registro depende de outro que não existe, ou outro depende dele';
    ekRequired: Result := 'Falta preencher um campo obrigatório';
    ekCheck: Result := 'O valor não passou em uma regra da tabela';
    ekBusy: Result := 'O registro ou o banco está em uso por outro programa';
    ekReadOnly: Result := 'O banco está aberto só para leitura';
    ekTransaction: Result := 'A transação falhou antes e precisa ser desfeita';
  else
    Result := 'Erro no banco';
  end;
end;

function PcPasswordRefused(E: EPcDatabaseError): Boolean;
begin
  // Ao conectar, o SQLdb nem sempre passa o código adiante, e só sobra o texto
  Result := (Copy(E.SQLState, 1, 2) = '28') or (E.NativeCode = 1045) or (E.NativeCode = 335544472)
    or (Pos('fe_sendauth', E.NativeMessage) > 0) or (Pos('using password: NO', E.NativeMessage) > 0);
end;

// O corpo de um gatilho, procedimento ou bloco tem vários ";" e é um comando só
function HasBody(const AStart: String): Boolean;
begin
  Result := (Pos('EXECUTE BLOCK', AStart) = 1)
    or (((Pos('CREATE ', AStart) = 1) or (Pos('RECREATE ', AStart) = 1) or (Pos('ALTER ', AStart) = 1))
      and ((Pos(' TRIGGER ', AStart) > 0) or (Pos(' PROCEDURE ', AStart) > 0)
        or (Pos(' FUNCTION ', AStart) > 0) or (Pos(' PACKAGE ', AStart) > 0)
        or (Pos(' EVENT ', AStart) > 0)));
end;

function PcHasSecondCommand(const ASQL: String; ABackslash: Boolean): Boolean;
var
  I, J, N: Integer;
  Ended: Boolean;
  Tag, Words: String;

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
      // As primeiras palavras dizem que tipo de comando é
      if Length(Words) < 60 then
        Words := Words + UpCase(ASQL[I]);
      if HasBody(Words) then
        Exit(False);
      case ASQL[I] of
        '''', '"', '`':
          begin
            J := I;
            Inc(I);
            while (I <= N) and (ASQL[I] <> ASQL[J]) do
              if ABackslash and (ASQL[I] = '\') and (ASQL[J] <> '`') then
                Inc(I, 2)
              else
                Inc(I);
            Inc(I);
          end;
        '$':
          begin
            // O texto entre $$ ou $nome$, do PostgreSQL
            J := I + 1;
            while (J <= N) and (ASQL[J] in ['A'..'Z', 'a'..'z', '0'..'9', '_']) do
              Inc(J);
            if (J <= N) and (ASQL[J] = '$') and not (ASQL[I + 1] in ['0'..'9']) then
            begin
              Tag := Copy(ASQL, I, J - I + 1);
              I := J + 1;
              SkipTo(Tag);
            end
            else
              Inc(I);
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
  ANativeCode: Integer; const ANativeMessage: String; const ASQL: String; const ASQLState: String);
begin
  inherited Create(AMessage);
  FKind := AKind;
  FNativeCode := ANativeCode;
  FNativeMessage := ANativeMessage;
  FSQL := ASQL;
  FSQLState := ASQLState;
end;

function EPcDatabaseError.Copy: EPcDatabaseError;
begin
  Result := EPcDatabaseError.Create(FKind, Message, FNativeCode, FNativeMessage, FSQL,
    FSQLState);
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

procedure TPcDriver.PrepareTransaction(ATransaction: TSQLTransaction);
begin
  ATransaction.Params.Clear;
end;

procedure TPcDriver.Opened(ANative: TSQLConnection);
begin
end;

function TPcDriver.OpenSQL: String;
begin
  Result := '';
end;

function TPcDriver.PingSQL: String;
begin
  Result := 'select 1';
end;

procedure TPcDriver.Release(ANative: TSQLConnection; ACursor: TSQLCursor);
begin
end;

function TPcDriver.BackslashEscapes: Boolean;
begin
  Result := False;
end;

function TPcDriver.LockClause: String;
begin
  Result := '';
end;

end.
