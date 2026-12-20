//! Ownership marks and the regeneration engine.
//!
//! A generator (a kit, or the site builder) says what it wants as a list of [`Desired`]
//! objects. [`plan`] compares that with the marks the site recorded last time and with what
//! is in the project now, and says per object: create, update, keep, remove or conflict.
//! Nothing is applied by `plan`. [`apply`] runs the accepted groups inside one undo step
//! and never overwrites a hand edit: a conflict is listed and waits for the user's choice.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{AnyId, Project, Result as CoreResult, Tx};
use serde::{Deserialize, Serialize};

use super::site::{InstanceId, LinkId};

/// Who a generated object belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    Site,
    Instance(InstanceId),
    Link(LinkId),
}

/// The generator's stable name for one object, for example `coil/K1`.
pub type Key = (Owner, String);

/// What the site recorded when it last generated an object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub id: AnyId,
    /// Group the object was generated in (`power`, `signals`, `plc`, ...), for per-group accept.
    pub group: String,
    /// Hash of the generator's input for this object when it was written.
    pub content_hash: u64,
    /// Hash of the object as it stood in the project right after it was written.
    pub object_hash: u64,
}

/// All marks of a site.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Ownership {
    marks: Vec<(Key, Mark)>,
}

impl Ownership {
    pub fn get(&self, key: &Key) -> Option<&Mark> {
        self.marks.iter().find(|(k, _)| k == key).map(|(_, m)| m)
    }

    pub fn set(&mut self, key: Key, mark: Mark) {
        match self.marks.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = mark,
            None => self.marks.push((key, mark)),
        }
    }

    pub fn remove(&mut self, key: &Key) -> Option<Mark> {
        let i = self.marks.iter().position(|(k, _)| k == key)?;
        Some(self.marks.remove(i).1)
    }

    /// Marks of one owner.
    pub fn of(&self, owner: Owner) -> impl Iterator<Item = (&str, &Mark)> {
        self.marks
            .iter()
            .filter(move |(k, _)| k.0 == owner)
            .map(|(k, m)| (k.1.as_str(), m))
    }

    pub fn len(&self) -> usize {
        self.marks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    /// Forgets the marks of an owner that went away. The generated objects stay in the project
    /// as ordinary objects: deleting a machine from the site never deletes drawn work silently.
    pub fn forget_owner(&mut self, owner: Owner) {
        self.marks.retain(|(k, _)| k.0 != owner);
    }

    /// Which key owns an object, if any.
    pub fn owner_of(&self, id: AnyId) -> Option<&Key> {
        self.marks.iter().find(|(_, m)| m.id == id).map(|(k, _)| k)
    }
}

/// FNV-1a 64: stable across Rust versions, unlike `DefaultHasher`.
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Hash of an object as the project holds it now (`None` when it no longer exists).
pub fn object_hash(project: &Project, id: AnyId) -> Option<u64> {
    let record = project.record(id)?;
    let json = serde_json::to_string(&record).ok()?;
    Some(hash_bytes(json.as_bytes()))
}

/// One object a generator wants to exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desired {
    pub owner: Owner,
    pub key: String,
    pub group: String,
    /// Hash of everything the generator used to decide this object (use [`hash_bytes`]).
    pub content_hash: u64,
}

impl Desired {
    pub fn new(owner: Owner, key: &str, group: &str, content: &str) -> Self {
        Self {
            owner,
            key: key.into(),
            group: group.into(),
            content_hash: hash_bytes(content.as_bytes()),
        }
    }
    fn key(&self) -> Key {
        (self.owner, self.key.clone())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    /// You changed the object and the generator wants to change it too.
    EditedByHand,
    /// You deleted the object and the generator still wants it.
    DeletedByHand,
    /// The generator no longer wants the object but you edited it.
    EditedNoLongerGenerated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Create,
    Update,
    /// Nothing to do. `hand_edited` is true when the object differs from what was generated;
    /// the edit is kept.
    Keep {
        hand_edited: bool,
    },
    Remove,
    /// The generator no longer wants it and the project no longer has it: drop the mark.
    Forget,
    Conflict(ConflictKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: Key,
    pub group: String,
    pub action: Action,
    /// The object, when one exists.
    pub id: Option<AnyId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub entries: Vec<Entry>,
}

impl Plan {
    pub fn groups(&self) -> BTreeSet<String> {
        self.entries.iter().map(|e| e.group.clone()).collect()
    }

    pub fn conflicts(&self) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(|e| matches!(e.action, Action::Conflict(_)))
    }

    /// True when applying would change nothing.
    pub fn is_noop(&self) -> bool {
        self.entries
            .iter()
            .all(|e| matches!(e.action, Action::Keep { .. }))
    }

    /// Counts by action name, for the diff summary (`create`, `update`, `remove`, `conflict`).
    pub fn counts(&self) -> BTreeMap<&'static str, usize> {
        let mut m = BTreeMap::new();
        for e in &self.entries {
            let name = match e.action {
                Action::Create => "create",
                Action::Update => "update",
                Action::Keep { .. } => "keep",
                Action::Remove => "remove",
                Action::Forget => "forget",
                Action::Conflict(_) => "conflict",
            };
            *m.entry(name).or_insert(0) += 1;
        }
        m
    }
}

/// Compares the generator's wishes with the recorded marks and the project.
/// `desired` limited to some owners only plans those owners: marks of other owners are left alone.
pub fn plan(
    ownership: &Ownership,
    desired: &[Desired],
    project: &Project,
    scope: &BTreeSet<Owner>,
) -> Plan {
    let mut out = Plan::default();
    let wanted: BTreeMap<Key, &Desired> = desired.iter().map(|d| (d.key(), d)).collect();
    for d in desired {
        let key = d.key();
        let entry = |action, id| Entry {
            key: key.clone(),
            group: d.group.clone(),
            action,
            id,
        };
        match ownership.get(&key) {
            None => out.entries.push(entry(Action::Create, None)),
            Some(mark) => {
                let current = object_hash(project, mark.id);
                let generator_changed = d.content_hash != mark.content_hash;
                match current {
                    None => out
                        .entries
                        .push(entry(Action::Conflict(ConflictKind::DeletedByHand), None)),
                    Some(now) => {
                        let hand_edited = now != mark.object_hash;
                        let action = if !generator_changed {
                            Action::Keep { hand_edited }
                        } else if hand_edited {
                            Action::Conflict(ConflictKind::EditedByHand)
                        } else {
                            Action::Update
                        };
                        out.entries.push(entry(action, Some(mark.id)));
                    }
                }
            }
        }
    }
    // Marks the generator no longer asks for.
    for owner in scope {
        for (name, mark) in ownership.of(*owner) {
            let key = (*owner, name.to_owned());
            if wanted.contains_key(&key) {
                continue;
            }
            let entry = |action, id| Entry {
                key: key.clone(),
                group: mark.group.clone(),
                action,
                id,
            };
            match object_hash(project, mark.id) {
                None => out.entries.push(entry(Action::Forget, None)),
                Some(now) if now == mark.object_hash => {
                    out.entries.push(entry(Action::Remove, Some(mark.id)))
                }
                Some(_) => out.entries.push(entry(
                    Action::Conflict(ConflictKind::EditedNoLongerGenerated),
                    Some(mark.id),
                )),
            }
        }
    }
    out.entries.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

/// What the user chose for a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    /// Keep the object as it is now; the generator's newer version is not applied.
    KeepMine,
    /// Let the generator win: rewrite, recreate or remove.
    TakeGenerated,
}

/// What to apply: accepted groups and the answers to conflicts.
#[derive(Debug, Clone, Default)]
pub struct Accept {
    pub groups: BTreeSet<String>,
    pub resolutions: BTreeMap<Key, Resolution>,
}

impl Accept {
    pub fn all(plan: &Plan) -> Self {
        Self {
            groups: plan.groups(),
            resolutions: BTreeMap::new(),
        }
    }
}

/// What the generator does to the project. The kits and the site builder implement this;
/// the engine decides when to call it.
pub trait Generator {
    /// Creates the object for `d` and returns its id.
    fn create(&mut self, tx: &mut Tx<'_>, d: &Desired) -> CoreResult<AnyId>;
    /// Rewrites the existing object to match `d`.
    fn update(&mut self, tx: &mut Tx<'_>, id: AnyId, d: &Desired) -> CoreResult<()>;
    /// Removes an object that is no longer wanted.
    fn remove(&mut self, tx: &mut Tx<'_>, id: AnyId) -> CoreResult<()> {
        tx.remove(id)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApplyReport {
    pub created: usize,
    pub updated: usize,
    pub removed: usize,
    /// Entries skipped because their group was not accepted.
    pub skipped_groups: usize,
    /// Conflicts that got no resolution and were left alone.
    pub unresolved: Vec<Key>,
    /// Objects kept although the project differs from what was generated.
    pub hand_edited_kept: Vec<Key>,
}

/// Applies a plan inside the given transaction. Marks are updated in `ownership`, which the
/// caller stores in the same transaction, so undo restores both.
pub fn apply(
    tx: &mut Tx<'_>,
    ownership: &mut Ownership,
    plan: &Plan,
    desired: &[Desired],
    accept: &Accept,
    generator: &mut dyn Generator,
) -> CoreResult<ApplyReport> {
    let wanted: BTreeMap<Key, &Desired> = desired.iter().map(|d| (d.key(), d)).collect();
    let mut report = ApplyReport::default();
    for e in &plan.entries {
        if let Action::Keep { hand_edited } = e.action {
            if hand_edited {
                report.hand_edited_kept.push(e.key.clone());
            }
            continue;
        }
        if !accept.groups.contains(&e.group) {
            report.skipped_groups += 1;
            continue;
        }
        let d = wanted.get(&e.key).copied();
        // Which concrete step to take.
        let step = match e.action {
            Action::Conflict(kind) => match (accept.resolutions.get(&e.key), kind) {
                (None, _) => {
                    report.unresolved.push(e.key.clone());
                    continue;
                }
                (Some(Resolution::KeepMine), ConflictKind::EditedByHand) => Step::AdoptMine,
                (Some(Resolution::KeepMine), _) => Step::Release,
                (Some(Resolution::TakeGenerated), ConflictKind::EditedByHand) => Step::Update,
                (Some(Resolution::TakeGenerated), ConflictKind::DeletedByHand) => Step::Create,
                (Some(Resolution::TakeGenerated), ConflictKind::EditedNoLongerGenerated) => {
                    Step::Remove
                }
            },
            Action::Create => Step::Create,
            Action::Update => Step::Update,
            Action::Remove => Step::Remove,
            Action::Forget => Step::Release,
            Action::Keep { .. } => continue,
        };
        match step {
            Step::Create => {
                let d = d.expect("create has a desired object");
                let id = generator.create(tx, d)?;
                record(tx, ownership, d, id);
                report.created += 1;
            }
            Step::Update => {
                let d = d.expect("update has a desired object");
                let id = e.id.expect("update has an object");
                generator.update(tx, id, d)?;
                record(tx, ownership, d, id);
                report.updated += 1;
            }
            Step::Remove => {
                let id = e.id.expect("remove has an object");
                generator.remove(tx, id)?;
                ownership.remove(&e.key);
                report.removed += 1;
            }
            Step::AdoptMine => {
                // Keep the hand edit; remember the generator's newer input so the same
                // difference is not raised again until the generator changes once more.
                let d = d.expect("adopt has a desired object");
                let id = e.id.expect("adopt has an object");
                record(tx, ownership, d, id);
                if let Some(h) = object_hash(tx.project(), id)
                    && let Some(m) = ownership.get(&e.key).cloned()
                {
                    ownership.set(
                        e.key.clone(),
                        Mark {
                            object_hash: h,
                            ..m
                        },
                    );
                }
            }
            Step::Release => {
                ownership.remove(&e.key);
            }
        }
    }
    Ok(report)
}

enum Step {
    Create,
    Update,
    Remove,
    AdoptMine,
    Release,
}

fn record(tx: &Tx<'_>, ownership: &mut Ownership, d: &Desired, id: AnyId) {
    let object_hash = object_hash(tx.project(), id).unwrap_or(0);
    ownership.set(
        d.key(),
        Mark {
            id,
            group: d.group.clone(),
            content_hash: d.content_hash,
            object_hash,
        },
    );
}
