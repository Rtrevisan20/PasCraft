//! Model: onde fica cada painel em volta do editor.
//!
//! O editor sempre existe, no centro. Em volta há cinco regiões fixas, cada uma com grupos de
//! painéis, e um grupo com mais de um painel vira abas. Um painel fechado, ou que agora não tem o que
//! mostrar, continua no grupo dele: ao voltar, aparece no mesmo lugar.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Panel {
    Project,
    Structure,
    Inspector,
    Palette,
    Messages,
    Search,
    /// Até a versão 0.1 as três partes da depuração eram um painel só.
    #[serde(alias = "Debug")]
    Variables,
    Stack,
    Watches,
}

impl Panel {
    pub const ALL: [Self; 9] = [
        Self::Project,
        Self::Structure,
        Self::Inspector,
        Self::Palette,
        Self::Messages,
        Self::Search,
        Self::Variables,
        Self::Stack,
        Self::Watches,
    ];
    /// Os que só servem para depurar.
    pub const DEBUG: [Self; 3] = [Self::Variables, Self::Stack, Self::Watches];

    pub fn title(self) -> &'static str {
        match self {
            Self::Project => "Projeto",
            Self::Structure => "Estrutura",
            Self::Inspector => "Inspetor",
            Self::Palette => "Componentes",
            Self::Messages => "Mensagens",
            Self::Search => "Resultados",
            Self::Variables => "Variáveis locais",
            Self::Stack => "Pilha de chamadas",
            Self::Watches => "Expressões",
        }
    }

    /// Quando ele aparece, para os que não ficam sempre na tela.
    pub fn when(self) -> &'static str {
        match self {
            Self::Project => "",
            Self::Structure | Self::Inspector | Self::Palette => "Aparece com um formulário aberto",
            Self::Messages => "Aparece quando há mensagens",
            Self::Search => "Aparece depois de procurar no projeto",
            Self::Variables | Self::Stack | Self::Watches => "Aparece ao depurar",
        }
    }

    /// Largura e altura de quem nunca mudou o tamanho.
    fn usual_size(self) -> (f32, f32) {
        match self {
            Self::Project => (200.0, 200.0),
            Self::Structure => (240.0, 240.0),
            Self::Inspector => (300.0, 260.0),
            Self::Palette => (200.0, 200.0),
            Self::Messages => (300.0, 130.0),
            Self::Search => (340.0, 200.0),
            Self::Variables | Self::Stack | Self::Watches => (340.0, 240.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Region {
    Left,
    Right,
    /// Em cima de tudo.
    Top,
    /// Embaixo do editor, entre as laterais.
    Below,
    /// Embaixo de tudo.
    Bottom,
}

impl Region {
    pub const ALL: [Self; 5] = [Self::Left, Self::Right, Self::Top, Self::Below, Self::Bottom];

    /// Nas laterais os grupos ficam um embaixo do outro; nas outras, lado a lado.
    pub fn is_side(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub region: Region,
    pub panels: Vec<Panel>,
    pub active: Panel,
    /// A parte da região que fica com ele, comparada com a dos outros.
    pub weight: f32,
    /// Na borda da janela só ficam as abas dele; o clique abre o painel por cima do editor.
    #[serde(default)]
    pub hidden: bool,
    /// Fora da janela principal, em uma só dele.
    #[serde(default)]
    pub float: Option<Float>,
}

impl Group {
    fn new(region: Region, panels: &[Panel], weight: f32) -> Self {
        let (panels, active) = (panels.to_vec(), panels[0]);
        Self { region, panels, active, weight, hidden: false, float: None }
    }
}

/// Uma janela solta.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Float {
    pub id: u32,
    pub frame: Frame,
    /// Com quem ele dividia as abas, para voltar ao mesmo lugar.
    beside: Option<Panel>,
}

/// O canto é em pixels, contando todos os monitores; o tamanho segue a escala do monitor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Frame {
    pub const SMALLEST: (f32, f32) = (180.0, 100.0);
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct State {
    panel: Panel,
    width: f32,
    height: f32,
    closed: bool,
}

/// Os layouts guardados. Cada um fica como a pessoa o deixou.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Desk {
    #[default]
    Edit,
    Debug,
}

impl Desk {
    pub const ALL: [Self; 2] = [Self::Edit, Self::Debug];

    pub fn title(self) -> &'static str {
        match self {
            Self::Edit => "Edição",
            Self::Debug => "Depuração",
        }
    }
}

/// A ordem dos grupos é a da tela, dentro de cada região.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub groups: Vec<Group>,
    states: Vec<State>,
}

impl Default for Layout {
    fn default() -> Self {
        let states = Panel::ALL.map(|panel| {
            let (width, height) = panel.usual_size();
            State { panel, width, height, closed: false }
        });
        Self {
            groups: vec![
                Group::new(Region::Left, &[Panel::Project, Panel::Structure], 0.38),
                Group::new(Region::Left, &[Panel::Inspector], 0.62),
                Group::new(
                    Region::Right,
                    &[Panel::Palette, Panel::Variables, Panel::Stack, Panel::Watches],
                    1.0,
                ),
                Group::new(Region::Below, &[Panel::Messages, Panel::Search], 1.0),
            ],
            states: states.to_vec(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Place {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Place {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

    /// Uma parte dele, de 0 a 1, na horizontal ou na vertical.
    fn part(&self, across: bool, from: f32, to: f32) -> Self {
        let mut part = *self;
        if across {
            part.left = self.left + self.width() * from;
            part.right = self.left + self.width() * to;
        } else {
            part.top = self.top + self.height() * from;
            part.bottom = self.top + self.height() * to;
        }
        part
    }
}

/// Uma divisão que a pessoa arrasta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Split {
    /// Entre a região e o centro.
    Region(Region),
    /// Entre dois grupos da mesma região, pela posição em `groups`.
    Groups(usize, usize),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Arranged {
    pub area: Place,
    pub center: Place,
    /// A posição em `groups` e o lugar de cada um que está na tela.
    pub groups: Vec<(usize, Place)>,
    /// O lugar é a linha da divisão, sem espessura.
    pub splits: Vec<(Split, Place)>,
    /// As faixas nas bordas, com os grupos ocultos de cada uma.
    pub strips: Vec<(Region, Place, Vec<usize>)>,
}

/// Onde soltar um painel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// Junto com os deste grupo, em abas.
    Tabs(usize),
    /// Em um grupo novo, antes ou depois deste.
    Beside(usize, bool),
    /// No fim desta região.
    Region(Region),
}

const CENTER: (f32, f32) = (260.0, 140.0);
const SMALLEST: (f32, f32) = (120.0, 60.0);
/// Perto da borda de baixo, o painel vai para baixo de tudo.
const EDGE: f32 = 28.0;
/// O título do painel, com a margem do cartão.
const TITLE: f32 = 34.0;
/// A espessura da faixa de abas na borda.
const STRIP: f32 = 28.0;

impl Layout {
    /// Um arquivo de outra versão, ou mexido à mão, não pode sumir com um painel.
    pub fn fix(&mut self) {
        let usual = Self::default();
        let (mut seen, mut ids) = (Vec::new(), Vec::new());
        for group in &mut self.groups {
            group.panels.retain(|p| !seen.contains(p) && {
                seen.push(*p);
                true
            });
            if !(group.weight.is_finite() && group.weight > 0.01) {
                group.weight = 1.0;
            }
            group.float = group.float.filter(|f| f.frame.x.is_finite() && f.frame.y.is_finite());
            if let Some(float) = &mut group.float {
                let Frame { width, height, .. } = &mut float.frame;
                for (size, least) in [(width, Frame::SMALLEST.0), (height, Frame::SMALLEST.1)] {
                    *size = if size.is_finite() { size.clamp(least, 8000.0) } else { least * 2.0 };
                }
                // Duas janelas com o mesmo número seriam uma só
                while ids.contains(&float.id) {
                    float.id += 1;
                }
                ids.push(float.id);
            }
        }
        for group in &usual.groups {
            for panel in group.panels.iter().filter(|p| !seen.contains(p)) {
                // Um painel novo nesta versão entra onde a pessoa deixou os vizinhos dele
                let near = |g: &&mut Group| g.panels.iter().any(|p| group.panels.contains(p));
                if let Some(near) = self.groups.iter_mut().find(near) {
                    near.panels.push(*panel);
                    continue;
                }
                self.groups.push(Group { panels: vec![*panel], active: *panel, ..group.clone() });
            }
        }
        self.clean();
        let old = std::mem::replace(&mut self.states, usual.states);
        for state in &mut self.states {
            let Some(old) = old.iter().find(|o| o.panel == state.panel) else { continue };
            state.closed = old.closed;
            for (new, old) in [(&mut state.width, old.width), (&mut state.height, old.height)] {
                if old.is_finite() {
                    *new = old.clamp(SMALLEST.1, 4000.0);
                }
            }
        }
    }

    /// O de depuração, como no Delphi: à esquerda o que se acompanha, uma parte embaixo da outra; à
    /// direita o projeto. Os painéis de montar o formulário ficam só com a aba, na borda.
    pub fn debugging() -> Self {
        let tools = [Panel::Inspector, Panel::Structure, Panel::Palette];
        Self {
            groups: vec![
                Group::new(Region::Left, &[Panel::Variables], 0.46),
                Group::new(Region::Left, &[Panel::Stack], 0.27),
                Group::new(Region::Left, &[Panel::Watches], 0.27),
                Group::new(Region::Right, &[Panel::Project], 1.0),
                Group { hidden: true, ..Group::new(Region::Right, &tools, 1.0) },
                Group::new(Region::Below, &[Panel::Messages, Panel::Search], 1.0),
            ],
            ..Self::default()
        }
    }

    fn clean(&mut self) {
        self.groups.retain(|g| !g.panels.is_empty());
        for group in &mut self.groups {
            if !group.panels.contains(&group.active) {
                group.active = group.panels[0];
            }
        }
    }

    pub fn is_closed(&self, panel: Panel) -> bool {
        self.states.iter().any(|s| s.panel == panel && s.closed)
    }

    pub fn close(&mut self, panel: Panel) {
        self.states.iter_mut().filter(|s| s.panel == panel).for_each(|s| s.closed = true);
    }

    /// Abre onde ele estava, na frente das outras abas.
    pub fn open(&mut self, panel: Panel) {
        self.states.iter_mut().filter(|s| s.panel == panel).for_each(|s| s.closed = false);
        if let Some(group) = self.groups.iter_mut().find(|g| g.panels.contains(&panel)) {
            group.active = panel;
        }
    }

    fn group_of(&self, panel: Panel) -> Option<usize> {
        self.groups.iter().position(|g| g.panels.contains(&panel))
    }

    /// Só a aba dele aparece, em uma borda.
    pub fn is_hidden(&self, panel: Panel) -> bool {
        self.group_of(panel).is_some_and(|g| self.groups[g].hidden)
    }

    /// Esconde na borda, ou volta a fixar, o painel e os que dividem as abas com ele.
    pub fn hide(&mut self, panel: Panel, hidden: bool) {
        if let Some(group) = self.group_of(panel) {
            self.groups[group].hidden = hidden;
            self.groups[group].active = panel;
        }
    }

    pub fn is_floating(&self, panel: Panel) -> bool {
        self.group_of(panel).is_some_and(|g| self.groups[g].float.is_some())
    }

    /// Leva o painel para uma janela só dele.
    pub fn float(&mut self, panel: Panel, frame: Frame) {
        let Some(at) = self.group_of(panel) else { return };
        let id = self.groups.iter().filter_map(|g| g.float).map(|f| f.id + 1).max().unwrap_or(0);
        let group = &mut self.groups[at];
        if group.panels.len() == 1 {
            let old = group.float;
            group.float = Some(Float { id: old.map_or(id, |f| f.id), frame, beside: old.and_then(|f| f.beside) });
            group.hidden = false;
        } else {
            group.panels.retain(|p| *p != panel);
            let beside = group.float.map_or(Some(group.panels[0]), |f| f.beside);
            let float = Some(Float { id, frame, beside });
            let new = Group { region: group.region, panels: vec![panel], active: panel, weight: group.weight, hidden: false, float };
            self.groups.insert(at + 1, new);
        }
        self.clean();
        self.open(panel);
    }

    /// Volta para a janela principal, com os que dividem as abas com ele.
    pub fn dock(&mut self, panel: Panel) {
        let Some(at) = self.group_of(panel) else { return };
        let Some(float) = self.groups[at].float.take() else { return };
        let home = float.beside.and_then(|p| self.group_of(p)).filter(|g| *g != at);
        if let Some(home) = home.filter(|g| self.groups[*g].float.is_none()) {
            let panels = std::mem::take(&mut self.groups[at].panels);
            self.groups[home].panels.extend(panels);
        }
        self.clean();
        self.open(panel);
    }

    /// Onde a janela solta ficou depois que a pessoa mexeu nela.
    pub fn set_frame(&mut self, id: u32, frame: Frame) {
        self.groups.iter_mut().filter_map(|g| g.float.as_mut()).filter(|f| f.id == id).for_each(|f| f.frame = frame);
    }

    /// Leva a aba para o lugar de outra do mesmo grupo.
    pub fn reorder(&mut self, panel: Panel, place_of: Panel) {
        let Some(group) = self.group_of(panel) else { return };
        let panels = &mut self.groups[group].panels;
        let place = |p| panels.iter().position(|other| *other == p);
        if let Some((from, to)) = place(panel).zip(place(place_of)) {
            panels.remove(from);
            panels.insert(to, panel);
        }
    }

    /// Os que aparecem neste grupo. `ready`: os que têm o que mostrar agora.
    pub fn shown(&self, group: usize, ready: &[Panel]) -> Vec<Panel> {
        let panels = self.groups[group].panels.iter().copied();
        panels.filter(|p| ready.contains(p) && !self.is_closed(*p)).collect()
    }

    /// O que está na frente.
    pub fn front(&self, group: usize, ready: &[Panel]) -> Option<Panel> {
        let shown = self.shown(group, ready);
        let active = self.groups[group].active;
        if shown.contains(&active) { Some(active) } else { shown.first().copied() }
    }

    fn visible(&self, region: Region, ready: &[Panel]) -> Vec<usize> {
        let all = self.groups.iter().enumerate().filter(|(_, g)| g.region == region && !g.hidden && g.float.is_none());
        all.map(|(index, _)| index).filter(|i| !self.shown(*i, ready).is_empty()).collect()
    }

    fn size_of(&self, panel: Panel, side: bool) -> f32 {
        let state = self.states.iter().find(|s| s.panel == panel);
        state.map_or(200.0, |s| if side { s.width } else { s.height })
    }

    /// A do maior painel, mesmo atrás de outra aba: trocar de aba não mexe no resto da janela.
    fn region_size(&self, region: Region, ready: &[Panel]) -> f32 {
        let groups = self.visible(region, ready).into_iter();
        groups.flat_map(|g| self.shown(g, ready)).map(|p| self.size_of(p, region.is_side())).fold(0.0, f32::max)
    }

    /// Tira da janela as faixas das bordas que têm algum grupo oculto.
    fn strips(&self, area: &mut Place, ready: &[Panel]) -> Vec<(Region, Place, Vec<usize>)> {
        let mut strips = Vec::new();
        for region in [Region::Top, Region::Bottom, Region::Left, Region::Right] {
            // Os dois de baixo dividem a mesma borda
            let here = |g: &Group| g.region == region || region == Region::Bottom && g.region == Region::Below;
            let groups = self.groups.iter().enumerate().filter(|(_, g)| g.hidden && g.float.is_none() && here(g));
            let groups: Vec<_> = groups.map(|(i, _)| i).filter(|i| !self.shown(*i, ready).is_empty()).collect();
            if groups.is_empty() {
                continue;
            }
            let mut place = *area;
            match region {
                Region::Left => (area.left, place.right) = (area.left + STRIP, area.left + STRIP),
                Region::Right => (area.right, place.left) = (area.right - STRIP, area.right - STRIP),
                Region::Top => (area.top, place.bottom) = (area.top + STRIP, area.top + STRIP),
                _ => (area.bottom, place.top) = (area.bottom - STRIP, area.bottom - STRIP),
            }
            strips.push((region, place, groups));
        }
        strips
    }

    /// Onde um painel oculto abre, e a divisão que muda o tamanho dele.
    pub fn over(&self, panel: Panel, now: &Arranged) -> Option<(Place, Place)> {
        let region = self.groups[self.group_of(panel)?].region;
        let size = self.size_of(panel, region.is_side());
        let mut place = now.area;
        let (width, height) = (size.min(place.width() * 0.9), size.min(place.height() * 0.9));
        match region {
            Region::Left => place.right = place.left + width,
            Region::Right => place.left = place.right - width,
            Region::Top => place.bottom = place.top + height,
            Region::Below | Region::Bottom => place.top = place.bottom - height,
        }
        let mut line = place;
        match region {
            Region::Left => line.left = place.right,
            Region::Right => line.right = place.left,
            Region::Top => line.top = place.bottom,
            Region::Below | Region::Bottom => line.bottom = place.top,
        }
        Some((place, line))
    }

    /// Leva até o mouse a divisão de um painel aberto por cima do editor.
    pub fn resize_over(&mut self, panel: Panel, x: f32, y: f32, now: &Arranged) {
        let Some(group) = self.group_of(panel) else { return };
        let (area, region) = (now.area, self.groups[group].region);
        let size = match region {
            Region::Left => x - area.left,
            Region::Right => area.right - x,
            Region::Top => y - area.top,
            Region::Below | Region::Bottom => area.bottom - y,
        };
        let Some(state) = self.states.iter_mut().find(|s| s.panel == panel) else { return };
        if region.is_side() {
            state.width = size.clamp(SMALLEST.0, (area.width() * 0.9).max(SMALLEST.0));
        } else {
            state.height = size.clamp(SMALLEST.1, (area.height() * 0.9).max(SMALLEST.1));
        }
    }

    pub fn arrange(&self, mut area: Place, ready: &[Panel]) -> Arranged {
        let strips = self.strips(&mut area, ready);
        let mut result = Arranged { area, center: area, strips, ..Arranged::default() };
        let [left, right, top, below, bottom] = Region::ALL.map(|r| self.region_size(r, ready));
        // Em uma janela pequena todos encolhem, e o editor não some
        let fit = |total: f32, room: f32| if total > room { (room / total).max(0.0) } else { 1.0 };
        let across = fit(left + right, area.width() - CENTER.0);
        let down = fit(top + below + bottom, area.height() - CENTER.1);
        let center = &mut result.center;
        let mut places = Vec::new();
        // Os de cima e de baixo de tudo primeiro: eles passam por cima das laterais
        for (region, size) in [
            (Region::Top, top * down),
            (Region::Bottom, bottom * down),
            (Region::Left, left * across),
            (Region::Right, right * across),
            (Region::Below, below * down),
        ] {
            if size <= 0.0 {
                continue;
            }
            let (mut place, mut line) = (*center, *center);
            match region {
                Region::Top => {
                    center.top += size;
                    place.bottom = center.top;
                    (line.top, line.bottom) = (center.top, center.top);
                }
                Region::Bottom | Region::Below => {
                    center.bottom -= size;
                    place.top = center.bottom;
                    (line.top, line.bottom) = (center.bottom, center.bottom);
                }
                Region::Left => {
                    center.left += size;
                    place.right = center.left;
                    (line.left, line.right) = (center.left, center.left);
                }
                Region::Right => {
                    center.right -= size;
                    place.left = center.right;
                    (line.left, line.right) = (center.right, center.right);
                }
            }
            result.splits.push((Split::Region(region), line));
            places.push((region, place));
        }
        for (region, place) in places {
            let groups = self.visible(region, ready);
            let total: f32 = groups.iter().map(|g| self.groups[*g].weight).sum();
            let mut from = 0.0;
            for (index, group) in groups.iter().enumerate() {
                let to = if index + 1 == groups.len() { 1.0 } else { from + self.groups[*group].weight / total };
                let part = place.part(!region.is_side(), from, to);
                result.groups.push((*group, part));
                if let Some(next) = groups.get(index + 1) {
                    let line = place.part(!region.is_side(), to, to);
                    result.splits.push((Split::Groups(*group, *next), line));
                }
                from = to;
            }
        }
        result
    }

    /// Leva uma divisão até o mouse.
    pub fn resize(&mut self, split: Split, x: f32, y: f32, now: &Arranged, ready: &[Panel]) {
        match split {
            Split::Region(region) => {
                let places = now.groups.iter().filter(|(g, _)| self.groups[*g].region == region);
                let Some(place) = places.map(|(_, place)| *place).next() else { return };
                let side = region.is_side();
                let size = match region {
                    Region::Left => x - place.left,
                    Region::Right => place.right - x,
                    Region::Top => y - place.top,
                    Region::Below | Region::Bottom => place.bottom - y,
                };
                let (room, center) = if side {
                    (now.center.width() + place.width(), CENTER.0)
                } else {
                    (now.center.height() + place.height(), CENTER.1)
                };
                let least = if side { SMALLEST.0 } else { SMALLEST.1 };
                let size = size.clamp(least, (room - center).max(least));
                let old = self.region_size(region, ready);
                let shown: Vec<_> =
                    self.visible(region, ready).iter().flat_map(|g| self.shown(*g, ready)).collect();
                for state in self.states.iter_mut().filter(|s| shown.contains(&s.panel)) {
                    let value = if side { &mut state.width } else { &mut state.height };
                    // Os menores guardam o tamanho deles, para quando ficarem sozinhos
                    *value = if *value >= old { size } else { value.min(size) };
                }
            }
            Split::Groups(first, second) => {
                let place = |group| now.groups.iter().find(|(g, _)| *g == group).map(|(_, place)| *place);
                let Some((a, b)) = place(first).zip(place(second)) else { return };
                let (from, to, at, least) = if self.groups[first].region.is_side() {
                    (a.top, b.bottom, y, SMALLEST.1)
                } else {
                    (a.left, b.right, x, SMALLEST.0)
                };
                let least = (least / (to - from).max(1.0)).min(0.5);
                let part = ((at - from) / (to - from).max(1.0)).clamp(least, 1.0 - least);
                let both = self.groups[first].weight + self.groups[second].weight;
                self.groups[first].weight = both * part;
                self.groups[second].weight = both * (1.0 - part);
            }
        }
    }

    /// Onde o painel cairia se fosse solto aqui, e o lugar para mostrar antes.
    pub fn target(&self, panel: Panel, x: f32, y: f32, now: &Arranged, ready: &[Panel]) -> Option<(Target, Place)> {
        if !now.area.contains(x, y) {
            return None;
        }
        let size = |side| self.size_of(panel, side);
        if y > now.area.bottom - EDGE && self.visible(Region::Bottom, ready).is_empty() {
            let mut place = now.area;
            place.top = (place.bottom - size(false)).max(place.top);
            return Some((Target::Region(Region::Bottom), place));
        }
        if let Some((group, place)) = now.groups.iter().find(|(_, place)| place.contains(x, y)) {
            let across = !self.groups[*group].region.is_side();
            let at = if across { (x - place.left) / place.width() } else { (y - place.top) / place.height() };
            let own = self.groups[*group].panels.contains(&panel);
            if own && self.shown(*group, ready).len() < 2 {
                return None; // já é o lugar dele
            }
            // Em cima do título é sempre para juntar, e o começo conta a partir dele
            let title = if across { 0.0 } else { TITLE / place.height() };
            return match at {
                _ if !own && at < title => Some((Target::Tabs(*group), *place)),
                _ if at < title + 0.2 => Some((Target::Beside(*group, true), place.part(across, 0.0, 0.5))),
                0.8.. => Some((Target::Beside(*group, false), place.part(across, 0.5, 1.0))),
                _ if own => None,
                _ => Some((Target::Tabs(*group), *place)),
            };
        }
        let center = now.center;
        let (h, v) = ((x - center.left) / center.width(), (y - center.top) / center.height());
        // A borda mais próxima, se estiver perto de alguma
        let (region, near) = [(Region::Left, h), (Region::Right, 1.0 - h), (Region::Top, v), (Region::Below, 1.0 - v)]
            .into_iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        if near > 0.25 {
            return None;
        }
        let last = self.visible(region, ready).last().copied();
        let last = last.and_then(|last| now.groups.iter().find(|(g, _)| *g == last));
        if let Some((group, place)) = last {
            if self.groups[*group].panels.contains(&panel) && self.shown(*group, ready).len() < 2 {
                return None;
            }
            return Some((Target::Beside(*group, false), place.part(!region.is_side(), 0.5, 1.0)));
        }
        let mut place = if region == Region::Top { now.area } else { center };
        match region {
            Region::Left => place.right = (place.left + size(true)).min(center.right),
            Region::Right => place.left = (place.right - size(true)).max(center.left),
            Region::Top => place.bottom = (place.top + size(false)).min(center.bottom),
            _ => place.top = (place.bottom - size(false)).max(center.top),
        }
        Some((Target::Region(region), place))
    }

    pub fn move_to(&mut self, panel: Panel, target: Target) {
        if let Target::Tabs(group) = target
            && self.groups.get(group).is_none_or(|g| g.panels.contains(&panel))
        {
            return;
        }
        // O grupo antigo só some no fim, para as posições não mudarem no meio
        for group in &mut self.groups {
            group.panels.retain(|p| *p != panel);
        }
        let mean = |region: Region, groups: &[Group]| {
            let weights: Vec<f32> = groups.iter().filter(|g| g.region == region && g.float.is_none()).map(|g| g.weight).collect();
            if weights.is_empty() { 1.0 } else { weights.iter().sum::<f32>() / weights.len() as f32 }
        };
        let new = |region, weight| Group { region, panels: vec![panel], active: panel, weight, hidden: false, float: None };
        match target {
            Target::Tabs(group) => self.groups[group].panels.push(panel),
            Target::Beside(group, before) => {
                // Os dois dividem o lugar que era de um, a não ser que ele fique vazio
                let old = &mut self.groups[group];
                if !old.panels.is_empty() {
                    old.weight /= 2.0;
                }
                let added = new(old.region, old.weight);
                self.groups.insert(group + usize::from(!before), added);
            }
            Target::Region(region) => self.groups.push(new(region, mean(region, &self.groups))),
        }
        self.clean();
        self.open(panel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Panel::*;

    const AREA: Place = Place { left: 0.0, top: 100.0, right: 1200.0, bottom: 800.0 };

    fn place(layout: &Layout, panel: Panel, ready: &[Panel]) -> Option<Place> {
        let now = layout.arrange(AREA, ready);
        now.groups.iter().find(|(g, _)| layout.front(*g, ready) == Some(panel)).map(|(_, place)| *place)
    }

    fn drop_at(layout: &mut Layout, panel: Panel, x: f32, y: f32, ready: &[Panel]) -> Option<Target> {
        let now = layout.arrange(AREA, ready);
        let (target, _) = layout.target(panel, x, y, &now, ready)?;
        layout.move_to(panel, target);
        Some(target)
    }

    #[test]
    fn starts_like_the_fixed_window() {
        let layout = Layout::default();
        let now = layout.arrange(AREA, &[Project]);
        assert_eq!(now.center, Place { left: 200.0, ..AREA });
        let form = [Project, Inspector, Palette, Messages];
        let now = layout.arrange(AREA, &form);
        assert_eq!(now.center, Place { left: 300.0, right: 1000.0, bottom: 670.0, ..AREA });
        assert_eq!(place(&layout, Messages, &form).unwrap().left, 300.0, "só embaixo do editor");
        assert_eq!(place(&layout, Project, &form).unwrap().bottom, 100.0 + 700.0 * 0.38);
    }

    #[test]
    fn moves_between_regions_and_tabs() {
        let ready = [Project, Inspector, Palette, Messages];
        let mut layout = Layout::default();
        // No meio de outro painel: abas
        assert_eq!(drop_at(&mut layout, Palette, 100.0, 550.0, &ready), Some(Target::Tabs(1)));
        assert_eq!(layout.groups[1].panels, [Inspector, Palette]);
        assert_eq!(place(&layout, Palette, &ready).unwrap().right, 300.0);
        assert_eq!(layout.arrange(AREA, &ready).center.right, 1200.0, "a região vazia não ocupa lugar");
        // Na borda do centro: a região vazia
        assert_eq!(drop_at(&mut layout, Palette, 1190.0, 400.0, &ready), Some(Target::Region(Region::Right)));
        assert_eq!(place(&layout, Palette, &ready).unwrap().left, 1000.0);
        // Embaixo de tudo
        assert_eq!(drop_at(&mut layout, Messages, 100.0, 795.0, &ready), Some(Target::Region(Region::Bottom)));
        assert_eq!(place(&layout, Messages, &ready).unwrap(), Place { top: 670.0, ..AREA });
        // Antes de outro, e no próprio lugar nada muda
        assert_eq!(drop_at(&mut layout, Inspector, 100.0, 150.0, &ready), Some(Target::Beside(0, true)));
        assert!(place(&layout, Inspector, &ready).unwrap().top < place(&layout, Project, &ready).unwrap().top);
        let before = layout.clone();
        assert_eq!(drop_at(&mut layout, Inspector, 100.0, 150.0, &ready), None);
        assert_eq!(drop_at(&mut layout, Inspector, 700.0, 380.0, &ready), None, "no meio do editor");
        assert_eq!(layout, before);
        // Todos continuam existindo, uma vez só
        let mut all: Vec<_> = layout.groups.iter().flat_map(|g| g.panels.clone()).collect();
        all.sort_by_key(|p| *p as usize);
        assert_eq!(all, Panel::ALL);
    }

    #[test]
    fn tabs_change_places() {
        let mut layout = Layout::default();
        layout.move_to(Inspector, Target::Tabs(0));
        layout.reorder(Project, Inspector);
        assert_eq!(layout.groups[0].panels, [Structure, Inspector, Project]);
        layout.reorder(Project, Structure);
        assert_eq!(layout.groups[0].panels, [Project, Structure, Inspector]);
        let before = layout.clone();
        layout.reorder(Project, Messages);
        assert_eq!(layout, before, "só dentro do mesmo grupo");
    }

    #[test]
    fn debugging_puts_what_to_watch_at_the_left() {
        let mut layout = Layout::debugging();
        let same = layout.clone();
        layout.fix();
        assert_eq!(layout, same, "nenhum painel falta");
        let now = layout.arrange(AREA, &[Project, Inspector, Variables, Stack, Watches, Messages]);
        let place = |panel: Panel| {
            let group = |(g, _): &&(usize, Place)| layout.groups[*g].panels.contains(&panel);
            now.groups.iter().find(group).map(|(_, place)| *place)
        };
        let (variables, stack) = (place(Variables).unwrap(), place(Stack).unwrap());
        assert!(variables.bottom <= stack.top && stack.bottom <= place(Watches).unwrap().top);
        assert!(variables.right <= now.center.left && now.center.right <= place(Project).unwrap().left);
        assert_eq!(place(Inspector), None);
    }

    /// Quem já usava o painel único de depuração não perde o resto do layout.
    #[test]
    fn reads_the_single_debug_panel() {
        let mut old = Layout::default();
        old.close(Project);
        old.groups[2].panels = vec![Palette, Variables];
        old.states.truncate(7);
        let text = serde_json::to_string(&old).unwrap().replace("\"Variables\"", "\"Debug\"");
        let mut layout: Layout = serde_json::from_str(&text).unwrap();
        layout.fix();
        assert!(layout.is_closed(Project));
        assert_eq!(layout.groups[2].panels, [Palette, Variables, Stack, Watches]);
    }

    #[test]
    fn floats_and_comes_back_to_its_tabs() {
        let ready = [Project, Structure, Inspector, Messages];
        let frame = Frame { x: -500.0, y: 40.0, width: 300.0, height: 400.0 };
        let mut layout = Layout::default();
        layout.float(Structure, frame);
        assert!(layout.is_floating(Structure) && !layout.is_floating(Project));
        assert_eq!(place(&layout, Structure, &ready), None, "não ocupa lugar na janela principal");
        // Sozinho no grupo, o grupo inteiro sai; de novo, só muda de lugar
        layout.float(Messages, frame);
        layout.float(Messages, Frame { x: 7.0, ..frame });
        let floats: Vec<_> = layout.groups.iter().filter_map(|g| g.float).collect();
        assert_eq!(floats.iter().map(|f| f.id).collect::<Vec<_>>(), [0, 1]);
        let text = serde_json::to_string(&layout).unwrap();
        let mut read: Layout = serde_json::from_str(&text).unwrap();
        read.fix();
        assert_eq!(read, layout, "fica guardado");
        // Mensagens divide o grupo com Resultados: sai sem ele, e volta para junto
        assert!(!layout.is_floating(Search));
        layout.dock(Messages);
        layout.dock(Structure);
        let mut usual = Layout::default();
        usual.groups[3].panels = vec![Search, Messages];
        usual.groups[0].active = Structure;
        assert_eq!(layout, usual);
        // Junto de outro que está solto, vira aba na janela dele
        layout.float(Structure, frame);
        let group = layout.group_of(Structure).unwrap();
        layout.move_to(Inspector, Target::Tabs(group));
        assert!(layout.is_floating(Inspector));
        // Um arquivo mexido à mão não cria duas janelas iguais nem uma sem tamanho
        layout.float(Messages, Frame { width: f32::NAN, ..frame });
        layout.groups.iter_mut().filter_map(|g| g.float.as_mut()).for_each(|f| f.id = 3);
        layout.fix();
        let floats: Vec<_> = layout.groups.iter().filter_map(|g| g.float).collect();
        assert!(floats[0].id != floats[1].id && floats.iter().all(|f| f.frame.width >= 180.0), "{floats:?}");
    }

    #[test]
    fn a_closed_panel_comes_back_to_its_place() {
        let ready = [Project, Messages, Search];
        let mut layout = Layout::default();
        layout.open(Search);
        let before = place(&layout, Search, &ready);
        layout.close(Search);
        assert_eq!(place(&layout, Search, &ready), None);
        assert!(place(&layout, Messages, &ready).is_some());
        layout.open(Search);
        assert_eq!(place(&layout, Search, &ready), before);
        layout.close(Project);
        assert_eq!(layout.arrange(AREA, &ready).center.left, 0.0);
    }

    #[test]
    fn hides_on_the_edge_and_opens_over_the_editor() {
        let ready = [Project, Inspector, Palette, Messages, Search];
        let mut layout = Layout::default();
        layout.hide(Palette, true);
        layout.hide(Search, true);
        let now = layout.arrange(AREA, &ready);
        assert_eq!(now.area, Place { right: 1200.0 - STRIP, bottom: 800.0 - STRIP, ..AREA });
        assert_eq!(now.center, Place { left: 300.0, ..now.area }, "só a faixa ocupa lugar");
        let strips: Vec<_> = now.strips.iter().map(|(region, _, groups)| (*region, groups.clone())).collect();
        assert_eq!(strips, [(Region::Bottom, vec![3]), (Region::Right, vec![2])]);
        let (place, _) = layout.over(Palette, &now).unwrap();
        assert_eq!((place.left, place.right), (now.area.right - 200.0, now.area.right));
        layout.resize_over(Palette, 700.0, 0.0, &now);
        assert_eq!(layout.over(Palette, &now).unwrap().0.left, 700.0);
        // Sem nada para mostrar, a faixa também some
        assert_eq!(layout.arrange(AREA, &[Project]).strips, []);
        // Solto em outro lugar, volta a ser fixo
        assert_eq!(drop_at(&mut layout, Palette, 100.0, 550.0, &ready), Some(Target::Tabs(1)));
        assert!(!layout.is_hidden(Palette) && layout.is_hidden(Messages));
        layout.hide(Messages, false);
        assert_eq!(layout.arrange(AREA, &ready).strips, []);
        assert_eq!(layout.front(2, &ready), None);
        assert!(place_of_messages(&layout, &ready));
    }

    fn place_of_messages(layout: &Layout, ready: &[Panel]) -> bool {
        place(layout, Messages, ready).is_some_and(|p| p.height() == 200.0)
    }

    #[test]
    fn resizes_regions_and_groups() {
        let mut layout = Layout::default();
        let form = [Project, Inspector];
        let now = layout.arrange(AREA, &form);
        layout.resize(Split::Region(Region::Left), 400.0, 0.0, &now, &form);
        assert_eq!(layout.arrange(AREA, &form).center.left, 400.0);
        assert_eq!(layout.arrange(AREA, &[Project]).center.left, 200.0, "sem o Inspetor, volta ao dele");
        layout.resize(Split::Region(Region::Left), 5000.0, 0.0, &now, &form);
        assert_eq!(layout.arrange(AREA, &form).center.width(), CENTER.0);
        let now = layout.arrange(AREA, &form);
        layout.resize(Split::Groups(0, 1), 0.0, 450.0, &now, &form);
        assert_eq!(place(&layout, Project, &form).unwrap().bottom.round(), 450.0);
        // Em uma janela pequena o editor continua
        let small = Place { left: 0.0, top: 0.0, right: 400.0, bottom: 300.0 };
        assert!(layout.arrange(small, &Panel::ALL).center.width() >= CENTER.0 - 0.1);
    }

    #[test]
    fn repairs_a_strange_file() {
        let mut layout = Layout::default();
        layout.groups.remove(1);
        layout.groups[0].panels = vec![Project, Project, Palette];
        layout.groups[0].weight = f32::NAN;
        layout.groups[2].active = Variables;
        layout.states.truncate(2);
        layout.states[0].width = -5.0;
        layout.fix();
        let mut all: Vec<_> = layout.groups.iter().flat_map(|g| g.panels.clone()).collect();
        all.sort_by_key(|p| *p as usize);
        assert_eq!(all, Panel::ALL);
        assert!(layout.groups.iter().all(|g| g.panels.contains(&g.active) && g.weight > 0.0));
        assert_eq!(layout.states.len(), 9);
        let with = |panel| layout.groups.iter().find(|g| g.panels.contains(&panel)).unwrap();
        assert!(with(Structure).panels.contains(&Project), "o que faltava entra com os vizinhos");
        let good = Layout::default();
        let mut same = good.clone();
        same.fix();
        assert_eq!(same, good);
        let text = serde_json::to_string(&good).unwrap();
        assert_eq!(serde_json::from_str::<Layout>(&text).unwrap(), good);
    }
}
