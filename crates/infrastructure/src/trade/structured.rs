//! Item estruturado do fetch → texto no formato do Ctrl+C.
//!
//! No PoE2 a trade não manda `extended.text`: só nome, propriedades e mods em JSON. Montar o
//! texto deixa o anúncio passar pelo mesmo parser do seu item (DPS, stats locais, sockets…),
//! e os dois lados da comparação saem com os mesmos ids.

use serde::Deserialize;
use serde_json::{Map, Value};

use mirrorsight_domain::item::{Item, Modifier, ModifierKind};
use mirrorsight_domain::item_class::canonical;

const SEPARATOR: &str = "--------";

/// Listas de mods, na ordem do jogo, e o marcador que o texto usa para cada tipo.
const MOD_LISTS: &[(&str, &str)] = &[
    ("enchantMods", "enchant"),
    ("runeMods", "rune"),
    ("implicitMods", "implicit"),
    ("fracturedMods", "fractured"),
    ("explicitMods", "explicit"),
    ("craftedMods", "crafted"),
    ("desecratedMods", "desecrated"),
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StructuredItem {
    #[serde(default)]
    name: String,
    type_line: String,
    #[serde(default)]
    rarity: Option<String>,
    /// Gemas e currency não têm `rarity`: o tipo vem aqui ("Gem", "Currency").
    #[serde(default)]
    frame_type_id: Option<String>,
    #[serde(default)]
    ilvl: u32,
    #[serde(default)]
    identified: Option<bool>,
    #[serde(default)]
    corrupted: bool,
    /// Espelhado.
    #[serde(default)]
    duplicated: bool,
    #[serde(default)]
    properties: Vec<Property>,
    #[serde(default)]
    sockets: Vec<Socket>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Property {
    name: String,
    /// Cada valor é `["130-272", 1]`: texto e estilo.
    #[serde(default)]
    values: Vec<(String, Value)>,
    /// 0 = "nome: valor"; 3 = nome com `{0}` no meio (cargas de frasco), sem uso aqui.
    #[serde(default)]
    display_mode: u32,
}

#[derive(Debug, Deserialize)]
struct Socket {
    #[serde(default, rename = "type")]
    kind: Option<String>,
}

/// Texto equivalente ao Ctrl+C; `None` se o JSON não descreve um item.
pub fn clipboard_text(raw: &Map<String, Value>) -> Option<String> {
    let item: StructuredItem = serde_json::from_value(Value::Object(raw.clone()))
        .inspect_err(|err| tracing::debug!(%err, "item do anúncio em formato inesperado"))
        .ok()?;
    let rarity = item.rarity.as_deref().or(item.frame_type_id.as_deref()).unwrap_or("Normal");

    let mut nameplate = vec![format!("Item Class: {}", item_class(&item, rarity)), format!("Rarity: {rarity}")];
    nameplate.extend([&item.name, &item.type_line].into_iter().filter(|l| !l.is_empty()).map(|l| strip_markup(l)));
    let mut sections = vec![nameplate];

    sections.push(
        item.properties
            .iter()
            .filter(|p| p.display_mode == 0 && !p.values.is_empty())
            .map(|p| {
                let values: Vec<&str> = p.values.iter().map(|(text, _)| text.as_str()).collect();
                format!("{}: {}", strip_markup(&p.name), values.join(", "))
            })
            .collect(),
    );
    let runes = item.sockets.iter().filter(|s| s.kind.as_deref() == Some("rune")).count();
    if runes > 0 {
        sections.push(vec![format!("Sockets: {}", vec!["S"; runes].join(" "))]);
    }
    if item.ilvl > 0 {
        sections.push(vec![format!("Item Level: {}", item.ilvl)]);
    }
    for (list, default_domain) in MOD_LISTS {
        let lines = raw.get(*list).and_then(Value::as_array).into_iter().flatten();
        sections.push(lines.flat_map(|line| mod_lines(line, default_domain)).collect());
    }
    for (on, flag) in [
        (item.identified == Some(false), "Unidentified"),
        (item.corrupted, "Corrupted"),
        (item.duplicated, "Mirrored"),
    ] {
        if on {
            sections.push(vec![flag.to_owned()]);
        }
    }

    let sections: Vec<String> = sections.iter().filter(|s| !s.is_empty()).map(|s| s.join("\n")).collect();
    Some(sections.join(&format!("\n{SEPARATOR}\n")))
}

/// Classe do item: equipamentos trazem como primeira propriedade, sem valor ("[Quarterstaff]"),
/// que vira o nome que o texto do jogo usa ("Quarterstaves").
/// Nas gemas essa linha são as tags, e waystones/currency não a têm.
fn item_class(item: &StructuredItem, rarity: &str) -> String {
    match rarity {
        "Gem" => return "Skill Gems".to_owned(),
        "Currency" => return "Stackable Currency".to_owned(),
        _ => {}
    }
    match item.properties.first() {
        Some(p) if p.values.is_empty() => canonical(&strip_markup(&p.name)).to_owned(),
        _ if item.type_line.contains("Waystone") => "Waystones".to_owned(),
        _ => "Item".to_owned(),
    }
}

/// Linhas de um mod (texto puro ou `{description, domain}`), com o marcador do tipo em cada uma.
fn mod_lines(line: &Value, default_domain: &str) -> Vec<String> {
    let Some(text) = line.as_str().or_else(|| line.get("description")?.as_str()) else { return vec![] };
    let domain = line.get("domain").and_then(Value::as_str).unwrap_or(default_domain);
    let marker = if domain == "explicit" { String::new() } else { format!(" ({domain})") };
    strip_markup(text).lines().map(|l| format!("{l}{marker}")).collect()
}

/// Mods que o parser não reconheceu pelo texto (stat fora do catálogo embutido) entram com o id
/// que a trade já manda na linha, para não sumirem do detalhe do anúncio.
pub fn recover_unknown_mods(item: &mut Item, raw: &Map<String, Value>) {
    for (list, default_domain) in MOD_LISTS {
        for line in raw.get(*list).and_then(Value::as_array).into_iter().flatten() {
            let field = |name: &str| line.get(name).and_then(Value::as_str);
            let (Some(hash), Some(text)) = (field("hash"), field("description")) else { continue };
            let Some(kind) = kind_of(field("domain").unwrap_or(default_domain)) else { continue };
            let lines = mod_lines(line, default_domain);
            let Some(start) = item.unknown_lines.windows(lines.len().max(1)).position(|w| w == lines) else { continue };
            item.unknown_lines.drain(start..start + lines.len());
            item.modifiers.push(Modifier {
                trade_id: hash.trim_start_matches("stat.").to_owned(),
                text: strip_markup(text),
                kind,
                ..Modifier::default()
            });
        }
    }
}

fn kind_of(domain: &str) -> Option<ModifierKind> {
    Some(match domain {
        "explicit" => ModifierKind::Explicit,
        "implicit" => ModifierKind::Implicit,
        "fractured" => ModifierKind::Fractured,
        "crafted" => ModifierKind::Crafted,
        "enchant" => ModifierKind::Enchant,
        "rune" => ModifierKind::Rune,
        "desecrated" => ModifierKind::Desecrated,
        _ => return None,
    })
}

/// Tira os links de glossário: "[Critical|Critical Hit] Chance" → "Critical Hit Chance".
pub fn strip_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((link, tail)) = after.split_once(']') else { break };
        out.push_str(before);
        out.push_str(link.rsplit('|').next().unwrap_or(link));
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(item: &Value) -> Option<String> {
        clipboard_text(item.as_object().expect("objeto"))
    }

    #[test]
    fn strips_glossary_links() {
        assert_eq!(strip_markup("[Critical|Critical Hit] Chance"), "Critical Hit Chance");
        assert_eq!(strip_markup("71% increased [Physical] Damage"), "71% increased Physical Damage");
        assert_eq!(strip_markup("sem link [aberto"), "sem link [aberto");
    }

    #[test]
    fn writes_sections_like_the_game() {
        let bow = json!({
            "name": "Storm Reach", "typeLine": "Tribal Bow", "rarity": "Rare", "ilvl": 58, "identified": true,
            "corrupted": true,
            "sockets": [{"group": 0, "type": "rune"}, {"group": 1, "type": "rune"}],
            "properties": [
                {"name": "[Bow]", "values": [], "displayMode": 0},
                {"name": "[ElementalDamage|Elemental] Damage", "values": [["4-10", 4], ["17-31", 5]], "displayMode": 0}
            ],
            "runeMods": [{"description": "18% increased [Physical] Damage", "domain": "rune"}],
            "explicitMods": [
                {"description": "Inflict [Exposure]\nfor 4 seconds", "domain": "explicit"},
                {"description": "+5 to [Strength|Strength]", "domain": "desecrated"}
            ]
        });
        assert_eq!(
            text(&bow).unwrap(),
            "Item Class: Bows\nRarity: Rare\nStorm Reach\nTribal Bow\n--------\nElemental Damage: 4-10, 17-31\n--------\n\
             Sockets: S S\n--------\nItem Level: 58\n--------\n18% increased Physical Damage (rune)\n--------\n\
             Inflict Exposure\nfor 4 seconds\n+5 to Strength (desecrated)\n--------\nCorrupted"
        );
    }

    #[test]
    fn names_the_class_when_there_is_no_class_line() {
        let gem = json!({"name": "", "typeLine": "Haemorrhage", "frameTypeId": "Gem", "ilvl": 0,
            "properties": [{"name": "[Attack], [Melee]", "values": [], "displayMode": 0}, {"name": "Level", "values": [["6", 0]], "displayMode": 0}]});
        assert_eq!(text(&gem).unwrap(), "Item Class: Skill Gems\nRarity: Gem\nHaemorrhage\n--------\nLevel: 6");
        let map = json!({"name": "", "typeLine": "Waystone (Tier 16)", "rarity": "Normal", "ilvl": 82});
        assert!(text(&map).unwrap().starts_with("Item Class: Waystones\n"));
    }

    #[test]
    fn without_a_base_there_is_no_item() {
        assert_eq!(text(&json!({"stackSize": 3})), None);
    }
}
