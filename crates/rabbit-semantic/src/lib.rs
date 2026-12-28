//! Executable Genesis semantic model. This checker consumes an internal operation
//! stream; the current source parser does not emit it. Rust is a temporary host only.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceKind { Copy, Identity, Resource }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowKind { Shared, Exclusive }
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effect { ConsoleWrite, FsRead, FsWrite, NetConnect, ProcessSpawn, ModelInvoke }
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability { ConsoleWrite, FsRead, FsWrite, NetConnect, ProcessSpawn, ModelInvoke }

impl Effect {
    pub fn required_capability(self) -> Capability {
        match self {
            Self::ConsoleWrite => Capability::ConsoleWrite, Self::FsRead => Capability::FsRead,
            Self::FsWrite => Capability::FsWrite, Self::NetConnect => Capability::NetConnect,
            Self::ProcessSpawn => Capability::ProcessSpawn, Self::ModelInvoke => Capability::ModelInvoke,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Declare { name: String, kind: PlaceKind },
    Read { name: String },
    Write { name: String },
    Move { from: String, to: String },
    Borrow { name: String, borrow_id: String, kind: BorrowKind },
    EndBorrow { borrow_id: String },
    Release { name: String },
    RegionEnter { id: RegionId },
    RegionExit,
    CopyOut { source: String, destination: String, destination_region: RegionId },
    EscapeReference { source: String, destination_region: RegionId },
    Call { effect: Effect },
    RevokeCapability { capability: Capability },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Program {
    pub declared_effects: BTreeSet<Effect>,
    pub initial_capabilities: BTreeSet<Capability>,
    pub operations: Vec<Operation>,
}
impl Program {
    pub fn new() -> Self { Self::default() }
    pub fn with_effect(mut self, e: Effect) -> Self { self.declared_effects.insert(e); self }
    pub fn with_capability(mut self, c: Capability) -> Self { self.initial_capabilities.insert(c); self }
    pub fn push(&mut self, op: Operation) { self.operations.push(op); }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemanticError {
    DuplicatePlace(String), UnknownPlace(String), UseAfterMove(String),
    ImmutableWrite(String), InvalidWriteTarget(String), BorrowConflict(String),
    DuplicateBorrow(String), UnknownBorrow(String), BorrowStillActive(String), ExclusiveBorrowOfImmutable(String),
    ReleaseNonResource(String), LiveResourceAtRegionExit(String), CannotMoveCopy(String),
    RegionAlreadyUsed(RegionId), RegionStackUnderflow, RegionNotActive(RegionId),
    RegionEscape { source: RegionId, destination: RegionId },
    CopyOutRequiresCopy(String),
    CopyOutDestinationNotAncestor { source: RegionId, destination: RegionId },
    UndeclaredEffect(Effect), MissingCapability(Capability), CapabilityNotGranted(Capability),
    ActiveBorrowsAtEnd(Vec<String>),
    UnclosedRegionAtEnd(RegionId),
    LiveResourceAtEnd(String),
}
impl SemanticError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::DuplicatePlace(_) => "DuplicatePlace", Self::UnknownPlace(_) => "UnknownPlace",
            Self::UseAfterMove(_) => "UseAfterMove", Self::ImmutableWrite(_) => "ImmutableWrite",
            Self::InvalidWriteTarget(_) => "InvalidWriteTarget", Self::BorrowConflict(_) => "BorrowConflict",
            Self::DuplicateBorrow(_) => "DuplicateBorrow", Self::UnknownBorrow(_) => "UnknownBorrow",
            Self::BorrowStillActive(_) => "BorrowStillActive", Self::ExclusiveBorrowOfImmutable(_) => "ExclusiveBorrowOfImmutable", Self::ReleaseNonResource(_) => "ReleaseNonResource",
            Self::LiveResourceAtRegionExit(_) => "LiveResourceAtRegionExit",
            Self::CannotMoveCopy(_) => "CannotMoveCopy", Self::RegionAlreadyUsed(_) => "RegionAlreadyUsed",
            Self::RegionStackUnderflow => "RegionStackUnderflow", Self::RegionNotActive(_) => "RegionNotActive",
            Self::RegionEscape { .. } => "RegionEscape", Self::CopyOutRequiresCopy(_) => "CopyOutRequiresCopy",
            Self::CopyOutDestinationNotAncestor { .. } => "CopyOutDestinationNotAncestor",
            Self::UndeclaredEffect(_) => "UndeclaredEffect", Self::MissingCapability(_) => "MissingCapability",
            Self::CapabilityNotGranted(_) => "CapabilityNotGranted", Self::ActiveBorrowsAtEnd(_) => "ActiveBorrowsAtEnd",
            Self::UnclosedRegionAtEnd(_) => "UnclosedRegionAtEnd", Self::LiveResourceAtEnd(_) => "LiveResourceAtEnd",
        }
    }
}
impl std::fmt::Display for SemanticError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for SemanticError {}

#[derive(Debug, Clone, Copy)]
struct PlaceState { kind: PlaceKind, region: RegionId }
#[derive(Debug, Clone, PartialEq, Eq)]
struct BorrowState { owner: String, kind: BorrowKind, region: RegionId }

struct Checker {
    places: HashMap<String, PlaceState>, ever_declared: HashSet<String>, moved: HashSet<String>,
    borrows: BTreeMap<String, BorrowState>, regions: HashMap<RegionId, Option<RegionId>>,
    region_stack: Vec<RegionId>, capabilities: BTreeSet<Capability>, declared_effects: BTreeSet<Effect>,
}
impl Checker {
    fn new(p: &Program) -> Self {
        let mut regions = HashMap::new(); regions.insert(RegionId(0), None);
        Self { places: HashMap::new(), ever_declared: HashSet::new(), moved: HashSet::new(),
            borrows: BTreeMap::new(), regions, region_stack: vec![RegionId(0)],
            capabilities: p.initial_capabilities.clone(), declared_effects: p.declared_effects.clone() }
    }
    fn current_region(&self) -> RegionId { *self.region_stack.last().expect("root region exists") }
    fn place(&self, n: &str) -> Result<PlaceState, SemanticError> {
        self.places.get(n).copied().ok_or_else(|| if self.moved.contains(n) {
            SemanticError::UseAfterMove(n.into())
        } else { SemanticError::UnknownPlace(n.into()) })
    }
    fn borrows_for(&self, n: &str) -> Vec<&BorrowState> {
        self.borrows.values().filter(|b| b.owner == n).collect()
    }
    fn is_ancestor(&self, ancestor: RegionId, mut region: RegionId) -> bool {
        loop {
            if ancestor == region { return true; }
            match self.regions.get(&region) { Some(Some(parent)) => region = *parent, _ => return false }
        }
    }
    fn require_active_region(&self, r: RegionId) -> Result<(), SemanticError> {
        if self.region_stack.contains(&r) { Ok(()) } else { Err(SemanticError::RegionNotActive(r)) }
    }
    fn apply(&mut self, op: &Operation) -> Result<(), SemanticError> {
        match op {
            Operation::Declare { name, kind } => {
                if !self.ever_declared.insert(name.clone()) { return Err(SemanticError::DuplicatePlace(name.clone())); }
                self.places.insert(name.clone(), PlaceState { kind: *kind, region: self.current_region() });
            }
            Operation::Read { name } => {
                self.place(name)?;
                if self.borrows_for(name).iter().any(|b| b.kind == BorrowKind::Exclusive) {
                    return Err(SemanticError::BorrowConflict(name.clone()));
                }
            }
            Operation::Write { name } => {
                let p = self.place(name)?;
                if p.kind == PlaceKind::Copy { return Err(SemanticError::ImmutableWrite(name.clone())); }
                if p.kind != PlaceKind::Identity { return Err(SemanticError::InvalidWriteTarget(name.clone())); }
                if !self.borrows_for(name).is_empty() { return Err(SemanticError::BorrowConflict(name.clone())); }
            }
            Operation::Move { from, to } => {
                let p = self.place(from)?;
                if p.kind == PlaceKind::Copy { return Err(SemanticError::CannotMoveCopy(from.clone())); }
                if !self.borrows_for(from).is_empty() { return Err(SemanticError::BorrowConflict(from.clone())); }
                if self.ever_declared.contains(to) { return Err(SemanticError::DuplicatePlace(to.clone())); }
                self.places.remove(from); self.moved.insert(from.clone()); self.ever_declared.insert(to.clone());
                self.places.insert(to.clone(), PlaceState { kind: p.kind, region: self.current_region() });
            }
            Operation::Borrow { name, borrow_id, kind } => {
                let owner = self.place(name)?;
                if *kind == BorrowKind::Exclusive && owner.kind == PlaceKind::Copy {
                    return Err(SemanticError::ExclusiveBorrowOfImmutable(name.clone()));
                }
                if self.borrows.contains_key(borrow_id) { return Err(SemanticError::DuplicateBorrow(borrow_id.clone())); }
                let active = self.borrows_for(name);
                let conflict = match kind {
                    BorrowKind::Shared => active.iter().any(|b| b.kind == BorrowKind::Exclusive),
                    BorrowKind::Exclusive => !active.is_empty(),
                };
                if conflict { return Err(SemanticError::BorrowConflict(name.clone())); }
                self.borrows.insert(borrow_id.clone(), BorrowState {
                    owner: name.clone(), kind: *kind, region: self.current_region(),
                });
            }
            Operation::EndBorrow { borrow_id } => {
                self.borrows.remove(borrow_id).ok_or_else(|| SemanticError::UnknownBorrow(borrow_id.clone()))?;
            }
            Operation::Release { name } => {
                let p = self.place(name)?;
                if p.kind != PlaceKind::Resource { return Err(SemanticError::ReleaseNonResource(name.clone())); }
                if !self.borrows_for(name).is_empty() { return Err(SemanticError::BorrowStillActive(name.clone())); }
                self.places.remove(name); self.moved.insert(name.clone());
            }
            Operation::RegionEnter { id } => {
                if self.regions.contains_key(id) { return Err(SemanticError::RegionAlreadyUsed(*id)); }
                let parent = self.current_region(); self.regions.insert(*id, Some(parent)); self.region_stack.push(*id);
            }
            Operation::RegionExit => {
                if self.region_stack.len() == 1 { return Err(SemanticError::RegionStackUnderflow); }
                let exiting = self.current_region();
                if let Some((_, b)) = self.borrows.iter().find(|(_, b)| {
                    b.region == exiting || self.places.get(&b.owner).is_some_and(|p| p.region == exiting)
                }) { return Err(SemanticError::BorrowStillActive(b.owner.clone())); }
                if let Some((name, _)) = self.places.iter().find(|(_, p)| p.region == exiting && p.kind == PlaceKind::Resource) {
                    return Err(SemanticError::LiveResourceAtRegionExit(name.clone()));
                }
                self.places.retain(|_, p| p.region != exiting); self.region_stack.pop();
            }
            Operation::CopyOut { source, destination, destination_region } => {
                let p = self.place(source)?;
                if p.kind != PlaceKind::Copy { return Err(SemanticError::CopyOutRequiresCopy(source.clone())); }
                self.require_active_region(*destination_region)?;
                if !self.is_ancestor(*destination_region, p.region) {
                    return Err(SemanticError::CopyOutDestinationNotAncestor { source: p.region, destination: *destination_region });
                }
                if self.ever_declared.contains(destination) { return Err(SemanticError::DuplicatePlace(destination.clone())); }
                self.ever_declared.insert(destination.clone());
                self.places.insert(destination.clone(), PlaceState { kind: PlaceKind::Copy, region: *destination_region });
            }
            Operation::EscapeReference { source, destination_region } => {
                let p = self.place(source)?; self.require_active_region(*destination_region)?;
                if !self.is_ancestor(p.region, *destination_region) {
                    return Err(SemanticError::RegionEscape { source: p.region, destination: *destination_region });
                }
            }
            Operation::Call { effect } => {
                if !self.declared_effects.contains(effect) { return Err(SemanticError::UndeclaredEffect(*effect)); }
                let cap = effect.required_capability();
                if !self.capabilities.contains(&cap) { return Err(SemanticError::MissingCapability(cap)); }
            }
            Operation::RevokeCapability { capability } => {
                if !self.capabilities.remove(capability) { return Err(SemanticError::CapabilityNotGranted(*capability)); }
            }
        }
        Ok(())
    }
}

/// Accepts only streams satisfying every rule modeled by this experimental profile.
pub fn check(program: &Program) -> Result<(), SemanticError> {
    let mut c = Checker::new(program);
    for op in &program.operations { c.apply(op)?; }
    if !c.borrows.is_empty() {
        return Err(SemanticError::ActiveBorrowsAtEnd(c.borrows.keys().cloned().collect()));
    }
    if c.region_stack.len() != 1 {
        return Err(SemanticError::UnclosedRegionAtEnd(c.current_region()));
    }
    if let Some((name, _)) = c.places.iter().find(|(_, p)| p.kind == PlaceKind::Resource) {
        return Err(SemanticError::LiveResourceAtEnd(name.clone()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(operations: Vec<Operation>) -> Result<(), SemanticError> {
        check(&Program { operations, ..Program::new() })
    }
    fn declare(name: &str, kind: PlaceKind) -> Operation {
        Operation::Declare { name: name.into(), kind }
    }
    fn borrow(name: &str, id: &str, kind: BorrowKind) -> Operation {
        Operation::Borrow { name: name.into(), borrow_id: id.into(), kind }
    }

    #[test]
    fn accepts_shared_borrows_and_plain_reads() {
        assert_eq!(run(vec![declare("v", PlaceKind::Copy), Operation::Read { name: "v".into() },
            borrow("v", "b1", BorrowKind::Shared), borrow("v", "b2", BorrowKind::Shared),
            Operation::EndBorrow { borrow_id: "b1".into() }, Operation::EndBorrow { borrow_id: "b2".into() }]), Ok(()));
    }
    #[test]
    fn move_invalidates_source_and_preserves_single_resource_owner() {
        assert_eq!(run(vec![declare("fd", PlaceKind::Resource),
            Operation::Move { from: "fd".into(), to: "owned_fd".into() },
            Operation::Read { name: "fd".into() }]), Err(SemanticError::UseAfterMove("fd".into())));
        assert_eq!(run(vec![declare("fd", PlaceKind::Resource),
            Operation::Move { from: "fd".into(), to: "owned_fd".into() },
            Operation::Release { name: "owned_fd".into() }]), Ok(()));
    }
    #[test]
    fn rejects_conflicting_borrows_and_mutation_during_shared_borrow() {
        assert_eq!(run(vec![declare("state", PlaceKind::Identity), borrow("state", "s", BorrowKind::Shared),
            borrow("state", "x", BorrowKind::Exclusive)]), Err(SemanticError::BorrowConflict("state".into())));
        assert_eq!(run(vec![declare("state", PlaceKind::Identity), borrow("state", "s", BorrowKind::Shared),
            Operation::Write { name: "state".into() }]), Err(SemanticError::BorrowConflict("state".into())));
    }
    #[test]
    fn rejects_release_while_borrowed_and_live_resource_region_exit() {
        assert_eq!(run(vec![declare("file", PlaceKind::Resource), borrow("file", "b", BorrowKind::Shared),
            Operation::Release { name: "file".into() }]), Err(SemanticError::BorrowStillActive("file".into())));
        assert_eq!(run(vec![Operation::RegionEnter { id: RegionId(1) }, declare("file", PlaceKind::Resource),
            Operation::RegionExit]), Err(SemanticError::LiveResourceAtRegionExit("file".into())));
    }
    #[test]
    fn copy_out_is_immutable_only_and_reference_escape_is_rejected() {
        assert_eq!(run(vec![Operation::RegionEnter { id: RegionId(1) }, declare("v", PlaceKind::Copy),
            Operation::CopyOut { source: "v".into(), destination: "promoted".into(), destination_region: RegionId(0) },
            Operation::RegionExit, Operation::Read { name: "promoted".into() }]), Ok(()));
        assert_eq!(run(vec![Operation::RegionEnter { id: RegionId(1) }, declare("r", PlaceKind::Resource),
            Operation::CopyOut { source: "r".into(), destination: "leak".into(), destination_region: RegionId(0) }]),
            Err(SemanticError::CopyOutRequiresCopy("r".into())));
        assert!(matches!(run(vec![Operation::RegionEnter { id: RegionId(1) }, declare("inner", PlaceKind::Identity),
            Operation::EscapeReference { source: "inner".into(), destination_region: RegionId(0) }]),
            Err(SemanticError::RegionEscape { .. })));
    }
    #[test]
    fn checks_effect_declaration_capability_and_revocation() {
        let mut p = Program::new().with_effect(Effect::FsRead).with_capability(Capability::FsRead);
        p.push(Operation::Call { effect: Effect::FsRead }); assert_eq!(check(&p), Ok(()));
        let mut undeclared = Program::new().with_capability(Capability::FsRead);
        undeclared.push(Operation::Call { effect: Effect::FsRead });
        assert_eq!(check(&undeclared), Err(SemanticError::UndeclaredEffect(Effect::FsRead)));
        let mut denied = Program::new().with_effect(Effect::FsRead);
        denied.push(Operation::Call { effect: Effect::FsRead });
        assert_eq!(check(&denied), Err(SemanticError::MissingCapability(Capability::FsRead)));
        p.operations.insert(0, Operation::RevokeCapability { capability: Capability::FsRead });
        assert_eq!(check(&p), Err(SemanticError::MissingCapability(Capability::FsRead)));
    }
    #[test]
    fn borrow_must_end_before_owner_or_borrow_region_exits_and_before_program_end() {
        assert_eq!(run(vec![Operation::RegionEnter { id: RegionId(1) }, declare("x", PlaceKind::Identity),
            borrow("x", "b", BorrowKind::Shared), Operation::RegionExit]),
            Err(SemanticError::BorrowStillActive("x".into())));
        assert!(matches!(run(vec![declare("x", PlaceKind::Identity), borrow("x", "b", BorrowKind::Shared)]),
            Err(SemanticError::ActiveBorrowsAtEnd(_))));
    }
    #[test]
    fn requires_all_regions_and_resources_to_be_closed_at_program_end() {
        assert_eq!(run(vec![declare("fd", PlaceKind::Resource)]),
            Err(SemanticError::LiveResourceAtEnd("fd".into())));
        assert_eq!(run(vec![Operation::RegionEnter { id: RegionId(9) }]),
            Err(SemanticError::UnclosedRegionAtEnd(RegionId(9))));
        assert_eq!(run(vec![declare("fd", PlaceKind::Resource),
            Operation::Release { name: "fd".into() }]), Ok(()));
    }

    #[test]
    fn exclusive_borrow_requires_a_mutable_or_resource_place() {
        assert_eq!(run(vec![declare("constant", PlaceKind::Copy),
            borrow("constant", "exclusive", BorrowKind::Exclusive)]),
            Err(SemanticError::ExclusiveBorrowOfImmutable("constant".into())));
    }

    #[test]
    fn shared_borrow_allows_read_but_exclusive_borrow_blocks_it() {
        assert_eq!(run(vec![declare("state", PlaceKind::Identity),
            borrow("state", "shared", BorrowKind::Shared),
            Operation::Read { name: "state".into() },
            Operation::EndBorrow { borrow_id: "shared".into() }]), Ok(()));
        assert_eq!(run(vec![declare("state", PlaceKind::Identity),
            borrow("state", "exclusive", BorrowKind::Exclusive),
            Operation::Read { name: "state".into() }]),
            Err(SemanticError::BorrowConflict("state".into())));
    }

    #[test]
    fn rejects_copy_move_and_undeclared_effect_even_if_capability_exists() {
        assert_eq!(run(vec![declare("n", PlaceKind::Copy), Operation::Move { from: "n".into(), to: "m".into() }]),
            Err(SemanticError::CannotMoveCopy("n".into())));
        let mut p = Program::new().with_capability(Capability::NetConnect);
        p.push(Operation::Call { effect: Effect::NetConnect });
        assert_eq!(check(&p), Err(SemanticError::UndeclaredEffect(Effect::NetConnect)));
    }
}
