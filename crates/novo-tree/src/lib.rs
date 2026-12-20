//! The unified project tree (readiness plan, phase 1): one tree that knows
//! both worlds. The top level is the project's structure by location
//! (IEC 81346 `+location`); under a location sit its function groups with
//! their schematic pages, and, when the location is an enclosure, its
//! cabinet: surfaces (plate, door, walls, ...) and the rails and ducts on
//! the plate.
//!
//! This is the model only: pure, no egui. The Navigator (`novo-app`) draws it.
//! The tests that need the outline's edit helpers stay in `novo-app`. One selection
//! (a node key) serves both workspaces: [`ProjectTree::open`] says what a
//! node opens, [`ProjectTree::breadcrumb`] names the way to it, and
//! [`ProjectTree::filtered`] shows only schematic or only cabinet items.

use novo_core::{DeviceTag, PageId, PageKind, Project, Rail, RailId, RailKind, StructureId};
use novo_layout::surfaces::MAIN_PLATE;

use novo_layout::surface_summary::summarize;

/// One level name list, as `DeviceTag` stores it (`["A1"]` for `+A1`).
pub type Levels = Vec<String>;

/// What a node is.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    /// A location (`+A1`); `enclosure` when it is a box that holds devices.
    Location { location: Levels, enclosure: bool },
    /// A function group (`=G1`), inside a location or at the top level.
    Function { function: Levels },
    /// A schematic page.
    Page { page: PageId },
    /// The report, contents and other generated pages.
    Generated,
    /// The cabinet of an enclosure location: its surfaces are the children.
    Cabinet { structure: StructureId },
    /// A mounting surface: `plate`, `door`, `left`, ...
    Surface {
        structure: StructureId,
        name: String,
    },
    /// A rail or duct on the plate.
    Rail {
        structure: StructureId,
        rail: RailId,
        duct: bool,
    },
}

/// One node with its children.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Stable id: the selection and the fold state are remembered by it.
    pub key: String,
    pub kind: NodeKind,
    pub label: String,
    pub children: Vec<Node>,
}

/// What clicking a node does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// Schematic workspace on this page.
    Page(PageId),
    /// Cabinet workspace on this enclosure and surface; `rail` is selected
    /// on the plate when set.
    Cabinet {
        structure: StructureId,
        surface: String,
        rail: Option<RailId>,
    },
}

/// Which side of the project a view of the tree shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    /// Schematic pages only.
    Schematic,
    /// Cabinet items only.
    Cabinet,
}

/// The workspace a node belongs to, for the breadcrumb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Workspace {
    Schematic,
    Cabinet,
}

/// One step of the breadcrumb.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb {
    pub key: String,
    pub label: String,
}

/// The whole tree.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProjectTree {
    pub roots: Vec<Node>,
}

pub fn page_key(page: PageId) -> String {
    format!("page:{}", page.0)
}

pub fn cabinet_key(structure: StructureId) -> String {
    format!("cab:{}", structure.0)
}

pub fn surface_key(structure: StructureId, name: &str) -> String {
    format!("surf:{}:{name}", structure.0)
}

pub fn rail_key(rail: RailId) -> String {
    format!("rail:{}", rail.0)
}

fn levels_key(levels: &[String]) -> String {
    levels.join("\u{1f}")
}

fn location_label(location: &[String]) -> String {
    DeviceTag {
        location: location.to_vec(),
        ..Default::default()
    }
    .to_string()
}

fn function_label(function: &[String]) -> String {
    DeviceTag {
        function: function.to_vec(),
        ..Default::default()
    }
    .to_string()
}

fn page_label(name: &str, title: &str) -> String {
    if title.trim().is_empty() {
        name.to_owned()
    } else {
        format!("{name}  {}", title.trim())
    }
}

fn node(key: String, kind: NodeKind, label: String, children: Vec<Node>) -> Node {
    Node {
        key,
        kind,
        label,
        children,
    }
}

/// Builds the tree of `project`.
pub fn build(project: &Project) -> ProjectTree {
    use std::collections::BTreeSet;

    let pages = project.pages_in_order();
    let page_node = |p: &novo_core::Page| {
        node(
            page_key(p.id),
            NodeKind::Page { page: p.id },
            page_label(&p.name, &p.title),
            Vec::new(),
        )
    };

    // Every location: those pages are filed in, and every structure node.
    let mut locations: BTreeSet<Levels> = BTreeSet::new();
    let mut functions: BTreeSet<(Levels, Levels)> = BTreeSet::new();
    for p in &pages {
        if matches!(p.kind, PageKind::Generated { .. }) {
            continue;
        }
        if !p.structure.location.is_empty() {
            locations.insert(p.structure.location.clone());
        }
        if !p.structure.function.is_empty() {
            functions.insert((p.structure.location.clone(), p.structure.function.clone()));
        }
    }
    for s in project.structures() {
        if !s.tag.location.is_empty() {
            locations.insert(s.tag.location.clone());
        }
        if !s.tag.function.is_empty() {
            functions.insert((s.tag.location.clone(), s.tag.function.clone()));
        }
    }
    let mut locations: Vec<Levels> = locations.into_iter().collect();
    locations.sort_by(|a, b| novo_core::natural_cmp(&a.join("+"), &b.join("+")));

    // The pages that sit directly in (location, function).
    let pages_of = |location: &Levels, function: &Levels| -> Vec<Node> {
        pages
            .iter()
            .filter(|p| {
                !matches!(p.kind, PageKind::Generated { .. })
                    && p.structure.location == *location
                    && p.structure.function == *function
            })
            .map(|p| page_node(p))
            .collect()
    };
    // Function groups of a location, then its own pages.
    let contents_of = |location: &Levels| -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        let mut groups: Vec<&Levels> = functions
            .iter()
            .filter(|(l, f)| l == location && !f.is_empty())
            .map(|(_, f)| f)
            .collect();
        groups.sort_by(|a, b| novo_core::natural_cmp(&a.join("="), &b.join("=")));
        out.extend(pages_of(location, &Vec::new()));
        for f in groups {
            out.push(node(
                format!("fn:{}@{}", levels_key(f), levels_key(location)),
                NodeKind::Function {
                    function: f.clone(),
                },
                function_label(f),
                pages_of(location, f),
            ));
        }
        out
    };

    let mut roots: Vec<Node> = Vec::new();
    // Pages in no structure.
    roots.extend(pages_of(&Vec::new(), &Vec::new()));
    for loc in &locations {
        let enclosure = project
            .structures()
            .find(|s| s.enclosure && s.tag.location == *loc);
        let mut children = contents_of(loc);
        if let Some(s) = enclosure {
            children.push(cabinet_node(project, s.id, &s.tag));
        }
        roots.push(node(
            format!("loc:{}", levels_key(loc)),
            NodeKind::Location {
                location: loc.clone(),
                enclosure: enclosure.is_some(),
            },
            location_label(loc),
            children,
        ));
    }
    // An enclosure with no +location tag has no location row to sit under:
    // its cabinet stands at the top level.
    for s in project
        .structures()
        .filter(|s| s.enclosure && s.tag.location.is_empty())
    {
        roots.push(cabinet_node(project, s.id, &s.tag));
    }
    // Function groups that are in no location.
    let no_location: Levels = Vec::new();
    for n in contents_of(&no_location) {
        if matches!(n.kind, NodeKind::Function { .. }) {
            roots.push(n);
        }
    }
    let generated: Vec<Node> = pages
        .iter()
        .filter(|p| matches!(p.kind, PageKind::Generated { .. }))
        .map(|p| page_node(p))
        .collect();
    if !generated.is_empty() {
        roots.push(node(
            "generated".into(),
            NodeKind::Generated,
            "Contents and reports".into(),
            generated,
        ));
    }
    ProjectTree { roots }
}

fn cabinet_node(project: &Project, structure: StructureId, tag: &DeviceTag) -> Node {
    let mut surfaces: Vec<Node> = Vec::new();
    if let Some(summary) = summarize(project, structure) {
        let mut rails: Vec<&Rail> = project
            .all::<Rail>()
            .filter(|r| r.structure == structure)
            .collect();
        rails.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        let (mut n_rail, mut n_duct, mut n_bar) = (0, 0, 0);
        let rail_nodes: Vec<Node> = rails
            .iter()
            .map(|r| {
                let duct = r.kind == RailKind::Duct;
                let label = if duct {
                    n_duct += 1;
                    format!("Duct {n_duct}")
                } else if r.kind == RailKind::Busbar {
                    n_bar += 1;
                    format!("Busbar {n_bar}")
                } else {
                    n_rail += 1;
                    format!("Rail {n_rail}")
                };
                node(
                    rail_key(r.id),
                    NodeKind::Rail {
                        structure,
                        rail: r.id,
                        duct,
                    },
                    label,
                    Vec::new(),
                )
            })
            .collect();
        let mut rail_nodes = Some(rail_nodes);
        for row in &summary.rows {
            // Rails and ducts belong to the mounting plate.
            let children = if row.name == MAIN_PLATE {
                rail_nodes.take().unwrap_or_default()
            } else {
                Vec::new()
            };
            surfaces.push(node(
                surface_key(structure, &row.name),
                NodeKind::Surface {
                    structure,
                    name: row.name.clone(),
                },
                row.name.clone(),
                children,
            ));
        }
    }
    node(
        cabinet_key(structure),
        NodeKind::Cabinet { structure },
        match location_label(&tag.location) {
            l if l.is_empty() => format!("Cabinet {}", tag),
            l => format!("Cabinet {l}"),
        },
        surfaces,
    )
}

impl Node {
    fn is_cabinet_item(&self) -> bool {
        matches!(
            self.kind,
            NodeKind::Cabinet { .. } | NodeKind::Surface { .. } | NodeKind::Rail { .. }
        )
    }

    fn is_schematic_item(&self) -> bool {
        matches!(
            self.kind,
            NodeKind::Page { .. } | NodeKind::Function { .. } | NodeKind::Generated
        )
    }

    fn workspace(&self) -> Option<Workspace> {
        if self.is_cabinet_item() {
            Some(Workspace::Cabinet)
        } else if matches!(self.kind, NodeKind::Page { .. }) {
            Some(Workspace::Schematic)
        } else {
            None
        }
    }

    fn open(&self) -> Option<Open> {
        match &self.kind {
            NodeKind::Page { page } => Some(Open::Page(*page)),
            NodeKind::Cabinet { structure } => Some(Open::Cabinet {
                structure: *structure,
                surface: MAIN_PLATE.into(),
                rail: None,
            }),
            NodeKind::Surface { structure, name } => Some(Open::Cabinet {
                structure: *structure,
                surface: name.clone(),
                rail: None,
            }),
            NodeKind::Rail {
                structure, rail, ..
            } => Some(Open::Cabinet {
                structure: *structure,
                surface: MAIN_PLATE.into(),
                rail: Some(*rail),
            }),
            _ => None,
        }
    }

    fn walk<'a>(
        &'a self,
        path: &mut Vec<&'a Node>,
        f: &mut impl FnMut(&[&'a Node]) -> bool,
    ) -> bool {
        path.push(self);
        if f(path) {
            return true;
        }
        for c in &self.children {
            if c.walk(path, f) {
                return true;
            }
        }
        path.pop();
        false
    }

    fn filtered(&self, filter: Filter) -> Option<Node> {
        let keep_self = match filter {
            Filter::All => return Some(self.clone()),
            Filter::Schematic => self.is_schematic_item(),
            Filter::Cabinet => self.is_cabinet_item(),
        };
        let children: Vec<Node> = self
            .children
            .iter()
            .filter_map(|c| c.filtered(filter))
            .collect();
        // A container stays when something it holds does; a leaf of the
        // other side goes.
        if children.is_empty() && !keep_self {
            return None;
        }
        // A function group with no page left says nothing in a cabinet view.
        if children.is_empty()
            && matches!(self.kind, NodeKind::Function { .. })
            && filter == Filter::Cabinet
        {
            return None;
        }
        Some(Node {
            children,
            ..self.clone()
        })
    }
}

impl ProjectTree {
    fn find_path(&self, key: &str) -> Option<Vec<&Node>> {
        let mut found: Option<Vec<&Node>> = None;
        for r in &self.roots {
            let mut path = Vec::new();
            let mut hit: Option<Vec<&Node>> = None;
            r.walk(&mut path, &mut |p| {
                if p.last().is_some_and(|n| n.key == key) {
                    hit = Some(p.to_vec());
                    true
                } else {
                    false
                }
            });
            if hit.is_some() {
                found = hit;
                break;
            }
        }
        found
    }

    pub fn get(&self, key: &str) -> Option<&Node> {
        self.find_path(key).and_then(|p| p.last().copied())
    }

    /// What a node opens; `None` for a container such as a location.
    pub fn open(&self, key: &str) -> Option<Open> {
        self.get(key)?.open()
    }

    /// The workspace a node is in; `None` for containers.
    pub fn workspace(&self, key: &str) -> Option<Workspace> {
        self.get(key)?.workspace()
    }

    /// The labels from the top of the tree to the node, each with the key
    /// that selects it. The project and workspace come in front in the
    /// header; this is the part inside the project.
    pub fn breadcrumb(&self, key: &str) -> Vec<Crumb> {
        self.find_path(key)
            .map(|p| {
                p.iter()
                    .map(|n| Crumb {
                        key: n.key.clone(),
                        label: n.label.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The same tree showing one side only. Empty locations drop out.
    pub fn filtered(&self, filter: Filter) -> ProjectTree {
        ProjectTree {
            roots: self
                .roots
                .iter()
                .filter_map(|n| n.filtered(filter))
                .collect(),
        }
    }

    /// Where a project opens: the remembered node when it still exists,
    /// else the first page, else the first cabinet's plate, so a project
    /// that holds only a cabinet opens in Cabinet.
    pub fn landing(&self, last: Option<&str>) -> Option<(String, Open)> {
        if let Some(k) = last
            && let Some(o) = self.open(k)
        {
            return Some((k.to_owned(), o));
        }
        let mut first_page = None;
        let mut first_cabinet = None;
        for r in &self.roots {
            let mut path = Vec::new();
            r.walk(&mut path, &mut |p| {
                let n = p[p.len() - 1];
                match n.kind {
                    NodeKind::Page { .. } if first_page.is_none() => {
                        first_page = Some(n.key.clone())
                    }
                    NodeKind::Cabinet { .. } if first_cabinet.is_none() => {
                        first_cabinet = Some(n.key.clone())
                    }
                    _ => {}
                }
                false
            });
        }
        let key = first_page.or(first_cabinet)?;
        let open = self.open(&key)?;
        Some((key, open))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_project_has_an_empty_tree_and_nowhere_to_land() {
        let tree = build(&Project::default());
        assert!(tree.roots.is_empty());
        assert!(tree.landing(None).is_none());
        assert!(tree.filtered(Filter::Cabinet).roots.is_empty());
    }

    #[test]
    fn keys_are_stable_text() {
        assert_eq!(page_key(PageId(7)), "page:7");
        assert_eq!(cabinet_key(StructureId(3)), "cab:3");
        assert_eq!(surface_key(StructureId(3), "door"), "surf:3:door");
    }
}
