//! Model: o formulário em edição, como o processo de design o descreveu.

use serde::Deserialize;

/// Um componente instalado, como a unit dele o registrou.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PaletteItem {
    pub page: String,
    pub class: String,
    /// Falso para os que aparecem só no designer, como TTimer.
    pub visual: bool,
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
    /// Falso se está em uma aba fechada ou não tem lugar no formulário.
    pub shown: bool,
}

impl Component {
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
    /// Vazio quando a seleção é o próprio formulário.
    pub selected: String,
    pub props: Vec<Property>,
}

impl Design {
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

    /// O componente mais interno neste ponto da imagem. Entre irmãos, vale o último criado.
    pub fn component_at(&self, x: i32, y: i32) -> Option<&Component> {
        self.components
            .iter()
            .filter(|c| c.contains(x, y))
            .max_by_key(|c| (c.icon, self.depth(c)))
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

    /// Onde um componente novo entra: pai e posição dentro dele.
    pub fn drop_target(&self, x: i32, y: i32) -> (String, i32, i32) {
        self.components
            .iter()
            .filter(|c| c.container && c.contains(x, y))
            .max_by_key(|c| self.depth(c))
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
    fn circular_parents_do_not_hang() {
        let design = Design {
            components: vec![component("A", "B", 0, 0, 9), component("B", "A", 0, 0, 9)],
            ..Default::default()
        };
        assert!(design.component_at(1, 1).is_some());
    }
}
