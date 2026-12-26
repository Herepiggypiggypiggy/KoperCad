//! Gathers every page of the site report into one printable file.

use novo_site::report::cables;
use novo_site::report::causes::{self, matrix};
use novo_site::report::commissioning::{self, plan};
use novo_site::report::cost;
use novo_site::report::dossier::{Section, html, machines, throughput_table};
use novo_site::report::energy;
use novo_site::report::io::{self, io_report};
use novo_site::report::load::{self, LoadBalance};
use novo_site::report::sld;

use super::SiteBuilder;

/// The dossier of the site as HTML.
pub(super) fn build(win: &mut SiteBuilder, balance: &LoadBalance) -> String {
    let schedule = cables::schedule(&win.site, &win.plan, &win.ratings, balance);
    let run = super::energy::day_run(win);
    let site = &win.site;
    let io = io_report(site, &win.ratings, &schedule);
    let causes_matrix = matrix(site);
    let checks = plan(site, &win.ratings, &io, &causes_matrix);
    let used = energy::energy(site, &win.ratings, &run);
    let price = cost::estimate(site, &schedule);
    let sections = [
        machines(site, &win.ratings),
        Section::drawing(
            "Single line",
            sld::diagram(site, balance, &schedule).to_svg(),
        ),
        Section::table("Load balance", load::to_csv(balance)),
        Section::table("Cable schedule", cables::to_csv(&schedule)),
        Section::table("I/O list", io::io_csv(&io)),
        Section::table("Bus layout", io::network_csv(&io)),
        Section::table("Cause and effect", causes::to_csv(&causes_matrix)),
        throughput_table(&run),
        Section::table("Energy", energy::to_csv(site, &used)),
        Section::table("Cost estimate", cost::to_csv(site, &price)),
        Section::table("Test sheets", commissioning::to_csv(site, &checks)),
    ];
    html(site, &sections)
}

#[cfg(test)]
mod tests {
    use novo_site::model::Site;
    use novo_site::report::load::load_balance;

    use super::*;

    #[test]
    fn the_dossier_of_a_template_site_has_every_section() {
        let mut site = Site::new("Dossier");
        let palette = super::super::logic::palette(None).0;
        let template = super::super::template::TEMPLATES
            .iter()
            .find(|t| t.name == "Recycling plant")
            .expect("template");
        super::super::template::apply(&mut site, template, &palette).expect("apply");
        let plan_data = super::super::example::routes(&site);
        let mut win = SiteBuilder::new(site, plan_data, None);
        let balance = load_balance(&win.site, &win.ratings);
        let page = build(&mut win, &balance);
        for title in [
            "Machines",
            "Single line",
            "Load balance",
            "Cable schedule",
            "I/O list",
            "Bus layout",
            "Cause and effect",
            "Throughput",
            "Energy",
            "Cost estimate",
            "Test sheets",
        ] {
            assert!(page.contains(&format!(">{title}</h2>")), "{title}");
        }
    }
}
