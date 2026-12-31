// O corpo de um conector que acompanha os comandos, igual nos quatro bancos. O FPC não aceita uma
// classe genérica que herde do próprio parâmetro. Quem inclui define CDTraced, o nome da classe.

procedure CDTraced.PrepareStatement(ACursor: TSQLCursor; ATransaction: TSQLTransaction; ASQL: String;
  AParams: TParams);
var
  Start: Int64;
begin
  FTrace.Prepared(ACursor, ASQL);
  Start := CDClock;
  try
    inherited PrepareStatement(ACursor, ATransaction, ASQL, AParams);
  except
    on E: Exception do
    begin
      FTrace.Executed(ACursor, nil, Start, -1, E.Message);
      raise;
    end;
  end;
end;

procedure CDTraced.UnPrepareStatement(ACursor: TSQLCursor);
begin
  FTrace.Unprepared(ACursor);
  inherited UnPrepareStatement(ACursor);
end;

procedure CDTraced.Execute(ACursor: TSQLCursor; ATransaction: TSQLTransaction; AParams: TParams);
var
  Rows, Start: Int64;
begin
  Start := CDClock;
  try
    inherited Execute(ACursor, ATransaction, AParams);
  except
    on E: Exception do
    begin
      FTrace.Executed(ACursor, AParams, Start, -1, E.Message);
      raise;
    end;
  end;
  Rows := -1;
  if Assigned(FTrace.OnCommand) and (ACursor.FStatementType in [stInsert, stUpdate, stDelete]) then
    Rows := RowsAffected(ACursor);
  FTrace.Executed(ACursor, AParams, Start, Rows, '');
end;

function CDTraced.Fetch(ACursor: TSQLCursor): Boolean;
var
  Start: Int64;
begin
  if not Assigned(FTrace.OnCommand) then
    Exit(inherited Fetch(ACursor));
  Start := CDClock;
  try
    Result := inherited Fetch(ACursor);
  except
    on E: Exception do
    begin
      FTrace.Fetched(ACursor, Start, False, E.Message);
      raise;
    end;
  end;
  FTrace.Fetched(ACursor, Start, Result, '');
end;
