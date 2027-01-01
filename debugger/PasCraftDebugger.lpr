program PasCraftDebugger;

{$mode objfpc}{$H+}

{
  Processo de depuração do PasCraft, sobre o FpDebug do Lazarus.

  Cada linha da entrada é um comando em JSON e cada linha da saída é um evento. O Windows só
  entrega os eventos de um programa à thread que o abriu: a principal cuida do programa, e
  outra lê a entrada. Fechar este processo encerra também o programa.
}

uses
  {$IFDEF UNIX}cthreads,{$ENDIF} LazUTF8, PasCraftDebuggerMain;

begin
  RunDebugger;
end.
