program LmxDemo;

{$mode objfpc}{$H+}
{$apptype gui}
{$R LmxDemo.rc}

{ A janela do protótipo: sem LCL }

uses
  LmxForms, LmxDemoForm;

var
  Form: TDemoForm;

begin
  Application.Initialize;
  Application.CreateForm(TDemoForm, Form);
  Application.Run;
end.
