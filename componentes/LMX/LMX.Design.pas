unit LMX.Design;

{$mode objfpc}{$H+}

{ O que o designer do PasCraft pede a um controle. A mesma declaração está em
  host/PasCraftHostForeign.pas: mude as duas juntas, com um GUID novo }

interface

uses
  Classes;

type
  IPasCraftDesigned = interface
    ['{7E2A9D34-51C6-4B0F-8D1B-6A3F0C5E7B12}']
    procedure GetDesignBounds(out ALeft, ATop, AWidth, AHeight: Integer);
    procedure SetDesignBounds(ALeft, ATop, AWidth, AHeight: Integer);
    function DesignParent: TComponent;
    function AddDesignChild(AChild: TComponent): Boolean;
    function AcceptsDesignChildren: Boolean;
    procedure LeaveDesignParent;
    procedure DesignArrange(AWidth, AHeight: Integer);
    function DesignIndex: Integer;
    function DesignSiblings: Integer;
    procedure SetDesignIndex(AIndex: Integer);
    procedure DesignPaint(ABits: Pointer; AWidth, AHeight: Integer; AFont: TPersistent);
  end;

implementation

end.
