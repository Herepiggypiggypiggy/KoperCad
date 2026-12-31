//! The maker modules of one PLC family for the I/O wizard: the family profile names the order
//! numbers, the add-on's parts rows give their data. No value is made up here.

use novo_core::Value;
use novo_parts::{CatalogPart, DataSource};
use novo_plc::family::FamilyProfile;

/// One module of the family.
#[derive(Debug, Clone, PartialEq)]
pub struct StationModule {
    pub maker: String,
    pub order: String,
    pub description: String,
    /// `DI16`, or the onboard channels of a CPU (`DI14 DQ10 AI2`), or empty.
    pub channels: String,
    pub loss_w: f64,
    /// Whether the row states no heat loss, so `loss_w` is 0.
    pub loss_unknown: bool,
    /// 24 V draw in A, where the maker states one.
    pub supply_a: Option<f64>,
    /// What a card draws from the internal bus, A.
    pub backplane_a: Option<f64>,
    /// Whether the bus or supply current above is an estimate, not the maker's figure.
    pub currents_estimated: bool,
    /// What a CPU or interface module gives its cards on the internal bus, A.
    pub backplane_out_a: Option<f64>,
}

/// The modules a station of one family is built from.
#[derive(Debug, Clone, PartialEq)]
pub struct StationFamily {
    pub id: String,
    pub name: String,
    pub cpu: StationModule,
    pub coupler: Option<StationModule>,
    pub cards: Vec<StationModule>,
    pub remote_cards: Vec<StationModule>,
    pub rack_cards_max: Option<usize>,
    pub remote_cards_max: Option<usize>,
    /// The fieldbus to the remote nodes, as the drawing names it.
    pub bus: &'static str,
}

fn module(order: &str, parts: &[CatalogPart]) -> Result<StationModule, String> {
    let part = parts
        .iter()
        .find(|p| p.order_number == order)
        .ok_or_else(|| {
            format!("the family names module {order}, which no installed parts file has")
        })?;
    let number = |key: &str| match part.data.get(key) {
        Some(Value::Float(v)) => Some(*v),
        Some(Value::Int(v)) => Some(*v as f64),
        _ => None,
    };
    Ok(StationModule {
        maker: part.manufacturer.clone(),
        order: part.order_number.clone(),
        description: part.description.clone(),
        channels: match part.data.get("plc.channels") {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        },
        loss_w: number("power_loss_w").unwrap_or(0.0),
        loss_unknown: number("power_loss_w").is_none(),
        supply_a: number("supply_current_a"),
        backplane_a: number("backplane_current_a"),
        currents_estimated: [
            "supply_current_a",
            "backplane_current_a",
            "backplane_output_current_a",
        ]
        .iter()
        .any(|key| part.sources.get(*key) == Some(&DataSource::Estimated)),
        backplane_out_a: number("backplane_output_current_a"),
    })
}

/// The profile's bus word as drawings write it.
fn bus_name(word: &str) -> &'static str {
    match word {
        "profinet" => "PROFINET",
        "ethercat" => "EtherCAT",
        "ethernet-ip" => "EtherNet/IP",
        _ => "Ethernet",
    }
}

impl StationFamily {
    /// The modules `profile` names, looked up in `parts`.
    pub fn from_profile(profile: &FamilyProfile, parts: &[CatalogPart]) -> Result<Self, String> {
        let st = profile
            .station
            .as_ref()
            .ok_or_else(|| format!("{} has no module list for the I/O wizard", profile.name))?;
        let list = |orders: &[String]| -> Result<Vec<StationModule>, String> {
            orders.iter().map(|o| module(o, parts)).collect()
        };
        let cpu = module(&st.cpu, parts)?;
        let coupler = st
            .coupler
            .as_deref()
            .map(|c| module(c, parts))
            .transpose()?;
        // a rack without a stated count must at least have a current limit
        let remote = coupler.as_ref().map(|c| (st.remote_cards_max, c));
        for (max, head) in [Some((st.rack_cards_max, &cpu)), remote]
            .into_iter()
            .flatten()
        {
            if max.is_none() && head.backplane_out_a.is_none() {
                return Err(format!(
                    "{}: no module count and no internal bus current for {}",
                    profile.name, head.order
                ));
            }
        }
        Ok(StationFamily {
            id: profile.id.clone(),
            name: profile.name.clone(),
            cpu,
            coupler,
            cards: list(&st.cards)?,
            remote_cards: list(&st.remote_cards)?,
            rack_cards_max: st.rack_cards_max.map(|n| n as usize),
            remote_cards_max: st.remote_cards_max.map(|n| n as usize),
            bus: bus_name(&profile.bus),
        })
    }
}
