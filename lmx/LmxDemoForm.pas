unit LmxDemoForm;

{$mode objfpc}{$H+}

interface

uses
  Classes, LmxControls, LmxWindow;

type
  TDemoForm = class(TLmxWindow)
    PanelCard: TLmxPanel;
    LabelName: TLmxLabel;
    EditName: TLmxEdit;
    ButtonOk: TLmxButton;
    LabelResult: TLmxLabel;
    procedure ButtonOkClick(ASender: TObject);
  end;

implementation

{$R *.lfm}

procedure TDemoForm.ButtonOkClick(ASender: TObject);
begin
  LabelResult.Caption := 'Olá, ' + EditName.Text + '!';
end;

initialization
  RegisterClasses([TLmxPanel, TLmxLabel, TLmxEdit, TLmxButton]);
end.
