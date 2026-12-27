//! Which graphics card a workflow can use (issue 440). A workflow says what it needs, never the name of a computer:
//! `not_on = ["intel"]` and `vram_mb`; a card with other needs has its own line in [graphs], [vram] and [ram], by its maker.
//! A computer's name still works in those places, for workflows somebody wrote for their own computers.
use std::collections::{BTreeMap, HashMap};

use crate::{AppState, config::GpuConfig};

use super::workflow::Workflow;

/// A graphics card as far as a workflow cares.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card {
    pub machine: String,
    /// "amd", "intel" or "nvidia"; None while Kompanion can't tell.
    pub maker: Option<String>,
    /// The card's memory in MiB; 0: not known.
    pub vram_mib: u64,
}

/// A card known by its computer's name only.
impl From<&str> for Card {
    fn from(machine: &str) -> Self {
        Card { machine: machine.to_string(), ..Card::default() }
    }
}

impl From<&Card> for Card {
    fn from(c: &Card) -> Self {
        c.clone()
    }
}

/// The maker of a card, from its driver, else from its name.
pub fn maker_of(driver: &str, name: &str) -> Option<&'static str> {
    match driver {
        "amdgpu" | "radeon" => return Some("amd"),
        "i915" | "xe" => return Some("intel"),
        "nvidia" | "nouveau" => return Some("nvidia"),
        _ => {}
    }
    let name = name.to_lowercase();
    [("nvidia", "nvidia"), ("geforce", "nvidia"), ("radeon", "amd"), ("amd", "amd"), ("intel", "intel")]
        .into_iter()
        .find(|(word, _)| name.contains(word))
        .map(|(_, maker)| maker)
}

fn maker_name(maker: &str) -> &str {
    match maker {
        "amd" => "an AMD",
        "intel" => "an Intel",
        "nvidia" => "an NVIDIA",
        other => other,
    }
}

/// The value for this card: its computer's own line, else its maker's.
pub fn pick<'a, T>(map: &'a BTreeMap<String, T>, card: &Card) -> Option<&'a T> {
    map.get(&card.machine).or_else(|| map.get(card.maker.as_deref()?))
}

/// The values by computer: the workflow's own lines, and for each computer that of its first card in the list.
pub fn by_machine(map: &BTreeMap<String, u64>, cards: &[&Card]) -> BTreeMap<String, u64> {
    let mut out = map.clone();
    let mut done: Vec<&str> = Vec::new();
    for c in cards {
        if !done.contains(&c.machine.as_str()) {
            done.push(&c.machine);
            out.extend(pick(map, c).map(|v| (c.machine.clone(), *v)));
        }
    }
    out
}

/// Whether the workflow can run on this card, else why not. What Kompanion doesn't know is no reason to refuse.
pub fn fits(w: &Workflow, card: &Card) -> Result<(), String> {
    if !w.machines.is_empty() && !w.machines.contains(&card.machine) {
        return Err(format!("This runs only on {}.", w.machines.join(", ")));
    }
    if let Some(maker) = card.maker.as_deref().filter(|m| w.not_on.iter().any(|n| n == m)) {
        return Err(format!("This can't run on {} graphics card yet.", maker_name(maker)));
    }
    let need = w.vram_for(card);
    if card.vram_mib > 0 && need > card.vram_mib {
        return Err(format!("This needs a graphics card with about {} GB of memory; {} has {} GB.", need.div_ceil(1024), card.machine, card.vram_mib.div_ceil(1024)));
    }
    Ok(())
}

/// The card behind a configured GPU: its `maker` setting, else what the computer reports.
fn card(g: &GpuConfig, read: &[(String, String, Option<&'static str>, u64)]) -> Card {
    let here = read.iter().filter(|r| r.0 == g.machine);
    // pci = "*": the computer's GPU with the most memory, as in the ledger.
    let found = if g.pci == "*" { here.max_by_key(|r| r.3) } else { here.into_iter().find(|r| r.1.eq_ignore_ascii_case(&g.pci)) };
    let maker = g.maker.as_ref().map(|m| m.trim().to_lowercase()).or_else(|| found.and_then(|r| r.2).map(String::from));
    Card { machine: g.machine.clone(), maker, vram_mib: (g.vram_gb * 1024.0).round() as u64 }
}

/// The card of every configured GPU, by its id.
pub async fn cards(s: &AppState) -> HashMap<String, Card> {
    let names: HashMap<String, String> = sqlx::query_as::<_, (String, String)>("SELECT id, name FROM machines").fetch_all(&s.db).await.unwrap_or_default().into_iter().collect();
    let local = s.config.machine_name.clone().unwrap_or_default();
    let read: Vec<(String, String, Option<&'static str>, u64)> = s
        .host
        .gpu_cards(s)
        .into_iter()
        .filter_map(|(remote, g)| {
            let machine = match remote {
                None => local.clone(),
                Some(id) => names.get(&id)?.clone(),
            };
            Some((machine, g.pci_slot, maker_of(&g.driver, &g.name), (g.vram_total_gb.unwrap_or(0.0) * 1024.0) as u64))
        })
        .collect();
    s.config.gpus.iter().map(|g| (g.id.clone(), card(g, &read))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wf(extra: &str) -> Workflow {
        toml::from_str(&format!("title = \"T\"\ngraph = \"graph.json\"\n{extra}")).unwrap()
    }

    fn on(maker: &str, gb: u64) -> Card {
        Card { machine: "pc".into(), maker: (!maker.is_empty()).then(|| maker.to_string()), vram_mib: gb * 1024 }
    }

    #[test]
    fn a_computer_with_two_cards_has_the_value_of_the_first() {
        let map = BTreeMap::from([("amd".to_string(), 7000), ("intel".to_string(), 11500)]);
        assert_eq!(by_machine(&map, &[&on("amd", 16), &on("intel", 16)])["pc"], 7000);
        assert_eq!(by_machine(&map, &[&on("intel", 16), &on("amd", 16)])["pc"], 11500);
        // The first card has no line of its own: the workflow's own number counts, not that of the second card.
        assert_eq!(by_machine(&map, &[&on("nvidia", 16), &on("amd", 16)]).get("pc"), None);
    }

    #[test]
    fn the_maker_comes_from_the_driver_or_the_name() {
        assert_eq!(maker_of("amdgpu", ""), Some("amd"));
        assert_eq!(maker_of("xe", ""), Some("intel"));
        assert_eq!(maker_of("nvidia", ""), Some("nvidia"));
        assert_eq!(maker_of("unknown", "NVIDIA GeForce RTX 4070"), Some("nvidia"));
        assert_eq!(maker_of("unknown", "AMD Radeon RX 9070 XT"), Some("amd"));
        assert_eq!(maker_of("unknown", "GPU"), None);
    }

    #[test]
    fn a_workflow_runs_where_the_card_can_do_it() {
        let w = wf("vram_mb = 11000\nnot_on = [\"intel\"]\n[vram]\namd = 7000\n");
        assert_eq!(fits(&w, &on("nvidia", 12)), Ok(()));
        assert_eq!(fits(&w, &on("amd", 8)), Ok(()), "its own number counts");
        assert_eq!(fits(&w, &on("intel", 16)).unwrap_err(), "This can't run on an Intel graphics card yet.");
        assert_eq!(fits(&w, &on("nvidia", 8)).unwrap_err(), "This needs a graphics card with about 11 GB of memory; pc has 8 GB.");
        assert_eq!(fits(&w, &on("", 0)), Ok(()), "what is not known is no reason to refuse");
    }

    #[test]
    fn a_computers_name_still_works() {
        let w = wf("machines = [\"pc\"]\nvram_mb = 9000\n[vram]\npc = 5000\namd = 7000\n");
        assert_eq!(w.vram_for(on("amd", 8)), 5000);
        assert_eq!(fits(&w, &on("amd", 8)), Ok(()));
        assert_eq!(fits(&w, &"other".into()).unwrap_err(), "This runs only on pc.");
    }

    #[test]
    fn the_setting_counts_before_the_reading() {
        let g = |more: &str| -> GpuConfig { toml::from_str(&format!("id = \"g\"\nmachine = \"pc\"\nvram_gb = 16\n{more}")).unwrap() };
        let read = [("pc".to_string(), "0000:0e:00.0".to_string(), Some("intel"), 512), ("pc".to_string(), "0000:03:00.0".to_string(), Some("amd"), 16304)];
        assert_eq!(card(&g("pci = \"*\""), &read), on("amd", 16));
        assert_eq!(card(&g("pci = \"0000:0E:00.0\""), &read), on("intel", 16));
        assert_eq!(card(&g("pci = \"*\"\nmaker = \"NVIDIA\""), &read), on("nvidia", 16));
        assert_eq!(card(&g("pci = \"*\""), &[]), on("", 16));
    }
}
