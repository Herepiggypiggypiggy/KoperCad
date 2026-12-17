//! Validation of a descriptor, and loading from TOML.

use super::descriptor::{ModuleDescriptor, SCHEMA_VERSION};
use super::ids::valid_id;
use super::port::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Whether a problem blocks use (error) or only deserves a look (warning).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Severity {
    /// Cannot be used as it stands.
    Error,
    /// Works, but the engineer should look.
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub severity: Severity,
    /// Where, for example `port[supply].rated_current_a`.
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("not valid TOML or not a module descriptor: {0}")]
    Parse(#[from] toml::de::Error),
    #[error(
        "descriptor schema {found} is not supported (this build reads schema {SCHEMA_VERSION})"
    )]
    Schema { found: String },
    #[error("descriptor has {} error(s); first: {}", .0.len(), .0.first().map(|i| i.to_string()).unwrap_or_default())]
    Invalid(Vec<ValidationIssue>),
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// One file of a descriptor folder and what loading it gave.
pub type LoadedFile = (PathBuf, Result<ModuleDescriptor, LoadError>);

impl ModuleDescriptor {
    /// Parse and check a descriptor. Fails on unsupported schema, bad TOML and validation errors; warnings are
    /// available from [`ModuleDescriptor::validate`].
    pub fn from_toml(text: &str) -> Result<Self, LoadError> {
        let table: toml::Table = text.parse()?;
        match table.get("schema") {
            Some(toml::Value::Integer(n)) if *n == SCHEMA_VERSION as i64 => {}
            Some(other) => {
                return Err(LoadError::Schema {
                    found: other.to_string(),
                });
            }
            None => {
                return Err(LoadError::Schema {
                    found: "missing".into(),
                });
            }
        }
        let d: ModuleDescriptor = toml::from_str(text)?;
        let errors: Vec<_> = d
            .validate()
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .collect();
        if errors.is_empty() {
            Ok(d)
        } else {
            Err(LoadError::Invalid(errors))
        }
    }

    pub fn from_file(path: &Path) -> Result<Self, LoadError> {
        let text = std::fs::read_to_string(path).map_err(|source| LoadError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_toml(&text)
    }

    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string(self)
    }

    /// Every `*.module.toml` directly inside `dir`, sorted by file name. A bad file is reported next to the good ones.
    pub fn load_dir(dir: &Path) -> Result<Vec<LoadedFile>, LoadError> {
        let rd = std::fs::read_dir(dir).map_err(|source| LoadError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let mut paths: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with(".module.toml"))
            })
            .collect();
        paths.sort();
        Ok(paths
            .into_iter()
            .map(|p| (p.clone(), Self::from_file(&p)))
            .collect())
    }

    /// All problems of the descriptor, errors and warnings, in a stable order.
    pub fn validate(&self) -> Vec<ValidationIssue> {
        let mut v = Vec::new();
        let mut err = |path: String, message: String| {
            v.push(ValidationIssue {
                severity: Severity::Error,
                path,
                message,
            })
        };
        if self.schema != SCHEMA_VERSION {
            err(
                "schema".into(),
                format!("schema {} is not supported", self.schema),
            );
        }
        let m = &self.module;
        if !valid_id(m.id.as_str()) {
            err(
                "module.id".into(),
                format!(
                    "`{}` is not a valid id (lowercase letters, digits, . - _)",
                    m.id
                ),
            );
        }
        if m.name.trim().is_empty() {
            err("module.name".into(), "name is empty".into());
        }
        if m.kit.trim().is_empty() {
            err(
                "module.kit".into(),
                "kit is empty (use `core` for stand-ins)".into(),
            );
        }
        if !is_version(&m.kit_version) {
            err(
                "module.kit_version".into(),
                format!("`{}` is not a version like 1.2.3", m.kit_version),
            );
        }
        let mut variant_ids = HashSet::new();
        for (i, var) in m.variants.iter().enumerate() {
            if !valid_id(&var.id) || !variant_ids.insert(var.id.clone()) {
                err(
                    format!("module.variants[{i}].id"),
                    format!("`{}` is not a valid unique id", var.id),
                );
            }
        }
        if self.ports.is_empty() {
            err("port".into(), "a module needs at least one port".into());
        }
        let mut seen = HashSet::new();
        for p in &self.ports {
            let base = format!("port[{}]", p.id);
            if !valid_id(p.id.as_str()) {
                err(base.clone(), format!("`{}` is not a valid port id", p.id));
            } else if !seen.insert(p.id.clone()) {
                err(base.clone(), "duplicate port id".into());
            }
            if p.name.trim().is_empty() {
                err(format!("{base}.name"), "name is empty".into());
            }
            validate_port(p, &base, &mut err);
        }
        if let Some(ph) = &self.physical {
            if !(ph.footprint_mm[0] > 0.0 && ph.footprint_mm[1] > 0.0) {
                err(
                    "physical.footprint_mm".into(),
                    "footprint must be positive".into(),
                );
            }
            if ph.height_mm <= 0.0 {
                err(
                    "physical.height_mm".into(),
                    "height must be positive".into(),
                );
            }
            if ph.service_clearance_mm < 0.0 {
                err(
                    "physical.service_clearance_mm".into(),
                    "clearance cannot be negative".into(),
                );
            }
            if ph.rotation_steps_deg.is_empty()
                || ph
                    .rotation_steps_deg
                    .iter()
                    .any(|r| !matches!(r, 0 | 90 | 180 | 270))
            {
                err(
                    "physical.rotation_steps_deg".into(),
                    "rotations must be a non-empty list of 0, 90, 180, 270".into(),
                );
            }
            let mut attach_ids = HashSet::new();
            for a in &ph.attach {
                let path = format!("physical.attach[{}]", a.id);
                if !attach_ids.insert(a.id.clone()) {
                    err(path.clone(), "duplicate attach point id".into());
                }
                if let Some(port) = &a.port
                    && self.port(port.as_str()).is_none()
                {
                    err(path.clone(), format!("refers to unknown port `{port}`"));
                }
                if a.x_mm < 0.0
                    || a.y_mm < 0.0
                    || a.x_mm > ph.footprint_mm[0]
                    || a.y_mm > ph.footprint_mm[1]
                {
                    err(path, "attach point lies outside the footprint".into());
                }
            }
        }
        if self.sim.step_ms == 0 {
            err("sim.step_ms".into(), "step must be at least 1 ms".into());
        }
        // Warnings: things that work but weaken the site.
        let mut warn = |path: String, message: String| {
            v.push(ValidationIssue {
                severity: Severity::Warning,
                path,
                message,
            })
        };
        if self.sim.stand_in.is_none() && self.sim.solver.is_none() {
            warn(
                "sim".into(),
                "no solver and no stand-in: the module cannot be simulated".into(),
            );
        }
        for p in &self.ports {
            if p.behaviour.trim().is_empty() {
                warn(
                    format!("port[{}].behaviour", p.id),
                    "no behaviour line".into(),
                );
            }
            if p.basis == Basis::Estimate && p.source.is_none() {
                warn(
                    format!("port[{}].source", p.id),
                    "estimate without a source note".into(),
                );
            }
        }
        v
    }
}

fn is_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    (2..=3).contains(&parts.len())
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

fn validate_port(p: &Port, base: &str, err: &mut impl FnMut(String, String)) {
    let mut e = |field: &str, msg: &str| err(format!("{base}.{field}"), msg.to_string());
    let pos = |x: f64| x.is_finite() && x > 0.0;
    match (&p.spec, p.direction) {
        (PortSpec::Bus(_), Direction::In | Direction::Out) => {
            e("direction", "bus ports use direction `both`")
        }
        (PortSpec::Bus(_), Direction::Both) => {}
        (_, Direction::Both) => e("direction", "only bus ports use direction `both`"),
        _ => {}
    }
    match &p.spec {
        PortSpec::Power(s) => {
            if !pos(s.voltage_v) {
                e("voltage_v", "voltage must be positive");
            }
            if !matches!(s.phases, 1 | 3) {
                e("phases", "phases must be 1 or 3");
            }
            if s.current == CurrentKind::Dc && s.phases != 1 {
                e("phases", "a DC port has 1 phase");
            }
            if s.current == CurrentKind::Dc && s.frequency_hz.is_some() {
                e("frequency_hz", "a DC port has no frequency");
            }
            if s.frequency_hz.is_some_and(|f| !pos(f)) {
                e("frequency_hz", "frequency must be positive");
            }
            if !pos(s.rated_current_a) {
                e("rated_current_a", "rated current must be positive");
            }
            if s.peak_current_a.is_some_and(|x| !pos(x)) {
                e("peak_current_a", "peak current must be positive");
            }
            if !(s.simultaneity > 0.0 && s.simultaneity <= 1.0) {
                e("simultaneity", "simultaneity must be above 0 and at most 1");
            }
        }
        PortSpec::Signal(s) => match s.form {
            SignalForm::Digital => {
                if !s.level_v.is_some_and(pos) {
                    e("level_v", "a digital signal needs a positive level_v");
                }
                if s.logic.is_none() {
                    e(
                        "logic",
                        "a digital signal needs logic (pnp, npn or contact)",
                    );
                }
                if s.range.is_some() {
                    e("range", "a digital signal has no analog range");
                }
            }
            SignalForm::Analog => {
                if s.range.is_none() {
                    e("range", "an analog signal needs a range");
                }
                if s.logic.is_some() || s.level_v.is_some() {
                    e("logic", "an analog signal has no digital level or logic");
                }
            }
        },
        PortSpec::Interlock(_) => {}
        PortSpec::Safety(s) => {
            if s.category > 4 {
                e("category", "category is 0 (B) to 4");
            }
            if !matches!(s.channels, 1 | 2) {
                e("channels", "channels must be 1 or 2");
            }
        }
        PortSpec::Bus(s) => {
            if s.update_ms.is_some_and(|x| !pos(x)) {
                e("update_ms", "update time must be positive");
            }
            if s.address_count > 0 && s.address_start.is_none() && s.role != BusRole::Master {
                e("address_start", "address_count without address_start");
            }
            if let BusProtocol::Other(name) = &s.protocol
                && name.trim().is_empty()
            {
                e("protocol", "other protocol needs a name");
            }
        }
        PortSpec::Fluid(s) | PortSpec::Air(s) => {
            if s.medium.trim().is_empty() {
                e("medium", "medium is empty");
            }
            if !pos(s.dn_mm) {
                e("dn_mm", "nominal diameter must be positive");
            }
            for (name, val) in [
                ("pressure_bar", s.pressure_bar),
                ("max_pressure_bar", s.max_pressure_bar),
                ("flow_m3h", s.flow_m3h),
            ] {
                if val.is_some_and(|x| !x.is_finite() || x < 0.0) {
                    e(name, "must not be negative");
                }
            }
        }
        PortSpec::Product(s) => {
            if s.item.trim().is_empty() {
                e("item", "item is empty");
            }
            if s.size_mm.iter().any(|x| !pos(*x)) {
                e("size_mm", "item size must be positive");
            }
            if !pos(s.mass_kg) {
                e("mass_kg", "mass must be positive");
            }
            if !pos(s.rate_per_min) {
                e("rate_per_min", "rate must be positive");
            }
            if !s.height_mm.is_finite() || s.height_mm < 0.0 {
                e("height_mm", "height must not be negative");
            }
            if s.merge && p.direction == Direction::Out {
                e("merge", "merge belongs on an input");
            }
            if s.split && p.direction == Direction::In {
                e("split", "split belongs on an output");
            }
        }
        PortSpec::LiftZone(s) => match p.direction {
            Direction::Out if !s.capacity_kg.is_some_and(pos) => {
                e("capacity_kg", "a lift zone output needs capacity_kg")
            }
            Direction::In if !s.load_kg.is_some_and(pos) => {
                e("load_kg", "a lift zone input needs load_kg")
            }
            _ => {}
        },
        PortSpec::Heat(s) => {
            if !s.power_w.is_finite() || s.power_w < 0.0 {
                e("power_w", "heat power must not be negative");
            }
        }
    }
}
