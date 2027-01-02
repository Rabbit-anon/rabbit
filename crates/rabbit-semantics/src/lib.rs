//! Executable semantic model for the implemented Genesis 0/1 source subset.
//!
//! The compiler lowers parsed source into a source-located typed SSA graph and CFG;
//! the canonical source path validates and checks that graph with fixed-point dataflow.
//! The lower-level straight-line checker remains available for direct instruction tests.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Copy,
    Identity,
    Resource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ownership {
    Available,
    Moved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowKind {
    Shared,
    Exclusive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instruction {
    EnterScope {
        name: String,
    },
    ExitScope {
        name: String,
    },
    EnterRegion {
        name: String,
    },
    ExitRegion {
        name: String,
    },
    Declare {
        name: String,
        kind: ValueKind,
        region: Option<String>,
    },
    Use {
        name: String,
    },
    Move {
        from: String,
        to: String,
    },
    Borrow {
        name: String,
        borrow_id: String,
        kind: BorrowKind,
    },
    EndBorrow {
        borrow_id: String,
    },
    CopyOut {
        from: String,
        to: String,
    },
    Perform {
        effect: String,
        capability: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub instructions: Vec<Instruction>,
}

impl Program {
    pub fn new(instructions: Vec<Instruction>) -> Self {
        Self { instructions }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Policy {
    /// Effects declared by the enclosing function/intent contract.
    pub declared_effects: BTreeSet<String>,
    /// Capabilities granted by the execution environment.
    pub granted_capabilities: BTreeSet<String>,
    /// Environment policy mapping each effect to the capability required to invoke it.
    pub effect_capabilities: BTreeMap<String, String>,
}

impl Policy {
    pub fn with_effects(mut self, effects: &[&str]) -> Self {
        self.declared_effects
            .extend(effects.iter().map(|v| (*v).to_owned()));
        self
    }

    pub fn with_capabilities(mut self, capabilities: &[&str]) -> Self {
        self.granted_capabilities
            .extend(capabilities.iter().map(|v| (*v).to_owned()));
        self
    }

    pub fn authorize_effect(mut self, effect: &str, capability: &str) -> Self {
        self.effect_capabilities
            .insert(effect.to_owned(), capability.to_owned());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub instruction_index: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
struct Binding {
    kind: ValueKind,
    scope: Option<String>,
    ownership: Ownership,
    region: Option<String>,
    region_expired: bool,
    shared_borrows: BTreeSet<String>,
    exclusive_borrow: Option<String>,
}

impl Binding {
    fn new(kind: ValueKind, region: Option<String>, scope: Option<String>) -> Self {
        Self {
            kind,
            scope,
            ownership: Ownership::Available,
            region,
            region_expired: false,
            shared_borrows: BTreeSet::new(),
            exclusive_borrow: None,
        }
    }

    fn is_borrowed(&self) -> bool {
        self.exclusive_borrow.is_some() || !self.shared_borrows.is_empty()
    }
}

#[derive(Debug, Default)]
struct State {
    bindings: BTreeMap<String, Binding>,
    borrows: BTreeMap<String, String>,
    borrow_scopes: BTreeMap<String, Option<String>>,
    scopes: Vec<String>,
    regions: Vec<String>,
    region_scopes: BTreeMap<String, Option<String>>,
}

/// Check a semantic instruction stream against static ownership and policy rules.
///
/// This is a deterministic, single-pass checker for the current abstract Genesis model.
/// It is not yet connected to parsed source, control-flow graphs, functions, or a runtime.
pub fn check(program: &Program, policy: &Policy) -> Result<(), Diagnostic> {
    let mut state = State::default();

    for (index, instruction) in program.instructions.iter().enumerate() {
        let fail = |code, message: String| Diagnostic {
            code,
            instruction_index: index,
            message,
        };

        match instruction {
            Instruction::EnterScope { name } => {
                if state.scopes.iter().any(|active| active == name) {
                    return Err(fail(
                        "DuplicateScope",
                        format!("scope '{name}' is already active"),
                    ));
                }
                state.scopes.push(name.clone());
            }
            Instruction::ExitScope { name } => {
                if state.scopes.last() != Some(name) {
                    return Err(fail(
                        "ScopeNesting",
                        format!("scope '{name}' is not the innermost active scope"),
                    ));
                }
                if state
                    .region_scopes
                    .values()
                    .any(|scope| scope.as_deref() == Some(name))
                {
                    return Err(fail(
                        "ScopeHasActiveRegion",
                        format!("scope '{name}' contains a region that has not been exited"),
                    ));
                }
                if state
                    .borrow_scopes
                    .values()
                    .any(|scope| scope.as_deref() == Some(name))
                    || state.bindings.values().any(|binding| {
                        binding.scope.as_deref() == Some(name) && binding.is_borrowed()
                    })
                {
                    return Err(fail(
                        "ScopeHasLiveBorrow",
                        format!("scope '{name}' contains a live borrow"),
                    ));
                }
                if state.bindings.values().any(|binding| {
                    binding.scope.as_deref() == Some(name)
                        && binding.kind == ValueKind::Resource
                        && binding.ownership == Ownership::Available
                }) {
                    return Err(fail("LiveResourceAtScopeExit", format!("scope '{name}' contains an owned resource that was not transferred or released")));
                }
                state
                    .bindings
                    .retain(|_, binding| binding.scope.as_deref() != Some(name));
                state.scopes.pop();
            }
            Instruction::EnterRegion { name } => {
                if state.regions.iter().any(|active| active == name) {
                    return Err(fail(
                        "DuplicateRegion",
                        format!("region '{name}' is already active"),
                    ));
                }
                state.regions.push(name.clone());
                state
                    .region_scopes
                    .insert(name.clone(), state.scopes.last().cloned());
            }
            Instruction::ExitRegion { name } => {
                if state.regions.last() != Some(name) {
                    return Err(fail(
                        "RegionNesting",
                        format!("region '{name}' is not the innermost active region"),
                    ));
                }
                if state.bindings.iter().any(|(_binding_name, binding)| {
                    binding.region.as_deref() == Some(name.as_str()) && binding.is_borrowed()
                }) {
                    return Err(fail(
                        "RegionHasLiveBorrow",
                        format!("region '{name}' contains a live borrow"),
                    ));
                }
                if state.bindings.values().any(|binding| {
                    binding.region.as_deref() == Some(name.as_str())
                        && binding.kind == ValueKind::Resource
                        && binding.ownership == Ownership::Available
                }) {
                    return Err(fail("LiveResourceAtRegionExit",
                        format!("region '{name}' contains an owned resource that was not transferred or released")));
                }
                // Keep expired bindings for precise diagnostics, but never revive
                // them if a later region reuses this name.
                for binding in state.bindings.values_mut() {
                    if binding.region.as_deref() == Some(name.as_str()) {
                        binding.region_expired = true;
                    }
                }
                state.regions.pop();
                state.region_scopes.remove(name);
            }
            Instruction::Declare { name, kind, region } => {
                if state.bindings.contains_key(name) {
                    return Err(fail(
                        "DuplicateBinding",
                        format!("binding '{name}' already exists"),
                    ));
                }
                if let Some(region_name) = region {
                    if !state.regions.iter().any(|active| active == region_name) {
                        return Err(fail(
                            "InactiveRegion",
                            format!("region '{region_name}' is not active"),
                        ));
                    }
                }
                state.bindings.insert(
                    name.clone(),
                    Binding::new(*kind, region.clone(), state.scopes.last().cloned()),
                );
            }
            Instruction::Use { name } => {
                let binding = state.bindings.get(name).ok_or_else(|| {
                    fail("UndefinedName", format!("binding '{name}' does not exist"))
                })?;
                if binding.ownership == Ownership::Moved {
                    return Err(fail("UseAfterMove", format!("binding '{name}' was moved")));
                }
                if binding.region_expired
                    || binding
                        .region
                        .as_ref()
                        .is_some_and(|region| !state.regions.contains(region))
                {
                    return Err(fail(
                        "RegionExpired",
                        format!("binding '{name}' belongs to an exited region"),
                    ));
                }
                if binding.exclusive_borrow.is_some() {
                    return Err(fail(
                        "UseDuringExclusiveBorrow",
                        format!("binding '{name}' has an active exclusive borrow"),
                    ));
                }
            }
            Instruction::Move { from, to } => {
                if state.bindings.contains_key(to) {
                    return Err(fail(
                        "DuplicateBinding",
                        format!("destination binding '{to}' already exists"),
                    ));
                }
                let binding = state.bindings.get_mut(from).ok_or_else(|| {
                    fail("UndefinedName", format!("binding '{from}' does not exist"))
                })?;
                if binding.ownership == Ownership::Moved {
                    return Err(fail(
                        "UseAfterMove",
                        format!("binding '{from}' was already moved"),
                    ));
                }
                if binding.region_expired
                    || binding
                        .region
                        .as_ref()
                        .is_some_and(|region| !state.regions.contains(region))
                {
                    return Err(fail(
                        "RegionExpired",
                        format!("binding '{from}' belongs to an exited region"),
                    ));
                }
                if binding.is_borrowed() {
                    return Err(fail(
                        "MoveWhileBorrowed",
                        format!("binding '{from}' cannot move while borrowed"),
                    ));
                }
                let transferred = Binding::new(
                    binding.kind,
                    binding.region.clone(),
                    state.scopes.last().cloned(),
                );
                if binding.kind != ValueKind::Copy {
                    binding.ownership = Ownership::Moved;
                }
                state.bindings.insert(to.clone(), transferred);
            }
            Instruction::Borrow {
                name,
                borrow_id,
                kind,
            } => {
                if state.borrows.contains_key(borrow_id) {
                    return Err(fail(
                        "DuplicateBorrowId",
                        format!("borrow id '{borrow_id}' is already active"),
                    ));
                }
                let binding = state.bindings.get_mut(name).ok_or_else(|| {
                    fail("UndefinedName", format!("binding '{name}' does not exist"))
                })?;
                if binding.ownership == Ownership::Moved {
                    return Err(fail(
                        "BorrowAfterMove",
                        format!("binding '{name}' was moved"),
                    ));
                }
                if binding.region_expired
                    || binding
                        .region
                        .as_ref()
                        .is_some_and(|region| !state.regions.contains(region))
                {
                    return Err(fail(
                        "RegionExpired",
                        format!("binding '{name}' belongs to an exited region"),
                    ));
                }
                match kind {
                    BorrowKind::Shared if binding.exclusive_borrow.is_some() => {
                        return Err(fail(
                            "BorrowConflict",
                            format!("binding '{name}' has an exclusive borrow"),
                        ));
                    }
                    BorrowKind::Shared => {
                        binding.shared_borrows.insert(borrow_id.clone());
                    }
                    BorrowKind::Exclusive if binding.is_borrowed() => {
                        return Err(fail(
                            "BorrowConflict",
                            format!("binding '{name}' already has an active borrow"),
                        ));
                    }
                    BorrowKind::Exclusive => {
                        binding.exclusive_borrow = Some(borrow_id.clone());
                    }
                }
                state.borrows.insert(borrow_id.clone(), name.clone());
                state
                    .borrow_scopes
                    .insert(borrow_id.clone(), state.scopes.last().cloned());
            }
            Instruction::EndBorrow { borrow_id } => {
                let name = state.borrows.remove(borrow_id).ok_or_else(|| {
                    fail(
                        "UnknownBorrow",
                        format!("borrow id '{borrow_id}' is not active"),
                    )
                })?;
                state.borrow_scopes.remove(borrow_id);
                let binding = state
                    .bindings
                    .get_mut(&name)
                    .expect("borrow owner must exist");
                if binding.exclusive_borrow.as_deref() == Some(borrow_id.as_str()) {
                    binding.exclusive_borrow = None;
                } else {
                    binding.shared_borrows.remove(borrow_id);
                }
            }
            Instruction::CopyOut { from, to } => {
                if state.bindings.contains_key(to) {
                    return Err(fail(
                        "DuplicateBinding",
                        format!("destination binding '{to}' already exists"),
                    ));
                }
                let binding = state.bindings.get(from).ok_or_else(|| {
                    fail("UndefinedName", format!("binding '{from}' does not exist"))
                })?;
                if binding.ownership == Ownership::Moved {
                    return Err(fail("UseAfterMove", format!("binding '{from}' was moved")));
                }
                let region_name = binding.region.as_ref().ok_or_else(|| {
                    fail(
                        "NotRegionBound",
                        format!("binding '{from}' is not allocated in a region"),
                    )
                })?;
                if binding.region_expired || !state.regions.contains(region_name) {
                    return Err(fail(
                        "RegionExpired",
                        format!("binding '{from}' belongs to an exited region"),
                    ));
                }
                if binding.exclusive_borrow.is_some() {
                    return Err(fail(
                        "UseDuringExclusiveBorrow",
                        format!("binding '{from}' cannot be copied out while exclusively borrowed"),
                    ));
                }
                if binding.kind != ValueKind::Copy {
                    return Err(fail("RegionEscape", format!("non-Copy value '{from}' cannot be copied out of region '{region_name}'")));
                }
                state.bindings.insert(
                    to.clone(),
                    Binding::new(ValueKind::Copy, None, state.scopes.last().cloned()),
                );
            }
            Instruction::Perform { effect, capability } => {
                if !policy.declared_effects.contains(effect) {
                    return Err(fail(
                        "UndeclaredEffect",
                        format!("effect '{effect}' is not declared by the contract"),
                    ));
                }
                let required = policy.effect_capabilities.get(effect).ok_or_else(|| {
                    fail(
                        "EffectCapabilityUnmapped",
                        format!(
                            "effect '{effect}' has no capability mapping in the environment policy"
                        ),
                    )
                })?;
                if required != capability {
                    return Err(fail("CapabilityMismatch", format!("effect '{effect}' requires capability '{required}', not '{capability}'")));
                }
                if !policy.granted_capabilities.contains(required) {
                    return Err(fail(
                        "CapabilityDenied",
                        format!("capability '{required}' was not granted"),
                    ));
                }
            }
        }
    }

    if let Some(scope) = state.scopes.last() {
        return Err(Diagnostic {
            code: "ScopeNotExited",
            instruction_index: program.instructions.len(),
            message: format!("scope '{scope}' remains active at end of program"),
        });
    }
    if let Some((borrow_id, name)) = state.borrows.iter().next() {
        return Err(Diagnostic {
            code: "BorrowNotEnded",
            instruction_index: program.instructions.len(),
            message: format!("borrow '{borrow_id}' of '{name}' remains active at end of program"),
        });
    }
    if let Some(region) = state.regions.last() {
        return Err(Diagnostic {
            code: "RegionNotExited",
            instruction_index: program.instructions.len(),
            message: format!("region '{region}' remains active at end of program"),
        });
    }
    if let Some((name, _)) = state.bindings.iter().find(|(_, binding)| {
        binding.kind == ValueKind::Resource && binding.ownership == Ownership::Available
    }) {
        return Err(Diagnostic {
            code: "LiveResourceAtReturn",
            instruction_index: program.instructions.len(),
            message: format!("resource '{name}' remains owned at function return"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(instructions: Vec<Instruction>) -> Program {
        Program::new(instructions)
    }

    fn declare(name: &str, kind: ValueKind) -> Instruction {
        Instruction::Declare {
            name: name.into(),
            kind,
            region: None,
        }
    }

    #[test]
    fn reentering_region_does_not_revive_expired_binding() {
        let p = program(vec![
            Instruction::EnterRegion {
                name: "scratch".into(),
            },
            Instruction::Declare {
                name: "local".into(),
                kind: ValueKind::Copy,
                region: Some("scratch".into()),
            },
            Instruction::ExitRegion {
                name: "scratch".into(),
            },
            Instruction::EnterRegion {
                name: "scratch".into(),
            },
            Instruction::Use {
                name: "local".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "RegionExpired"
        );
    }

    #[test]
    fn rejects_live_resource_at_region_exit() {
        let p = program(vec![
            Instruction::EnterRegion {
                name: "scratch".into(),
            },
            Instruction::Declare {
                name: "socket".into(),
                kind: ValueKind::Resource,
                region: Some("scratch".into()),
            },
            Instruction::ExitRegion {
                name: "scratch".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "LiveResourceAtRegionExit"
        );
    }

    #[test]
    fn accepts_copy_use_and_multiple_shared_borrows() {
        let p = program(vec![
            declare("n", ValueKind::Copy),
            Instruction::Use { name: "n".into() },
            Instruction::Borrow {
                name: "n".into(),
                borrow_id: "r1".into(),
                kind: BorrowKind::Shared,
            },
            Instruction::Borrow {
                name: "n".into(),
                borrow_id: "r2".into(),
                kind: BorrowKind::Shared,
            },
            Instruction::EndBorrow {
                borrow_id: "r1".into(),
            },
            Instruction::EndBorrow {
                borrow_id: "r2".into(),
            },
            Instruction::Use { name: "n".into() },
        ]);
        assert_eq!(check(&p, &Policy::default()), Ok(()));
    }

    #[test]
    fn accepts_resource_transfer_and_rejects_use_of_source() {
        let p = program(vec![
            declare("socket", ValueKind::Resource),
            Instruction::Move {
                from: "socket".into(),
                to: "owned_socket".into(),
            },
            Instruction::Use {
                name: "owned_socket".into(),
            },
            Instruction::Use {
                name: "socket".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "UseAfterMove"
        );
    }

    #[test]
    fn rejects_use_after_resource_move() {
        let p = program(vec![
            declare("socket", ValueKind::Resource),
            Instruction::Move {
                from: "socket".into(),
                to: "owned_socket".into(),
            },
            Instruction::Use {
                name: "socket".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "UseAfterMove"
        );
    }

    #[test]
    fn rejects_shared_and_exclusive_borrow_conflict() {
        let p = program(vec![
            declare("object", ValueKind::Identity),
            Instruction::Borrow {
                name: "object".into(),
                borrow_id: "read".into(),
                kind: BorrowKind::Shared,
            },
            Instruction::Borrow {
                name: "object".into(),
                borrow_id: "write".into(),
                kind: BorrowKind::Exclusive,
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "BorrowConflict"
        );
    }

    #[test]
    fn rejects_use_during_exclusive_borrow() {
        let p = program(vec![
            declare("value", ValueKind::Identity),
            Instruction::Borrow {
                name: "value".into(),
                borrow_id: "write".into(),
                kind: BorrowKind::Exclusive,
            },
            Instruction::Use {
                name: "value".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "UseDuringExclusiveBorrow"
        );
    }

    #[test]
    fn rejects_move_while_borrowed() {
        let p = program(vec![
            declare("resource", ValueKind::Resource),
            Instruction::Borrow {
                name: "resource".into(),
                borrow_id: "view".into(),
                kind: BorrowKind::Shared,
            },
            Instruction::Move {
                from: "resource".into(),
                to: "moved_resource".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "MoveWhileBorrowed"
        );
    }

    #[test]
    fn permits_copy_out_but_rejects_identity_copy_out() {
        let p = program(vec![
            Instruction::EnterRegion {
                name: "scratch".into(),
            },
            Instruction::Declare {
                name: "number".into(),
                kind: ValueKind::Copy,
                region: Some("scratch".into()),
            },
            Instruction::CopyOut {
                from: "number".into(),
                to: "number_out".into(),
            },
            Instruction::Declare {
                name: "object".into(),
                kind: ValueKind::Identity,
                region: Some("scratch".into()),
            },
            Instruction::CopyOut {
                from: "object".into(),
                to: "object_out".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "RegionEscape"
        );
    }

    #[test]
    fn rejects_undeclared_effect_and_missing_capability() {
        let undeclared = program(vec![Instruction::Perform {
            effect: "fs.read".into(),
            capability: "filesystem.read".into(),
        }]);
        let policy = Policy::default()
            .with_capabilities(&["filesystem.read"])
            .authorize_effect("fs.read", "filesystem.read");
        assert_eq!(
            check(&undeclared, &policy).unwrap_err().code,
            "UndeclaredEffect"
        );

        let missing = program(vec![Instruction::Perform {
            effect: "fs.read".into(),
            capability: "filesystem.read".into(),
        }]);
        let policy = Policy::default()
            .with_effects(&["fs.read"])
            .authorize_effect("fs.read", "filesystem.read");
        assert_eq!(
            check(&missing, &policy).unwrap_err().code,
            "CapabilityDenied"
        );
    }

    #[test]
    fn accepts_effect_only_when_declared_and_authorized() {
        let p = program(vec![Instruction::Perform {
            effect: "fs.read".into(),
            capability: "filesystem.read".into(),
        }]);
        let policy = Policy::default()
            .with_effects(&["fs.read"])
            .with_capabilities(&["filesystem.read"])
            .authorize_effect("fs.read", "filesystem.read");
        assert_eq!(check(&p, &policy), Ok(()));
    }

    #[test]
    fn rejects_copy_out_during_exclusive_borrow() {
        let p = program(vec![
            Instruction::EnterRegion {
                name: "scratch".into(),
            },
            Instruction::Declare {
                name: "number".into(),
                kind: ValueKind::Copy,
                region: Some("scratch".into()),
            },
            Instruction::Borrow {
                name: "number".into(),
                borrow_id: "write".into(),
                kind: BorrowKind::Exclusive,
            },
            Instruction::CopyOut {
                from: "number".into(),
                to: "escaped".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "UseDuringExclusiveBorrow"
        );
    }

    #[test]
    fn rejects_live_unscoped_resource_at_program_end() {
        let p = program(vec![declare("socket", ValueKind::Resource)]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "LiveResourceAtReturn"
        );
    }

    #[test]
    fn accepts_explicit_copy_out_of_region() {
        let p = program(vec![
            Instruction::EnterRegion {
                name: "temp".into(),
            },
            Instruction::Declare {
                name: "local".into(),
                kind: ValueKind::Copy,
                region: Some("temp".into()),
            },
            Instruction::CopyOut {
                from: "local".into(),
                to: "local_out".into(),
            },
            Instruction::ExitRegion {
                name: "temp".into(),
            },
            Instruction::Use {
                name: "local_out".into(),
            },
        ]);
        assert_eq!(check(&p, &Policy::default()), Ok(()));
    }

    #[test]
    fn rejects_access_after_region_exit() {
        let p = program(vec![
            Instruction::EnterRegion {
                name: "temp".into(),
            },
            Instruction::Declare {
                name: "local".into(),
                kind: ValueKind::Copy,
                region: Some("temp".into()),
            },
            Instruction::ExitRegion {
                name: "temp".into(),
            },
            Instruction::Use {
                name: "local".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "RegionExpired"
        );
    }

    #[test]
    fn rejects_effect_capability_mismatch() {
        let p = program(vec![Instruction::Perform {
            effect: "fs.read".into(),
            capability: "network.connect".into(),
        }]);
        let policy = Policy::default()
            .with_effects(&["fs.read"])
            .with_capabilities(&["network.connect"])
            .authorize_effect("fs.read", "filesystem.read");
        assert_eq!(check(&p, &policy).unwrap_err().code, "CapabilityMismatch");
    }

    #[test]
    fn rejects_resource_copy_out() {
        let p = program(vec![
            Instruction::EnterRegion {
                name: "arena".into(),
            },
            Instruction::Declare {
                name: "file".into(),
                kind: ValueKind::Resource,
                region: Some("arena".into()),
            },
            Instruction::CopyOut {
                from: "file".into(),
                to: "file_out".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "RegionEscape"
        );
    }

    #[test]
    fn lexical_scope_hides_bindings_after_exit() {
        let p = program(vec![
            Instruction::EnterScope {
                name: "inner".into(),
            },
            declare("local", ValueKind::Copy),
            Instruction::ExitScope {
                name: "inner".into(),
            },
            Instruction::Use {
                name: "local".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "UndefinedName"
        );
    }

    #[test]
    fn borrow_created_in_nested_scope_must_end_before_scope_exit() {
        let p = program(vec![
            declare("outer", ValueKind::Identity),
            Instruction::EnterScope {
                name: "nested".into(),
            },
            Instruction::Borrow {
                name: "outer".into(),
                borrow_id: "nested-loan".into(),
                kind: BorrowKind::Shared,
            },
            Instruction::ExitScope {
                name: "nested".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "ScopeHasLiveBorrow"
        );
    }

    #[test]
    fn lexical_scope_cannot_abandon_a_live_resource() {
        let p = program(vec![
            Instruction::EnterScope {
                name: "resource".into(),
            },
            declare("file", ValueKind::Resource),
            Instruction::ExitScope {
                name: "resource".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "LiveResourceAtScopeExit"
        );
    }

    #[test]
    fn lexical_scope_cannot_end_with_a_live_region() {
        let p = program(vec![
            Instruction::EnterScope {
                name: "scope".into(),
            },
            Instruction::EnterRegion {
                name: "region".into(),
            },
            Instruction::ExitScope {
                name: "scope".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "ScopeHasActiveRegion"
        );
    }

    #[test]
    fn outer_region_may_span_a_nested_scope() {
        let p = program(vec![
            Instruction::EnterScope {
                name: "outer".into(),
            },
            Instruction::EnterRegion {
                name: "outer-region".into(),
            },
            Instruction::EnterScope {
                name: "inner".into(),
            },
            Instruction::ExitScope {
                name: "inner".into(),
            },
            Instruction::ExitRegion {
                name: "outer-region".into(),
            },
            Instruction::ExitScope {
                name: "outer".into(),
            },
        ]);
        assert_eq!(check(&p, &Policy::default()), Ok(()));
    }

    #[test]
    fn expired_region_binding_cannot_be_moved_after_region_name_reuse() {
        let p = program(vec![
            Instruction::EnterRegion {
                name: "scratch".into(),
            },
            Instruction::Declare {
                name: "local".into(),
                kind: ValueKind::Identity,
                region: Some("scratch".into()),
            },
            Instruction::ExitRegion {
                name: "scratch".into(),
            },
            Instruction::EnterRegion {
                name: "scratch".into(),
            },
            Instruction::Move {
                from: "local".into(),
                to: "moved".into(),
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "RegionExpired"
        );
    }

    #[test]
    fn expired_region_binding_cannot_be_borrowed_after_region_name_reuse() {
        let p = program(vec![
            Instruction::EnterRegion {
                name: "scratch".into(),
            },
            Instruction::Declare {
                name: "local".into(),
                kind: ValueKind::Identity,
                region: Some("scratch".into()),
            },
            Instruction::ExitRegion {
                name: "scratch".into(),
            },
            Instruction::EnterRegion {
                name: "scratch".into(),
            },
            Instruction::Borrow {
                name: "local".into(),
                borrow_id: "stale".into(),
                kind: BorrowKind::Shared,
            },
        ]);
        assert_eq!(
            check(&p, &Policy::default()).unwrap_err().code,
            "RegionExpired"
        );
    }
}

pub mod cfg;
pub mod compiler;
pub mod dataflow;
pub mod dominance;
pub mod source;
