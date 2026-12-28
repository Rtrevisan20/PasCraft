unit PasCraftHostPackages;

{$mode objfpc}{$H+}

{
  Os pacotes que a pessoa instalou. A IDE escreve esta unit de novo ao compilar o processo,
  com uma chamada para cada unit que registra componentes. Esta versão é a sem pacotes.
}

interface

type
  TCallRegister = procedure(const APackage, AUnit: String; ARegister: TProcedure);

procedure RegisterPackages(ACall: TCallRegister);

implementation

procedure RegisterPackages(ACall: TCallRegister);
begin
end;

end.
