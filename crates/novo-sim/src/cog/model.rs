//! A device model: the validated `[behavior]` table together with the
//! program it names, parsed and checked against each other.

use std::sync::Arc;

use super::spec::{CogError, CogSpec, err};
use crate::program::{Program, Runtime, Space, VarType};

/// Most bytes of Structured Text a model may have.
pub const MAX_ST_BYTES: usize = 64 * 1024;
/// Most distinct `%M` addresses a program may use.
pub const MAX_MEMORY_BITS: usize = 64;
/// Most variables a model program may declare.
pub const MAX_VARS: usize = 256;
/// The longest a loop may run inside one model scan.
pub const COG_LOOP_LIMIT: u32 = 1_000;
/// Most statements one model scan may execute before it is stopped.
pub const COG_SCAN_BUDGET: u64 = 10_000;

/// A model ready to run. Cheap to clone: the program is shared.
#[derive(Debug, Clone)]
pub struct Cog {
    /// The model's file name without folder, as devices refer to it.
    pub name: String,
    pub spec: CogSpec,
    /// The two texts as read, kept so a project can carry its own copy.
    pub toml: String,
    pub st: String,
    program: Arc<Program>,
    /// Identifies the exact texts, so a running model restarts when either
    /// changes.
    pub digest: u64,
}

fn fnv(a: &str, b: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in a.bytes().chain([0xff]).chain(b.bytes()) {
        h ^= u64::from(byte);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

impl Cog {
    /// Builds a model from its two texts. `name` is only a label.
    pub fn from_texts(name: &str, toml: &str, st: &str) -> Result<Cog, CogError> {
        let spec = CogSpec::parse(toml)?;
        if st.len() > MAX_ST_BYTES {
            return err(format!("the program is over {MAX_ST_BYTES} bytes"));
        }
        let program = Program::parse(st).map_err(|e| CogError(format!("program: {e}")))?;
        if program.vars.len() > MAX_VARS {
            return err(format!(
                "the program declares more than {MAX_VARS} variables"
            ));
        }
        let memory = program
            .addresses
            .iter()
            .filter(|a| a.space == Space::Memory)
            .count();
        if memory > MAX_MEMORY_BITS {
            return err(format!(
                "the program uses more than {MAX_MEMORY_BITS} memory addresses"
            ));
        }
        for address in &program.addresses {
            let bound = match address.space {
                Space::Input => spec.inputs.contains_key(address),
                Space::Output => spec.outputs.contains_key(address),
                // Memory bits are the program's own.
                Space::Memory => true,
            };
            if !bound {
                return err(format!(
                    "the program uses {address}, which the model does not bind in \
                     [behavior.inputs] or [behavior.outputs]"
                ));
            }
        }
        for name in spec.params.keys() {
            let ok = program.slot(name).is_some_and(|slot| {
                let v = &program.vars[slot];
                v.address.is_none() && matches!(v.ty, VarType::Elem(_))
            });
            if !ok {
                return err(format!(
                    "parameter `{name}` is not a plain variable of the program"
                ));
            }
        }
        Ok(Cog {
            name: name.to_owned(),
            spec,
            toml: toml.to_owned(),
            st: st.to_owned(),
            program: Arc::new(program),
            digest: fnv(toml, st),
        })
    }

    /// A fresh runtime with the watchdog tightened for untrusted programs.
    pub fn runtime(&self) -> Runtime {
        Runtime::from_shared(Arc::clone(&self.program)).with_limits(COG_LOOP_LIMIT, COG_SCAN_BUDGET)
    }

    pub fn program(&self) -> &Program {
        &self.program
    }
}
