//! Controller: o projeto, os arquivos abertos, a compilação e a execução.

use std::collections::{HashMap, HashSet, VecDeque};
use std::os::windows::process::CommandExt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use super::pascraft_assistant::{Answer, FoundInfo, PasCraftAssistant, Question, Request};
use super::pascraft_build::{Build, BuildEvent, clean};
use super::pascraft_check::{OpenFile, PasCraftCheck, remove_compiled};
use super::pascraft_debugger::{Breakpoint, DebugEvent, PasCraftDebugger, Step, Variable};
use super::pascraft_designer::{Action, HostStatus, PasCraftDesigner, Wake};
use super::pascraft_lazarus::{can_build, check_lazarus, find_lazarus, lazarus_dir};
use super::pascraft_linux::Linux;
use super::pascraft_options_manager::PasCraftOptionsManager;
use super::pascraft_package_manager::PasCraftPackageManager;
use super::pascraft_plugin_manager::PasCraftPluginManager;
use super::pascraft_program::Program;
use super::pascraft_project_search::PasCraftProjectSearch;
use super::pascraft_session_manager::PasCraftSessionManager;
use super::pascraft_unit_finder::PasCraftUnitFinder;
use super::pascraft_versions::{PasCraftVersions, Version};
use crate::model::pascraft_folders::belongs;
use crate::model::pascraft_compile_progress::CompileProgress;
use crate::model::pascraft_design::Component;
use crate::model::pascraft_blocks::Blocks;
use crate::model::pascraft_build_modes::{Platform, change_all};
use crate::model::pascraft_outputs::{set_platform, split_modes};
use crate::model::pascraft_analysis::Completion;
use crate::model::pascraft_files;
use crate::model::pascraft_lmx_names;
use crate::model::pascraft_format::format as format_code;
use crate::model::pascraft_group::Group;
use crate::model::pascraft_highlight::{Language, LineStates};
use crate::model::pascraft_library::Overlay;
use crate::model::pascraft_changes::LineChanges;
use crate::model::pascraft_component_rename::{method_renames, rename_members, renamed_links};
use crate::model::pascraft_icon;
use crate::model::pascraft_lfm::{FormRename, components, form_name, inherited_class, keep_links, linked_forms, remove_classes, rename_form, unlink};
use crate::model::pascraft_messages::{Message, Severity};
use crate::model::pascraft_packages::{PackageFinder, PackageRef, libraries, library_of};
use crate::model::pascraft_plugin_api::{Event, PluginRequest};
use crate::model::pascraft_project::{remove_packages, FormOrigin, LMX, NewForm, NewUnit, Project, ProjectForm, ProjectKind, add_packages, create_project, lmx_unit, project_to_open};
use crate::model::pascraft_project_list::{
    ListedUnit, add_unit, add_unit_path, relative, remove_unit, rename_unit_file, same_path,
    set_form_name,
};
use crate::model::pascraft_project_rename::{PROJECT_FILES, rename_in_lpi, rename_in_program};
use crate::model::pascraft_search::{Query, counted};
use crate::model::pascraft_session::{OpenedFile, ProjectState};
use crate::model::pascraft_extension::{
    Extension, add_to_package, control_unit, extension_of, remove_from_package, rename_in_package,
};
use crate::model::pascraft_settings::Settings;
use crate::model::pascraft_text::{Pos, TextBuffer};
use crate::model::pascraft_missing::{Fix, Remedy, fixes, missing_in};
use crate::model::pascraft_orphans::{self, assigns, has_component, orphans};
use crate::model::pascraft_unit_index::UnitIndex;
use crate::model::pascraft_unit_sync::{add_method, add_resource, add_to_program, created_forms, declares, empty_methods, mentions, missing_methods, parent_class, remove_from_program, rename_names, rename_unit, renamed, set_created_forms, set_program_title, sync_fields, unit_name, used_units, uses_unit};
use crate::model::pascraft_unused::{Around, acting, named_in, names_of, removable};
use crate::model::pascraft_uses::{Section, add as add_to_uses, has_sections};
use crate::model::pascraft_uses_order::{Kept, UsesOptions, organize};

/// O editor dividido em dois. O arquivo ativo fica no lado em que a pessoa está.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    /// O documento do outro lado. None: vazio, à espera do próximo que for aberto.
    pub other: Option<u64>,
    pub active_right: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum IconChange {
    #[default]
    Keep,
    /// Uma imagem, que é copiada para a pasta do projeto.
    From(PathBuf),
    /// O do PasCraft.
    Default,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    NewProject(PathBuf, ProjectKind),
    /// Põe units que já existem no projeto.
    AddUnits(Vec<PathBuf>),
    /// Tira do projeto, e não do disco.
    RemoveUnit(PathBuf),
    /// Tira do projeto e manda os arquivos para a Lixeira.
    DeleteUnit(PathBuf),
    /// Instala na IDE o pacote ou o plugin que o projeto aberto é.
    InstallExtension,
    /// Troca o nome do formulário desta unit em todo o projeto, e salva os arquivos mudados.
    RenameForm { unit: PathBuf, name: String },
    /// Tira do projeto inteiro os componentes que não estão instalados.
    RemoveMissing,
    /// Troca o nome do arquivo e da unit, também em todo o projeto. `name`: sem a extensão.
    RenameUnit { unit: PathBuf, name: String },
    /// Troca o nome do projeto deste .lpi, do programa e do executável.
    RenameProject { project: PathBuf, name: String },
    /// Põe uma versão do histórico no arquivo ativo, sem salvar.
    RestoreVersion(Version),
    /// Leva uma aba do editor para outro lugar.
    MoveTab { from: usize, to: usize },
    /// Troca o Windows para o qual o projeto é compilado.
    SetPlatform(Platform),
    /// Troca o modo, como Debug ou Release.
    SetMode(String),
    /// Cria os modos Debug e Release em um projeto que só tem um.
    CreateModes,
    /// As opções do projeto, com um ícone novo ou não.
    SetProject(Box<Settings>, IconChange),
    /// Os formulários que o programa cria ao iniciar: a classe e a variável de cada um.
    SetForms(Vec<(String, String)>),
    CloseProject,
    /// Cria um projeto e o põe no grupo aberto.
    NewInGroup(PathBuf, ProjectKind),
    /// Põe no grupo um projeto que já existe, e vai para ele. `save`: salva antes o que mudou, e
    /// sem conseguir fica onde está.
    AddProject { project: PathBuf, save: bool },
    /// Tira do grupo, e não do disco.
    RemoveProject { project: PathBuf, save: bool },
    /// Vai para outro projeto do grupo.
    SwitchProject { project: PathBuf, save: bool },
    /// Salva a lista de projetos neste arquivo, que passa a ser o do grupo.
    SaveGroup(PathBuf),
    /// Compila um por um todos os projetos do grupo.
    CompileGroup,
    /// Compila só estes, na ordem. `rebuild`: também o que não mudou.
    CompileProjects { projects: Vec<PathBuf>, rebuild: bool },
    /// Apaga o que a compilação deste projeto gerou.
    CleanProject(PathBuf),
    /// Muda a vez do projeto na lista e em "Compilar todos".
    MoveProject { project: PathBuf, up: bool },
    /// Abre o Explorer com o arquivo selecionado.
    ShowInExplorer(PathBuf),
    /// Cria uma unit, com ou sem formulário, e a põe no projeto.
    NewUnit(NewUnit),
    Open(PathBuf),
    Activate(usize),
    Close(usize),
    Save { overwrite: bool },
    SaveAll { overwrite: bool },
    Compile,
    /// Compila tudo de novo, mesmo o que não mudou.
    Build,
    Run,
    /// Executa com o depurador ou, se o programa está parado, continua.
    Debug,
    Stop,
    Step(Step),
    /// Continua até a linha do cursor.
    RunToCursor,
    /// Liga ou desliga na linha do arquivo atual, a partir de 0. None: a do cursor.
    ToggleBreakpoint(Option<usize>),
    SelectFrame(usize),
    /// Ver os campos de um objeto do programa parado.
    Expand(Box<Variable>),
    AddWatch(String),
    RemoveWatch(usize),
    /// Avalia o que está sob o mouse.
    Evaluate(String),
    StopOnExceptions(bool),
    ShowForm(bool),
    /// Divide o editor em dois lados, ou volta a um só.
    Split,
    /// Passa a trabalhar no outro lado do editor dividido.
    FocusOther,
    ForgetProject(PathBuf),
    GoTo { file: PathBuf, line: usize, column: usize },
    /// Vai a um trecho e o seleciona.
    Select { file: PathBuf, from: Pos, to: Pos },
    SearchProject(Query),
    /// Troca nos arquivos do projeto, sem salvar.
    ReplaceInProject { query: Query, with: String },
    ClearSearch,
    /// Pergunta sobre o código no cursor.
    Ask(Question),
    /// Diz o que é o nome nesta posição, para mostrar ao lado do mouse.
    Explain { document: u64, revision: u64, at: Pos },
    /// Põe uma unit no `uses` do arquivo ativo.
    AddUnit { unit: String, section: Section },
    /// Põe no `uses` a unit que falta para este erro, no arquivo dele.
    AddMissing { file: PathBuf, unit: String, section: Section, line: usize, column: usize },
    /// Dá a um componente do formulário o nome que o campo dele tem no código.
    RenameComponent { file: PathBuf, component: String, field: String },
    /// Põe em ordem os `uses` do arquivo ativo.
    OrganizeUses,
    ToggleComment,
    /// Formata o arquivo ativo, ou as linhas selecionadas.
    Format,
    /// Recolhe ou abre a rotina desta linha, ou a do cursor.
    ToggleFold(Option<usize>),
    /// Abre todas, ou recolhe se nenhuma está recolhida.
    ToggleFolds,
    /// Tira do `uses` do arquivo ativo uma unit não usada, ou todas elas.
    RemoveUnused(Option<String>),
    /// Não avisa mais que esta unit não é usada.
    IgnoreUnused(String),
    /// Volta para onde o cursor estava antes de ir a uma declaração.
    Back,
    InstallPackage(PathBuf),
    UninstallPackage(String),
    /// Os plugins são identificados pelo plugin.json.
    InstallPlugin(PathBuf),
    RemovePlugin(PathBuf),
    RestartPlugin(PathBuf),
    /// Um comando do menu de um plugin.
    PluginMenu { plugin: PathBuf, id: String },
    Design(Action),
}

/// Pausa na digitação antes de verificar o código.
const CHECK_DELAY: Duration = Duration::from_millis(700);

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum AfterBuild {
    #[default]
    Nothing,
    Run,
    Debug,
}

/// Um plugin não pode encher o painel de mensagens sem fim.
const MAX_PLUGIN_MESSAGES: usize = 5000;

/// O texto que um plugin recebeu, e que ele pode trocar.
struct PluginEdit {
    plugin: PathBuf,
    document: u64,
    revision: u64,
    selection: Option<(Pos, Pos)>,
}

pub struct Document {
    pub id: u64,
    pub path: PathBuf,
    pub buffer: TextBuffer,
    pub changes: LineChanges,
    pub language: Language,
    pub states: LineStates,
    /// O .lfm desta unit, se ela tiver um.
    pub form: Option<PathBuf>,
    pub show_form: bool,
    /// O que havia no disco na última leitura ou gravação.
    disk: u64,
    form_disk: u64,
    /// Erros e avisos do código como está na tela.
    pub problems: Vec<Message>,
    /// As units que o FPC não viu serem usadas, e a versão do código em que ele disse isso.
    accused: (Vec<String>, u64),
    /// Dessas, as que podem sair do `uses`. Estão em `problems` também.
    pub unused: Vec<String>,
    /// Os outros formulários que o deste usava na última conta.
    links: Vec<String>,
    /// As que o código não usa, mas que rodam ao iniciar o programa: só saem uma a uma.
    pub acting: Vec<String>,
    /// Linhas que havia quando `problems` foi atualizado.
    problem_lines: usize,
    /// Última versão verificada, ou em verificação.
    checked: u64,
    /// O que um `{$IFDEF}` deixa fora do programa.
    pub inactive: Vec<(Pos, Pos)>,
    /// A versão em que isso foi perguntado.
    inactive_asked: u64,
    /// Última versão vista, e quando apareceu.
    seen: (u64, Instant),
    /// O cursor veio da sessão anterior, e a tela ainda não foi até ele.
    restored: bool,
}

impl Document {
    pub fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// A unit não usada que está nesta posição, das duas listas.
    pub fn unused_at(&self, pos: Pos) -> Option<&str> {
        let unused = self.unused.iter().map(|unit| (unit, unused_text(unit)));
        let mut all = unused.chain(self.acting.iter().map(|unit| (unit, acting_text(unit))));
        let found = all.find(|(unit, text)| {
            self.problems.iter().any(|p| {
                let start = p.column.saturating_sub(1);
                p.line == pos.line + 1 && p.text == *text && (start..=start + unit.len()).contains(&pos.byte)
            })
        });
        found.map(|(unit, _)| unit.as_str())
    }

    /// Linhas criadas ou apagadas movem os erros de baixo, até a próxima verificação.
    fn shift_problems(&mut self, breakpoints: &mut Vec<Breakpoint>) {
        let lines = self.buffer.lines().len();
        let added = lines as isize - self.problem_lines as isize;
        self.problem_lines = lines;
        let first = self.buffer.cursor().line + 1 - added.max(0).unsigned_abs().min(self.buffer.cursor().line);
        for problem in self.problems.iter_mut().filter(|p| p.line > first) {
            problem.line = problem.line.saturating_add_signed(added);
        }
        for pos in self.inactive.iter_mut().flat_map(|(from, to)| [from, to]) {
            if pos.line + 1 > first {
                pos.line = pos.line.saturating_add_signed(added);
            }
        }
        // Os pontos de parada acompanham o código, e somem com ele
        for point in breakpoints.iter_mut().filter(|b| b.file == self.path) {
            point.line -= 1;
        }
        let path = &self.path;
        self.buffer.follow_lines(breakpoints, |b| (b.file == *path).then_some(&mut b.line));
        for point in breakpoints.iter_mut().filter(|b| b.file == self.path) {
            point.line = (point.line + 1).min(lines);
        }
        let mut seen = std::collections::HashSet::new();
        breakpoints.retain(|b| seen.insert((b.file.clone(), b.line)));
    }
}

fn unused_text(unit: &str) -> String {
    format!("A unit {unit} não é usada neste código.")
}

fn acting_text(unit: &str) -> String {
    format!("O código não usa a {unit}, mas ela executa código ao iniciar o programa. Confira antes de tirar.")
}

/// Uma classe de componente que não está instalada, e onde o projeto a usa.
#[derive(Debug, Clone, PartialEq)]
pub struct MissingClass {
    pub class: String,
    /// A unit e os nomes dos componentes.
    pub places: Vec<(PathBuf, Vec<String>)>,
}

enum SaveError {
    /// Outro programa mudou o arquivo depois que ele foi aberto aqui.
    Conflict(PathBuf),
    Failed(String),
}

pub struct PasCraftWorkspace {
    /// Por que a pasta do Lazarus não serve.
    pub lazarus_problem: Option<String>,
    pub options: PasCraftOptionsManager,
    pub session: PasCraftSessionManager,
    pub search: PasCraftProjectSearch,
    pub designer: PasCraftDesigner,
    pub packages: PasCraftPackageManager,
    pub plugins: PasCraftPluginManager,
    plugin_edit: Option<PluginEdit>,
    /// Pacotes que os componentes novos pedem e o .lpi ainda não tem.
    new_packages: Vec<PackageRef>,
    assistant: PasCraftAssistant,
    /// Tudo o que as units do projeto, dos pacotes e do FPC oferecem.
    pub units: PasCraftUnitFinder,
    /// Quando adiantar a leitura delas, sem atrapalhar a abertura do projeto.
    units_due: Option<Instant>,
    /// As units e as opções com que as não usadas foram marcadas.
    marked: (Arc<UnitIndex>, UsesOptions),
    /// A imagem do designer na última conta das ligações entre formulários.
    linked_image: u64,
    /// As units que resolvem os erros à vista, no código e no painel de mensagens.
    pub fixes: Vec<Fix>,
    /// O arquivo que espera a leitura das units para ter o `uses` organizado.
    organizing: Option<u64>,
    check: PasCraftCheck,
    /// Resposta para o editor mostrar, com o documento.
    pub completion: Option<(u64, Completion)>,
    /// O último nome em que o mouse parou.
    pub name_info: Option<FoundInfo>,
    history: Vec<(PathBuf, Pos)>,
    pub versions: PasCraftVersions,
    /// Quando o .lpi mudou pela última vez, e quando isso foi conferido.
    project_seen: Option<SystemTime>,
    /// O Library Path com que o projeto foi lido.
    library: Vec<PathBuf>,
    project_checked: Instant,
    pub documents: Vec<Document>,
    pub active: Option<usize>,
    pub project: Option<Project>,
    /// Os projetos abertos juntos. Com um só, ainda não é um grupo de verdade.
    pub group: Group,
    /// O próximo projeto a abrir entra no grupo.
    joining: bool,
    /// Os que ainda faltam compilar, e quantos eram.
    group_build: (VecDeque<PathBuf>, usize),
    /// A compilação que vai começar refaz também o que não mudou.
    rebuild: bool,
    /// Os outros projetos do grupo, como estavam no disco nesta hora.
    neighbors: HashMap<PathBuf, (Option<SystemTime>, Option<Project>)>,
    pub messages: Vec<Message>,
    pub status: String,
    /// Os componentes que o projeto usa e não estão instalados.
    pub missing: Vec<MissingClass>,
    /// O projeto acabou de abrir e faltam componentes: a janela pergunta o que fazer.
    pub ask_missing: bool,
    /// A remoção deles espera o índice das units.
    removing_missing: bool,
    /// A próxima resposta do designer é sobre um projeto que acabou de abrir.
    just_opened: bool,
    /// Arquivo mudado por fora: a janela pergunta e repete o comando.
    pub conflict: Option<(PathBuf, Command)>,
    /// O projeto que acabou de abrir tem os nomes antigos do LMX: a janela pergunta se troca.
    pub old_lmx: Option<PathBuf>,
    /// O cursor mudou por comando da IDE, e a tela precisa ir até ele.
    pub reveal_cursor: bool,
    /// O editor dividido. None: um arquivo só na tela.
    pub split: Option<Split>,
    build: Option<(Build, Instant)>,
    after_build: AfterBuild,
    pub debugger: Option<PasCraftDebugger>,
    pub breakpoints: Vec<Breakpoint>,
    pub watches: Vec<String>,
    pub stop_on_exceptions: bool,
    /// O modo escolhido, como Release. None: o principal do projeto.
    mode: Option<String>,
    /// As units que saíram do projeto. O FPC ainda as acharia na pasta.
    removed: Vec<PathBuf>,
    /// Como apagar arquivos: para a Lixeira.
    pub recycle: fn(&[PathBuf]) -> Result<(), String>,
    /// Onde o programa está parado: o arquivo e a linha, a partir de 0.
    pub execution: Option<(PathBuf, usize)>,
    /// O programa parou, e a janela precisa vir para a frente.
    pub wants_attention: bool,
    building: Option<Project>,
    /// A compilação que a janela mostra, também depois de acabar.
    pub progress: Option<CompileProgress>,
    program: Option<Program>,
    /// Comandos que esperam o designer terminar.
    queue: VecDeque<Command>,
    next_id: u64,
    wake: Wake,
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|m| m.modified()).ok()
}

fn hash_file(path: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    std::fs::read(path).ok().hash(&mut hasher);
    hasher.finish()
}

/// Tira das mensagens as units não usadas, que a IDE confere antes de mostrar.
fn take_accused(messages: &mut Vec<Message>, path: &Path) -> Vec<String> {
    let mut accused = Vec::new();
    messages.retain(|message| {
        let Some(unit) = named_in(&message.text) else { return true };
        if message.file.as_ref().is_some_and(|f| same_path(f, path)) {
            accused.push(unit.to_owned());
        }
        false
    });
    accused
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Como fica um projeto com o nome novo.
struct ProjectRename {
    old: String,
    moved: Vec<(PathBuf, PathBuf)>,
    /// O texto de cada arquivo, já no caminho novo.
    texts: Vec<(PathBuf, String)>,
}

/// O que acompanha uma unit com o mesmo nome.
const UNIT_FILES: [&str; 5] = ["lfm", "lrs", "lrj", "lrt", "dfm"];

/// A classe de que todo data module herda.
fn is_module(base: &str) -> bool {
    base.eq_ignore_ascii_case("TDataModule")
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn has_extension(path: &Path, list: &[&str]) -> bool {
    path.extension().is_some_and(|e| list.iter().any(|item| e.eq_ignore_ascii_case(item)))
}

impl PasCraftWorkspace {
    /// `config`: onde ficam as escolhas da pessoa.
    pub fn new(wake: Wake, config: &Path) -> Self {
        let (options, problem) = PasCraftOptionsManager::new(config);
        // Antes de tudo o que usa o compilador ou a LCL
        let lazarus = find_lazarus();
        let packages = PasCraftPackageManager::new(config, wake.clone());
        Self {
            lazarus_problem: check_lazarus(&lazarus).err(),
            options,
            session: PasCraftSessionManager::new(config),
            search: PasCraftProjectSearch::new(wake.clone()),
            designer: PasCraftDesigner::new(packages.refs(), wake.clone()),
            packages,
            plugins: PasCraftPluginManager::new(config, wake.clone()),
            plugin_edit: None,
            new_packages: Vec::new(),
            assistant: PasCraftAssistant::new(lazarus_dir(), wake.clone()),
            units: PasCraftUnitFinder::new(config, lazarus_dir(), wake.clone()),
            units_due: None,
            marked: Default::default(),
            linked_image: 0,
            fixes: Vec::new(),
            organizing: None,
            check: PasCraftCheck::new(lazarus_dir(), wake.clone()),
            completion: None,
            name_info: None,
            history: Vec::new(),
            versions: PasCraftVersions::new(config),
            project_seen: None,
            group: Group::default(),
            joining: false,
            group_build: Default::default(),
            rebuild: false,
            neighbors: HashMap::new(),
            library: Vec::new(),
            project_checked: Instant::now(),
            documents: Vec::new(),
            active: None,
            project: None,
            messages: problem.map(|p| Message::new(Severity::Warning, p)).into_iter().collect(),
            missing: Vec::new(),
            ask_missing: false,
            just_opened: false,
            removing_missing: false,
            status: String::new(),
            conflict: None,
            old_lmx: None,
            reveal_cursor: false,
            split: None,
            build: None,
            after_build: AfterBuild::Nothing,
            debugger: None,
            breakpoints: Vec::new(),
            watches: Vec::new(),
            stop_on_exceptions: true,
            mode: None,
            removed: Vec::new(),
            recycle: pascraft_files::recycle,
            execution: None,
            wants_attention: false,
            building: None,
            progress: None,
            program: None,
            queue: VecDeque::new(),
            next_id: 0,
            wake,
        }
    }

    /// Procura de novo o compilador e a LCL, depois de a pessoa consertar a instalação.
    pub fn retry_lazarus(&mut self) {
        self.lazarus_problem = check_lazarus(&find_lazarus()).err();
        if self.lazarus_problem.is_some() {
            return;
        }
        self.packages.lazarus_changed();
        self.assistant = PasCraftAssistant::new(lazarus_dir(), self.wake.clone());
        self.units.lazarus_changed(lazarus_dir());
        self.check = PasCraftCheck::new(lazarus_dir(), self.wake.clone());
        self.set_designer_packages();
    }

    pub fn document(&self) -> Option<&Document> {
        self.documents.get(self.active?)
    }

    pub fn is_modified(&self, document: &Document) -> bool {
        document.buffer.modified() || self.designer.form(document.id).is_some_and(|f| f.modified)
    }

    pub fn any_modified(&self) -> bool {
        self.documents.iter().any(|d| self.is_modified(d))
    }

    pub fn is_building(&self) -> bool {
        self.build.is_some()
    }

    pub fn is_running(&self) -> bool {
        self.program.is_some() || self.debugger.is_some()
    }

    /// Ainda há algo que esta estrutura espera para terminar.
    pub fn is_waiting(&self) -> bool {
        self.designer.busy()
            || !self.queue.is_empty()
            || self.is_building()
            || self.assistant.busy()
            || self.organizing.is_some()
            || self.packages.working().is_some()
            || self.plugins.is_starting()
            || self.search.is_running()
    }

    /// O código mudou e ainda não foi verificado.
    pub fn is_checking(&self) -> bool {
        self.check.busy() || self.document().is_some_and(|d| d.checked != d.buffer.revision)
    }

    pub fn run(&mut self, command: Command) {
        // Passar o mouse sobre o código não pode apagar um aviso
        if !matches!(command, Command::Evaluate(_)) {
            self.status.clear();
        }
        // Salvar no meio de uma mudança do designer perderia essa mudança
        let needs_form = matches!(
            command,
            Command::Save { .. }
                | Command::SaveAll { .. }
                | Command::Compile
                | Command::Run
                | Command::Debug
                | Command::Build
                | Command::CompileGroup
                | Command::CompileProjects { .. }
                | Command::SwitchProject { .. }
                | Command::AddProject { .. }
                | Command::RemoveProject { .. }
                | Command::Close(_)
                | Command::RemoveUnit(_)
                | Command::DeleteUnit(_)
                | Command::InstallExtension
                | Command::CloseProject
                | Command::RenameUnit { .. }
                | Command::RenameProject { .. }
                | Command::RenameForm { .. }
                | Command::RemoveMissing
                | Command::UninstallPackage(_)
        );
        let waits = self.designer.busy() && !self.designer.stuck();
        if needs_form && (waits || !self.queue.is_empty()) {
            self.queue.push_back(command);
            return;
        }
        self.execute(command);
    }

    fn execute(&mut self, command: Command) {
        match command {
            Command::NewProject(file, kind) => {
                let file = file.with_extension("lpi");
                match create_project(&file, kind) {
                    Ok(()) => self.open_new_project(&file, kind),
                    Err(error) => self.status = error,
                }
            }
            Command::NewInGroup(file, kind) => {
                self.joining = true;
                self.execute(Command::NewProject(file, kind));
                self.joining = false;
            }
            Command::AddProject { project, save } => {
                if !project.with_extension("lpi").is_file() {
                    self.status = format!("{} não é um projeto do Lazarus.", file_name(&project));
                } else if self.saved_before(save) {
                    self.joining = true;
                    self.open(&project);
                    self.joining = false;
                }
            }
            Command::RemoveProject { project, save } => {
                if self.saved_before(save)
                    && let Err(error) = self.remove_from_group(&project)
                {
                    self.status = error;
                }
            }
            Command::SwitchProject { project, save } => {
                if self.saved_before(save) {
                    self.open(&project);
                }
            }
            Command::SaveGroup(file) => {
                self.status = match self.save_group_as(&file.with_extension("lpg")) {
                    Ok(()) => format!("Grupo salvo em {}.", file.with_extension("lpg").display()),
                    Err(error) => error,
                };
            }
            Command::CompileGroup => self.compile_projects(self.group.projects.clone(), false, Command::CompileGroup),
            Command::CompileProjects { projects, rebuild } => {
                let retry = Command::CompileProjects { projects: projects.clone(), rebuild };
                self.compile_projects(projects, rebuild, retry);
            }
            Command::CleanProject(project) => {
                self.status = self.clean_project(&project).unwrap_or_else(|error| error);
            }
            Command::MoveProject { project, up } => {
                let projects = &mut self.group.projects;
                let from = projects.iter().position(|p| same_path(p, &project));
                let to = from.and_then(|at| if up { at.checked_sub(1) } else { Some(at + 1) });
                if let (Some(from), Some(to)) = (from, to.filter(|to| *to < projects.len())) {
                    projects.swap(from, to);
                    if let Err(error) = self.write_group() {
                        self.status = error;
                    }
                }
            }
            Command::ShowInExplorer(path) => {
                // O Explorer não entende o argumento com aspas em volta de tudo
                let opened = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
                if let Err(error) = opened {
                    self.status = format!("O Explorer não abriu: {error}");
                }
            }
            Command::Split => self.toggle_split(),
            Command::FocusOther => {
                let other = self.split.and_then(|s| s.other);
                if let Some(index) = other.and_then(|id| self.index_of(id)) {
                    self.activate(index);
                }
            }
            Command::ForgetProject(file) => {
                if let Err(error) = self.session.forget(&file) {
                    self.status = error;
                }
            }
            Command::NewUnit(new) => {
                if let Err(error) = self.new_unit(&new) {
                    self.status = error;
                }
            }
            Command::AddUnits(paths) => {
                let results: Vec<String> = paths
                    .iter()
                    .map(|path| match self.add_existing_unit(path) {
                        Ok(text) => text,
                        Err(error) => format!("{}: {error}", file_name(path)),
                    })
                    .collect();
                self.status = results.join("  ·  ");
            }
            Command::RemoveUnit(path) => {
                self.status = self.remove_project_unit(&path).unwrap_or_else(|error| error);
            }
            Command::RemoveMissing => {
                // Só com todas as units lidas dá para saber quais não existem
                self.status = "Procurando o que sai do projeto...".into();
                self.removing_missing = true;
                self.refresh_units(true);
            }
            Command::DeleteUnit(path) => {
                self.status = self.delete_project_unit(&path).unwrap_or_else(|error| error);
            }
            Command::InstallExtension => {
                if let Err(error) = self.install_extension() {
                    self.status = error;
                }
            }
            Command::RenameForm { unit, name } => {
                self.status = self.rename_project_form(&unit, &name).unwrap_or_else(|error| error);
            }
            Command::RenameUnit { unit, name } => {
                self.status = self.rename_project_unit(&unit, &name).unwrap_or_else(|error| error);
            }
            Command::RenameProject { project, name } => {
                self.status = self.rename_project(&project, &name).unwrap_or_else(|error| error);
            }
            Command::RestoreVersion(version) => self.restore_version(version),
            Command::MoveTab { from, to } => self.move_tab(from, to),
            Command::SetProject(settings, icon) => {
                self.status = match self.set_project(&settings, &icon) {
                    Ok(()) => "Opções do projeto salvas.".into(),
                    Err(error) => error,
                };
            }
            Command::SetForms(forms) => {
                self.status = match self.set_forms(&forms) {
                    Ok(()) => "Opções do projeto salvas.".into(),
                    Err(error) => error,
                };
            }
            Command::SetPlatform(platform) => {
                if let Err(error) = self.set_platform(platform) {
                    self.status = error;
                }
            }
            Command::CreateModes => {
                if let Err(error) = self.edit_lpi(split_modes) {
                    self.status = error;
                }
            }
            Command::SetMode(mode) => {
                if self.is_building() {
                    self.status = "Espere a compilação terminar.".into();
                    return;
                }
                self.mode = Some(mode);
                self.reload_project();
                self.save_session();
            }
            Command::CloseProject => self.close_project(),
            Command::Open(path) => self.open(&path),
            Command::Activate(index) => self.activate(index),
            Command::Close(index) => self.close(index),
            Command::Save { overwrite } => {
                if let Some(index) = self.active {
                    self.save(index..index + 1, overwrite, Command::Save { overwrite: true });
                }
            }
            Command::SaveAll { overwrite } => {
                let all = 0..self.documents.len();
                self.save(all, overwrite, Command::SaveAll { overwrite: true });
            }
            Command::Compile => self.compile(AfterBuild::Nothing),
            Command::Build => self.compile_again(AfterBuild::Nothing, true),
            Command::Run => self.compile(AfterBuild::Run),
            Command::Debug => match &self.debugger {
                Some(_) => self.step(Step::Continue),
                None => self.compile(AfterBuild::Debug),
            },
            Command::Step(step) => self.step(step),
            Command::RunToCursor => {
                let place = self.document().map(|d| (d.path.clone(), d.buffer.cursor().line + 1));
                if let (Some(debugger), Some((file, line))) = (&mut self.debugger, place) {
                    debugger.run_to(&file, line);
                    self.execution = None;
                }
            }
            Command::ToggleBreakpoint(line) => self.toggle_breakpoint(line),
            Command::SelectFrame(index) => {
                if let Some(debugger) = &mut self.debugger {
                    debugger.select_frame(index);
                }
                self.show_frame();
            }
            Command::Expand(variable) => {
                if let Some(debugger) = &mut self.debugger {
                    debugger.expand(&variable);
                }
            }
            Command::AddWatch(text) => {
                if !self.watches.contains(&text) {
                    self.watches.push(text);
                }
                self.evaluate_watches();
            }
            Command::RemoveWatch(index) => {
                if index < self.watches.len() {
                    self.watches.remove(index);
                }
            }
            Command::Evaluate(text) => {
                if let Some(debugger) = &mut self.debugger {
                    debugger.evaluate(&text);
                }
            }
            Command::StopOnExceptions(on) => {
                self.stop_on_exceptions = on;
                if let Some(debugger) = &self.debugger {
                    debugger.set_exceptions(on);
                }
            }
            Command::Stop => {
                self.group_build = Default::default();
                if self.debugger.take().is_some() {
                    self.execution = None;
                    self.status = "Programa encerrado.".into();
                }
                if let Some(mut program) = self.program.take() {
                    program.stop();
                    self.status = "Programa encerrado.".into();
                }
                if self.build.take().is_some() {
                    self.progress = None;
                    self.status = "Compilação cancelada.".into();
                }
            }
            Command::ShowForm(show) => {
                if let Some(document) = self.active.and_then(|i| self.documents.get_mut(i)) {
                    document.show_form = show && document.form.is_some();
                    if document.show_form {
                        let id = document.id;
                        self.show_form(id);
                    }
                }
            }
            Command::GoTo { file, line, column } => {
                self.go_to(&file, Pos::new(line.saturating_sub(1), column.saturating_sub(1)));
            }
            Command::Select { file, from, to } => {
                if let Some(document) = self.document() {
                    self.history.push((document.path.clone(), document.buffer.cursor()));
                }
                self.go_to(&file, from);
                if let Some(document) = self.active.and_then(|i| self.documents.get_mut(i))
                    && same_file(&document.path, &file)
                {
                    let (from, to) = (document.buffer.clamp(from), document.buffer.clamp(to));
                    document.buffer.select(from, to);
                }
            }
            Command::SearchProject(query) => {
                let sources = self.source_files().into_iter().map(|path| {
                    let open = self.documents.iter().find(|d| same_file(&d.path, &path));
                    let text = open.filter(|d| d.buffer.modified()).map(|d| d.buffer.text());
                    (path, text)
                });
                let sources = sources.collect();
                self.search.start(query, sources);
            }
            Command::ReplaceInProject { query, with } => self.replace_in_project(&query, &with),
            Command::ClearSearch => self.search.clear(),
            Command::Ask(question) => self.ask(question),
            Command::Explain { document, revision, at } => self.ask_at(document, at, Question::Info(revision)),
            Command::AddUnit { unit, section } => self.add_unit_to_uses(&unit, section),
            Command::AddMissing { file, unit, section, line, column } => {
                // No arquivo que já está à vista o cursor fica onde está
                if !self.document().is_some_and(|d| !d.show_form && same_path(&d.path, &file)) {
                    self.execute(Command::GoTo { file: file.clone(), line, column });
                }
                if self.document().is_some_and(|d| same_file(&d.path, &file)) {
                    self.add_unit_to_uses(&unit, section);
                }
            }
            Command::RenameComponent { file, component, field } => {
                if !self.document().is_some_and(|d| same_path(&d.path, &file)) {
                    self.execute(Command::Open(file));
                }
                // Na fila: o formulário pode ainda estar abrindo
                let (prop, value) = ("Name".to_owned(), field);
                self.run(Command::Design(Action::SetProperty { name: component, prop, value, gesture: 0 }));
            }
            Command::RemoveUnused(unit) => self.remove_unused(unit.as_deref()),
            Command::IgnoreUnused(unit) => {
                self.status = format!("{unit} não será mais avisada. A lista fica nas opções da IDE, em Uses.");
                self.options.options.uses.ignored.push(unit);
            }
            Command::ToggleFold(line) => {
                if let Some(index) = self.active.filter(|i| !self.documents[*i].show_form) {
                    let buffer = &mut self.documents[index].buffer;
                    let line = line.unwrap_or(buffer.cursor().line);
                    if let Some(fold) = Blocks::new(buffer.lines()).fold_around(line) {
                        buffer.toggle_fold(fold.from, fold.to);
                    }
                }
            }
            Command::ToggleFolds => {
                if let Some(index) = self.active.filter(|i| !self.documents[*i].show_form) {
                    let buffer = &mut self.documents[index].buffer;
                    if !buffer.folded.is_empty() {
                        buffer.folded.clear();
                        self.reveal_cursor = true;
                        return;
                    }
                    for fold in Blocks::new(buffer.lines()).folds {
                        buffer.toggle_fold(fold.from, fold.to);
                    }
                    self.reveal_cursor = true;
                }
            }
            Command::ToggleComment => {
                if let Some(index) = self.active.filter(|i| !self.documents[*i].show_form) {
                    self.documents[index].buffer.toggle_comment();
                    self.reveal_cursor = true;
                }
            }
            Command::Format => self.format(),
            Command::OrganizeUses => match self.can_add_unit() {
                Ok(()) => {
                    self.organizing = self.document().map(|d| d.id);
                    self.refresh_units(true);
                    self.status = "Lendo as units para organizar o uses...".into();
                }
                Err(problem) => self.status = problem,
            },
            Command::Back => {
                if let Some((file, pos)) = self.history.pop() {
                    self.go_to(&file, pos);
                }
            }
            Command::InstallPackage(file) => {
                let known = self.designer.palette.iter().map(|i| i.class.clone()).collect();
                self.packages.install(&file, known);
            }
            Command::UninstallPackage(name) => {
                if self.packages.uninstall(&name) {
                    self.set_designer_packages();
                }
            }
            Command::InstallPlugin(file) => {
                let project = self.project.as_ref().map(|p| p.file.as_path());
                if let Err(error) = self.plugins.install(&file, project) {
                    self.status = error;
                }
            }
            Command::RemovePlugin(file) => {
                if let Err(error) = self.plugins.remove(&file) {
                    self.status = error;
                }
            }
            Command::RestartPlugin(file) => {
                let project = self.project.as_ref().map(|p| p.file.as_path());
                self.plugins.restart(&file, project);
            }
            Command::PluginMenu { plugin, id } => self.plugin_menu(plugin, &id),
            Command::Design(action @ (Action::Paste(_) | Action::PasteInto { .. })) => {
                // Um evento copiado de outro formulário chamaria um método que não existe
                let code = self.document().map(|d| d.buffer.text().to_lowercase());
                let class = self.designer.design.form_class.to_lowercase();
                let exists = |method: &str| {
                    let name = format!("{class}.{}", method.to_lowercase());
                    let ends = |rest: &str| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_');
                    code.as_ref().is_some_and(|code| {
                        code.match_indices(&name).any(|(at, _)| ends(&code[at + name.len()..]))
                    })
                };
                self.designer.run(match action {
                    Action::PasteInto { parent, text } => {
                        Action::PasteInto { parent, text: keep_links(&text, exists) }
                    }
                    Action::Paste(text) => Action::Paste(keep_links(&text, exists)),
                    other => other,
                });
            }
            Command::Design(Action::SetProperty { name, prop, value, .. })
                if prop == "Name" && !name.is_empty() =>
            {
                let code = self.document().map(|d| d.buffer.text()).unwrap_or_default();
                let form = self.document().and_then(|d| self.designer.form(d.id));
                let class = &self.designer.design.form_class;
                let mut methods = Vec::new();
                if let Some(form) = form {
                    let names = self.designer.design.renamed_fields(&name, &value);
                    for (old, new) in std::iter::once((name.clone(), value.clone())).chain(names) {
                        methods.extend(method_renames(&code, &form.lfm, class, &old, &new));
                    }
                }
                self.designer.run(Action::Rename { name, value, methods });
            }
            Command::Design(action) => self.designer.run(action),
        }
    }

    // ---- depuração ----

    fn step(&mut self, step: Step) {
        if let Some(debugger) = &mut self.debugger {
            debugger.step(step);
            if step != Step::Pause {
                self.execution = None;
            }
        }
    }

    fn toggle_breakpoint(&mut self, line: Option<usize>) {
        let Some(document) = self.document().filter(|d| d.language == Language::Pascal) else {
            return;
        };
        let line = line.unwrap_or(document.buffer.cursor().line) + 1;
        let file = document.path.clone();
        match self.breakpoints.iter().position(|b| b.file == file && b.line == line) {
            Some(index) => {
                self.breakpoints.remove(index);
            }
            None => self.breakpoints.push(Breakpoint { file, line, valid: true }),
        }
        if let Some(debugger) = &self.debugger {
            debugger.set_breaks(&self.breakpoints);
        }
    }

    fn evaluate_watches(&mut self) {
        if let Some(debugger) = &mut self.debugger {
            for watch in &self.watches {
                debugger.evaluate(watch);
            }
        }
    }

    /// O arquivo de uma rotina. O FPC às vezes grava só o nome dele.
    fn find_source(&self, file: &str) -> Option<PathBuf> {
        let path = PathBuf::from(file.replace('/', "\\"));
        if path.is_absolute() {
            return path.is_file().then_some(path);
        }
        let name = path.file_name()?;
        let open = self.documents.iter().map(|d| &d.path);
        let units = self.project.iter().flat_map(|p| &p.units);
        if let Some(path) = open.chain(units).find(|p| {
            p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name))
        }) {
            return Some(path.clone());
        }
        let project = self.project.as_ref()?;
        let folders = std::iter::once(project.folder())
            .chain(project.unit_paths.iter().map(PathBuf::as_path))
            .chain(project.include_paths.iter().map(PathBuf::as_path));
        folders.map(|f| f.join(&path)).find(|p| p.is_file())
    }

    /// Mostra a linha da rotina selecionada e avalia as expressões nela.
    fn show_frame(&mut self) {
        self.execution = None;
        let Some(debugger) = &self.debugger else { return };
        let place = debugger.stack.get(debugger.frame).filter(|f| f.line > 0).cloned();
        self.evaluate_watches();
        let Some(place) = place else { return };
        let Some(file) = self.find_source(&place.file) else { return };
        let line = place.line - 1;
        self.go_to(&file, Pos::new(line, 0));
        if let Some(document) = self.document().filter(|d| same_file(&d.path, &file)) {
            self.execution = Some((document.path.clone(), line));
        }
    }

    fn poll_debugger(&mut self) {
        let Some(debugger) = &mut self.debugger else { return };
        for event in debugger.poll() {
            match event {
                DebugEvent::Paused => {
                    self.show_frame();
                    self.wants_attention = true;
                    let text = self.debugger.as_ref().map(|d| d.text.clone()).unwrap_or_default();
                    self.status = text;
                }
                DebugEvent::Placed(list) => {
                    for (file, line, valid) in list {
                        let mut points = self.breakpoints.iter_mut();
                        if let Some(point) = points.find(|b| b.file == file && b.line == line) {
                            point.valid = valid;
                        }
                    }
                }
                DebugEvent::NoDebugInfo => {
                    let text = "O programa foi compilado sem informação de depuração: os pontos de \
                                parada não funcionam. Ligue-a nas opções do projeto, no Lazarus.";
                    self.messages.push(Message::new(Severity::Warning, text));
                }
                DebugEvent::Exited(code) => {
                    self.execution = None;
                    let text = format!("O programa terminou com o código {code}.");
                    self.messages.push(Message::new(Severity::Info, text));
                }
                DebugEvent::Failed(error) => {
                    self.messages.push(Message::new(Severity::Error, error));
                }
                DebugEvent::Closed => {
                    self.debugger = None;
                    self.execution = None;
                    for point in &mut self.breakpoints {
                        point.valid = true;
                    }
                }
            }
        }
    }

    // ---- plugins ----

    fn plugin_menu(&mut self, plugin: PathBuf, id: &str) {
        let document = self.document();
        let buffer = document.map(|d| &d.buffer);
        let cursor = buffer.map(TextBuffer::cursor).unwrap_or_default();
        let column = buffer.map_or(0, |b| b.lines()[cursor.line][..cursor.byte].chars().count());
        let event = Event::Menu {
            id,
            file: document.map(|d| d.path.as_path()),
            text: buffer.map(TextBuffer::text).unwrap_or_default(),
            selection: buffer.map(TextBuffer::selected_text).unwrap_or_default(),
            line: cursor.line + 1,
            column: column + 1,
        };
        self.plugins.send(&plugin, &event);
        self.plugin_edit = document.map(|d| PluginEdit {
            plugin,
            document: d.id,
            revision: d.buffer.revision,
            selection: d.buffer.selection(),
        });
    }

    fn poll_plugins(&mut self) {
        for (plugin, request) in self.plugins.poll() {
            match request {
                PluginRequest::Menu { .. } => {}
                PluginRequest::Status { text } => self.status = text,
                PluginRequest::Message { text, severity, file, line, column } => {
                    if self.messages.len() >= MAX_PLUGIN_MESSAGES {
                        continue;
                    }
                    let severity = match severity.as_str() {
                        "error" => Severity::Error,
                        "warning" => Severity::Warning,
                        _ => Severity::Info,
                    };
                    let (line, column) = (line.max(1), column.max(1));
                    self.messages.push(Message { file, line, column, ..Message::new(severity, text) });
                }
                PluginRequest::Replace { text, selection } => {
                    self.plugin_replace(&plugin, &text.replace("\r\n", "\n"), selection);
                }
                PluginRequest::Open { file, line: 0, .. } => self.run(Command::Open(file)),
                PluginRequest::Open { file, line, column } => {
                    self.run(Command::GoTo { file, line, column });
                }
                PluginRequest::Save => self.run(Command::SaveAll { overwrite: false }),
                PluginRequest::Compile => self.run(Command::Compile),
                PluginRequest::Run => self.run(Command::Run),
            }
        }
    }

    /// Só no texto que o plugin recebeu: o que a pessoa escreveu depois não pode se perder.
    fn plugin_replace(&mut self, plugin: &Path, text: &str, selection: bool) {
        let edit = self.plugin_edit.take_if(|e| e.plugin == plugin);
        let document = edit.as_ref().and_then(|edit| {
            let mut documents = self.documents.iter_mut();
            documents.find(|d| d.id == edit.document && d.buffer.revision == edit.revision)
        });
        let (Some(edit), Some(document)) = (edit, document) else {
            self.status = "O código mudou antes da resposta do plugin. Repita o comando.".into();
            return;
        };
        if document.buffer.read_only {
            self.status = "Este arquivo é somente leitura.".into();
            return;
        }
        if !selection {
            let old = document.buffer.text();
            replace_changed_part(&mut document.buffer, &old, text);
        } else if let Some((start, end)) = edit.selection {
            document.buffer.replace(start, end, text);
            let end = document.buffer.cursor();
            document.buffer.select(start, end);
        } else {
            document.buffer.insert(text);
        }
    }

    fn go_to(&mut self, file: &Path, pos: Pos) {
        self.open_file(file);
        let Some(document) = self.active.and_then(|i| self.documents.get_mut(i)) else { return };
        if same_file(&document.path, file) {
            document.show_form = false;
            document.buffer.move_to(pos, false);
            self.reveal_cursor = true;
        }
    }

    // ---- procurar no projeto ----

    /// Os arquivos de código do projeto ou, sem um projeto, os abertos.
    fn source_files(&self) -> Vec<PathBuf> {
        const CODE: &[&str] = &["pas", "pp", "inc", "lpr", "dpr"];
        let mut files: Vec<PathBuf> = Vec::new();
        let mut known = HashSet::new();
        let lazarus = lazarus_dir().canonicalize().ok();
        let mut add = |path: PathBuf| {
            // O mesmo arquivo pode vir por caminhos diferentes
            let Ok(real) = path.canonicalize() else { return };
            let outside = lazarus.as_ref().is_none_or(|l| !belongs(&real, l));
            if outside && known.insert(real) {
                files.push(path);
            }
        };
        if let Some(project) = &self.project {
            project.units.iter().cloned().for_each(&mut add);
            let folders = std::iter::once(project.folder())
                .chain(project.unit_paths.iter().map(PathBuf::as_path))
                .chain(project.include_paths.iter().map(PathBuf::as_path));
            for folder in folders {
                let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
                let mut found: Vec<PathBuf> =
                    entries.map(|e| e.path()).filter(|p| has_extension(p, CODE)).collect();
                found.sort();
                found.into_iter().for_each(&mut add);
            }
        }
        let open = self.documents.iter().filter(|d| d.language == Language::Pascal);
        open.map(|d| d.path.clone()).for_each(&mut add);
        files
    }

    /// Muda os textos na tela, e não os arquivos: dá para conferir e desfazer.
    fn replace_in_project(&mut self, query: &Query, with: &str) {
        // Abrir os arquivos não pode mudar o que está na tela
        let split = self.split.take();
        let before = self.active.and_then(|i| self.documents.get(i)).map(|d| d.id);
        let matcher = query.matcher();
        let (mut total, mut changed, mut failed) = (0, 0, 0);
        for path in self.source_files() {
            let mut index = self.documents.iter().position(|d| same_file(&d.path, &path));
            if index.is_none() {
                let Ok(text) = pascraft_files::read_text(&path) else {
                    failed += 1;
                    continue;
                };
                if !text.lines().any(|line| !matcher.matches(line).is_empty()) {
                    continue;
                }
                self.open_file(&path);
                index = self.documents.iter().position(|d| same_file(&d.path, &path));
            }
            let Some(index) = index else {
                failed += 1;
                continue;
            };
            let count = self.documents[index].buffer.replace_all(query, with);
            total += count;
            changed += usize::from(count > 0);
        }
        if let Some(index) = before.and_then(|id| self.index_of(id)) {
            self.split = None;
            self.activate(index);
        }
        self.split = split;
        self.search.clear();
        self.status = match total {
            0 => format!("\"{}\" não foi encontrado no projeto.", query.text),
            _ => format!(
                "{} em {}, ainda sem salvar.",
                counted(total, "troca"),
                counted(changed, "arquivo")
            ),
        };
        if failed > 0 {
            self.status += &format!(" Sem conseguir ler: {}.", counted(failed, "arquivo"));
        }
    }

    // ---- sessão ----

    /// Passa a guardar o que está aberto, e abre um arquivo ou o que estava aberto antes.
    pub fn start_session(&mut self, file: Option<PathBuf>) {
        self.session.start();
        if let Some(file) = file {
            self.run(Command::Open(file));
            return;
        }
        let Some(state) = self.session.last().filter(|_| self.options.options.reopen) else {
            return;
        };
        match &state.project {
            Some(project) if project.is_file() => {
                let saved = state.group.as_ref().and_then(|file| Group::read(file).ok());
                self.group = match saved {
                    Some((group, _)) => group,
                    None => Group { file: None, projects: state.group_projects.clone() },
                };
                self.open_project(&project.clone());
            }
            Some(project) => {
                self.status = format!("O projeto {} não existe mais.", project.display());
            }
            None => {
                self.restore(&state);
            }
        }
    }

    fn state(&self) -> ProjectState {
        let files = self.documents.iter().map(|d| OpenedFile {
            path: d.path.clone(),
            line: d.buffer.cursor().line,
            byte: d.buffer.cursor().byte,
            form: d.show_form,
            bookmarks: d.buffer.bookmarks.clone(),
        });
        ProjectState {
            project: self.project.as_ref().map(|p| p.file.clone()),
            files: files.collect(),
            active: self.active,
            split: self.split.and_then(|s| self.index_of(s.other?)),
            active_right: self.split.is_some_and(|s| s.active_right),
            breakpoints: self.breakpoints.iter().map(|b| (b.file.clone(), b.line)).collect(),
            watches: self.watches.clone(),
            removed: self.removed.clone(),
            mode: self.mode.clone(),
            group: self.group.file.clone().filter(|_| self.project.is_some()),
            group_projects: if self.group.is_unsaved() { self.group.projects.clone() } else { Vec::new() },
        }
    }

    pub fn save_session(&mut self) {
        let state = self.state();
        if let Err(error) = self.session.save(state) {
            self.messages.push(Message::new(Severity::Warning, error));
        }
    }

    /// Abre os arquivos de uma sessão. Falso se nenhum existe mais.
    fn restore(&mut self, state: &ProjectState) -> bool {
        let (mut active, mut other) = (None, None);
        for (index, file) in state.files.iter().enumerate().filter(|(_, f)| f.path.is_file()) {
            self.open_file(&file.path);
            let opened = self.documents.iter_mut().find(|d| same_file(&d.path, &file.path));
            let Some(document) = opened else { continue };
            document.show_form = file.form && document.form.is_some();
            let pos = document.buffer.clamp(Pos::new(file.line, file.byte));
            document.buffer.move_to(pos, false);
            // O arquivo pode ter mudado com a IDE fechada
            let lines = document.buffer.lines().len();
            document.buffer.bookmarks = file.bookmarks.iter().copied().filter(|(_, line)| *line < lines).collect();
            document.restored = true;
            if state.active == Some(index) {
                active = Some(document.id);
            } else if state.split == Some(index) {
                other = Some(document.id);
            }
        }
        for (file, line) in state.breakpoints.iter().filter(|(file, _)| file.is_file()) {
            self.breakpoints.push(Breakpoint { file: file.clone(), line: *line, valid: true });
        }
        self.watches = state.watches.clone();
        let index = active.and_then(|id| self.documents.iter().position(|d| d.id == id));
        if let Some(index) = index.or_else(|| self.documents.len().checked_sub(1)) {
            self.activate(index);
        }
        if active.is_some() && other.is_some() {
            self.split = Some(Split { other, active_right: state.active_right });
        }
        !self.documents.is_empty()
    }

    // ---- ajuda ao escrever ----

    fn ask(&mut self, question: Question) {
        if let Some(document) = self.document() {
            self.ask_at(document.id, document.buffer.cursor(), question);
        }
    }

    /// O projeto aberto ou, para um programa sozinho, o que vale para todos.
    fn project_for(&self, path: &Path) -> Option<Project> {
        let library = &self.options.options.library;
        self.project.clone().or_else(|| Some(Project::for_program(path).with_library(library)))
    }

    fn ask_at(&mut self, id: u64, cursor: Pos, question: Question) {
        let document = self.documents.iter().find(|d| d.id == id);
        let Some(document) = document.filter(|d| d.language == Language::Pascal) else {
            return;
        };
        let overlays = self.documents.iter().filter(|d| d.buffer.modified()).map(|d| Overlay {
            path: d.path.clone(),
            revision: d.buffer.revision,
            text: Arc::from(d.buffer.text()),
        });
        let request = Request {
            document: document.id,
            path: document.path.clone(),
            text: document.buffer.text(),
            cursor,
            question,
            project: self.project_for(&document.path),
            overlays: overlays.collect(),
        };
        self.assistant.ask(request);
    }

    /// Atualiza o índice das units. `hurry`: a pessoa está esperando por ele.
    pub fn refresh_units(&mut self, hurry: bool) {
        self.units_due = None;
        let Some(document) = self.document().filter(|d| d.language == Language::Pascal) else {
            return;
        };
        let path = document.path.clone();
        let overlays = self.documents.iter().filter(|d| d.buffer.modified()).map(|d| Overlay {
            path: d.path.clone(),
            revision: d.buffer.revision,
            text: Arc::from(d.buffer.text()),
        });
        let overlays = overlays.collect();
        self.units.refresh(&path, self.project.as_ref(), overlays, hurry);
    }

    /// Diz por que o arquivo ativo não pode receber uma unit no `uses`.
    pub fn can_add_unit(&self) -> Result<(), String> {
        let document = self.document().ok_or("Abra o código que vai usar a unit.")?;
        if document.language != Language::Pascal || has_extension(&document.path, &["inc"]) {
            return Err("Só uma unit ou um programa em Pascal tem uses.".into());
        }
        if document.buffer.read_only {
            return Err("Este arquivo é somente leitura.".into());
        }
        Ok(())
    }

    pub fn can_format(&self) -> Result<(), String> {
        let document = self.document().filter(|d| !d.show_form).ok_or("Abra o código que vai ser formatado.")?;
        if document.language != Language::Pascal {
            return Err("Só dá para formatar código Pascal.".into());
        }
        if document.buffer.read_only {
            return Err("Este arquivo é somente leitura.".into());
        }
        Ok(())
    }

    fn format(&mut self) {
        if let Err(error) = self.can_format() {
            self.status = error;
            return;
        }
        let Some(index) = self.active else { return };
        let options = &self.options.options;
        let buffer = &mut self.documents[index].buffer;
        let only = selected_lines(buffer);
        self.status = match format_code(buffer.lines(), options.editor.indent, &options.format, only) {
            Ok(changes) if changes.is_empty() => "O código já está formatado.".into(),
            Ok(changes) => {
                buffer.change_each(&changes);
                self.reveal_cursor = true;
                "Código formatado. Ctrl+Z volta como estava.".into()
            }
            Err(error) => format!("O código não foi formatado: {error}."),
        };
    }

    fn add_unit_to_uses(&mut self, unit: &str, section: Section) {
        let result = self.can_add_unit().and_then(|()| {
            let code = self.document().map(|d| d.buffer.text()).unwrap_or_default();
            Ok((add_to_uses(&code, unit, section)?, code))
        });
        let added = result.is_ok();
        self.status = match (result, self.active) {
            (Ok((new, old)), Some(index)) => {
                replace_changed_part(&mut self.documents[index].buffer, &old, &new);
                if has_sections(&new) {
                    format!("{unit} está no uses da {}.", section.title())
                } else {
                    format!("{unit} está no uses.")
                }
            }
            (Err(problem), _) => problem,
            _ => return,
        };
        if added && self.options.options.uses.after_adding && !self.units.index().is_empty() {
            let done = std::mem::take(&mut self.status);
            // O que não dá para organizar já está adicionado, e isso basta
            self.organize_uses();
            self.status = done;
        }
        if added && let Some(index) = self.active {
            self.documents[index].shift_problems(&mut self.breakpoints);
            self.find_fixes();
        }
    }

    /// Procura as units que têm os nomes que o compilador não achou.
    fn find_fixes(&mut self) {
        let shown = self.documents.iter().flat_map(|d| &d.problems).chain(&self.messages);
        let renames = shown.clone().filter_map(|message| {
            let (field, component) = pascraft_orphans::named_in(&message.text)?;
            let remedy = Remedy::Component(component.to_owned());
            Some(Fix { message: message.clone(), name: field.to_owned(), remedy })
        });
        let mut found: Vec<Fix> = renames.collect();
        let mut files: Vec<(&Path, Vec<&Message>)> = Vec::new();
        for message in shown.filter(|m| missing_in(&m.text).is_some()) {
            let Some(file) = &message.file else { continue };
            match files.iter_mut().find(|(path, _)| path == file) {
                Some((_, list)) if list.contains(&message) => {}
                Some((_, list)) => list.push(message),
                None => files.push((file, vec![message])),
            }
        }
        let index = self.units.index();
        for (path, messages) in files {
            let open = self.documents.iter().find(|d| same_path(&d.path, path));
            let include = has_extension(path, &["inc"]);
            if include || open.is_some_and(|d| d.buffer.read_only) {
                continue;
            }
            if let Some(source) = self.source_of(path) {
                found.extend(fixes(&source, path, &messages, &index));
            }
        }
        self.fixes = found;
    }

    /// As units que resolvem este erro.
    pub fn fix_of(&self, message: &Message) -> Option<&Fix> {
        self.fixes.iter().find(|fix| fix.message == *message)
    }

    /// Sublinha as units que podem sair do `uses`.
    fn mark_unused(&mut self, id: u64) {
        let Some(document) = self.documents.iter().find(|d| d.id == id) else { return };
        let (mut found, mut found_acting) = (Vec::new(), Vec::new());
        let links = self.designer.form(id).map(|f| linked_forms(&f.lfm)).unwrap_or_default();
        let linked: Vec<String> = match links.is_empty() {
            true => Vec::new(),
            false => {
                let mut forms = self.project_forms();
                forms.retain(|f| links.contains(&f.name.to_lowercase()));
                forms.into_iter().map(|f| f.unit.to_lowercase()).collect()
            }
        };
        let options = &self.options.options.uses;
        if !options.hide_unused && !document.buffer.read_only {
            let (code, index) = (document.buffer.text(), self.units.index());
            let mut names = document.accused.0.clone();
            if document.accused.1 != document.buffer.revision {
                // O código mudou depois: o que apareceu nele pode ser da unit
                let written = names_of(&code);
                names.retain(|unit| !index.mentioned(unit, &written));
            }
            let main = self.project.as_ref().filter(|p| p.units.iter().any(|u| same_file(u, &document.path)));
            let program = main.and_then(|p| self.source_of(&p.main)).unwrap_or_default();
            let read = |path: &Path| self.source_of(path);
            let around = Around { index: &index, ignored: &options.ignored, program: &program, read: &read };
            let message = |at: usize, severity: Severity, text: String| {
                let start = code[..at].rfind('\n').map_or(0, |n| n + 1);
                Message {
                    file: Some(document.path.clone()),
                    line: code[..at].matches('\n').count() + 1,
                    column: at - start + 1,
                    ..Message::new(severity, text)
                }
            };
            // A que só o formulário usa, em uma ligação como "Dados.Conn", não aparece no código
            let mut free = removable(&code, &names, &around);
            free.retain(|(unit, _)| !linked.contains(&unit.to_lowercase()));
            for (unit, at) in acting(&code, &around) {
                if linked.contains(&unit.to_lowercase()) {
                    continue;
                }
                if !free.iter().any(|(u, _)| *u == unit) {
                    let message = message(at, Severity::Info, acting_text(&unit));
                    found_acting.push((unit, message));
                }
            }
            for (unit, at) in free {
                let message = message(at, Severity::Hint, unused_text(&unit));
                found.push((unit, message));
            }
        }
        if let Some(document) = self.documents.iter_mut().find(|d| d.id == id) {
            document.links = links;
            document.problems.retain(|p| !matches!(p.severity, Severity::Hint | Severity::Info));
            for (found, units) in [(found, &mut document.unused), (found_acting, &mut document.acting)] {
                let (names, messages): (Vec<_>, Vec<_>) = found.into_iter().unzip();
                *units = names;
                document.problems.extend(messages);
            }
        }
    }

    fn remove_unused(&mut self, only: Option<&str>) {
        if let Err(problem) = self.can_add_unit() {
            self.status = problem;
            return;
        }
        let Some(index) = self.active else { return };
        // O código pode ter mudado depois do último aviso
        self.mark_unused(self.documents[index].id);
        let document = &mut self.documents[index];
        // As que rodam ao iniciar só saem quando a pessoa pede aquela
        let units: Vec<String> = match only {
            Some(only) => document.unused.iter().chain(&document.acting).filter(|u| *u == only).cloned().collect(),
            None => document.unused.clone(),
        };
        self.status = match &units[..] {
            [] => "Nenhuma unit para tirar do uses.".into(),
            [unit] => format!("{unit} saiu do uses."),
            units => format!("{} saíram do uses.", units.join(", ")),
        };
        let old = document.buffer.text();
        let new = units.iter().fold(old.clone(), |code, unit| remove_from_program(&code, unit, None));
        if new != old {
            replace_changed_part(&mut document.buffer, &old, &new);
            document.accused.0.retain(|a| !units.iter().any(|u| u.eq_ignore_ascii_case(a)));
            let id = document.id;
            document.shift_problems(&mut self.breakpoints);
            self.mark_unused(id);
        }
    }

    /// Devolve o que dizer à pessoa.
    fn organize_uses(&mut self) -> String {
        let Some(index) = self.active else { return String::new() };
        if let Err(problem) = self.can_add_unit() {
            return problem;
        }
        let units = self.units.index();
        let options = &self.options.options;
        let buffer = &mut self.documents[index].buffer;
        let old = buffer.text();
        let result = match organize(&old, &units, &options.uses, options.editor.margin) {
            Ok(result) => result,
            Err(problem) => return problem,
        };
        let mut text = if result.code == old {
            "O uses já estava organizado.".to_owned()
        } else {
            replace_changed_part(buffer, &old, &result.code);
            "O uses está organizado.".to_owned()
        };
        if let Some(Kept { first, second, shared }) = result.kept.first() {
            text += &match shared.as_str() {
                "" => format!(" {second} continua depois de {first}: uma delas não foi achada."),
                _ => format!(" {second} continua depois de {first}: {shared} existe nas duas."),
            };
        }
        text
    }

    /// Pergunta de novo o que não será compilado, se um código na tela mudou.
    fn ask_inactive(&mut self) {
        if self.assistant.busy() {
            return;
        }
        let other = self.split.and_then(|s| s.other);
        let active = self.active.and_then(|i| self.documents.get(i)).map(|d| d.id);
        let Some(document) = self.documents.iter_mut().find(|d| {
            (Some(d.id) == active || Some(d.id) == other) && d.inactive_asked != d.buffer.revision
        }) else {
            return;
        };
        document.inactive_asked = document.buffer.revision;
        let has_if = |line: &String| line.as_bytes().windows(3).any(|w| w.eq_ignore_ascii_case(b"$if"));
        // Um .inc depende de quem o inclui: marcar sem saber enganaria
        if document.language != Language::Pascal
            || has_extension(&document.path, &["inc"])
            || !document.buffer.lines().iter().any(has_if)
        {
            document.inactive.clear();
            return;
        }
        let (id, path, text) = (document.id, document.path.clone(), document.buffer.text());
        let project = self.project_for(&path);
        self.assistant.ask(Request {
            document: id,
            path,
            text,
            cursor: Pos::default(),
            question: Question::Inactive,
            project,
            overlays: Vec::new(),
        });
    }

    fn poll_assistant(&mut self) {
        while let Some(answer) = self.assistant.poll() {
            match answer {
                Answer::Nothing => {}
                Answer::Info(found) => self.name_info = Some(found),
                Answer::Completion { document, completion } => {
                    if !completion.reason.is_empty() {
                        self.status.clone_from(&completion.reason);
                    }
                    self.completion = Some((document, completion));
                }
                Answer::Inactive { document, parts } => {
                    if let Some(document) = self.documents.iter_mut().find(|d| d.id == document) {
                        document.inactive = parts;
                    }
                }
                Answer::Target(Ok(target)) => {
                    if let Some(document) = self.document() {
                        self.history.push((document.path.clone(), document.buffer.cursor()));
                    }
                    self.go_to(&target.file, target.pos);
                }
                Answer::Target(Err(reason)) => self.status = reason,
            }
        }
    }

    /// O projeto com que um arquivo é compilado. None: não dá para saber.
    fn project_of(&self, path: &Path) -> Option<Project> {
        let Some(project) = &self.project else { 
            let library = &self.options.options.library;
            return Some(Project::for_program(path).with_library(library).with_packages(libraries()));
        };
        let folder = path.parent()?;
        let known = project.units.iter().any(|unit| same_file(unit, path))
            || same_file(folder, project.folder())
            || project.unit_paths.iter().any(|p| same_file(p, folder));
        // Ao verificar antes de salvar, o projeto ainda não pede as da IDE que o código já usa
        known.then(|| project.clone().with_packages(libraries()))
    }

    fn poll_check(&mut self) {
        if let Some(result) = self.check.poll()
            && let Some(document) = self.documents.iter_mut().find(|d| d.id == result.document)
            && document.buffer.revision == result.revision
        {
            let mut messages = result.messages;
            let failed = messages.iter().any(|m| m.severity == Severity::Error);
            let accused = take_accused(&mut messages, &document.path);
            if !failed {
                document.accused = (accused, result.revision);
            }
            document.problems = messages;
            document.problem_lines = document.buffer.lines().len();
            let (id, path) = (document.id, document.path.clone());
            let project = self.project.as_ref();
            let foreign = project.map(|p| self.own_problems(p, Some(&path))).unwrap_or_default();
            if let Some(document) = self.documents.iter_mut().find(|d| d.id == id) {
                document.problems.extend(foreign);
            }
            self.mark_unused(id);
            self.find_fixes();
            // Uma unit nova, ou nenhuma ainda lida: o índice pode estar atrasado
            let missing = |m: &Message| missing_in(&m.text).is_some() && self.fix_of(m).is_none();
            let late = self.documents.iter().any(|d| d.id == id && d.problems.iter().any(missing));
            if late && self.units_due.is_none() && !self.units.busy() {
                self.units_due = Some(Instant::now());
            }
        }
        let options = &self.options.options.uses;
        if self.marked.1 != *options || !Arc::ptr_eq(&self.marked.0, &self.units.index()) {
            self.marked = (self.units.index(), options.clone());
            for id in self.documents.iter().map(|d| d.id).collect::<Vec<_>>() {
                self.mark_unused(id);
            }
            self.find_fixes();
        }
        let Some(index) = self.active else { return };
        let document = &mut self.documents[index];
        let revision = document.buffer.revision;
        if document.seen.0 != revision {
            document.seen = (revision, Instant::now());
            let moved = document.problem_lines != document.buffer.lines().len();
            document.shift_problems(&mut self.breakpoints);
            // Os erros mudaram de linha
            if moved && !self.fixes.is_empty() {
                self.find_fixes();
            }
        }
        let document = &self.documents[index];
        let pascal = document.language == Language::Pascal
            && !has_extension(&document.path, &["inc"])
            && !document.buffer.read_only;
        let document = &mut self.documents[index];
        if !pascal {
            document.checked = revision;
        }
        let idle = document.seen.1.elapsed() >= CHECK_DELAY;
        if document.checked == revision || !idle || self.build.is_some() || self.designer.busy() {
            return;
        }
        document.checked = revision;
        let document = &self.documents[index];
        let Some(project) = self.project_of(&document.path) else { return };
        let open = |d: &Document| OpenFile {
            path: d.path.clone(),
            text: d.buffer.file_text(),
            lfm: self.designer.form(d.id).map(|f| f.lfm.clone()),
        };
        let others = self.documents.iter().filter(|d| {
            d.id != document.id && d.buffer.modified() && d.language == Language::Pascal
        });
        let (id, main, others) = (document.id, open(document), others.map(open).collect());
        if let Err(error) = self.check.start(id, revision, &project, main, others) {
            self.status = format!("Não foi possível verificar o código: {error}");
        }
    }

    // ---- arquivos ----

    fn open(&mut self, path: &Path) {
        if has_extension(path, &["lpg"]) {
            if let Err(error) = self.open_group(path) {
                self.status = format!("Não foi possível abrir {}: {error}", path.display());
            }
            return;
        }
        let project = path.with_extension("lpi");
        // O programa do projeto aberto é só mais um arquivo: reabrir o projeto fecharia os outros
        let ours = self.project.as_ref().is_some_and(|p| same_file(&p.main, path));
        if !ours && has_extension(path, &["lpi", "lpr"]) && project.is_file() {
            self.open_project(&project);
        } else if has_extension(path, &["lfm"])
            && let Some(unit) = ["pas", "pp"].map(|e| path.with_extension(e)).iter().find(|u| u.is_file())
        {
            self.open_file(unit);
            self.execute(Command::ShowForm(true));
        } else {
            self.open_file(path);
        }
    }

    // ---- grupo de projetos ----

    /// Falso se era para salvar e algum arquivo não foi gravado.
    fn saved_before(&mut self, save: bool) -> bool {
        !save || self.save(0..self.documents.len(), false, Command::SaveAll { overwrite: true })
    }

    fn open_group(&mut self, file: &Path) -> Result<(), String> {
        let (group, active) = Group::read(file)?;
        let active = active.filter(|p| p.is_file());
        let first = self.session.latest_of(&group.projects).or(active);
        let first = first.or_else(|| group.projects.iter().find(|p| p.is_file()).cloned());
        let first = first.ok_or("nenhum dos projetos do grupo existe mais.")?;
        let missing: Vec<String> = group.projects.iter().filter(|p| !p.is_file()).map(|p| file_name(p)).collect();
        let old = std::mem::replace(&mut self.group, group);
        // O projeto pode já estar aberto, sozinho
        if self.project.as_ref().is_none_or(|p| !same_path(&p.file, &first)) {
            self.open_project(&first);
        }
        if self.project.as_ref().is_none_or(|p| !same_path(&p.file, &first)) {
            self.group = old;
            return Err(std::mem::take(&mut self.status));
        }
        if !missing.is_empty() {
            self.status = format!("Não estão mais no disco: {}.", missing.join(", "));
        }
        self.save_session();
        Ok(())
    }

    /// Grava a lista, se o grupo já tem um arquivo.
    fn write_group(&self) -> Result<(), String> {
        let Some(file) = &self.group.file else { return Ok(()) };
        let failed = |e: String| format!("O grupo {} não foi salvo: {e}", self.group.name());
        let old = std::fs::read_to_string(file).ok();
        let text = self.group.write(old.as_deref(), file).map_err(failed)?;
        if old.as_ref() == Some(&text) {
            return Ok(());
        }
        pascraft_files::write_text(file, &text).map_err(|e| failed(e.to_string()))
    }

    fn save_group_as(&mut self, file: &Path) -> Result<(), String> {
        if self.group.projects.is_empty() {
            return Err("Abra um projeto antes de salvar o grupo.".into());
        }
        // Na mesma pasta, o que o Lazarus guardou no arquivo anterior ainda vale
        let near = self.group.file.as_ref().filter(|old| old.parent() == file.parent());
        let old = near.and_then(|old| std::fs::read_to_string(old).ok());
        let failed = |e: String| format!("O grupo não foi salvo: {e}");
        let text = self.group.write(old.as_deref(), file).map_err(failed)?;
        pascraft_files::write_text(file, &text).map_err(|e| failed(e.to_string()))?;
        self.group.file = Some(file.to_owned());
        self.save_session();
        Ok(())
    }

    fn remove_from_group(&mut self, path: &Path) -> Result<(), String> {
        if self.is_building() {
            return Err("Espere a compilação terminar.".into());
        }
        let is_open = |s: &Self| s.project.as_ref().is_some_and(|p| same_path(&p.file, path));
        if is_open(self) {
            let other = self.group.projects.iter().find(|p| !same_path(p, path) && p.is_file()).cloned();
            self.open(&other.ok_or("É o único projeto do grupo.")?);
            if is_open(self) {
                return Err(std::mem::take(&mut self.status)); // o outro não abriu
            }
        }
        self.group.projects.retain(|p| !same_path(p, path));
        self.write_group()?;
        self.save_session();
        self.status = format!("{} saiu do grupo. Os arquivos continuam no disco.", file_name(path));
        Ok(())
    }

    /// Outro projeto do grupo, como está no disco. None: não dá para ler.
    pub fn neighbor(&mut self, file: &Path) -> Option<&Project> {
        let time = modified(file);
        if self.neighbors.get(file).is_none_or(|(seen, _)| *seen != time) {
            let project = self.load_neighbor(file).ok();
            self.neighbors.insert(file.to_owned(), (time, project));
        }
        self.neighbors.get(file)?.1.as_ref()
    }

    /// No modo em que ele foi usado pela última vez.
    fn load_neighbor(&self, file: &Path) -> Result<Project, String> {
        let mode = self.session.state_of(file).and_then(|s| s.mode);
        let project = Project::load_mode(file, &lazarus_dir(), mode.as_deref())?;
        Ok(project.with_library(&self.options.options.library))
    }

    /// O projeto deste arquivo, aberto ou só no grupo.
    fn project_at(&self, file: &Path) -> Result<Project, String> {
        match self.project.as_ref().filter(|p| same_path(&p.file, file)) {
            Some(project) => Ok(project.clone()),
            None => self.load_neighbor(file),
        }
    }

    fn clean_project(&mut self, file: &Path) -> Result<String, String> {
        if self.is_building() || self.is_running() {
            return Err("Espere a compilação terminar, ou pare o programa, antes de limpar.".into());
        }
        let project = self.project_at(file)?;
        let target = format!("{}, {}", project.mode, project.platform.name());
        Ok(match clean(&project)? {
            0 => format!("Não havia nada para limpar em {} ({target}).", project.name()),
            count => format!("{} limpo ({target}): {} a menos.", project.name(), counted(count, "arquivo")),
        })
    }

    fn compile_projects(&mut self, projects: Vec<PathBuf>, rebuild: bool, retry: Command) {
        if self.is_building() {
            return;
        }
        if self.is_running() {
            self.status = "O programa ainda está aberto. Pare-o antes de compilar.".into();
            return;
        }
        if projects.is_empty() {
            self.status = "Abra um projeto para compilar.".into();
            return;
        }
        if !self.save(0..self.documents.len(), false, retry) {
            return;
        }
        self.save_session();
        self.messages.clear();
        self.status.clear();
        self.rebuild = rebuild;
        let count = projects.len();
        self.group_build = (projects.into(), count);
        self.compile_next();
    }

    /// Compila o próximo do grupo. Para no primeiro que falha.
    fn compile_next(&mut self) {
        let Some(file) = self.group_build.0.pop_front() else {
            let count = std::mem::take(&mut self.group_build.1);
            if count > 1 {
                let text = format!("Grupo compilado: {}.", counted(count, "projeto"));
                self.messages.push(Message::new(Severity::Info, text));
            }
            return;
        };
        let active = self.project.as_ref().is_some_and(|p| same_path(&p.file, &file));
        let load = |s: &Self| if active { s.load_project(&file) } else { s.load_neighbor(&file) };
        let started = load(self).and_then(|project| {
            // As conferências são as do projeto aberto: por um instante, é este
            let removed = self.session.state_of(&file).map(|s| s.removed).unwrap_or_default();
            let old = (!active).then(|| {
                (self.project.replace(project), std::mem::replace(&mut self.removed, removed))
            });
            let started = self.next_build_number().and_then(|()| load(self)).map(|project| {
                self.start_build(project, AfterBuild::Nothing)
            });
            if let Some((project, removed)) = old {
                (self.project, self.removed) = (project, removed);
            }
            started
        });
        match started {
            Ok(true) => {}
            Ok(false) => {
                self.group_build = Default::default();
                self.go_to_first_error();
            }
            Err(error) => {
                self.group_build = Default::default();
                let text = format!("{}: {error}", file_name(&file));
                self.messages.push(Message::new(Severity::Error, text));
            }
        }
    }

    fn load_project(&self, file: &Path) -> Result<Project, String> {
        Ok(Project::load_mode(file, &lazarus_dir(), self.mode.as_deref())?.with_library(&self.options.options.library))
    }

    /// O Lazarus e o Boss também escrevem no .lpi: traz o que mudou nele.
    fn poll_project(&mut self) {
        if self.project_checked.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.project_checked = Instant::now();
        let Some(file) = self.project.as_ref().map(|p| p.file.clone()) else { return };
        let time = modified(&file);
        let library = self.library != self.options.options.library;
        if time.is_some() && time != self.project_seen || library {
            self.reload_project();
        }
    }

    /// O designer de um projeto do LMX tem também o pacote dele, mesmo sem estar instalado.
    fn set_designer_packages(&mut self) {
        let lmx = self.project.as_ref().is_some_and(Project::is_lmx);
        let mut packages = self.packages.refs();
        if lmx && !packages.iter().any(|(name, _)| name.eq_ignore_ascii_case(LMX)) {
            packages.push((LMX.into(), None));
        }
        self.designer.set_packages(packages, lmx);
        self.ask_classes();
    }

    /// Pergunta ao designer quais componentes do projeto não estão instalados.
    fn ask_classes(&mut self) {
        self.missing.clear();
        let mut classes: Vec<String> = Vec::new();
        for (_, _, lfm) in self.project_lfms() {
            classes.extend(components(&lfm).into_iter().map(|(_, class)| class.to_owned()));
        }
        classes.sort_unstable();
        classes.dedup();
        // Um frame do projeto, escrito como um componente qualquer
        let own = self.form_origins();
        classes.retain(|class| !own.iter().any(|o| o.class.eq_ignore_ascii_case(class)));
        if !classes.is_empty() {
            self.designer.ask_classes(&classes);
        }
    }

    /// A unit, o código e o .lfm de cada formulário do projeto.
    fn project_lfms(&self) -> Vec<(PathBuf, String, String)> {
        let units = self.project.iter().flat_map(|p| &p.units);
        units.filter_map(|unit| self.unit_texts(unit).map(|(code, lfm)| (unit.clone(), code, lfm))).collect()
    }

    fn found_missing(&mut self, classes: Vec<String>) {
        let forms = self.project_lfms();
        let place = |class: &str| {
            let names = |lfm: &str| -> Vec<String> {
                let mine = components(lfm).into_iter().filter(|(_, c)| c.eq_ignore_ascii_case(class));
                mine.map(|(name, _)| name.to_owned()).collect()
            };
            let places = forms.iter().map(|(unit, _, lfm)| (unit.clone(), names(lfm)));
            places.filter(|(_, names)| !names.is_empty()).collect()
        };
        self.missing = classes
            .into_iter()
            .map(|class| MissingClass { places: place(&class), class })
            .filter(|m: &MissingClass| !m.places.is_empty())
            .collect();
        self.ask_missing = std::mem::take(&mut self.just_opened) && !self.missing.is_empty();
    }

    fn remove_missing(&mut self) -> Result<String, String> {
        let classes: Vec<String> = self.missing.iter().map(|m| m.class.clone()).collect();
        if classes.is_empty() {
            return Ok("Nenhum componente para remover.".into());
        }
        let affected = |lfm: &str| components(lfm).iter().any(|(_, c)| classes.iter().any(|m| m.eq_ignore_ascii_case(c)));
        // Salvar antes mostra logo se outro programa mudou algum destes arquivos
        for (unit, _, lfm) in self.project_lfms() {
            if affected(&lfm)
                && let Some(index) = self.open_document(&unit)
                && !self.save(index..index + 1, false, Command::Save { overwrite: true })
            {
                return Err(self.status.clone());
            }
        }
        // Os que vêm de um formulário aparecem também nos que herdam dele e nos que o usam
        let forms = self.project_lfms();
        let mut gone: Vec<String> = Vec::new();
        for (_, _, lfm) in &forms {
            let form = form_name(lfm).map_or("", |f| f.0);
            let names = remove_classes(lfm, &classes).1;
            gone.extend(names.into_iter().map(|name| format!("{form}.{name}")));
        }
        let index = self.units.index();
        // Sem o Lazarus inteiro lido, uma unit dele pareceria não existir
        let complete = ["sysutils", "classes", "forms", "stdctrls"].iter().all(|u| index.origin(u).is_some());
        let project = self.project.as_ref().ok_or("Nenhum projeto aberto.")?;
        let finder = PackageFinder::for_user(&lazarus_dir());
        let owners = finder.resolve(&project.packages).owners;
        // Os pacotes de componentes que o projeto pede e a IDE não tem
        let mut lost = project.packages.clone();
        lost.retain(|(name, file)| {
            let used = finder.resolve(&[(name.clone(), file.clone())]);
            let registers = used.register.iter().any(|(p, _)| p.eq_ignore_ascii_case(name));
            !self.packages.is_installed(name) && (registers || !used.warnings.is_empty())
        });
        let is_lost = |unit: &str| {
            let owner = owners.get(&unit.to_lowercase());
            owner.is_some_and(|(name, _)| lost.iter().any(|(l, _)| l.eq_ignore_ascii_case(name)))
        };
        let (mut plan, mut count, mut left) = (Vec::new(), 0, Vec::new());
        for (unit, code, lfm) in &forms {
            let form = form_name(lfm).map_or("", |f| f.0);
            let (text, names) = remove_classes(lfm, &classes);
            let mut links = gone.clone();
            links.extend(names.iter().cloned());
            // Um formulário herdado aponta para o que é da origem sem dizer de quem é
            if inherited_class(lfm).is_some() {
                links.extend(gone.iter().filter_map(|g| g.split_once('.')).map(|(_, name)| name.to_owned()));
            }
            let text = unlink(&text, &links);
            if text != *lfm {
                plan.push((unit.with_extension("lfm"), text));
            }
            if names.is_empty() {
                continue;
            }
            count += names.len();
            let old: Vec<Component> =
                names.iter().map(|name| Component { name: name.clone(), ..Default::default() }).collect();
            let class = form_class(lfm).unwrap_or_default();
            let mut new = sync_fields(code, &class, &old, &[])
                .ok_or_else(|| format!("A classe {class} não está em {}.", file_name(unit)))?;
            // A unit deles sai junto, se nada mais no código é dela
            let written = names_of(&new);
            for (used, _) in used_units(&new) {
                let unknown = complete && index.origin(&used).is_none();
                if unknown || is_lost(&used) && !index.mentioned(&used, &written) {
                    new = remove_from_program(&new, &used, None);
                }
            }
            left.extend(names.iter().filter(|n| mentions(&new, n)).map(|n| format!("{form}.{n}")));
            if new != *code {
                plan.push((unit.clone(), new));
            }
        }
        // O pacote sai do projeto quando nenhuma unit dele é mais usada
        let main = self.program_text().unwrap_or_default();
        let planned = |unit: &PathBuf| plan.iter().find(|(p, _)| p == unit).map(|(_, text)| text.clone());
        let codes = project.units.iter().filter_map(|u| planned(u).or_else(|| self.source_of(u)));
        let used: Vec<String> = codes
            .chain([main])
            .flat_map(|code| used_units(&code).into_iter().map(|(u, _)| u.to_lowercase()).collect::<Vec<_>>())
            .collect();
        let names: Vec<String> = lost.into_iter().map(|(name, _)| name).collect();
        let free = names.into_iter().filter(|name| {
            !used.iter().any(|unit| owners.get(unit).is_some_and(|(owner, _)| owner.eq_ignore_ascii_case(name)))
        });
        let free: Vec<String> = free.collect();
        let list = match free.is_empty() {
            true => None,
            false => self.change_list(|text| remove_packages(text, &free)).ok().flatten(),
        };
        let files = plan.len();
        self.apply_plan(plan, list)?;
        self.missing.clear();
        self.reload_project();
        self.ask_classes();
        let removed = match count {
            1 => "1 componente saiu".to_owned(),
            n => format!("{n} componentes saíram"),
        };
        let mut text = format!("{removed} do projeto. Mudou em {}.", counted(files, "arquivo"));
        if !left.is_empty() {
            text += &format!(" O código ainda usa {}: compilar mostra onde.", left.join(", "));
        }
        Ok(text)
    }

    /// Reabre o designer só se o projeto trocou de biblioteca.
    fn match_designer(&mut self) {
        if self.project.as_ref().is_some_and(Project::is_lmx) != self.designer.is_lmx() {
            self.set_designer_packages();
        }
    }

    fn reload_project(&mut self) {
        let Some(old) = &self.project else { return };
        let file = old.file.clone();
        let new = if has_extension(&file, &["lpi"]) {
            self.load_project(&file)
        } else {
            Ok(Project::for_program(&file).with_library(&self.options.options.library))
        };
        self.library.clone_from(&self.options.options.library);
        // Pode estar escrito pela metade: a próxima conferência tenta de novo
        let Ok(new) = new else { return };
        self.project = Some(new);
        self.match_designer();
        self.project_seen = modified(&file);
        self.search.clear();
        // As units de uma biblioteca que acabou de entrar
        self.units_due = Some(Instant::now());
        // Um erro de unit que faltava pode ter deixado de existir
        for document in &mut self.documents {
            document.checked = u64::MAX;
            document.inactive_asked = u64::MAX;
        }
    }

    /// As opções do projeto, como estão no .lpi. None: não há um.
    pub fn settings(&self) -> Option<Settings> {
        let file = &self.project.as_ref()?.file;
        let text = has_extension(file, &["lpi"]).then(|| pascraft_files::read_text(file).ok())??;
        Some(Settings::read_mode(&text, &self.project.as_ref()?.mode))
    }

    /// Como escrever uma pasta no .lpi: a partir da pasta dele, se der.
    pub fn path_in_project(&self, folder: &Path) -> String {
        let Some(project) = &self.project else { return folder.display().to_string() };
        let text = pascraft_files::read_text(&project.file).unwrap_or_default();
        relative(&text, project.folder(), folder)
    }

    fn set_project(&mut self, settings: &Settings, icon: &IconChange) -> Result<(), String> {
        if self.is_building() {
            return Err("Espere a compilação terminar.".into());
        }
        let before = self.settings().ok_or("Este programa não tem um .lpi.")?;
        if settings.platform != before.platform {
            can_build(&lazarus_dir(), settings.platform)?;
        }
        // Lê a imagem antes de mudar qualquer coisa
        let icon = match icon {
            IconChange::Keep => None,
            IconChange::Default => Some(pascraft_icon::default_icon().to_vec()),
            IconChange::From(file) => {
                let failed = |e: std::io::Error| format!("{}: {e}", file.display());
                Some(pascraft_icon::to_ico(&std::fs::read(file).map_err(failed)?)?)
            }
        };
        let mode = self.project.as_ref().map(|p| p.mode.clone()).unwrap_or_default();
        let list = self.change_list(|text| settings.write_mode(text, &mode))?;
        let old = self.program_text()?;
        let mut program = old.clone();
        if settings.title != before.title {
            program = set_program_title(&program, &settings.title);
        }
        if settings.has_icon || settings.use_version {
            let main = self.project.as_ref().and_then(|p| p.main.file_stem());
            program = add_resource(&program, &main.unwrap_or_default().to_string_lossy());
        }
        if let Some((data, project)) = icon.zip(self.project.as_ref()) {
            let file = project.main.with_extension("ico");
            std::fs::write(&file, data).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        self.write_project(&old, &program, list)?;
        self.reload_project();
        Ok(())
    }

    fn set_platform(&mut self, platform: Platform) -> Result<(), String> {
        can_build(&lazarus_dir(), platform)?;
        let mode = self.project.as_ref().map(|p| p.mode.clone()).unwrap_or_default();
        self.edit_lpi(|text| set_platform(text, &mode, platform))
    }

    fn edit_lpi(&mut self, change: impl Fn(&str) -> Option<String>) -> Result<(), String> {
        if self.is_building() {
            return Err("Espere a compilação terminar.".into());
        }
        self.settings().ok_or("Este programa não tem um .lpi.")?;
        let list = self.change_list(change)?;
        let old = self.program_text()?;
        self.write_project(&old, &old, list)?;
        self.reload_project();
        Ok(())
    }

    /// Soma 1 ao número da compilação, se o projeto pede isso.
    fn next_build_number(&mut self) -> Result<(), String> {
        let Some(mut settings) = self.settings().filter(|s| s.use_version && s.auto_build) else {
            return Ok(());
        };
        settings.version[3] = settings.version[3].saturating_add(1);
        let mode = self.project.as_ref().map(|p| p.mode.clone()).unwrap_or_default();
        let list = self.change_list(|text| settings.write_mode(text, &mode))?;
        let file = self.project.as_ref().map(|p| p.file.clone());
        let files: Vec<_> = file.zip(list).into_iter().collect();
        self.write_closed(&files)
    }

    /// Fecha o projeto e todos os arquivos. Quem chama já perguntou sobre o que não foi salvo.
    fn close_project(&mut self) {
        if self.is_building() {
            self.status = "Espere a compilação terminar.".into();
            return;
        }
        if self.debugger.is_some() {
            self.execute(Command::Stop);
        }
        self.save_session();
        for document in std::mem::take(&mut self.documents) {
            self.designer.close(document.id);
        }
        (self.project, self.active, self.split) = (None, None, None);
        (self.project_seen, self.completion) = (None, None);
        self.history.clear();
        self.breakpoints.clear();
        self.watches.clear();
        self.removed.clear();
        self.mode = None;
        self.group = Group::default();
        self.group_build = Default::default();
        self.neighbors.clear();
        self.new_packages.clear();
        self.messages.clear();
        self.search.clear();
        self.check.cancel();
        self.status.clear();
    }

    /// Põe a aba `from` no lugar da `to`.
    fn move_tab(&mut self, from: usize, to: usize) {
        if from.max(to) >= self.documents.len() {
            return;
        }
        let active = self.document().map(|d| d.id);
        let document = self.documents.remove(from);
        self.documents.insert(to, document);
        self.active = active.and_then(|id| self.index_of(id));
    }

    fn open_project(&mut self, file: &Path) {
        let mode = self.session.state_of(file).and_then(|s| s.mode.clone());
        let old_mode = std::mem::replace(&mut self.mode, mode);
        let project = match self.load_project(file) {
            Ok(project) => project,
            Err(error) => {
                self.mode = old_mode;
                self.status = format!("Não foi possível abrir {}: {error}", file.display());
                return;
            }
        };
        let new_mode = std::mem::replace(&mut self.mode, old_mode);
        self.save_session();
        self.mode = new_mode;
        // Um projeto de fora do grupo o fecha, a menos que tenha vindo para entrar nele
        let mut unsaved = None;
        if !self.group.contains(file) {
            if !self.joining {
                self.group = Group::default();
            }
            self.group.projects.push(file.to_owned());
            unsaved = self.write_group().err();
        }
        for document in std::mem::take(&mut self.documents) {
            self.designer.close(document.id);
        }
        self.active = None;
        self.split = None;
        self.history.clear();
        self.breakpoints.clear();
        self.new_packages.clear();
        self.check.cancel();
        self.messages.clear();
        let form = project.units.iter().find(|u| u.with_extension("lfm").is_file());
        let first = form.unwrap_or(&project.main).clone();
        let has_form = form.is_some();
        self.plugins.send_all(&Event::Project { file });
        self.project = Some(project);
        self.match_designer();
        self.project_seen = modified(file);
        self.library.clone_from(&self.options.options.library);
        self.search.clear();
        let state = self.session.state_of(file);
        self.removed = state.as_ref().map(|s| s.removed.clone()).unwrap_or_default();
        if self.session.started() {
            self.watches.clear();
        }
        if !state.is_some_and(|state| self.restore(&state)) {
            self.open_file(&first);
            self.execute(Command::ShowForm(has_form));
        }
        if let Some(error) = unsaved {
            self.status = error;
        }
        let old_names = self.project.as_ref().is_some_and(|p| !pascraft_lmx_names::renamed(p).is_empty());
        self.old_lmx = old_names.then(|| file.to_owned());
        self.just_opened = true;
        self.removing_missing = false;
        self.ask_missing = false;
        self.ask_classes();
    }

    /// Troca os nomes antigos do LMX nos arquivos do projeto e o abre de novo.
    pub fn rename_lmx(&mut self, file: &Path) {
        let Some(project) = self.project.as_ref().filter(|p| same_file(&p.file, file)) else { return };
        let result = pascraft_lmx_names::apply(project, &pascraft_lmx_names::renamed(project));
        self.open_project(file);
        self.status = match result {
            Ok(copy) => format!("Nomes do LMX trocados. Os arquivos de antes estão em {}", copy.display()),
            Err(error) => format!("Os nomes do LMX não foram trocados: {error}"),
        };
    }

    fn open_file(&mut self, path: &Path) {
        if let Some(index) = self.documents.iter().position(|d| same_file(&d.path, path)) {
            self.activate(index);
            return;
        }
        let form_path = path.with_extension("lfm");
        // C:\lazarus é só para consultar
        let read_only = path.canonicalize().ok().is_some_and(|path| {
            lazarus_dir().canonicalize().is_ok_and(|lazarus| belongs(&path, &lazarus))
        });
        let has_form = !read_only && has_extension(path, &["pas", "pp"]) && form_path.is_file();
        let form = has_form.then_some(form_path);
        let read = |path: &Path| {
            pascraft_files::read_text(path).map_err(|e| format!("{}: {e}", path.display()))
        };
        let texts = read(path).and_then(|text| Ok((text, form.as_deref().map(read).transpose()?)));
        let (text, lfm) = match texts {
            Ok(texts) => texts,
            Err(error) => {
                self.status = format!("Não foi possível abrir {error}");
                return;
            }
        };
        self.next_id += 1;
        let id = self.next_id;
        if let Some(lfm) = lfm {
            self.designer.open(id, lfm);
        }
        let mut buffer = TextBuffer::new(&text);
        buffer.read_only = read_only;
        self.documents.push(Document {
            changes: LineChanges::new(buffer.lines()),
            id,
            path: path.to_owned(),
            problems: Vec::new(),
            accused: Default::default(),
            unused: Vec::new(),
            links: Vec::new(),
            acting: Vec::new(),
            problem_lines: buffer.lines().len(),
            // No projeto, o que já estava errado aparece ao abrir
            checked: if self.project.is_some() { u64::MAX } else { buffer.revision },
            inactive: Vec::new(),
            inactive_asked: u64::MAX,
            seen: (buffer.revision, Instant::now()),
            restored: false,
            buffer,
            language: Language::of(path),
            states: LineStates::default(),
            disk: hash_file(path),
            form_disk: form.as_deref().map_or(0, hash_file),
            form,
            show_form: false,
        });
        self.activate(self.documents.len() - 1);
        self.ask(Question::WarmUp);
        self.units_due = Some(Instant::now() + Duration::from_secs(2));
    }

    fn activate(&mut self, index: usize) {
        let id = self.documents.get(index).map(|d| d.id);
        let current = self.document().map(|d| d.id);
        // Um arquivo não aparece nos dois lados: o que já está no outro só recebe o foco
        if let Some(split) = &mut self.split
            && current != id
            && (split.other.is_none() || split.other == id)
        {
            *split = Split { other: current, active_right: !split.active_right };
        }
        if let Some(document) = self.documents.get_mut(index) {
            self.active = Some(index);
            if document.show_form {
                let id = document.id;
                self.show_form(id);
            } else if std::mem::take(&mut document.restored) {
                self.reveal_cursor = true;
            }
        }
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.documents.iter().position(|d| d.id == id)
    }

    fn toggle_split(&mut self) {
        if self.split.take().is_none()
            && let Some(active) = self.active
        {
            let near = self.documents.get(active + 1);
            let near = near.or_else(|| self.documents.get(active.checked_sub(1)?));
            self.split = Some(Split { other: near.map(|d| d.id), active_right: false });
        }
    }

    /// Os formulários do projeto, para outro herdar deles.
    pub fn form_origins(&self) -> Vec<FormOrigin> {
        let units = self.project.iter().flat_map(|p| &p.units);
        units
            .filter_map(|path| {
                let (source, lfm) = self.unit_texts(path)?;
                Some(FormOrigin { class: form_class(&lfm)?, unit: unit_name(&source)? })
            })
            .collect()
    }

    /// Os de que um formulário novo pode herdar: um data module não é um formulário.
    pub fn form_parents(&self) -> Vec<FormOrigin> {
        let modules: Vec<_> = self.project_forms().into_iter().filter(|f| f.module).collect();
        let mut origins = self.form_origins();
        origins.retain(|o| !modules.iter().any(|m| m.class.eq_ignore_ascii_case(&o.class)));
        origins
    }

    /// As units do projeto, com o nome como está no código, e não no arquivo.
    pub fn project_units(&self) -> Vec<(String, PathBuf)> {
        let name = |path: &PathBuf| {
            let open = self.documents.iter().find(|d| same_file(&d.path, path));
            let text = open.map(|d| d.buffer.text()).or_else(|| pascraft_files::read_text(path).ok())?;
            Some((unit_name(&text)?, path.clone()))
        };
        self.project.iter().flat_map(|p| &p.units).filter_map(name).collect()
    }

    /// Os que o programa pode criar ao iniciar. Um frame só existe dentro de um formulário.
    pub fn project_forms(&self) -> Vec<ProjectForm> {
        let units = self.project.iter().flat_map(|p| &p.units);
        let form = |path: &PathBuf| {
            let (source, lfm) = self.unit_texts(path)?;
            let class = form_class(&lfm)?;
            let mut parent = parent_class(&source, &class).unwrap_or_default();
            if inherited_class(&lfm).is_some()
                && let Ok((_, base)) = self.origins(path.clone(), source.clone(), lfm.clone())
            {
                parent = base;
            }
            let name = form_name(&lfm)?.0.to_owned();
            (!parent.eq_ignore_ascii_case("TFrame")).then(|| ProjectForm {
                module: is_module(&parent),
                declared: declares(&source, &name, &class),
                unit: unit_name(&source).unwrap_or_default(),
                class,
                name,
            })
        };
        units.filter_map(form).collect()
    }

    /// Os que ele cria agora, na ordem.
    pub fn created_forms(&self) -> Vec<(String, String)> {
        self.program_text().map(|text| created_forms(&text)).unwrap_or_default()
    }

    fn set_forms(&mut self, forms: &[(String, String)]) -> Result<(), String> {
        let old = self.program_text()?;
        let before = created_forms(&old);
        let mut program = set_created_forms(&old, forms)?;
        let all = self.project_forms();
        for (class, name) in forms.iter().filter(|f| !before.contains(f)) {
            let Some(form) = all.iter().find(|f| f.class.eq_ignore_ascii_case(class)) else { continue };
            if !form.declared {
                return Err(format!("A unit {} não tem a variável {name}: {class}.", form.unit));
            }
            program = add_to_program(&program, &form.unit, None)?;
        }
        self.write_project(&old, &program, None)
    }

    /// O código e o .lfm de uma unit, como estão na tela ou no disco. None se não tem formulário.
    fn unit_texts(&self, path: &Path) -> Option<(String, String)> {
        let open = self.documents.iter().find(|d| same_file(&d.path, path));
        if let Some((document, form)) = open.and_then(|d| Some((d, self.designer.form(d.id)?))) {
            return Some((document.buffer.text(), form.lfm.clone()));
        }
        let lfm = pascraft_files::read_text(&path.with_extension("lfm")).ok()?;
        Some((pascraft_files::read_text(path).ok()?, lfm))
    }

    /// Um data module novo: DataModule1, em uma unit com o próximo nome livre.
    pub fn suggest_module(&self) -> NewUnit {
        let new = |n: usize, unit: String| {
            let name = format!("DataModule{n}");
            let form = NewForm { name, origin: None, auto_create: true, module: true };
            NewUnit { unit, form: Some(form) }
        };
        let unit = self.suggest_unit(false).unit;
        let free = |n: &NewUnit| self.check_new_unit(n).is_ok();
        (1..1000).map(|n| new(n, unit.clone())).find(free).unwrap_or_else(|| new(1, unit.clone()))
    }

    /// Os próximos nomes livres: Unit2 e Form2.
    pub fn suggest_unit(&self, form: bool) -> NewUnit {
        let new = |n: usize| NewUnit {
            unit: format!("Unit{n}"),
            form: form.then(|| NewForm {
                name: format!("Form{n}"),
                origin: None,
                auto_create: true,
                module: false,
            }),
        };
        (1..1000).map(new).find(|n| self.check_new_unit(n).is_ok()).unwrap_or_else(|| new(1))
    }

    /// Diz por que esta unit não pode ser criada.
    pub fn check_new_unit(&self, new: &NewUnit) -> Result<(), String> {
        let project = self.project.as_ref().ok_or("Abra ou crie um projeto primeiro.")?;
        let form = new.form.as_ref().map(|f| f.name.as_str());
        let wrong = |name: &str| Err(format!("\"{name}\" não serve como nome em Pascal."));
        if !pascraft_files::is_free_unit_name(&new.unit) {
            return wrong(&new.unit);
        }
        if let Some(form) = form.filter(|f| !pascraft_files::is_free_name(f)) {
            return wrong(form);
        }
        if form.is_some_and(|f| f.eq_ignore_ascii_case(&new.unit)) {
            return Err("A unit e o formulário precisam de nomes diferentes.".into());
        }
        let used = |path: &PathBuf| {
            path.file_stem().is_some_and(|s| s.eq_ignore_ascii_case(new.unit.as_str()))
        };
        let folder = self.new_unit_folder(form.is_some());
        let exists = |e: &&str| folder.join(new.file_name(e)).exists();
        if project.units.iter().any(used) || ["pas", "pp", "lfm"].iter().any(exists) {
            return Err(format!("Já existe uma unit {} nesta pasta.", new.unit));
        }
        if let Some(form) = form {
            let class = format!("T{form}");
            if self.form_origins().iter().any(|o| o.class.eq_ignore_ascii_case(&class)) {
                return Err(format!("O projeto já tem um formulário {form}."));
            }
        }
        Ok(())
    }

    fn new_unit(&mut self, new: &NewUnit) -> Result<(), String> {
        self.check_new_unit(new)?;
        let project = self.project.as_ref().ok_or("Nenhum projeto aberto.")?;
        let folder = self.new_unit_folder(new.form.is_some());
        let path = folder.join(new.file_name("pas"));

        // Prepara todas as mudanças antes de gravar a primeira
        let old = self.program_text()?;
        let form = new.form.as_ref().filter(|f| f.auto_create).map(|f| f.name.as_str());
        let program = add_to_program(&old, &new.unit, form)?;
        let listed = ListedUnit {
            file: relative("", project.folder(), &path),
            unit: new.unit.clone(),
            form: new.form.as_ref().map(|f| (f.name.clone(), f.base())),
        };
        let list = self.change_list(|text| add_unit(text, &listed))?;

        let source = if project.is_lmx() { lmx_unit(&new.source()) } else { new.source() };
        let texts = [("lfm", new.lfm()), ("pas", Some(source))];
        for (extension, text) in texts {
            if let Some(text) = text {
                let path = path.with_extension(extension);
                pascraft_files::write_text(&path, &text.replace('\n', "\r\n"))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        self.write_project(&old, &program, list)?;
        if let Some(project) = &mut self.project {
            project.units.push(path.clone());
        }
        self.open_file(&path);
        self.execute(Command::ShowForm(new.form.is_some()));
        self.change_package(|text, folder| add_to_package(text, folder, &path, &new.unit))
    }

    /// Onde uma unit nova fica. As de um pacote ficam nele, e os formulários no programa de teste.
    pub fn new_unit_folder(&self, form: bool) -> PathBuf {
        let Some(project) = &self.project else { return PathBuf::new() };
        match extension_of(project) {
            Some(Extension::Package(file)) if !form => file.parent().unwrap_or(Path::new("")).to_owned(),
            _ => project.folder().to_owned(),
        }
    }

    /// Muda a lista de units do pacote, se o projeto aberto é o de um.
    fn change_package(&self, change: impl Fn(&str, &Path) -> Option<String>) -> Result<(), String> {
        let Some(Extension::Package(file)) = self.project.as_ref().and_then(extension_of) else {
            return Ok(());
        };
        let failed = |e: std::io::Error| format!("{}: {e}", file.display());
        let text = pascraft_files::read_text(&file).map_err(failed)?;
        match change(&text, file.parent().unwrap_or(Path::new(""))) {
            Some(text) => pascraft_files::write_text(&file, &text).map_err(failed),
            None => Ok(()),
        }
    }

    fn open_new_project(&mut self, file: &Path, kind: ProjectKind) {
        let project = project_to_open(file, kind);
        self.open(&project);
        // O que interessa em um pacote é o componente, e não o programa de teste
        if kind == ProjectKind::Package && self.project.as_ref().is_some_and(|p| p.file == project) {
            let name = control_unit(&file.file_stem().unwrap_or_default().to_string_lossy());
            self.open_file(&file.with_file_name(name).with_added_extension("pas"));
        }
    }

    /// O pacote ou o plugin que o projeto aberto é.
    pub fn extension(&self) -> Option<Extension> {
        self.project.as_ref().and_then(extension_of)
    }

    fn install_extension(&mut self) -> Result<(), String> {
        let extension = self.extension().ok_or("Este projeto não é um pacote nem um plugin.")?;
        // A instalação compila o que está no disco
        if !self.save(0..self.documents.len(), false, Command::InstallExtension) {
            return Ok(());
        }
        match extension {
            Extension::Package(file) => self.execute(Command::InstallPackage(file)),
            Extension::Plugin(file) => {
                let installed = self.plugins.plugins.iter().find(|p| same_file(&p.file, &file));
                match installed.map(|p| p.file.clone()) {
                    Some(file) => self.execute(Command::RestartPlugin(file)),
                    None => self.plugins.install(&file, self.project.as_ref().map(|p| p.file.as_path()))?,
                }
                self.status = "Plugin instalado. Os comandos dele ficam no menu Ferramentas.".into();
            }
        }
        Ok(())
    }

    // ---- units do projeto ----

    /// O código do programa principal, como está na tela ou no disco.
    fn program_text(&self) -> Result<String, String> {
        let main = &self.project.as_ref().ok_or("Nenhum projeto aberto.")?.main;
        if let Some(document) = self.documents.iter().find(|d| same_file(&d.path, main)) {
            return Ok(document.buffer.text());
        }
        let text = pascraft_files::read_text(main).map_err(|e| format!("{}: {e}", main.display()))?;
        Ok(TextBuffer::new(&text).text())
    }

    /// O .lpi com uma mudança, sem gravar. None em um programa sem .lpi, que não tem lista.
    fn change_list(
        &self,
        change: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<String>, String> {
        let lpi = &self.project.as_ref().ok_or("Nenhum projeto aberto.")?.file;
        if !has_extension(lpi, &["lpi"]) {
            return Ok(None);
        }
        let text = pascraft_files::read_text(lpi).map_err(|e| format!("{}: {e}", lpi.display()))?;
        let error = || format!("Não foi possível mudar a lista de units em {}.", lpi.display());
        change(&text).map(Some).ok_or_else(error)
    }

    /// Grava o programa e o .lpi já mudados.
    fn write_project(
        &mut self,
        old: &str,
        program: &str,
        list: Option<String>,
    ) -> Result<(), String> {
        let project = self.project.as_ref().ok_or("Nenhum projeto aberto.")?;
        let (main, lpi) = (project.main.clone(), project.file.clone());
        let index = self.documents.iter().position(|d| same_file(&d.path, &main));
        let mut files: Vec<(PathBuf, String)> = list.map(|list| (lpi, list)).into_iter().collect();
        if index.is_none() && old != program {
            let text =
                pascraft_files::read_text(&main).map_err(|e| format!("{}: {e}", main.display()))?;
            let mut buffer = TextBuffer::new(&text);
            replace_changed_part(&mut buffer, old, program);
            files.push((main, buffer.file_text()));
        }
        self.write_closed(&files)?;
        if let Some(index) = index.filter(|_| old != program) {
            // O que a pessoa ainda não salvou no programa continua sem salvar
            let pending = self.documents[index].buffer.modified();
            replace_changed_part(&mut self.documents[index].buffer, old, program);
            if !pending && !self.save(index..index + 1, false, Command::Save { overwrite: true }) {
                return Err(self.status.clone());
            }
        }
        Ok(())
    }

    fn add_existing_unit(&mut self, path: &Path) -> Result<String, String> {
        let project = self.project.as_ref().ok_or("Abra ou crie um projeto primeiro.")?;
        if project.units.iter().any(|u| same_file(u, path)) {
            return Err("já está no projeto.".into());
        }
        let in_lazarus = path.canonicalize().ok().zip(lazarus_dir().canonicalize().ok());
        if in_lazarus.is_some_and(|(path, lazarus)| belongs(&path, &lazarus)) {
            return Err("faz parte do Lazarus: basta citar no \"uses\".".into());
        }
        let open = self.documents.iter().find(|d| same_file(&d.path, path));
        let source = match open {
            Some(document) => document.buffer.text(),
            None => pascraft_files::read_text(path).map_err(|e| e.to_string())?,
        };
        let unit = unit_name(&source).ok_or("não é uma unit em Pascal.")?;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if !stem.eq_ignore_ascii_case(&unit) {
            return Err(format!("a unit se chama {unit}, e o arquivo precisa ter o mesmo nome."));
        }
        let same_name = |u: &PathBuf| u.file_stem().is_some_and(|s| s.eq_ignore_ascii_case(&*unit));
        if project.units.iter().any(same_name) {
            return Err(format!("o projeto já tem uma unit {unit}."));
        }

        let lfm = self.unit_texts(path).map(|(_, lfm)| lfm);
        let form = lfm.as_deref().and_then(form_name);
        if let Some((name, class)) = form
            && self.form_origins().iter().any(|o| o.class.eq_ignore_ascii_case(class))
        {
            return Err(format!("o projeto já tem um formulário {name}."));
        }
        let form = form.map(|(name, class)| {
            let base = match parent_class(&source, class).unwrap_or_default().to_lowercase().as_str() {
                "tdatamodule" => "DataModule",
                "tframe" => "Frame",
                _ => "Form",
            };
            // Só dá para criar ao iniciar o que tem a variável, e um frame fica em um formulário
            let create = base != "Frame"
                && class.eq_ignore_ascii_case(&format!("T{name}"))
                && declares(&source, name, class);
            (name.to_owned(), base, create)
        });

        let folder = path.parent().unwrap_or(Path::new(""));
        let known = same_path(folder, project.folder())
            || project.unit_paths.iter().any(|p| same_path(p, folder) && !project.library.contains(p));
        if !known && !has_extension(&project.file, &["lpi"]) {
            return Err("sem um .lpi, a unit precisa estar na pasta do programa.".into());
        }
        let old = self.program_text()?;
        let create = form.as_ref().filter(|f| f.2).map(|f| f.0.as_str());
        // Um programa sem Application.Run fica só com o "uses"
        let created = create.and_then(|name| add_to_program(&old, &unit, Some(name)).ok());
        let creates = created.is_some();
        let program = created.map_or_else(|| add_to_program(&old, &unit, None), Ok)?;
        let list = self.change_list(|text| {
            let project_folder = project.folder();
            // Um arquivo que o Lazarus só lembrava de ter aberto também pode estar na lista
            let text = remove_unit(text, project_folder, path)?;
            let text = add_unit(&text, &ListedUnit {
                file: relative(&text, project_folder, path),
                unit: unit.clone(),
                form: form.as_ref().map(|(name, base, _)| (name.clone(), *base)),
            })?;
            if known {
                return Some(text);
            }
            let folder = relative(&text, project_folder, folder);
            change_all(&text, |text| add_unit_path(text, &folder))
        })?;
        self.write_project(&old, &program, list)?;

        if let Some(project) = &mut self.project {
            project.units.push(path.to_owned());
            if !known {
                project.unit_paths.push(folder.to_owned());
            }
        }
        self.open_file(path);
        self.execute(Command::ShowForm(form.is_some()));
        let mut text = format!("{} entrou no projeto.", file_name(path));
        if let Some((name, _, _)) = form.filter(|_| creates) {
            text += &format!(" O programa cria {name} ao iniciar.");
        }
        Ok(text)
    }

    fn remove_project_unit(&mut self, path: &Path) -> Result<String, String> {
        let project = self.project.as_ref().ok_or("Nenhum projeto aberto.")?;
        let index = project.units.iter().position(|u| same_file(u, path));
        let index = index.ok_or("Este arquivo não está no projeto.")?;
        if same_file(path, &project.main) {
            return Err("O programa principal não pode sair do projeto.".into());
        }
        // Ela fecha no fim, e o que a pessoa escreveu não pode se perder
        let changed = |d: &Document| same_file(&d.path, path) && self.is_modified(d);
        if let Some(index) = self.documents.iter().position(changed)
            && !self.save(index..index + 1, false, Command::Save { overwrite: true })
        {
            return Err(self.status.clone());
        }
        let project = self.project.as_ref().ok_or("Nenhum projeto aberto.")?;
        // O arquivo pode nem existir mais
        let open = self.documents.iter().find(|d| same_file(&d.path, path));
        let source = open.map(|d| d.buffer.text()).or_else(|| pascraft_files::read_text(path).ok());
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let unit = source.as_deref().and_then(unit_name).unwrap_or(stem);
        let lfm = self.unit_texts(path).map(|(_, lfm)| lfm);
        let class = lfm.as_deref().and_then(form_name).map(|(_, class)| class);

        let old = self.program_text()?;
        let program = remove_from_program(&old, &unit, class);
        let list = self.change_list(|text| remove_unit(text, project.folder(), path))?;
        self.write_project(&old, &program, list)?;
        let warning = self.change_package(|text, folder| remove_from_package(text, folder, path)).err();
        if let Some(project) = &mut self.project {
            project.units.remove(index);
            // O FPC usaria o que já está compilado, mesmo sem o código
            remove_compiled(&project.unit_output, &unit);
        }
        self.check.forget(&unit);
        if let Some(index) = self.open_document(path) {
            self.close(index);
        }
        self.removed.retain(|p| !same_path(p, path));
        self.removed.push(path.to_owned());
        self.save_session();
        // Quem ainda usa a unit passa a ter um erro
        for document in &mut self.documents {
            document.checked = u64::MAX;
        }
        let mut text = format!("{} saiu do projeto e continua no disco.", file_name(path));
        let users = self.users_of(path);
        if !users.is_empty() {
            text += &format!(" Ainda é usada em {}.", users.join(", "));
        }
        Ok(text + &warning.map(|w| format!(" {w}")).unwrap_or_default())
    }

    fn delete_project_unit(&mut self, path: &Path) -> Result<String, String> {
        let text = self.remove_project_unit(path)?;
        let own = path.extension().map(|e| e.to_string_lossy().into_owned());
        let files = own.iter().map(String::as_str).chain(UNIT_FILES).map(|e| path.with_extension(e));
        let files: Vec<PathBuf> = files.filter(|f| f.is_file()).collect();
        (self.recycle)(&files)?;
        Ok(text.replacen("continua no disco", "foi para a Lixeira", 1))
    }

    /// Os arquivos do projeto que citam a unit no "uses", sem contar o programa principal.
    pub fn users_of(&self, unit: &Path) -> Vec<String> {
        let Some(project) = &self.project else { return Vec::new() };
        let name = unit.file_stem().unwrap_or_default().to_string_lossy();
        let others = project.units.iter().filter(|u| !same_file(u, unit) && !same_file(u, &project.main));
        let uses = |u: &&PathBuf| self.source_of(u).is_some_and(|text| uses_unit(&text, &name));
        others.filter(uses).map(|u| file_name(u)).collect()
    }

    /// O código de um arquivo, como está na tela ou no disco.
    fn source_of(&self, path: &Path) -> Option<String> {
        match self.documents.iter().find(|d| same_file(&d.path, path)) {
            Some(document) => Some(document.buffer.text()),
            None => pascraft_files::read_text(path).ok(),
        }
    }

    /// Units que o FPC acharia na pasta, mas que não são do projeto. As que a pessoa tirou são um
    /// erro; as outras, só um aviso, porque um projeto do Lazarus pode funcionar assim.
    fn foreign_units(&self, project: &Project, only: Option<&Path>) -> Vec<Message> {
        if !has_extension(&project.file, &["lpi"]) {
            return Vec::new();
        }
        let stem = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        let own: HashSet<String> = project.units.iter().map(|u| stem(u)).collect();
        let removed: HashSet<String> = self.removed.iter().map(|p| stem(p)).collect();
        let folder = std::fs::read_dir(project.folder()).into_iter().flatten().flatten();
        let near = folder.map(|e| e.path()).filter(|p| has_extension(p, &["pas", "pp"]));
        let near: HashSet<String> = near.map(|p| stem(&p)).collect();

        let (mut messages, mut warned) = (Vec::new(), HashSet::new());
        for path in &project.units {
            if only.is_some_and(|only| !same_file(only, path))
                || !has_extension(path, &["pas", "pp", "lpr", "dpr"])
            {
                continue;
            }
            let Some(text) = self.source_of(path) else { continue };
            for (unit, at) in used_units(&text) {
                let key = unit.to_lowercase();
                let (severity, text_of) = if own.contains(&key) {
                    continue;
                } else if removed.contains(&key) {
                    let text = "saiu do projeto e ainda é usada aqui. Tire-a do \"uses\" ou adicione-a de novo.";
                    (Severity::Error, text)
                } else if near.contains(&key) && warned.insert(key) {
                    let text = "está na pasta, mas não faz parte do projeto. Adicione-a pelo menu Projeto.";
                    (Severity::Warning, text)
                } else {
                    continue;
                };
                let before = &text[..at];
                let start = before.rfind('\n').map_or(0, |n| n + 1);
                messages.push(Message {
                    file: Some(path.clone()),
                    line: before.matches('\n').count() + 1,
                    column: before[start..].chars().count() + 1,
                    ..Message::new(severity, format!("A unit {unit} {text_of}"))
                });
            }
        }
        messages
    }

    /// O que o FPC não vê, e a IDE confere antes dele.
    fn own_problems(&self, project: &Project, only: Option<&Path>) -> Vec<Message> {
        let mut messages = self.foreign_units(project, only);
        messages.extend(self.orphan_fields(project, only));
        messages
    }

    /// O .lfm desta unit, como está na tela ou no disco.
    fn lfm_of(&self, unit: &Path) -> Option<String> {
        let open = self.documents.iter().find(|d| same_file(&d.path, unit));
        match open.and_then(|d| self.designer.form(d.id)) {
            Some(form) => Some(form.lfm.clone()),
            None => pascraft_files::read_text(&unit.with_extension("lfm")).ok(),
        }
    }

    /// Os campos dos formulários que nenhum componente preenche.
    fn orphan_fields(&self, project: &Project, only: Option<&Path>) -> Vec<Message> {
        let mut messages = Vec::new();
        for path in &project.units {
            if only.is_some_and(|only| !same_file(only, path)) || !has_extension(path, &["pas", "pp"]) {
                continue;
            }
            let Some((source, lfm)) = self.source_of(path).zip(self.lfm_of(path)) else { continue };
            // Um formulário herdeiro tem o componente, ou outra unit cria e guarda aqui
            let filled = |name: &str| {
                project.units.iter().filter(|u| !same_file(u, path)).any(|other| {
                    self.lfm_of(other).is_some_and(|lfm| has_component(&lfm, name))
                        || self.source_of(other).is_some_and(|source| assigns(&source, name))
                })
            };
            for orphan in orphans(&source, &lfm, filled) {
                let before = &source[..orphan.at];
                let start = before.rfind('\n').map_or(0, |n| n + 1);
                let severity = if orphan.fails { Severity::Error } else { Severity::Warning };
                messages.push(Message {
                    file: Some(path.clone()),
                    line: before.matches('\n').count() + 1,
                    column: orphan.at - start + 1,
                    ..Message::new(severity, orphan.text())
                });
            }
        }
        messages
    }

    /// O formulário desta unit, para trocar o nome dele.
    pub fn form_of(&self, unit: &Path) -> Result<String, String> {
        if let Err(error) = pascraft_files::read_text(unit) {
            return Err(format!("{}: {error}", file_name(unit)));
        }
        let (_, lfm) = self.unit_texts(unit).ok_or("Esta unit não tem um formulário.")?;
        let (name, _) = form_name(&lfm).ok_or("O .lfm desta unit não pôde ser lido.")?;
        Ok(name.to_owned())
    }

    /// Diz por que o formulário não pode ter este nome.
    pub fn check_rename(&self, unit: &Path, name: &str) -> Result<(), String> {
        self.plan_rename(unit, name).map(|_| ())
    }

    /// Os arquivos que mudam com o nome novo, sem gravar nada.
    fn plan_rename(&self, unit: &Path, name: &str) -> Result<Vec<(PathBuf, String)>, String> {
        let (source, lfm) = self.unit_texts(unit).ok_or("Esta unit não tem um formulário.")?;
        let (old, old_class) = form_name(&lfm).ok_or("O .lfm desta unit não pôde ser lido.")?;
        if !pascraft_files::is_free_name(name) {
            return Err(format!("\"{name}\" não serve como nome em Pascal."));
        }
        let declared = unit_name(&source).ok_or("O arquivo não é uma unit em Pascal.")?;
        if parent_class(&source, old_class).is_none() {
            return Err(format!("A classe {old_class} não está em {}.", file_name(unit)));
        }
        let class = format!("T{name}");
        let taken = |new: &str| {
            !new.eq_ignore_ascii_case(old) && !new.eq_ignore_ascii_case(old_class)
        };
        let other = |o: &FormOrigin| {
            o.class.eq_ignore_ascii_case(&class) && !o.class.eq_ignore_ascii_case(old_class)
        };
        if self.form_origins().iter().any(other) {
            return Err(format!("O projeto já tem um formulário {name}."));
        }

        let mut files = vec![unit.to_owned()];
        if let Some(project) = &self.project {
            let others = project.units.iter().filter(|u| !same_file(u, unit));
            files.extend(others.filter(|u| has_extension(u, &["pas", "pp", "lpr", "dpr"])).cloned());
        }
        let rename = FormRename { name: (old, name), class: (old_class, &class) };
        let mut changed = Vec::new();
        for (index, path) in files.into_iter().enumerate() {
            let own = index == 0;
            let open = self.documents.iter().find(|d| same_file(&d.path, &path));
            let text = match open {
                Some(document) => document.buffer.text(),
                None if !path.is_file() => continue,
                None => pascraft_files::read_text(&path)
                    .map_err(|e| format!("{}: {e}", file_name(&path)))?,
            };
            // Um formulário pode usar um data module só pelo .lfm, sem a unit no "uses"
            let uses = own || uses_unit(&text, &declared);
            for new in [name, class.as_str()].into_iter().filter(|new| uses && taken(new)) {
                if mentions(&text, new) {
                    return Err(format!("O nome {new} já é usado em {}.", file_name(&path)));
                }
            }
            let new = rename_names(&text, &declared, &[(old, name), (old_class, &class)]);
            if uses && new != text {
                changed.push((path.clone(), new));
            }
            let form = open.and_then(|d| self.designer.form(d.id)).map(|f| f.lfm.clone());
            let form_path = path.with_extension("lfm");
            let form = form.or_else(|| pascraft_files::read_text(&form_path).ok());
            if let Some(form) = form {
                let new = rename_form(&form, &rename, own);
                if new != form {
                    changed.push((form_path, new));
                }
            }
        }
        Ok(changed)
    }

    fn rename_project_form(&mut self, unit: &Path, name: &str) -> Result<String, String> {
        let old = self.form_of(unit)?;
        if old == name {
            return Ok(String::new());
        }
        // Salvar antes mostra logo se outro programa mudou algum destes arquivos
        for (path, _) in self.plan_rename(unit, name)? {
            if let Some(index) = self.open_document(&path)
                && !self.save(index..index + 1, false, Command::Save { overwrite: true })
            {
                return Err(self.status.clone());
            }
        }
        let plan = self.plan_rename(unit, name)?;
        let list = match &self.project {
            Some(project) => {
                self.change_list(|text| set_form_name(text, project.folder(), unit, name))?
            }
            None => None,
        };
        let count = plan.len();
        self.apply_plan(plan, list)?;
        let mut text = format!("{old} agora é {name}. Mudou em {}.", counted(count, "arquivo"));
        if self.unit_texts(unit).is_some_and(|(source, _)| mentions(&source, &old)) {
            text += &format!(" {} ainda cita {old} como parte de outra coisa.", file_name(unit));
        }
        Ok(text)
    }

    /// Grava o texto novo destes arquivos e do .lpi. Os que estão abertos mudam na tela e são salvos.
    fn apply_plan(&mut self, plan: Vec<(PathBuf, String)>, list: Option<String>) -> Result<(), String> {
        let (open, mut closed): (Vec<_>, Vec<_>) =
            plan.into_iter().partition(|(path, _)| self.open_document(path).is_some());
        closed.extend(self.project.as_ref().map(|p| p.file.clone()).zip(list));
        self.write_closed(&closed)?;

        let mut documents = Vec::new();
        for (path, text) in open {
            let Some(index) = self.open_document(&path) else { continue };
            let document = &mut self.documents[index];
            if has_extension(&path, &["lfm"]) {
                self.designer.replace(document.id, text);
            } else {
                let before = document.buffer.text();
                replace_changed_part(&mut document.buffer, &before, &text);
            }
            if !documents.contains(&index) {
                documents.push(index);
            }
        }
        for index in documents {
            if !self.save(index..index + 1, false, Command::Save { overwrite: true }) {
                return Err(self.status.clone());
            }
        }
        // O que está na tela pode ser este formulário, ou um que herda dele
        if let Some(id) = self.document().filter(|d| d.show_form).map(|d| d.id) {
            self.relate(id);
            self.designer.reload(id);
        }
        Ok(())
    }

    /// Grava arquivos que não estão abertos, com o histórico de cada um.
    fn write_closed(&mut self, files: &[(PathBuf, String)]) -> Result<(), String> {
        let code = |path: &&PathBuf| has_extension(path, &["pas", "pp", "lpr", "dpr"]);
        let mut units: Vec<PathBuf> = files.iter().map(|(path, _)| path).filter(code).cloned().collect();
        for (path, _) in files.iter().filter(|(path, _)| has_extension(path, &["lfm"])) {
            let unit = ["pas", "pp"].map(|e| path.with_extension(e)).into_iter().find(|u| u.is_file());
            units.extend(unit.filter(|u| !units.contains(u)));
        }
        units.iter().for_each(|unit| self.versions.record(unit));
        pascraft_files::write_all(files)?;
        units.iter().for_each(|unit| self.versions.record(unit));
        Ok(())
    }

    /// Diz por que o arquivo não pode ter este nome.
    pub fn check_unit_name(&self, unit: &Path, name: &str) -> Result<(), String> {
        self.plan_unit_rename(unit, name).map(|_| ())
    }

    /// O código dos arquivos que mudam com o nome novo da unit, sem gravar nada.
    fn plan_unit_rename(&self, unit: &Path, name: &str) -> Result<Vec<(PathBuf, String)>, String> {
        let text_of = |path: &Path| match self.open_document(path) {
            Some(index) => Ok(self.documents[index].buffer.text()),
            None => pascraft_files::read_text(path).map_err(|e| format!("{}: {e}", file_name(path))),
        };
        let source = text_of(unit)?;
        let old = unit_name(&source).ok_or("Só dá para renomear uma unit em Pascal.")?;
        if !pascraft_files::is_free_unit_name(name) {
            return Err(format!("\"{name}\" não serve como nome em Pascal."));
        }
        let extension = unit.extension().unwrap_or_default().to_string_lossy().into_owned();
        // Só muda maiúsculas e minúsculas: é o mesmo arquivo
        let same = old.eq_ignore_ascii_case(name);
        let taken = |e: &str| unit.with_file_name(format!("{name}.{e}")).exists();
        if !same && ["pas", "pp", "lfm", extension.as_str()].iter().any(|e| taken(e)) {
            return Err(format!("Já existe um arquivo {name} nesta pasta."));
        }
        let mut files = vec![unit.to_owned()];
        if let Some(project) = &self.project {
            let others = project.units.iter().filter(|u| !same_file(u, unit));
            let stem = |u: &&PathBuf| u.file_stem().is_some_and(|s| s.eq_ignore_ascii_case(name));
            if others.clone().any(|u| stem(&u)) {
                return Err(format!("O projeto já tem uma unit {name}."));
            }
            files.extend(others.filter(|u| has_extension(u, &["pas", "pp", "lpr", "dpr"])).cloned());
        }
        let mut changed = Vec::new();
        for (index, path) in files.into_iter().enumerate() {
            if index > 0 && !path.is_file() && self.open_document(&path).is_none() {
                continue;
            }
            let text = text_of(&path)?;
            if index > 0 && !uses_unit(&text, &old) {
                continue;
            }
            if !same && !name.contains('.') && mentions(&text, name) {
                return Err(format!("O nome {name} já é usado em {}.", file_name(&path)));
            }
            let new = rename_unit(&text, &old, name, &UNIT_FILES);
            if index == 0 || new != text {
                changed.push((path, new));
            }
        }
        Ok(changed)
    }

    fn rename_project_unit(&mut self, unit: &Path, name: &str) -> Result<String, String> {
        if self.is_building() {
            return Err("Espere a compilação terminar.".into());
        }
        let project_main = self.project.as_ref().is_some_and(|p| same_file(&p.main, unit));
        if project_main {
            return Err("O programa principal não pode ser renomeado aqui.".into());
        }
        // Salvar antes mostra logo se outro programa mudou algum destes arquivos
        for (path, _) in self.plan_unit_rename(unit, name)? {
            if let Some(index) = self.open_document(&path)
                && !self.save(index..index + 1, false, Command::Save { overwrite: true })
            {
                return Err(self.status.clone());
            }
        }
        let plan = self.plan_unit_rename(unit, name)?;
        let extension = unit.extension().unwrap_or_default().to_string_lossy().into_owned();
        let new_path = unit.with_file_name(format!("{name}.{extension}"));
        let list = match &self.project {
            Some(project) => self.change_list(|text| {
                rename_unit_file(text, project.folder(), unit, &file_name(&new_path), name)
            })?,
            None => None,
        };

        // Primeiro os nomes dos arquivos: é o que pode falhar por estarem em uso
        let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
        let undo = |moved: &[(PathBuf, PathBuf)]| {
            for (old, new) in moved.iter().rev() {
                let _ = std::fs::rename(new, old);
            }
        };
        for extension in [extension.as_str()].iter().chain(&UNIT_FILES) {
            let old = unit.with_extension(extension);
            if !old.is_file() {
                continue;
            }
            let new = unit.with_file_name(format!("{name}.{extension}"));
            if let Err(error) = std::fs::rename(&old, &new) {
                undo(&moved);
                return Err(format!("Não foi possível renomear {}: {error}", file_name(&old)));
            }
            moved.push((old, new));
        }
        let own = self.open_document(unit);
        let (open, closed): (Vec<_>, Vec<_>) =
            plan.into_iter().partition(|(path, _)| self.open_document(path).is_some());
        let count = open.len() + closed.len();
        let mut closed: Vec<(PathBuf, String)> = closed
            .into_iter()
            .map(|(path, text)| (if same_path(&path, unit) { new_path.clone() } else { path }, text))
            .collect();
        closed.extend(self.project.as_ref().map(|p| p.file.clone()).zip(list));
        let open: Vec<(usize, String)> = open
            .into_iter()
            .filter_map(|(path, text)| Some((self.open_document(&path)?, text)))
            .collect();
        let _ = self.change_package(|text, folder| rename_in_package(text, folder, unit, &new_path));
        self.versions.rename(unit, &new_path);
        if let Err(error) = self.write_closed(&closed) {
            undo(&moved);
            let _ = self.change_package(|text, folder| rename_in_package(text, folder, &new_path, unit));
            self.versions.rename(&new_path, unit);
            return Err(error);
        }

        // Tudo o que guarda o caminho antigo
        if let Some(index) = own {
            let document = &mut self.documents[index];
            document.path = new_path.clone();
            document.form = document.form.take().map(|_| new_path.with_extension("lfm"));
        }
        let key = |path: &Path| same_path(path, unit);
        if let Some(project) = &mut self.project {
            project.units.iter_mut().filter(|u| key(u)).for_each(|u| *u = new_path.clone());
        }
        let breakpoints = self.breakpoints.iter_mut().map(|b| &mut b.file);
        let places = self.history.iter_mut().map(|(file, _)| file);
        let messages = self.messages.iter_mut().filter_map(|m| m.file.as_mut());
        for file in breakpoints.chain(places).chain(messages).filter(|f| key(f)) {
            *file = new_path.clone();
        }
        self.search.clear();

        for (index, text) in open {
            let before = self.documents[index].buffer.text();
            replace_changed_part(&mut self.documents[index].buffer, &before, &text);
            if !self.save(index..index + 1, false, Command::Save { overwrite: true }) {
                return Err(self.status.clone());
            }
        }
        let others = match count - 1 {
            0 => String::new(),
            n => format!(" O nome mudou em mais {}.", counted(n, "arquivo")),
        };
        Ok(format!("{} agora é {}.{others}", file_name(unit), file_name(&new_path)))
    }

    /// Diz por que o projeto não pode ter este nome.
    pub fn check_project_name(&self, file: &Path, name: &str) -> Result<(), String> {
        self.plan_project_rename(file, name).map(|_| ())
    }

    /// Os arquivos que mudam de nome e os que mudam por dentro, já com o nome novo, sem gravar nada.
    fn plan_project_rename(&self, file: &Path, name: &str) -> Result<ProjectRename, String> {
        if !has_extension(file, &["lpi"]) {
            return Err("Só dá para renomear um projeto com .lpi.".into());
        }
        if !pascraft_files::is_free_name(name) {
            return Err(format!("\"{name}\" não serve como nome de programa em Pascal."));
        }
        let project = self.project_at(file)?;
        let old = project.name();
        let folder = project.folder();
        let same = old.eq_ignore_ascii_case(name);
        let named = |path: &PathBuf, name: &str| path.file_stem().is_some_and(|s| s.eq_ignore_ascii_case(name));
        if !same && project.units.iter().any(|u| named(u, name)) {
            return Err(format!("O projeto já tem uma unit {name}."));
        }
        let mut moved = Vec::new();
        for extension in PROJECT_FILES {
            let from = folder.join(format!("{old}.{extension}"));
            let to = folder.join(format!("{name}.{extension}"));
            if !same && to.exists() {
                return Err(format!("{} já existe nesta pasta.", file_name(&to)));
            }
            if from.is_file() {
                moved.push((from, to));
            }
        }

        let read = |path: &Path| pascraft_files::read_text(path).map_err(|e| format!("{}: {e}", file_name(path)));
        // O programa pode ter outro nome que não o do projeto: esse fica
        let main = moved.iter().find(|(from, _)| same_path(from, &project.main)).cloned();
        let lpi = read(file)?;
        let mut new = rename_in_lpi(&lpi, &old, name);
        let mut texts = Vec::new();
        if let Some((from, to)) = &main {
            new = new.and_then(|text| rename_unit_file(&text, folder, from, &file_name(to), name));
            let open = self.open_document(from).map(|index| self.documents[index].buffer.text());
            let source = open.map_or_else(|| read(from), Ok)?;
            if !same && mentions(&source, name) {
                return Err(format!("O nome {name} já é usado em {}.", file_name(from)));
            }
            texts.push((to.clone(), rename_in_program(&source, &old, name)));
            // O que o Lazarus e os plugins guardam cita o programa
            let session = folder.join(format!("{old}.lps"));
            let plugin = folder.join("plugin.json");
            let (before, after) = (file_name(from), file_name(to));
            for (from, to) in [(session, folder.join(format!("{name}.lps"))), (plugin.clone(), plugin)] {
                let Some(text) = pascraft_files::read_text(&from).ok() else { continue };
                let changed = text.replace(&format!("\"{before}\""), &format!("\"{after}\""));
                if changed != text {
                    texts.push((to, changed));
                }
            }
        }
        let new = new.ok_or_else(|| format!("{} não pôde ser lido.", file_name(file)))?;
        texts.push((folder.join(format!("{name}.lpi")), new));
        Ok(ProjectRename { old, moved, texts })
    }

    fn rename_project(&mut self, file: &Path, name: &str) -> Result<String, String> {
        if self.is_building() || self.is_running() {
            return Err("Espere a compilação terminar, ou pare o programa, antes de renomear.".into());
        }
        self.plan_project_rename(file, name)?;
        let active = self.project.as_ref().is_some_and(|p| same_path(&p.file, file));
        // Salvar antes mostra logo se outro programa mudou algum destes arquivos
        if active && !self.saved_before(true) {
            return Err(self.status.clone());
        }
        let ProjectRename { old, moved, texts } = self.plan_project_rename(file, name)?;
        self.check.cancel();
        self.save_session();

        // Primeiro os nomes dos arquivos: é o que pode falhar por estarem em uso
        let undo = |done: &[(PathBuf, PathBuf)]| {
            for (old, new) in done.iter().rev() {
                let _ = std::fs::rename(new, old);
            }
        };
        for (index, (from, to)) in moved.iter().enumerate() {
            if let Err(error) = std::fs::rename(from, to) {
                undo(&moved[..index]);
                return Err(format!("Não foi possível renomear {}: {error}", file_name(from)));
            }
        }
        moved.iter().for_each(|(from, to)| self.versions.rename(from, to));
        if let Err(error) = self.write_closed(&texts) {
            undo(&moved);
            moved.iter().for_each(|(from, to)| self.versions.rename(to, from));
            return Err(error);
        }

        // Tudo o que guarda o caminho antigo
        let documents = self.documents.iter_mut().map(|d| &mut d.path);
        let breakpoints = self.breakpoints.iter_mut().map(|b| &mut b.file);
        let places = self.history.iter_mut().map(|(file, _)| file);
        let messages = self.messages.iter_mut().filter_map(|m| m.file.as_mut());
        let group = self.group.projects.iter_mut();
        for path in documents.chain(breakpoints).chain(places).chain(messages).chain(group) {
            if let Some((_, new)) = moved.iter().find(|(old, _)| same_path(old, path)) {
                path.clone_from(new);
            }
        }
        for (path, text) in &texts {
            let Some(index) = self.documents.iter().position(|d| same_path(&d.path, path)) else { continue };
            let document = &mut self.documents[index];
            let before = document.buffer.text();
            replace_changed_part(&mut document.buffer, &before, text);
            // O arquivo mudou no disco, mas fomos nós, agora mesmo
            if !self.save(index..index + 1, true, Command::Save { overwrite: true }) {
                return Err(self.status.clone());
            }
        }
        self.neighbors.clear();
        self.search.clear();
        let mut notes = Vec::new();
        notes.extend(self.session.rename(&moved).err());
        notes.extend(self.write_group().err());
        if active {
            let new = file.with_file_name(format!("{name}.lpi"));
            self.project = Some(self.load_project(&new)?);
            self.project_seen = modified(&new);
            self.units_due = Some(Instant::now());
            self.plugins.send_all(&Event::Project { file: &new });
        }
        self.save_session();
        notes.insert(0, format!("O projeto {old} agora é {name}."));
        Ok(notes.join(" "))
    }

    /// Volta o código, e o formulário se houver, a uma versão do histórico.
    fn restore_version(&mut self, version: Version) {
        let Some(index) = self.active else { return };
        let document = &mut self.documents[index];
        if document.buffer.read_only {
            self.status = "Este arquivo é só para leitura.".into();
            return;
        }
        let (id, path, now) = (document.id, document.path.clone(), document.buffer.text());
        let form = self.designer.form(id).map(|f| f.lfm.clone());
        // O que está na tela, mesmo sem salvar, também vira uma versão
        self.versions.keep(&path, now.clone(), form.clone());
        replace_changed_part(&mut document.buffer, &now, &version.code);
        if let (Some(old), Some(new)) = (form, version.form)
            && old != new
        {
            self.designer.replace(id, new);
            if document.show_form {
                self.relate(id);
                self.designer.reload(id);
            }
        }
        self.status = "A versão voltou para o editor. Salve para ela valer.".into();
    }

    /// O documento aberto deste arquivo, que pode ser o .lfm dele.
    fn open_document(&self, path: &Path) -> Option<usize> {
        if has_extension(path, &["lfm"]) {
            let mine = |form: &(PathBuf, u64)| same_file(&form.0, path);
            let forms = self.documents.iter().filter_map(|d| Some((d.form.clone()?, d.id)));
            return forms.filter(mine).find_map(|(_, id)| self.index_of(id));
        }
        self.documents.iter().position(|d| same_file(&d.path, path))
    }

    fn show_form(&mut self, id: u64) {
        self.relate(id);
        self.designer.show(id);
    }

    /// Diz ao designer de quem este formulário herda e quais data modules ele pode usar.
    fn relate(&mut self, id: u64) {
        let (ancestors, base) = match self.ancestors(id) {
            Ok((list, base)) => (Ok(list), base),
            Err(error) => (Err(error), String::new()),
        };
        self.designer.set_ancestors(id, ancestors);
        let own = self.documents.iter().find(|d| d.id == id).map(|d| d.path.clone());
        let units = self.project.iter().flat_map(|p| &p.units);
        let others = units.filter(|path| own.as_ref().is_none_or(|own| !same_file(own, path)));
        let modules = others.filter_map(|path| {
            let (source, lfm) = self.unit_texts(path)?;
            let (mut list, base) = self.origins(path.clone(), source, lfm.clone()).ok()?;
            list.push(lfm);
            is_module(&base).then_some(list)
        });
        let modules = modules.collect();
        self.designer.set_modules(id, is_module(&base), modules);
    }

    /// O .lfm de cada formulário de onde este herda, do primeiro ao pai, e a classe de que o
    /// primeiro herda, como TForm ou TDataModule.
    fn ancestors(&self, id: u64) -> Result<(Vec<String>, String), String> {
        let document = self.documents.iter().find(|d| d.id == id);
        match document.and_then(|d| Some((d, self.designer.form(id)?.lfm.clone()))) {
            Some((d, lfm)) => self.origins(d.path.clone(), d.buffer.text(), lfm),
            None => Ok((Vec::new(), String::new())),
        }
    }

    fn origins(
        &self,
        mut path: PathBuf,
        mut source: String,
        mut lfm: String,
    ) -> Result<(Vec<String>, String), String> {
        let mut result = Vec::new();
        while let Some(class) = inherited_class(&lfm) {
            let parent = parent_class(&source, class).ok_or_else(|| {
                format!("A classe {class} não está em {}.", path.display())
            })?;
            let missing = || {
                format!("O formulário herda de {parent}, que não foi encontrado.\n\
                         Ponha a unit dele no projeto ou na mesma pasta.")
            };
            (path, source, lfm) = self.find_form(&path, &parent).ok_or_else(missing)?;
            result.insert(0, lfm.clone());
            if result.len() > 32 {
                return Err(format!("{parent} herda de si mesmo."));
            }
        }
        let base = form_class(&lfm).and_then(|class| parent_class(&source, &class));
        Ok((result, base.unwrap_or_default()))
    }

    /// A unit, o código e o .lfm do formulário desta classe: primeiro os abertos, como estão na
    /// tela, depois os do projeto e das pastas dele.
    fn find_form(&self, near: &Path, class: &str) -> Option<(PathBuf, String, String)> {
        let is_it = |lfm: &str| form_class(lfm).is_some_and(|c| c.eq_ignore_ascii_case(class));
        for document in &self.documents {
            if let Some(form) = self.designer.form(document.id).filter(|f| is_it(&f.lfm)) {
                return Some((document.path.clone(), document.buffer.text(), form.lfm.clone()));
            }
        }
        let mut units: Vec<PathBuf> = Vec::new();
        let mut folders = vec![near.parent()?.to_owned()];
        if let Some(project) = &self.project {
            units.extend(project.units.iter().cloned());
            folders.extend(project.unit_paths.iter().cloned());
        }
        for folder in folders {
            let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
            units.extend(entries.map(|e| e.path()).filter(|p| has_extension(p, &["pas", "pp"])));
        }
        units.into_iter().find_map(|unit| {
            let lfm = pascraft_files::read_text(&unit.with_extension("lfm")).ok()?;
            let source = is_it(&lfm).then(|| pascraft_files::read_text(&unit).ok())??;
            Some((unit, source, lfm))
        })
    }

    fn close(&mut self, index: usize) {
        if index >= self.documents.len() {
            return;
        }
        let was_active = self.active == Some(index);
        let document = self.documents.remove(index);
        self.designer.close(document.id);
        // Fechar um dos dois lados deixa só o outro
        if let Some(split) = self.split.filter(|s| was_active || s.other == Some(document.id)) {
            self.split = None;
            if was_active && let Some(other) = split.other.and_then(|id| self.index_of(id)) {
                self.activate(other);
                return;
            }
        }
        let last = self.documents.len().checked_sub(1);
        self.active = match (self.active, last) {
            (Some(active), Some(last)) => {
                Some(if active > index { active - 1 } else { active.min(last) })
            }
            _ => None,
        };
        if let Some(active) = self.active {
            self.activate(active);
        }
    }

    fn save_document(&mut self, index: usize, overwrite: bool) -> Result<(), SaveError> {
        let document = &mut self.documents[index];
        let form = self.designer.form(document.id).filter(|f| f.modified);
        let form = document.form.clone().zip(form);
        let code = document.buffer.modified();
        // Confere tudo antes de gravar, para não salvar só metade
        if !overwrite {
            if code && hash_file(&document.path) != document.disk {
                return Err(SaveError::Conflict(document.path.clone()));
            }
            if let Some((path, _)) = &form
                && hash_file(path) != document.form_disk
            {
                return Err(SaveError::Conflict(path.clone()));
            }
        }
        let failed = |path: &Path, e: std::io::Error| {
            SaveError::Failed(format!("Não foi possível salvar {}: {e}", path.display()))
        };
        let changed = code || form.is_some();
        if changed {
            self.versions.record(&document.path);
        }
        if code {
            pascraft_files::write_text(&document.path, &document.buffer.file_text())
                .map_err(|e| failed(&document.path, e))?;
            document.disk = hash_file(&document.path);
            document.buffer.mark_saved();
            document.changes.mark_saved(document.buffer.lines());
            self.plugins.send_all(&Event::Saved { file: &document.path });
        }
        if let Some((path, form)) = form {
            pascraft_files::write_lfm(&path, &form.lfm).map_err(|e| failed(&path, e))?;
            document.form_disk = hash_file(&path);
            let id = document.id;
            self.designer.mark_saved(id);
            self.plugins.send_all(&Event::Saved { file: &path });
        }
        if changed {
            self.versions.record(&self.documents[index].path);
        }
        Ok(())
    }

    /// Apaga os eventos criados e nunca escritos. Só em arquivos mudados aqui: compilar um
    /// projeto não pode alterar o que ninguém editou.
    fn remove_empty_events(&mut self, index: usize) {
        let document = &self.documents[index];
        if !self.is_modified(document) {
            return;
        }
        let Some(class) = self.designer.form(document.id).and_then(|f| form_class(&f.lfm)) else {
            return;
        };
        let id = document.id;
        let mut text = document.buffer.text();
        let methods = empty_methods(&text, &class);
        // De trás para a frente, para as posições continuarem valendo
        let mut ranges: Vec<_> =
            methods.iter().flat_map(|m| [m.declaration.clone(), m.body.clone()]).collect();
        ranges.sort_by_key(|r| std::cmp::Reverse(r.start));
        for range in ranges {
            let mut next = text.clone();
            next.replace_range(range, "");
            replace_changed_part(&mut self.documents[index].buffer, &text, &next);
            text = next;
        }
        let names: Vec<String> = methods.into_iter().map(|m| m.name).collect();
        self.designer.unlink(id, &names);
    }

    /// Desliga eventos de métodos que não existem mais: o programa nem abriria. Só depois de
    /// compilar, quando se sabe que o código está inteiro. Devolve os métodos desligados.
    fn remove_broken_links(&mut self, project: &Project) -> Vec<String> {
        let mut removed = Vec::new();
        for document in &self.documents {
            if !project.units.iter().any(|unit| same_file(unit, &document.path)) {
                continue;
            }
            let Some(form) = self.designer.form(document.id) else { continue };
            let Some(class) = form_class(&form.lfm) else { continue };
            let missing = missing_methods(&document.buffer.text(), &class, &form.events);
            if self.designer.unlink(document.id, &missing) {
                removed.extend(missing);
            }
        }
        removed
    }

    /// Um componente de um pacote instalado faz o projeto depender desse pacote.
    fn require_packages(&mut self, units: &[String]) {
        let Some(project) = &mut self.project else { return };
        if self.packages.installed().is_empty() || units.is_empty() {
            return;
        }
        let finder = PackageFinder::for_user(&lazarus_dir());
        let used = finder.resolve(&project.packages).owners;
        let installed = finder.resolve(&self.packages.refs());
        for unit in units {
            let unit = unit.to_lowercase();
            let Some(package) = installed.owners.get(&unit).filter(|_| !used.contains_key(&unit))
            else {
                continue;
            };
            if !project.packages.iter().any(|(name, _)| name.eq_ignore_ascii_case(&package.0)) {
                project.packages.push(package.clone());
                self.new_packages.push(package.clone());
            }
        }
    }

    /// Uma biblioteca da IDE no `uses` faz o projeto depender do pacote dela, menos se o projeto tem uma
    /// unit com esse nome.
    fn require_libraries(&mut self) {
        let Some(project) = &self.project else { return };
        let mut new: Vec<PackageRef> = Vec::new();
        for document in self.documents.iter().filter(|d| d.language == Language::Pascal) {
            if self.project_of(&document.path).is_none() {
                continue;
            }
            for (unit, _) in used_units(&document.buffer.text()) {
                let Some(package) = library_of(&unit) else { continue };
                let file = format!("{unit}.pas");
                let own = project.unit_paths.iter().any(|p| p.join(&file).is_file())
                    || project.folder().join(&file).is_file()
                    || project.units.iter().any(|u| {
                        u.file_stem().is_some_and(|stem| stem.eq_ignore_ascii_case(unit.as_str()))
                    });
                let has = |list: &[PackageRef]| list.iter().any(|(n, _)| n.eq_ignore_ascii_case(&package.0));
                if !own && !has(&project.packages) && !has(&new) {
                    new.push(package);
                }
            }
        }
        if let Some(project) = &mut self.project {
            project.packages.extend(new.iter().cloned());
        }
        self.new_packages.extend(new);
    }

    /// Grava no .lpi os pacotes novos que algum formulário ou `uses` aberto ainda usa: a unit fica no
    /// código quando o componente é apagado.
    fn save_packages(&mut self) -> Result<(), String> {
        self.require_libraries();
        let Some(project) = &self.project else { return Ok(()) };
        if self.new_packages.is_empty() {
            return Ok(());
        }
        let mut packages = self.packages.refs();
        packages.extend(libraries());
        let owners = PackageFinder::for_user(&lazarus_dir()).resolve(&packages).owners;
        let mut units: Vec<String> =
            self.documents.iter().flat_map(|d| self.designer.units(d.id)).map(|u| u.to_lowercase()).collect();
        for document in &self.documents {
            units.extend(used_units(&document.buffer.text()).into_iter().map(|(u, _)| u.to_lowercase()));
        }
        let used: Vec<&PackageRef> = units.iter().filter_map(|u| owners.get(u)).collect();
        let needed: Vec<PackageRef> =
            self.new_packages.iter().filter(|p| used.contains(p)).cloned().collect();
        let failed = |e: std::io::Error| {
            format!("Não foi possível gravar os pacotes em {}: {e}", project.file.display())
        };
        let text = std::fs::read_to_string(&project.file).map_err(failed)?;
        if let Some(text) = add_packages(&text, &needed) {
            std::fs::write(&project.file, text).map_err(failed)?;
        }
        self.new_packages.clear();
        Ok(())
    }

    /// Devolve falso se algo não foi salvo.
    fn save(&mut self, range: std::ops::Range<usize>, overwrite: bool, retry: Command) -> bool {
        for index in range.clone() {
            self.remove_empty_events(index);
        }
        for index in range {
            match self.save_document(index, overwrite) {
                Ok(()) => {}
                Err(SaveError::Conflict(path)) => {
                    self.conflict = Some((path, retry));
                    return false;
                }
                Err(SaveError::Failed(error)) => {
                    self.status = error;
                    return false;
                }
            }
        }
        if let Err(error) = self.save_packages() {
            self.status = error;
            return false;
        }
        self.status = "Salvo.".into();
        true
    }

    // ---- compilar e executar ----

    fn compile(&mut self, after: AfterBuild) {
        self.compile_again(after, false);
    }

    fn compile_again(&mut self, after: AfterBuild, rebuild: bool) {
        if self.is_building() {
            return;
        }
        if self.is_running() {
            self.status = "O programa ainda está aberto. Pare-o antes de compilar.".into();
            return;
        }
        let retry = match after {
            AfterBuild::Nothing if rebuild => Command::Build,
            AfterBuild::Nothing => Command::Compile,
            AfterBuild::Run => Command::Run,
            AfterBuild::Debug => Command::Debug,
        };
        if !self.save(0..self.documents.len(), false, retry) {
            return;
        }
        // Só ao pedir para compilar: executar várias vezes não é uma versão nova
        if after == AfterBuild::Nothing
            && let Err(error) = self.next_build_number()
        {
            self.status = error;
            return;
        }
        let project = match (&self.project, self.document()) {
            (Some(project), _) => match self.load_project(&project.file) {
                Ok(project) => project, // o .lpi pode ter mudado no Lazarus
                Err(error) => {
                    self.status = error;
                    return;
                }
            },
            (None, Some(document)) if document.language == Language::Pascal => {
                Project::for_program(&document.path)
                    .with_library(&self.options.options.library)
                    .with_packages(libraries())
            }
            _ => {
                self.status = "Abra um projeto ou um programa para compilar.".into();
                return;
            }
        };
        self.messages.clear();
        self.status.clear();
        self.rebuild = rebuild;
        if !self.start_build(project, after) {
            self.go_to_first_error();
        }
    }

    /// Falso se o projeto tem um erro que a IDE já conhece.
    fn start_build(&mut self, project: Project, after: AfterBuild) -> bool {
        self.check.cancel();
        let all = if self.rebuild { "tudo de " } else { "" };
        let text = format!("Compilando {all}{}...", project.name());
        self.messages.push(Message::new(Severity::Info, text));
        let foreign = self.own_problems(&project, None);
        let blocked = foreign.iter().any(|m| m.severity == Severity::Error);
        let mut progress = CompileProgress::new(project.name(), project.file.clone(), self.rebuild);
        foreign.iter().for_each(|m| progress.count(m));
        self.messages.extend(foreign);
        self.progress = (!blocked).then_some(progress);
        if blocked {
            self.show_problems();
            self.messages.push(Message::new(Severity::Error, "A compilação falhou."));
            return false;
        }
        self.after_build = after;
        self.building = Some(project.clone());
        let wake = self.wake.clone();
        let build = Build::start(project, lazarus_dir(), self.rebuild, move || wake());
        self.build = Some((build, Instant::now()));
        true
    }

    /// Marca no código o que a compilação disse.
    fn show_problems(&mut self) {
        for document in &mut self.documents {
            let own = self.messages.iter().filter(|m| {
                matches!(m.severity, Severity::Error | Severity::Warning)
                    && m.file.as_ref().is_some_and(|f| same_path(f, &document.path))
            });
            document.problems = own.cloned().collect();
            document.problem_lines = document.buffer.lines().len();
            let accused: Vec<String> = self.messages.iter()
                .filter(|m| m.file.as_ref().is_some_and(|f| same_path(f, &document.path)))
                .filter_map(|m| named_in(&m.text).map(str::to_owned)).collect();
            let revision = document.buffer.revision;
            if !accused.is_empty() && !document.buffer.modified() {
                document.accused = (accused, revision);
            }
            // O FPC só fala das units não usadas ao compilar o arquivo: se ele não disse nada, a
            // verificação pergunta
            if !document.buffer.modified() && document.accused.1 == revision {
                document.checked = document.buffer.revision;
            }
        }
        for id in self.documents.iter().map(|d| d.id).collect::<Vec<_>>() {
            self.mark_unused(id);
        }
        self.find_fixes();
    }

    fn go_to_first_error(&mut self) {
        let mut errors = self.messages.iter().filter(|m| m.severity == Severity::Error);
        let first = errors.find(|m| m.file.is_some()).cloned();
        if let Some(Message { file: Some(file), line, column, .. }) = first {
            self.execute(Command::GoTo { file, line, column });
        }
    }

    fn finish_build(&mut self, success: bool) {
        let Some((_, started)) = self.build.take() else { return };
        let seconds = started.elapsed().as_secs_f32();
        if let Some(progress) = &mut self.progress {
            progress.finish(success);
        }
        let project = self.building.take();
        self.show_problems();
        // De um projeto do grupo que não é o aberto, os formulários não estão na tela
        let own = |p: &&Project| self.project.as_ref().is_none_or(|open| same_path(&open.file, &p.file));
        if success && let Some(project) = project.as_ref().filter(own) {
            let removed = self.remove_broken_links(project);
            if !removed.is_empty() {
                // O formulário vai dentro do executável: compila outra vez
                let after = std::mem::take(&mut self.after_build);
                self.compile(after);
                for name in removed {
                    let text = format!(
                        "O método {name} não existe mais no código. O evento que o chamava foi desligado."
                    );
                    self.messages.push(Message::new(Severity::Warning, text));
                }
                return;
            }
        }
        self.plugins.send_all(&Event::Built { success });
        let text = if success {
            format!("Compilado em {seconds:.1} s.")
        } else {
            "A compilação falhou.".to_owned()
        };
        let severity = if success { Severity::Info } else { Severity::Error };
        self.messages.push(Message::new(severity, text));
        if success && self.after_build == AfterBuild::Debug {
            if let Some(project) = &project {
                let (breaks, wake) = (&self.breakpoints, self.wake.clone());
                let linux = Linux::new(&self.options.options.linux);
                let debugger =
                    PasCraftDebugger::start(project, breaks, self.stop_on_exceptions, &linux, wake);
                self.debugger = Some(debugger);
            }
        } else if success
            && self.after_build == AfterBuild::Run
            && matches!(self.extension(), Some(Extension::Plugin(_)))
        {
            // Sozinho, um plugin só ficaria à espera da IDE
            if let Err(error) = self.install_extension() {
                self.messages.push(Message::new(Severity::Error, error));
            }
        } else if success && self.after_build == AfterBuild::Run {
            match project.as_ref().map(|p| Program::start(p, &Linux::new(&self.options.options.linux))) {
                Some(Ok(program)) => self.program = Some(program),
                Some(Err(error)) => self.messages.push(Message::new(Severity::Error, error)),
                None => {}
            }
        } else if !success {
            self.group_build = Default::default();
            self.go_to_first_error();
        }
        if success && self.group_build.1 > 0 {
            self.compile_next();
        }
    }

    // ---- a cada quadro ----

    pub fn poll(&mut self) {
        self.poll_project();
        self.designer.poll();
        if self.packages.poll() {
            self.set_designer_packages();
        }
        if let Some(classes) = self.designer.missing.take() {
            self.found_missing(classes);
        }
        // Uma ligação que entrou ou saiu pelo Inspetor muda as units que fazem falta
        if self.linked_image != self.designer.image_version {
            self.linked_image = self.designer.image_version;
            let shown = self.document().and_then(|d| Some((d, self.designer.form(d.id)?)));
            let changed = shown.filter(|(d, form)| linked_forms(&form.lfm) != d.links);
            if let Some(id) = changed.map(|(d, _)| d.id) {
                self.mark_unused(id);
            }
        }
        for change in std::mem::take(&mut self.designer.changes) {
            let known = |unit: &str| change.old.iter().any(|c| c.unit == unit);
            let units = change.new.iter().filter(|c| !known(&c.unit)).map(|c| c.unit.clone());
            self.require_packages(&units.collect::<Vec<_>>());
            let Some(document) = self.documents.iter_mut().find(|d| d.id == change.form) else {
                continue;
            };
            // O que falta entre o código e o formulário pode ter mudado
            document.checked = u64::MAX;
            let source = document.buffer.text();
            match sync_fields(&source, &change.class, &change.old, &change.new) {
                Some(mut text) => {
                    let pairs = renamed(&change.old, &change.new);
                    if !pairs.is_empty() {
                        let (before, after) = &change.lfm;
                        let mut names = Vec::new();
                        for (old, new) in pairs {
                            names.extend(renamed_links(before, after, old, new));
                            names.push((old.to_owned(), new.to_owned()));
                        }
                        let form = form_name(after).map_or("", |(name, _)| name);
                        text = rename_members(&text, form, &change.class, &names);
                    }
                    replace_changed_part(&mut document.buffer, &source, &text);
                }
                None => {
                    self.status =
                        format!("A classe {} não está em {}.", change.class, document.name());
                }
            }
        }

        for request in std::mem::take(&mut self.designer.methods) {
            let Some(index) = self.documents.iter().position(|d| d.id == request.form) else {
                continue;
            };
            let document = &mut self.documents[index];
            let source = document.buffer.text();
            let method = &request.method;
            let code =
                add_method(&source, &request.class, &method.name, &method.params, &method.result);
            let Some((text, line)) = code else {
                self.status = format!("A classe {} não está em {}.", request.class, document.name());
                continue;
            };
            replace_changed_part(&mut document.buffer, &source, &text);
            let end = document.buffer.lines()[line].len();
            document.buffer.move_to(Pos::new(line, end), false);
            if self.active == Some(index) {
                document.show_form = false;
                self.reveal_cursor = true;
            }
        }

        self.poll_debugger();
        self.poll_plugins();
        self.poll_assistant();
        self.units.poll();
        if self.removing_missing && !self.units.busy() {
            self.removing_missing = false;
            self.status = self.remove_missing().unwrap_or_else(|error| error);
        }
        if self.organizing.is_some() && !self.units.busy() {
            // Quem foi para outro arquivo enquanto isso já não espera por ele
            let here = self.document().map(|d| d.id);
            if self.organizing.take() == here {
                self.status = self.organize_uses();
            } else {
                self.status.clear();
            }
        }
        if self.units_due.is_some_and(|due| due <= Instant::now()) {
            self.refresh_units(false);
        }
        self.ask_inactive();
        self.poll_check();
        self.search.poll();

        let ready = !self.designer.busy()
            || self.designer.stuck()
            || matches!(self.designer.status, HostStatus::Stopped(_));
        while ready
            && self.conflict.is_none()
            && let Some(command) = self.queue.pop_front()
        {
            self.execute(command);
        }

        while let Some(event) = self.build.as_ref().and_then(|(b, _)| b.events.try_recv().ok()) {
            match event {
                BuildEvent::Message(message) => {
                    if let Some(progress) = &mut self.progress {
                        progress.count(&message);
                    }
                    self.messages.push(message);
                }
                BuildEvent::Step(step) => {
                    if let Some(progress) = &mut self.progress {
                        progress.step(step);
                    }
                }
                BuildEvent::Finished { success } => self.finish_build(success),
            }
        }

        if let Some(code) = self.program.as_mut().and_then(Program::finished) {
            let program = self.program.take();
            // Um que nem abriu não terminou: fica só o motivo
            let reasons = program.map(Program::explain).unwrap_or_default();
            if code >= 0 || reasons.is_empty() {
                let text = format!("O programa terminou com o código {code}.");
                self.messages.push(Message::new(Severity::Info, text));
            }
            self.messages.extend(reasons);
        }
    }
}

/// `object Form1: TForm1`
fn form_class(lfm: &str) -> Option<String> {
    let line = lfm.lines().next()?;
    Some(line.split_once(':')?.1.trim().to_owned())
}

/// Troca só o trecho diferente, para o cursor e o desfazer continuarem úteis.
/// As linhas selecionadas. Uma palavra só não conta, e a que tem só o começo selecionado fica de fora.
pub fn selected_lines(buffer: &TextBuffer) -> Option<std::ops::RangeInclusive<usize>> {
    let (from, to) = buffer.selection().filter(|(from, to)| from.line < to.line)?;
    Some(from.line..=if to.byte == 0 { to.line - 1 } else { to.line })
}

fn replace_changed_part(buffer: &mut TextBuffer, old: &str, new: &str) {
    let same = |a: (char, char)| a.0 == a.1;
    let prefix: usize =
        old.chars().zip(new.chars()).take_while(|p| same(*p)).map(|(c, _)| c.len_utf8()).sum();
    let (old_rest, new_rest) = (&old[prefix..], &new[prefix..]);
    let suffix: usize = old_rest
        .chars()
        .rev()
        .zip(new_rest.chars().rev())
        .take_while(|p| same(*p))
        .map(|(c, _)| c.len_utf8())
        .sum();
    let pos_at = |text: &str, offset: usize| {
        let before = &text[..offset];
        let line_start = before.rfind('\n').map_or(0, |at| at + 1);
        Pos::new(before.matches('\n').count(), offset - line_start)
    };
    let cursor = buffer.cursor();
    let offset: usize =
        old.split('\n').take(cursor.line).map(|l| l.len() + 1).sum::<usize>() + cursor.byte;
    let end = old.len() - suffix;
    buffer.replace(pos_at(old, prefix), pos_at(old, end), &new_rest[..new_rest.len() - suffix]);
    let offset = if offset >= end { offset + new.len() - old.len() } else { offset.min(prefix) };
    buffer.move_to(pos_at(new, offset), false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_what_changed() {
        for (old, new) in [
            ("a\nb\nc", "a\nx\ny\nb\nc"),
            ("a\nb\nc", "a\nc"),
            ("a\nb", "a\nb\nc"),
            ("a\nb\nc", "a"),
            ("a\na\na", "a\na"),
            ("", "x"),
        ] {
            let mut buffer = TextBuffer::new(old);
            replace_changed_part(&mut buffer, old, new);
            assert_eq!(buffer.text(), new, "{old:?}");
            buffer.undo();
            assert_eq!(buffer.text(), old);
        }
        let mut buffer = TextBuffer::new("a\nb\nc");
        buffer.move_to(Pos::new(2, 1), false);
        replace_changed_part(&mut buffer, "a\nb\nc", "a\nx\nb\nc");
        assert_eq!(buffer.cursor(), Pos::new(3, 1), "o cursor acompanha a linha");
    }
}
