unit CraftDAC.Driver;

{$mode objfpc}{$H+}

{
  Model: o que muda de um banco para outro.

  Os componentes só conhecem TCDDriver. Hoje cada driver usa um conector do SQLdb, que vem com o
  Free Pascal; se um banco precisar de mais, troca-se só o driver dele.

  Nada aqui depende da LCL.
}

interface

uses
  // No Linux, a conversão dos textos com acento, sem depender de bibliotecas do sistema
  {$IFDEF UNIX}fpwidestring, cp1252, {$ENDIF}Classes, SysUtils, DB, sqldb, CraftDAC.Trace;

type
  /// <summary>O tipo de um erro do banco, o mesmo em todos os bancos.</summary>
  TCDErrorKind = (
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

  { ECDDatabaseError }

  /// <summary>Um erro do banco, com a mensagem em português e o tipo dele em Kind.</summary>
  ECDDatabaseError = class(EDatabaseError)
  private
    FKind: TCDErrorKind;
    FNativeCode: Integer;
    FNativeMessage: String;
    FSQL: String;
    FSQLState: String;
  public
    constructor Create(AKind: TCDErrorKind; const AMessage: String; ANativeCode: Integer = 0;
      const ANativeMessage: String = ''; const ASQL: String = ''; const ASQLState: String = '');
    // Para gerar o mesmo erro de novo, fora do lugar onde ele aconteceu
    function Copy: ECDDatabaseError; virtual;
    /// <summary>O tipo do erro, como ekUniqueKey ou ekConnection. É o mesmo em todos os
    /// bancos.</summary>
    property Kind: TCDErrorKind read FKind;
    /// <summary>O código do próprio banco. 0 quando o erro não veio dele.</summary>
    property NativeCode: Integer read FNativeCode;
    /// <summary>A mensagem do próprio banco, sem tradução.</summary>
    property NativeMessage: String read FNativeMessage;
    /// <summary>O comando que falhou, ou vazio.</summary>
    property SQL: String read FSQL;
    /// <summary>O código padronizado de 5 letras, nos bancos que têm.</summary>
    property SQLState: String read FSQLState;
  end;

  /// <summary>Um campo que outra pessoa mudou: Original é o que eu li, Mine o que quero gravar e
  /// Theirs o que está no banco.</summary>
  TCDFieldConflict = record
    FieldName: String;
    Original, Mine, Theirs: Variant;
  end;

  TCDFieldConflicts = array of TCDFieldConflict;

  { ECDConflictError }

  /// <summary>Outra pessoa mudou ou apagou o registro depois que ele foi lido.</summary>
  ECDConflictError = class(ECDDatabaseError)
  private
    FFields: TCDFieldConflicts;
    FRecordDeleted: Boolean;
  public
    constructor Create(const ATable: String; const AFields: TCDFieldConflicts;
      ARecordDeleted: Boolean);
    function Copy: ECDDatabaseError; override;
    /// <summary>Os campos que outra pessoa mudou.</summary>
    property Fields: TCDFieldConflicts read FFields;
    /// <summary>A outra pessoa apagou o registro.</summary>
    property RecordDeleted: Boolean read FRecordDeleted;
  end;

  TCDSettings = record
    DatabaseName, HostName, UserName, Password: String;
    Port: Integer;
  end;

  { TCDDriver }

  TCDDriver = class
  private
    FTrace: TCDTrace;
  public
    constructor Create;
    destructor Destroy; override;
    property Trace: TCDTrace read FTrace;
    function CreateNative(AOwner: TComponent): TSQLConnection; virtual; abstract;
    // Antes de abrir: acha a DLL, confere as opções e as passa ao conector.
    procedure Prepare(ANative: TSQLConnection; const ASettings: TCDSettings); virtual; abstract;
    procedure PrepareTransaction(ATransaction: TSQLTransaction); virtual;
    // Depois de abrir: confirma que há mesmo um banco do outro lado.
    procedure Opened(ANative: TSQLConnection); virtual;
    // O que executar logo depois de abrir, ou vazio
    function OpenSQL: String; virtual;
    // A consulta mais barata, para saber se o banco ainda responde
    function PingSQL: String; virtual;
    // Os registros já vieram todos: solta o que a consulta aberta ainda prende no servidor
    procedure Release(ANative: TSQLConnection; ACursor: TSQLCursor); virtual;
    // Executa o que o banco só aceita ou só obedece fora de uma transação. Falso: não é o caso.
    function RunOutside(ANative: TSQLConnection; const ASQL: String): Boolean; virtual;
    // A barra invertida protege uma aspa dentro do texto
    function BackslashEscapes: Boolean; virtual;
    // O que vai no fim de um SELECT para segurar o registro até o Commit
    function LockClause: String; virtual;
    function Translate(ANative: TSQLConnection; E: Exception; const ASQL: String): ECDDatabaseError;
      virtual; abstract;
  end;

/// <summary>O que um tipo de erro quer dizer, nas palavras de quem usa o programa.</summary>
function CDExplain(AKind: TCDErrorKind): String;

/// <summary>Se o servidor respondeu, mas não aceitou o usuário ou a senha.</summary>
function CDPasswordRefused(E: ECDDatabaseError): Boolean;

// Diz se há outro comando depois do primeiro. O SQLdb só executaria o primeiro, sem avisar.
// ABackslash: a barra invertida protege uma aspa dentro do texto, como no MySQL.
function CDHasSecondCommand(const ASQL: String; ABackslash: Boolean = False): Boolean;

// Se o comando começa com uma destas palavras, em maiúsculas e separadas por um espaço
function CDStartsWith(const ASQL: String; const AWords: array of String): Boolean;

type
  /// <summary>Um comando de um script, e a linha onde ele começa.</summary>
  TCDCommand = record
    SQL: String;
    Line: Integer;
  end;

  TCDCommands = array of TCDCommand;

/// <summary>Separa os comandos de um script. O corpo de um gatilho ou procedimento fica inteiro, e
/// vale trocar o fim de comando com DELIMITER, do MySQL, ou SET TERM, do Firebird.</summary>
/// <param name="ABackslash">a barra invertida protege uma aspa dentro do texto, como no
/// MySQL</param>
function CDSplitScript(const ASQL: String; ABackslash: Boolean = False): TCDCommands;

implementation

// O FPC esquece esta opção ao compilar as units do "uses": ela vem depois dele.
// Um método que outra classe ou um evento define nem sempre usa todos os parâmetros
{$WARN 5024 OFF}

function CDExplain(AKind: TCDErrorKind): String;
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

function CDPasswordRefused(E: ECDDatabaseError): Boolean;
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

// Passa do texto, nome ou comentário que começa em I. Falso se não há um ali.
function SkipQuoted(const ASQL: String; ABackslash: Boolean; var I: Integer;
  out AComment: Boolean): Boolean;
var
  J, N: Integer;
  Escapes: Boolean;

  procedure SkipTo(const AEnd: String);
  begin
    while (I <= N) and not ((ASQL[I] = AEnd[1]) and (Copy(ASQL, I, Length(AEnd)) = AEnd)) do
      Inc(I);
    Inc(I, Length(AEnd));
  end;

begin
  Result := True;
  AComment := False;
  N := Length(ASQL);
  case ASQL[I] of
    '-', '/', '#':
      if (Copy(ASQL, I, 2) = '--') or (ABackslash and (ASQL[I] = '#')) then
      begin
        AComment := True;
        SkipTo(#10);
      end
      else if Copy(ASQL, I, 2) = '/*' then
      begin
        // O MySQL executa o que está em /*! ... */
        AComment := not (ABackslash and (Copy(ASQL, I, 3) = '/*!'));
        Inc(I, 2);
        SkipTo('*/');
      end
      else
        Result := False;
    '''', '"', '`':
      begin
        J := I;
        // E'...', do PostgreSQL, também usa a barra
        Escapes := (ABackslash and (ASQL[I] <> '`'))
          or ((ASQL[I] = '''') and (I > 1) and (ASQL[I - 1] in ['E', 'e'])
            and ((I = 2) or not (ASQL[I - 2] in ['A'..'Z', 'a'..'z', '0'..'9', '_'])));
        Inc(I);
        while (I <= N) and (ASQL[I] <> ASQL[J]) do
          if Escapes and (ASQL[I] = '\') then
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
        Result := (J <= N) and (ASQL[J] = '$') and not (ASQL[I + 1] in ['0'..'9'])
          and ((I = 1) or not (ASQL[I - 1] in ['A'..'Z', 'a'..'z', '0'..'9', '_']));
        if Result then
        begin
          N := J - I + 1;
          J := I;
          Inc(I, N);
          N := Length(ASQL);
          SkipTo(Copy(ASQL, J, Pos('$', Copy(ASQL, J + 1, N)) + 1));
        end;
      end;
    '[':
      SkipTo(']');
  else
    Result := False;
  end;
end;

function CDStartsWith(const ASQL: String; const AWords: array of String): Boolean;
var
  I: Integer;
  Start, Word: String;
  Comment: Boolean;
begin
  I := 1;
  Start := '';
  while (I <= Length(ASQL)) and (Length(Start) < 60) do
    if ASQL[I] <= ' ' then
    begin
      if (Start <> '') and (Start[Length(Start)] <> ' ') then
        Start := Start + ' ';
      Inc(I);
    end
    else if SkipQuoted(ASQL, False, I, Comment) then
    begin
      if not Comment then
        Start := Start + '?';
    end
    else
    begin
      Start := Start + UpCase(ASQL[I]);
      Inc(I);
    end;
  for Word in AWords do
    if (Copy(Start, 1, Length(Word)) = Word) and ((Length(Start) = Length(Word))
      or not (Start[Length(Word) + 1] in ['A'..'Z', '0'..'9', '_', '$'])) then
      Exit(True);
  Result := False;
end;

function CDHasSecondCommand(const ASQL: String; ABackslash: Boolean): Boolean;
var
  I, N: Integer;
  Ended, Comment: Boolean;
  Words: String;
  First: Char;
begin
  Result := False;
  Ended := False;
  Words := '';
  N := Length(ASQL);
  I := 1;
  while I <= N do
  begin
    First := ASQL[I];
    if First <= ' ' then
    begin
      if (Words <> '') and (Words[Length(Words)] <> ' ') then
        Words := Words + ' ';
      Inc(I);
    end
    else if First = ';' then
    begin
      Ended := True;
      Inc(I);
    end
    else
    begin
      if SkipQuoted(ASQL, ABackslash, I, Comment) then
      begin
        if Comment then
          Continue;
      end
      else
        Inc(I);
      if Ended then
        Exit(True);
      // As primeiras palavras dizem que tipo de comando é
      if Length(Words) < 60 then
        Words := Words + UpCase(First);
      if HasBody(Words) then
        Exit(False);
    end;
  end;
end;

function CDSplitScript(const ASQL: String; ABackslash: Boolean): TCDCommands;
const
  Letters = ['A'..'Z', 'a'..'z', '0'..'9', '_', '$', #128..#255];
var
  I, J, N, Start, Finish, Counted, Lines, Count, Depth: Integer;
  Body, Began, Declares, Comment: Boolean;
  Terminator, Words, Word, Before: String;

  function LineAt(APosition: Integer): Integer;
  begin
    while Counted < APosition do
    begin
      if ASQL[Counted] = #10 then
        Inc(Lines);
      Inc(Counted);
    end;
    Result := Lines;
  end;

  procedure Clear;
  begin
    Start := 0;
    Finish := 0;
    Depth := 0;
    Body := False;
    Began := False;
    Declares := False;
    Words := '';
    Before := '';
  end;

  procedure Add;
  var
    Text: String;
  begin
    if Start = 0 then
      Exit;
    Text := Copy(ASQL, Start, Finish - Start);
    if SameText(Copy(Words, 1, 9), 'SET TERM ') then
    begin
      Text := Trim(Copy(Trim(Text), 10, MaxInt));
      if Text <> '' then
        Terminator := Text;
    end
    else
    begin
      if Count = Length(Result) then
        SetLength(Result, Count * 2 + 16);
      Result[Count].SQL := Text;
      Result[Count].Line := LineAt(Start);
      Inc(Count);
    end;
    Clear;
  end;

  // BEGIN e CASE abrem, END fecha. END IF, END LOOP e os outros fecham o que não foi contado.
  procedure Follow;
  begin
    if Word = 'DECLARE' then
      Declares := True
    else if (Word = 'BEGIN') or ((Word = 'CASE') and (Before <> 'END')) then
    begin
      Inc(Depth);
      Began := Began or (Word = 'BEGIN');
    end
    else if Word = 'END' then
      Dec(Depth)
    else if (Before = 'END') and ((Word = 'IF') or (Word = 'LOOP') or (Word = 'WHILE')
      or (Word = 'REPEAT') or (Word = 'FOR')) then
      Inc(Depth);
  end;

begin
  Result := nil;
  Terminator := ';';
  Count := 0;
  Counted := 1;
  Lines := 1;
  N := Length(ASQL);
  I := 1;
  Clear;
  while I <= N do
  begin
    if ASQL[I] <= ' ' then
    begin
      if (Words <> '') and (Words[Length(Words)] <> ' ') and (Length(Words) < 60) then
        Words := Words + ' ';
      Inc(I);
      Continue;
    end;
    if (ASQL[I] = Terminator[1]) and (Copy(ASQL, I, Length(Terminator)) = Terminator)
      // Em um corpo, o ";" só termina o comando depois do último END
      and not (Body and (Terminator = ';') and ((Depth > 0) or (Declares and not Began))) then
    begin
      Inc(I, Length(Terminator));
      Add;
      Continue;
    end;
    J := I;
    if (Start = 0) and (ASQL[I] = '\') then
    begin
      // Um comando do psql, que ocupa a linha inteira
      while (I <= N) and not (ASQL[I] in [#10, #13]) do
        Inc(I);
      Start := J;
      Finish := I;
      Add;
      Continue;
    end;
    if SkipQuoted(ASQL, ABackslash, I, Comment) then
    begin
      if I > N + 1 then
        I := N + 1;
      if Comment then
        Continue;
      if Length(Words) < 60 then
        Words := Words + ASQL[J];
      Before := '';
    end
    else if ASQL[I] in Letters then
    begin
      repeat
        Inc(I);
      until (I > N) or not (ASQL[I] in Letters)
        or ((ASQL[I] = Terminator[1]) and (Copy(ASQL, I, Length(Terminator)) = Terminator));
      Word := UpperCase(Copy(ASQL, J, I - J));
      if (Start = 0) and (Word = 'DELIMITER') then
      begin
        // Vale a linha inteira, sem fim de comando
        J := I;
        while (I <= N) and not (ASQL[I] in [#10, #13]) do
          Inc(I);
        Word := Trim(Copy(ASQL, J, I - J));
        if Word <> '' then
          Terminator := Word;
        Clear;
        Continue;
      end;
      if Length(Words) < 60 then
      begin
        Words := Words + Word;
        Body := Body or HasBody(Words + ' ');
      end;
      if Body then
        Follow;
      Before := Word;
    end
    else
    begin
      Inc(I);
      if Length(Words) < 60 then
        Words := Words + ASQL[J];
      Before := '';
    end;
    if Start = 0 then
      Start := J;
    Finish := I;
  end;
  Add;
  SetLength(Result, Count);
end;

{ ECDDatabaseError }

constructor ECDDatabaseError.Create(AKind: TCDErrorKind; const AMessage: String;
  ANativeCode: Integer; const ANativeMessage: String; const ASQL: String; const ASQLState: String);
begin
  inherited Create(AMessage);
  FKind := AKind;
  FNativeCode := ANativeCode;
  FNativeMessage := ANativeMessage;
  FSQL := ASQL;
  FSQLState := ASQLState;
end;

function ECDDatabaseError.Copy: ECDDatabaseError;
begin
  Result := ECDDatabaseError.Create(FKind, Message, FNativeCode, FNativeMessage, FSQL,
    FSQLState);
end;

{ ECDConflictError }

function ECDConflictError.Copy: ECDDatabaseError;
begin
  Result := ECDConflictError.Create('', FFields, FRecordDeleted);
  Result.Message := Message;
end;

constructor ECDConflictError.Create(const ATable: String; const AFields: TCDFieldConflicts;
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

{ TCDDriver }

constructor TCDDriver.Create;
begin
  inherited Create;
  FTrace := TCDTrace.Create;
end;

destructor TCDDriver.Destroy;
begin
  FTrace.Free;
  inherited Destroy;
end;

procedure TCDDriver.PrepareTransaction(ATransaction: TSQLTransaction);
begin
  ATransaction.Params.Clear;
end;

procedure TCDDriver.Opened(ANative: TSQLConnection);
begin
end;

function TCDDriver.OpenSQL: String;
begin
  Result := '';
end;

function TCDDriver.PingSQL: String;
begin
  Result := 'select 1';
end;

procedure TCDDriver.Release(ANative: TSQLConnection; ACursor: TSQLCursor);
begin
end;

function TCDDriver.RunOutside(ANative: TSQLConnection; const ASQL: String): Boolean;
begin
  Result := False;
end;

function TCDDriver.BackslashEscapes: Boolean;
begin
  Result := False;
end;

function TCDDriver.LockClause: String;
begin
  Result := '';
end;

{$IFDEF UNIX}
initialization
  // Os textos dos bancos vêm em UTF-8, mesmo com o sistema sem língua escolhida
  SetMultiByteConversionCodePage(CP_UTF8);
{$ENDIF}
end.
