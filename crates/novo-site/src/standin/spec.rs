//! A site made of stand-ins as data: instances of core modules and the links between their
//! ports. The mini-site is one such file (`templates/mini-site.site.toml`). The site data model
//! (lane S3) holds the same information; this is the small form that runs without it.

use super::Source;
use super::catalog::{StandinError, build_standin, core_descriptor};
use super::world::{LinkError, SiteWorld};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize)]
pub struct InstanceSpec {
    pub name: String,
    /// Id of a core module (`core.pump`, `core.tank`, ...).
    pub module: String,
    /// Settings that override the descriptor's `sim.params`.
    #[serde(default)]
    pub params: toml::Table,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LinkSpec {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SiteSpec {
    pub name: String,
    #[serde(default = "default_dt")]
    pub dt_s: f64,
    #[serde(default)]
    pub externals: Vec<String>,
    /// Signal values set before the first step.
    #[serde(default)]
    pub initial: BTreeMap<String, f64>,
    #[serde(default, rename = "instance")]
    pub instances: Vec<InstanceSpec>,
    #[serde(default, rename = "link")]
    pub links: Vec<LinkSpec>,
}

fn default_dt() -> f64 {
    0.01
}

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("cannot read the site: {0}")]
    Parse(String),
    #[error("machine {instance}: there is no core module called {module}")]
    UnknownModule { instance: String, module: String },
    #[error("machine {instance}: the module has no stand-in to run")]
    NoStandIn { instance: String },
    #[error("machine {instance}: {source}")]
    Standin {
        instance: String,
        source: StandinError,
    },
    #[error("link {from} to {to}: {source}")]
    Link {
        from: String,
        to: String,
        source: LinkError,
    },
    #[error("the step of {0} s is outside 0 to 0.1 s")]
    Step(f64),
}

impl SiteSpec {
    pub fn from_toml(text: &str) -> Result<Self, BuildError> {
        toml::from_str(text).map_err(|e| BuildError::Parse(e.to_string()))
    }

    /// Makes the world: every instance as the stand-in its module names, links by port id.
    pub fn build_world(&self) -> Result<SiteWorld, BuildError> {
        if !(self.dt_s.is_finite() && self.dt_s > 0.0 && self.dt_s <= 0.1) {
            return Err(BuildError::Step(self.dt_s));
        }
        let mut w = SiteWorld::new(self.dt_s);
        for e in &self.externals {
            w.add(Source::new(e, &[]));
        }
        for inst in &self.instances {
            let d = core_descriptor(&inst.module).ok_or_else(|| BuildError::UnknownModule {
                instance: inst.name.clone(),
                module: inst.module.clone(),
            })?;
            let id = d
                .sim
                .stand_in
                .as_deref()
                .ok_or_else(|| BuildError::NoStandIn {
                    instance: inst.name.clone(),
                })?;
            let mut params = d.sim.params.clone();
            for (k, v) in &inst.params {
                params.insert(k.clone(), v.clone());
            }
            let s =
                build_standin(id, &inst.name, &params).map_err(|source| BuildError::Standin {
                    instance: inst.name.clone(),
                    source,
                })?;
            w.add_boxed(s);
        }
        for l in &self.links {
            w.link_ports(&l.from, &l.to)
                .map_err(|source| BuildError::Link {
                    from: l.from.clone(),
                    to: l.to.clone(),
                    source,
                })?;
        }
        for (k, v) in &self.initial {
            w.set(k, *v);
        }
        Ok(w)
    }
}
