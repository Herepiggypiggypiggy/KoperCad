//! The maker modules of one PLC family for the I/O wizard: the family profile names the order
//! numbers, the add-on's parts rows give their data. No value is made up here.

use novo_core::Value;
use novo_parts::CatalogPart;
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
    /// 24 V draw in A, where the maker states one.
    pub supply_a: Option<f64>,
}

/// The modules a station of one family is built from.
#[derive(Debug, Clone, PartialEq)]
pub struct StationFamily {
    pub id: String,
    pub name: String,
    pub cpu: StationModule,
    pub coupler: StationModule,
    pub cards: Vec<StationModule>,
    pub remote_cards: Vec<StationModule>,
    pub rack_cards_max: usize,
    pub remote_cards_max: usize,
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
        supply_a: number("supply_current_a"),
    })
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
        Ok(StationFamily {
            id: profile.id.clone(),
            name: profile.name.clone(),
            cpu: module(&st.cpu, parts)?,
            coupler: module(&st.coupler, parts)?,
            cards: list(&st.cards)?,
            remote_cards: list(&st.remote_cards)?,
            rack_cards_max: st.rack_cards_max as usize,
            remote_cards_max: st.remote_cards_max as usize,
        })
    }
}
