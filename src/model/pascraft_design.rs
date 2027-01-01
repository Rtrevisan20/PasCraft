//! Model: o formulário em edição, como o processo de design o descreveu.

use serde::Deserialize;

use super::pascraft_fields::{FieldInfo, is_field};

/// Uma cor como clRed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct NamedColor {
    pub name: String,
    /// Azul, verde e vermelho em hexadecimal. Vazia em clDefault e clNone.
    pub color: String,
}

/// Um componente instalado, como a unit dele o registrou.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PaletteItem {
    pub page: String,
    pub class: String,
    /// Falso para os que aparecem só no designer, como TTimer.
    pub visual: bool,
    /// Um controle do LMX, e não da LCL.
    pub foreign: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Component {
    pub name: String,
    pub class: String,
    pub unit: String,
    pub parent: String,
    pub left: i32,
    pub top: i32,
    /// Posição na imagem do formulário.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Aceita outros componentes dentro.
    pub container: bool,
    /// Onde começa a área interna, na imagem.
    pub client_x: i32,
    pub client_y: i32,
    /// Não aparece no programa: no designer é um ícone.
    pub icon: bool,
    /// Vem do formulário de origem: não pode ser apagado nem mudar de nome aqui.
    pub inherited: bool,
    /// A ordem entre os irmãos. Entre controles, o último fica na frente.
    pub index: i32,
    /// Só em itens de menu e, com o nome da coluna, em campos de uma tabela.
    pub caption: String,
    pub shortcut: String,
    /// Só em tabelas e consultas, na ordem delas.
    pub fields: Option<Vec<FieldInfo>>,
    /// Falso se está em uma aba fechada ou não tem lugar no formulário.
    pub shown: bool,
}

/// Pode ficar direto no formulário.
fn is_loose(class: &str) -> bool {
    !matches!(class, "TMenuItem" | "TTabSheet" | "TToolButton" | "TAction") && !is_field(class)
}

impl Component {
    /// Um componente desta classe pode ficar dentro deste.
    fn accepts(&self, class: &str) -> bool {
        match class {
            "TMenuItem" => matches!(self.class.as_str(), "TMainMenu" | "TPopupMenu" | "TMenuItem"),
            "TTabSheet" => self.class == "TPageControl",
            "TToolButton" => self.class == "TToolBar",
            "TAction" => self.class == "TActionList",
            _ if is_field(class) => self.fields.is_some(),
            _ => self.container,
        }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        self.shown
            && x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Property {
    pub name: String,
    pub kind: String,
    pub value: String,
    /// Só em cores: azul, verde e vermelho em hexadecimal.
    pub color: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Design {
    pub form: String,
    pub form_class: String,
    pub caption: String,
    pub width: usize,
    pub height: usize,
    pub components: Vec<Component>,
    /// O TMainMenu do formulário, ou vazio.
    pub menu: String,
    /// O primeiro selecionado. Vazio quando a seleção é o próprio formulário.
    pub selected: String,
    /// Todos os selecionados, na ordem em que foram escolhidos.
    pub selection: Vec<String>,
    pub props: Vec<Property>,
}

/// Como arrumar vários componentes. O primeiro selecionado é a referência.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Arrange {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
    SameWidth,
    SameHeight,
    SpaceAcross,
    SpaceDown,
}

/// Um componente e o lugar para onde ele vai: left, top, width e height.
pub type Placement = (String, [i32; 4]);

impl Design {
    /// Os selecionados, como o processo de design os recebe.
    pub fn selected_names(&self) -> String {
        self.selection.join(",")
    }

    pub fn is_selected(&self, name: &str) -> bool {
        self.selection.iter().any(|n| n == name)
    }

    /// A seleção com este componente a mais, ou a menos.
    pub fn toggled(&self, name: &str) -> String {
        let mut names = self.selection.clone();
        match names.iter().position(|n| n == name) {
            Some(index) => drop(names.remove(index)),
            None => names.push(name.to_owned()),
        }
        names.join(",")
    }

    fn has_selected_parent(&self, component: &Component) -> bool {
        let mut parent = self.find(&component.parent);
        for _ in 0..self.components.len() {
            let Some(p) = parent else { return false };
            if self.is_selected(&p.name) {
                return true;
            }
            parent = self.find(&p.parent);
        }
        false
    }

    /// Os selecionados que se movem. O que está dentro de outro selecionado vai com ele.
    pub fn movable(&self) -> Vec<&Component> {
        let selected = self.selection.iter().filter_map(|name| self.find(name));
        selected.filter(|c| c.shown && !self.has_selected_parent(c)).collect()
    }

    /// Os componentes direto no formulário que este retângulo da imagem toca.
    pub fn inside(&self, left: i32, top: i32, right: i32, bottom: i32) -> Vec<String> {
        let hit = |c: &&Component| {
            c.shown
                && self.find(&c.parent).is_none()
                && c.x < right
                && c.x + c.width > left
                && c.y < bottom
                && c.y + c.height > top
        };
        self.components.iter().filter(hit).map(|c| c.name.clone()).collect()
    }

    /// Os itens de um menu, na ordem em que aparecem.
    pub fn menu_items(&self, parent: &str) -> Vec<&Component> {
        let own = |c: &&Component| c.parent == parent && c.class == "TMenuItem";
        let mut items: Vec<_> = self.components.iter().filter(own).collect();
        items.sort_by_key(|c| c.index);
        items
    }

    /// Do menu até o item selecionado. Vazio se a seleção não é de um menu.
    pub fn menu_path(&self) -> Vec<&Component> {
        let mut path = Vec::new();
        let mut next = self.find(&self.selected);
        while let Some(component) = next.filter(|_| path.len() < self.components.len()) {
            path.insert(0, component);
            if matches!(component.class.as_str(), "TMainMenu" | "TPopupMenu") {
                return path;
            }
            if component.class != "TMenuItem" {
                break;
            }
            next = self.find(&component.parent);
        }
        Vec::new()
    }

    /// Quem recebe componentes colados: o selecionado ou o pai dele. None: a classe só entra
    /// em outro lugar, como um item fora de um menu.
    pub fn paste_parent(&self, class: &str, names: &[&str]) -> Option<String> {
        let mut next = self.find(&self.selected);
        // Colar logo depois de copiar cria um irmão, e não um filho
        if let Some(selected) = next.filter(|c| names.contains(&c.name.as_str())) {
            next = self.find(&selected.parent);
        }
        for _ in 0..=self.components.len() {
            match next {
                Some(c) if c.accepts(class) => return Some(c.name.clone()),
                Some(c) => next = self.find(&c.parent),
                None => break,
            }
        }
        is_loose(class).then(String::new)
    }

    /// Dos componentes `names`, os que mudam de lugar na árvore: o que está dentro de outro vai com ele.
    /// Vazio se algum não pode sair de onde está.
    pub fn carried(&self, names: &[String]) -> Vec<&Component> {
        let list: Vec<&Component> = names.iter().filter_map(|name| self.find(name)).collect();
        if list.iter().any(|c| c.inherited || c.icon || is_field(&c.class)) {
            return Vec::new();
        }
        let top = |c: &&Component| !list.iter().any(|other| self.is_inside(&c.parent, &other.name));
        list.iter().copied().filter(top).collect()
    }

    /// `name` é `outer` ou está em algum lugar dentro dele.
    fn is_inside(&self, name: &str, outer: &str) -> bool {
        let mut next = self.find(name);
        for _ in 0..=self.components.len() {
            match next {
                Some(c) if c.name == outer => return true,
                Some(c) => next = self.find(&c.parent),
                None => break,
            }
        }
        false
    }

    /// Quem recebe estes componentes ao soltá-los sobre `target`: ele ou o primeiro em volta que os
    /// aceita. Vazio: o formulário. None: nada mudaria, ou eles não podem ir para lá.
    pub fn drop_parent(&self, names: &[String], target: &str) -> Option<String> {
        let moved = self.carried(names);
        if moved.is_empty() || moved.iter().any(|c| self.is_inside(target, &c.name)) {
            return None;
        }
        let mut next = self.find(target);
        for _ in 0..self.components.len() {
            let Some(c) = next.filter(|c| !moved.iter().all(|m| c.accepts(&m.class))) else { break };
            next = self.find(&c.parent);
        }
        if next.is_none() && !moved.iter().all(|m| is_loose(&m.class)) {
            return None;
        }
        let parent = next.map_or("", |c| &c.name);
        // No formulário, o pai é ele, que não está entre os componentes
        let same = |m: &&Component| self.find(&m.parent).map_or("", |p| &p.name) == parent;
        (!moved.iter().all(same)).then(|| parent.to_owned())
    }

    /// Os campos que trocam de nome junto com a tabela deles: o de antes e o novo.
    pub fn renamed_fields(&self, table: &str, new: &str) -> Vec<(String, String)> {
        let fields = self.components.iter().filter(|c| c.parent == table && is_field(&c.class) && !c.inherited);
        let names = fields.filter_map(|c| {
            let start = c.name.get(..table.len()).filter(|s| s.eq_ignore_ascii_case(table))?;
            let rest = c.name[start.len()..].to_owned();
            (!rest.is_empty()).then(|| (c.name.clone(), format!("{new}{rest}")))
        });
        names.filter(|(_, new)| !self.components.iter().any(|c| c.name.eq_ignore_ascii_case(new))).collect()
    }

    pub fn arrange(&self, how: Arrange) -> Vec<Placement> {
        let mut items: Vec<&Component> =
            self.movable().into_iter().filter(|c| !c.icon).collect();
        let Some(first) = items.first().copied() else { return Vec::new() };
        let place = |c: &Component, x: i32, y: i32, width: i32, height: i32| {
            (c.name.clone(), [c.left + x - c.x, c.top + y - c.y, width, height])
        };
        if matches!(how, Arrange::SpaceAcross | Arrange::SpaceDown) {
            let across = how == Arrange::SpaceAcross;
            let at = |c: &Component| if across { (c.x, c.width) } else { (c.y, c.height) };
            items.sort_by_key(|c| at(c).0);
            let last = at(items[items.len() - 1]);
            let start = at(items[0]).0;
            let free = last.0 + last.1 - start - items.iter().map(|c| at(c).1).sum::<i32>();
            let gaps = (items.len() as i32 - 1).max(1);
            let mut used = 0;
            let spaced = items.iter().enumerate().map(|(n, c)| {
                let position = start + used + free * n as i32 / gaps;
                used += at(c).1;
                let (x, y) = if across { (position, c.y) } else { (c.x, position) };
                place(c, x, y, c.width, c.height)
            });
            return spaced.collect();
        }
        let arranged = items.iter().map(|c| {
            let (mut x, mut y, mut width, mut height) = (c.x, c.y, c.width, c.height);
            match how {
                Arrange::Left => x = first.x,
                Arrange::Center => x = first.x + (first.width - c.width) / 2,
                Arrange::Right => x = first.x + first.width - c.width,
                Arrange::Top => y = first.y,
                Arrange::Middle => y = first.y + (first.height - c.height) / 2,
                Arrange::Bottom => y = first.y + first.height - c.height,
                Arrange::SameWidth => width = first.width,
                Arrange::SameHeight => height = first.height,
                Arrange::SpaceAcross | Arrange::SpaceDown => {}
            }
            place(c, x, y, width, height)
        });
        arranged.collect()
    }

    pub fn find(&self, name: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.name == name)
    }

    fn depth(&self, component: &Component) -> usize {
        let mut depth = 0;
        let mut parent = self.find(&component.parent);
        // O limite evita um laço sem fim se o processo mandar pais circulares
        while let Some(p) = parent.filter(|_| depth < self.components.len()) {
            depth += 1;
            parent = self.find(&p.parent);
        }
        depth
    }

    /// O componente mais interno neste ponto da imagem. Entre irmãos, vale o da frente.
    pub fn component_at(&self, x: i32, y: i32) -> Option<&Component> {
        self.components
            .iter()
            .filter(|c| c.contains(x, y))
            .max_by_key(|c| (c.icon, self.depth(c), c.index))
    }

    /// Todos os componentes, cada um depois do pai, com a profundidade.
    pub fn tree(&self) -> Vec<(usize, &Component)> {
        let is_root = |c: &&Component| self.find(&c.parent).is_none();
        let mut stack: Vec<_> = self.components.iter().filter(is_root).map(|c| (0, c)).collect();
        stack.reverse();
        let mut result = Vec::new();
        while let Some((depth, component)) = stack.pop() {
            result.push((depth, component));
            let children = self.components.iter().filter(|c| c.parent == component.name);
            stack.extend(children.rev().map(|c| (depth + 1, c)));
        }
        result
    }

    /// Um lugar livre no meio do que está selecionado, para quem não aponta com o mouse.
    pub fn free_place(&self) -> (String, i32, i32) {
        let mut inside = self.find(&self.selected);
        while let Some(c) = inside.filter(|c| !c.container || !c.shown) {
            inside = self.find(&c.parent);
        }
        let (width, height) = inside.map_or((self.width as i32, self.height as i32), |c| (c.width, c.height));
        let parent = inside.map_or(&self.form, |c| &c.name);
        let taken = |x, y| {
            let near = |c: &&Component| c.icon || c.parent == *parent;
            self.components.iter().filter(near).any(|c| (c.left, c.top) == (x, y))
        };
        let start = |size: i32, own: i32| ((size - own) / 2).max(0) / 8 * 8;
        let (mut x, mut y) = (start(width, 80), start(height, 32));
        while taken(x, y) {
            (x, y) = (x + 16, y + 16);
        }
        (inside.map_or(String::new(), |c| c.name.clone()), x, y)
    }

    /// Onde um componente novo entra: pai e posição dentro dele.
    pub fn drop_target(&self, x: i32, y: i32) -> (String, i32, i32) {
        self.components
            .iter()
            .filter(|c| c.container && c.contains(x, y))
            .max_by_key(|c| (self.depth(c), c.index))
            .map_or((String::new(), x, y), |c| {
                (c.name.clone(), (x - c.client_x).max(0), (y - c.client_y).max(0))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn component(name: &str, parent: &str, x: i32, y: i32, size: i32) -> Component {
        Component {
            name: name.into(),
            parent: parent.into(),
            x,
            y,
            width: size,
            height: size,
            shown: true,
            ..Default::default()
        }
    }

    fn design() -> Design {
        let mut panel = component("Panel1", "Form1", 100, 100, 100);
        panel.container = true;
        (panel.client_x, panel.client_y) = (102, 102);
        Design {
            components: vec![component("Button1", "Panel1", 110, 110, 20), panel],
            ..Default::default()
        }
    }

    #[test]
    fn hits_the_innermost_component() {
        let design = design();
        assert_eq!(design.component_at(115, 115).unwrap().name, "Button1");
        assert_eq!(design.component_at(180, 180).unwrap().name, "Panel1");
        assert!(design.component_at(5, 5).is_none());
    }

    #[test]
    fn lists_children_after_parents() {
        let mut design = design();
        design.components.push(component("Timer1", "", 0, 0, 28));
        let names: Vec<_> = design.tree().iter().map(|(d, c)| (*d, c.name.as_str())).collect();
        assert_eq!(names, [(0, "Panel1"), (1, "Button1"), (0, "Timer1")]);
        // O ícone fica por cima, e uma aba fechada não recebe cliques
        design.components[2].icon = true;
        (design.components[2].x, design.components[2].y) = (105, 105);
        assert_eq!(design.component_at(115, 115).unwrap().name, "Timer1");
        design.components[2].shown = false;
        assert_eq!(design.component_at(115, 115).unwrap().name, "Button1");
    }

    #[test]
    fn drops_inside_containers_only() {
        let design = design();
        assert_eq!(design.drop_target(115, 115), ("Panel1".into(), 13, 13));
        assert_eq!(design.drop_target(5, 6), (String::new(), 5, 6));
    }

    #[test]
    fn arranges_by_the_first_selected() {
        let mut design = Design {
            components: vec![
                component("A", "Form1", 10, 10, 20),
                component("B", "Form1", 50, 90, 40),
                component("C", "Form1", 170, 30, 10),
                component("D", "B", 55, 95, 5),
            ],
            selection: ["A", "B", "C", "D"].map(String::from).to_vec(),
            ..Default::default()
        };
        for (c, left) in design.components.iter_mut().zip([10, 50, 170, 5]) {
            c.left = left;
            c.top = c.y;
        }
        let across = |d: &Design, how| d.arrange(how).iter().map(|p| p.1[0]).collect::<Vec<_>>();
        assert_eq!(across(&design, Arrange::Left), [10, 10, 10], "o filho vai com o pai");
        assert_eq!(across(&design, Arrange::Right), [10, -10, 20]);
        assert_eq!(across(&design, Arrange::SpaceAcross), [10, 80, 170]);
        assert_eq!(design.arrange(Arrange::SameHeight)[1].1, [50, 90, 40, 20]);
        assert_eq!(design.toggled("B"), "A,C,D");
        assert_eq!(design.toggled("X"), "A,B,C,D,X");
        assert_eq!(design.inside(0, 0, 60, 60), ["A"]);
        design.selection.clear();
        assert!(design.arrange(Arrange::Left).is_empty());
    }

    #[test]
    fn finds_where_to_paste() {
        let mut design = design();
        design.components.push(Component { class: "TPopupMenu".into(), ..component("P", "", 0, 0, 9) });
        design.components.push(Component { class: "TMenuItem".into(), ..component("I", "P", 0, 0, 9) });
        let mut parent = |selected: &str, class: &str, names: &[&str]| {
            design.selected = selected.into();
            design.paste_parent(class, names)
        };
        assert_eq!(parent("Panel1", "TButton", &["Button1"]).unwrap(), "Panel1");
        assert_eq!(parent("Panel1", "TPanel", &["Panel1"]).unwrap(), "", "ao lado do original");
        assert_eq!(parent("Button1", "TButton", &["Button1"]).unwrap(), "Panel1");
        assert_eq!(parent("I", "TMenuItem", &["I"]).unwrap(), "P");
        assert_eq!(parent("I", "TMenuItem", &["X"]).unwrap(), "I");
        assert_eq!(parent("Button1", "TMenuItem", &["I"]), None);
    }

    #[test]
    fn circular_parents_do_not_hang() {
        let design = Design {
            components: vec![component("A", "B", 0, 0, 9), component("B", "A", 0, 0, 9)],
            ..Default::default()
        };
        assert!(design.component_at(1, 1).is_some());
    }
}
