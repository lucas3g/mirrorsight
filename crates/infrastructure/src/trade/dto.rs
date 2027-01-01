//! Formatos de resposta da trade API e conversão para o domínio.
//! Só os campos que usamos; o resto é ignorado pelo serde.

use std::collections::HashMap;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::Deserialize;

use mirrorsight_domain::item::{Affix, AffixSlots, Item, ModifierKind};
use mirrorsight_domain::ports::ItemParser;
use mirrorsight_domain::price::{Currency, Listing, Price};
use mirrorsight_domain::GameVersion;

use super::structured::{clipboard_text, recover_unknown_mods, strip_markup};

#[derive(Debug, Deserialize)]
pub struct SearchResponse {
    pub id: String,
    #[serde(default)]
    pub result: Vec<String>,
    #[serde(default)]
    pub total: u32,
}

#[derive(Debug, Deserialize)]
pub struct FetchResponse {
    #[serde(default)]
    pub result: Vec<Option<FetchEntry>>,
}

#[derive(Debug, Deserialize)]
pub struct FetchEntry {
    pub listing: ListingDto,
    pub item: ItemDto,
}

#[derive(Debug, Deserialize)]
pub struct ListingDto {
    pub indexed: String,
    pub price: Option<PriceDto>,
    pub account: AccountDto,
    #[serde(default)]
    pub whisper: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PriceDto {
    pub amount: f64,
    pub currency: String,
}

#[derive(Debug, Deserialize)]
pub struct AccountDto {
    pub name: String,
    /// Presente (com a liga) quando o vendedor está online.
    #[serde(default)]
    pub online: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct ItemDto {
    #[serde(rename = "stackSize", default)]
    pub stack_size: Option<u32>,
    #[serde(default)]
    pub extended: Option<ExtendedDto>,
    /// Arte do item no poecdn (raros/mágicos: arte da base).
    #[serde(default)]
    pub icon: Option<String>,
    /// Resto do item, cru: as linhas de mod (`explicitMods`, `implicitMods`) e, no PoE2, tudo o que
    /// substitui o texto do item (ver [`clipboard_text`]). Lido aos poucos, para que um campo
    /// inesperado não derrube o fetch.
    #[serde(flatten)]
    pub raw: serde_json::Map<String, serde_json::Value>,
}

/// Linhas de mod da lista `field`. No formato atual cada linha é um objeto com `hash` e os mods
/// de origem (tier P/S e faixa); `explicitMods` inclui fractured, crafted e desecrated.
fn mod_lines(raw: &serde_json::Map<String, serde_json::Value>, field: &str) -> Vec<ModLineDto> {
    raw.get(field)
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| ModLineDto::deserialize(v).ok())
        .map(|mut line| {
            line.description = line.description.as_deref().map(strip_markup);
            line
        })
        .collect()
}

#[derive(Debug, Deserialize)]
pub struct ExtendedDto {
    /// Texto do item em base64, no mesmo formato do Ctrl+C do jogo. Não vem no PoE2.
    #[serde(default)]
    pub text: Option<String>,
    /// Defesas e DPS a 20% de qualidade: o que os filtros `armour_filters`/`weapon_filters`
    /// comparam (PoE1). O texto traz a qualidade atual do item.
    #[serde(default, deserialize_with = "flexible_number")]
    pub ar: Option<f64>,
    #[serde(default, deserialize_with = "flexible_number")]
    pub ev: Option<f64>,
    #[serde(default, deserialize_with = "flexible_number")]
    pub es: Option<f64>,
    #[serde(default, deserialize_with = "flexible_number")]
    pub ward: Option<f64>,
    #[serde(default, deserialize_with = "flexible_number")]
    pub dps: Option<f64>,
    #[serde(default, deserialize_with = "flexible_number")]
    pub pdps: Option<f64>,
    #[serde(default, deserialize_with = "flexible_number")]
    pub edps: Option<f64>,
}

impl ExtendedDto {
    /// Valores a 20% de qualidade por id do filtro de propriedade.
    fn max_quality(&self) -> HashMap<String, f64> {
        [("ar", self.ar), ("ev", self.ev), ("es", self.es), ("ward", self.ward), ("dps", self.dps), ("pdps", self.pdps), ("edps", self.edps)]
            .into_iter()
            .filter_map(|(id, v)| Some((id.to_owned(), v?)))
            .collect()
    }
}

/// `{"domain":"explicit","hash":"stat.explicit.stat_3299347043","mods":[{"name":"Robust","tier":"P4",
/// "magnitudes":[{"min":"70","max":"84"}]}]}`
#[derive(Debug, Deserialize)]
pub struct ModLineDto {
    pub hash: String,
    #[serde(default)]
    pub domain: Option<String>,
    /// Texto exibido da linha ("+80 to maximum Life").
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub mods: Vec<TradeModDto>,
}

#[derive(Debug, Deserialize)]
pub struct TradeModDto {
    #[serde(default)]
    pub name: Option<String>,
    /// "P2"/"S1" (prefixo/sufixo + tier); mods de bancada vêm com "R3" (rank).
    #[serde(default)]
    pub tier: Option<String>,
    /// Nível do mod; junto com nome e tier identifica as linhas de um mesmo mod híbrido.
    #[serde(default)]
    pub level: Option<u32>,
    #[serde(default)]
    pub magnitudes: Option<Vec<MagnitudeDto>>,
}

#[derive(Debug, Deserialize)]
pub struct MagnitudeDto {
    /// Stat da magnitude. No formato atual (nov/2026) não vem: cada linha já traz só as
    /// magnitudes do próprio stat. Quando vier, filtra as de outros stats do híbrido.
    #[serde(default)]
    pub hash: Option<String>,
    /// A API manda como string ("70"); aceita número também.
    #[serde(default, deserialize_with = "flexible_number")]
    pub min: Option<f64>,
    #[serde(default, deserialize_with = "flexible_number")]
    pub max: Option<f64>,
}

fn flexible_number<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Option<f64>, D::Error> {
    Ok(match serde_json::Value::deserialize(de)? {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

#[derive(Debug, Deserialize)]
pub struct ErrorResponse {
    pub error: ErrorBody,
}

#[derive(Debug, Deserialize)]
pub struct ErrorBody {
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct LeaguesResponse {
    pub result: Vec<LeagueDto>,
}

#[derive(Debug, Deserialize)]
pub struct LeagueDto {
    pub id: String,
    #[serde(default)]
    pub realm: Option<String>,
}

impl FetchEntry {
    /// Listagem do domínio. `None` para itens sem preço (não servem ao price check).
    /// O item listado é reconstruído pelo mesmo parser do clipboard, a partir do texto em base64
    /// ou, quando ele não vem (PoE2), do texto montado com os dados estruturados.
    pub fn into_listing(self, game: GameVersion, parser: &dyn ItemParser) -> Option<Listing> {
        let price = self.listing.price?;
        // Só imagens do CDN oficial, em https (vão direto para um <img>).
        let icon = self.item.icon.filter(|url| crate::ninja::is_https_poecdn(url));
        let lines = mod_lines(&self.item.raw, "explicitMods");
        let implicit_lines = mod_lines(&self.item.raw, "implicitMods");
        let max_quality = self.item.extended.as_ref().map(ExtendedDto::max_quality).unwrap_or_default();
        let item = self
            .item
            .extended
            .and_then(|e| e.text)
            .and_then(|b64| STANDARD.decode(b64).ok())
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .or_else(|| clipboard_text(&self.item.raw))
            .and_then(|text| parser.parse(game, &text).ok())
            .map(|mut item| {
                recover_unknown_mods(&mut item, &self.item.raw);
                enrich(&mut item, &lines);
                enrich_implicits(&mut item, &implicit_lines);
                item
            });
        Some(Listing {
            price: Price {
                amount: price.amount,
                currency: Currency(price.currency),
            },
            stack_size: self.item.stack_size,
            account: self.listing.account.name,
            online: self.listing.account.online.is_some_and(|v| !v.is_null()),
            indexed_at: self.listing.indexed,
            item,
            whisper: self.listing.whisper,
            icon,
            max_quality,
            at_max_quality: false,
        })
    }
}

impl TradeModDto {
    /// "P2" → (Prefix, 2); "S0" → (Suffix, 0). Rank de bancada ("R3") não é tier: o tipo
    /// sai do nome (sufixos do PoE começam com "of ").
    fn affix_and_tier(&self) -> (Option<Affix>, Option<u32>) {
        let tier = self.tier.as_deref().unwrap_or_default();
        let number = || tier.get(1..).and_then(|n| n.parse().ok());
        match tier.chars().next() {
            Some('P') => (Some(Affix::Prefix), number()),
            Some('S') => (Some(Affix::Suffix), number()),
            Some('R') => (self.affix_from_name(), None),
            _ => (None, None),
        }
    }

    /// Rank de bancada: "R3" → 3.
    fn rank(&self) -> Option<u32> {
        self.tier.as_deref()?.strip_prefix('R')?.parse().ok()
    }

    fn affix_from_name(&self) -> Option<Affix> {
        let name = self.name.as_deref()?.trim();
        if name.is_empty() {
            None
        } else if name.starts_with("of ") {
            Some(Affix::Suffix)
        } else {
            Some(Affix::Prefix)
        }
    }

    /// Faixa do tier para o stat `stat` (ex.: "stat_3299347043"); stats com vários números
    /// ("Adds # to #") usam a média, como o roll. Se as magnitudes trazem `hash`, só entram as
    /// do próprio stat (num híbrido armadura + vida, a faixa da armadura não vaza para a vida).
    #[allow(clippy::cast_precision_loss)]
    fn range(&self, stat: &str) -> Option<(f64, f64)> {
        let all = self.magnitudes.as_deref()?;
        let hashed = all.iter().any(|m| m.hash.is_some());
        let mags: Vec<&MagnitudeDto> = all
            .iter()
            .filter(|m| !hashed || m.hash.as_deref().and_then(|h| h.rsplit('.').next()) == Some(stat))
            .collect();
        let mins: Vec<f64> = mags.iter().filter_map(|m| m.min).collect();
        let maxs: Vec<f64> = mags.iter().filter_map(|m| m.max).collect();
        if mins.is_empty() || mins.len() != maxs.len() {
            return None;
        }
        let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        Some((avg(&mins), avg(&maxs)))
    }
}

/// Completa o item parseado do texto (formato Ctrl+C, sem tiers) com o tier, o tipo de afixo
/// e a faixa de cada mod, e conta os slots ocupados. Linha com mais de um mod de origem
/// (dois mods somando no mesmo stat) fica sem faixa.
/// Faixa dos implícitos (o texto do Ctrl+C não traz): só min/max, sem tier nem slots.
fn enrich_implicits(item: &mut Item, lines: &[ModLineDto]) {
    let mut done = vec![false; item.modifiers.len()];
    for line in lines {
        let [source] = line.mods.as_slice() else { continue };
        let stat = line.hash.rsplit('.').next().unwrap_or(&line.hash);
        let free = |i: usize, done: &[bool]| !done[i] && item.modifiers[i].kind == ModifierKind::Implicit;
        let Some(pos) = (0..item.modifiers.len())
            .find(|&i| free(i, &done) && item.modifiers[i].trade_id.rsplit('.').next() == Some(stat))
            .or_else(|| {
                let text = line.description.as_deref()?;
                (0..item.modifiers.len()).find(|&i| free(i, &done) && item.modifiers[i].text == text)
            })
        else {
            continue;
        };
        done[pos] = true;
        if let (Some(roll), Some((min, max))) = (item.modifiers[pos].roll.as_mut(), source.range(stat)) {
            let (min, max) = if roll.value < 0.0 && min >= 0.0 { (-max, -min) } else { (min, max) };
            roll.min = roll.min.or(Some(min));
            roll.max = roll.max.or(Some(max));
        }
    }
}

fn enrich(item: &mut Item, lines: &[ModLineDto]) {
    const DOMAINS: &[&str] = &["explicit", "fractured", "crafted", "desecrated"];
    let mut enriched = vec![false; item.modifiers.len()];
    // Chave de cada mod → afixo. Um híbrido aparece em várias linhas com o mesmo nome, tier e
    // nível, e ocupa um slot só. Mods de bancada não se juntam: nomes como "Upgraded"/"of Craft"
    // se repetem entre mods diferentes (multimod), então cada um conta um slot.
    let mut seen: HashMap<String, Affix> = HashMap::new();

    for (line_index, line) in lines.iter().enumerate() {
        if line.domain.as_deref().is_some_and(|d| !DOMAINS.contains(&d)) {
            continue;
        }
        let crafted = line.domain.as_deref() == Some("crafted");
        let desecrated = line.domain.as_deref() == Some("desecrated");
        for (mod_index, m) in line.mods.iter().enumerate() {
            let (Some(affix), Some(name)) = (m.affix_and_tier().0, m.name.as_deref()) else { continue };
            let key = if crafted {
                format!("crafted#{line_index}#{mod_index}")
            } else {
                format!("{name}|{}|{:?}|{affix:?}", m.tier.as_deref().unwrap_or_default(), m.level)
            };
            seen.insert(key, affix);
        }
        let [source] = line.mods.as_slice() else { continue };
        // "stat.fractured.stat_1" casa com "fractured.stat_1" e também com "explicit.stat_1"
        // (o parser cai para explicit quando o stat não existe no grupo fractured/crafted).
        let stat = line.hash.rsplit('.').next().unwrap_or(&line.hash);
        // Um desecrated pode repetir o stat de um explícito: cada linha só casa com o próprio tipo.
        let free = |i: usize| {
            !enriched[i]
                && match item.modifiers[i].kind {
                    ModifierKind::Explicit | ModifierKind::Fractured | ModifierKind::Crafted => !desecrated,
                    ModifierKind::Desecrated => desecrated,
                    _ => false,
                }
        };
        // Se o parser escolheu outra variante do stat (ex.: "(Local)"), casa pelo texto da linha.
        let Some(pos) = (0..item.modifiers.len())
            .find(|&i| free(i) && item.modifiers[i].trade_id.rsplit('.').next() == Some(stat))
            .or_else(|| {
                let text = line.description.as_deref()?;
                (0..item.modifiers.len()).find(|&i| free(i) && item.modifiers[i].text == text)
            })
        else {
            continue;
        };
        enriched[pos] = true;
        let modifier = &mut item.modifiers[pos];
        let (affix, tier) = source.affix_and_tier();
        modifier.affix = modifier.affix.or(affix);
        modifier.tier = modifier.tier.or(tier);
        modifier.rank = modifier.rank.or_else(|| source.rank());
        // O nome do afixo identifica o mod exato (puro ou híbrido) na base de tiers.
        if modifier.mod_name.is_none() {
            modifier.mod_name = source.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned);
        }
        if let (Some(roll), Some((min, max))) = (modifier.roll.as_mut(), source.range(stat)) {
            // "reduced" vira "increased" com valor negativo; a faixa da API vem positiva.
            let (min, max) = if roll.value < 0.0 && min >= 0.0 { (-max, -min) } else { (min, max) };
            roll.min = roll.min.or(Some(min));
            roll.max = roll.max.or(Some(max));
        }
    }

    if !seen.is_empty() {
        let mut slots = AffixSlots::default();
        for affix in seen.values() {
            slots.add(*affix);
        }
        item.affix_slots = Some(slots);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirrorsight_domain::item::{Item, Rarity};
    use mirrorsight_domain::ports::ItemParseError;

    /// Parser falso: só confirma que recebeu o texto decodificado.
    struct EchoParser;
    impl ItemParser for EchoParser {
        fn parse(&self, _game: GameVersion, text: &str) -> Result<Item, ItemParseError> {
            Ok(Item {
                item_class: "Gloves".into(),
                rarity: Rarity::Rare,
                name: None,
                base_type: text.lines().next().unwrap_or_default().into(),
                item_level: None,
                quality: None,
                corrupted: false,
                identified: true,
                sockets: None,
                influences: vec![],
                modifiers: vec![],
                properties: Vec::new(),
                unknown_lines: vec![],
                foulborn: false,
                discriminator: None,
                trade_type: None,
                map_tier: None,
                affix_slots: None,
                flags: Default::default(),
            })
        }
    }

    const FETCH: &str = r#"{"result":[
      {"id":"a","listing":{"indexed":"2026-11-25T02:47:18Z","price":{"type":"~b/o","amount":12,"currency":"chaos"},
        "account":{"name":"Vendedor#1","online":{"league":"Covens"}},"whisper":"@Fulano Hi"},
       "item":{"extended":{"text":"U29yY2VyZXIgR2xvdmVz"},"icon":"https://web.poecdn.com/gen/image/gloves.png"}},
      {"id":"b","listing":{"indexed":"2026-11-24T10:00:00Z","price":null,
        "account":{"name":"SemPreco","online":null}},"item":{}},
      null,
      {"id":"c","listing":{"indexed":"2026-11-24T10:00:00Z","price":{"amount":0.5,"currency":"divine"},
        "account":{"name":"Offline"}},"item":{"stackSize":3,"icon":"http://evil.example/x.png"}}
    ]}"#;

    #[test]
    fn maps_listings_skipping_unpriced_and_null_entries() {
        let resp: FetchResponse = serde_json::from_str(FETCH).unwrap();
        let listings: Vec<Listing> = resp
            .result
            .into_iter()
            .flatten()
            .filter_map(|e| e.into_listing(GameVersion::Poe1, &EchoParser))
            .collect();

        assert_eq!(listings.len(), 2);
        assert_eq!(listings[0].price.amount, 12.0);
        assert!(listings[0].online);
        assert_eq!(listings[0].item.as_ref().unwrap().base_type, "Sorcerer Gloves");
        assert_eq!(listings[0].whisper.as_deref(), Some("@Fulano Hi"));
        assert!(!listings[1].online);
        assert_eq!(listings[1].price.currency.0, "divine");
        assert_eq!(listings[1].stack_size, Some(3));
        assert!(listings[1].item.is_none());
        assert_eq!(listings[0].icon.as_deref(), Some("https://web.poecdn.com/gen/image/gloves.png"));
        // Fora do poecdn/https é descartada.
        assert!(listings[1].icon.is_none());
    }

    const GLOVES_TEXT: &str = "Item Class: Gloves\nRarity: Rare\nDoom Grip\nSorcerer Gloves\n--------\nItem Level: 86\n--------\n\
14% increased Attack Speed (fractured)\n+122 to maximum Life\nAdds 6 to 16 Cold Damage to Attacks\n\
+17% to Cold and Lightning Resistances (crafted)\n";

    /// Formato real do fetch (PoE1, nov/2026): `explicitMods` com objetos, incluindo fractured e crafted.
    const MOD_LINES: &str = r#"[
      {"description":"14% increased Attack Speed","domain":"fractured","hash":"stat.fractured.stat_681332047",
       "mods":[{"level":76,"magnitudes":[{"max":"16","min":"14"}],"name":"of Grandmastery","tier":"S1"}]},
      {"description":"+122 to maximum Life","domain":"explicit","hash":"stat.explicit.stat_3299347043",
       "mods":[{"level":54,"magnitudes":[{"max":"129","min":"115"}],"name":"Athlete's","tier":"P1"}]},
      {"description":"Adds 6 to 16 Cold Damage to Attacks","domain":"explicit","hash":"stat.explicit.stat_4067062424",
       "mods":[{"level":29,"magnitudes":[{"max":"9","min":"6"},{"max":16,"min":13}],"name":"Frigid","tier":"P3"}]},
      {"description":"+17% to Cold and Lightning Resistances","domain":"crafted","hash":"stat.crafted.stat_4277795662",
       "mods":[{"level":75,"magnitudes":[{"max":"20","min":"17"}],"name":"of Craft","tier":"R3"}]},
      "linha no formato antigo"
    ]"#;

    fn fetched(mods: &str) -> Listing {
        let json = format!(
            r#"{{"listing":{{"indexed":"x","price":{{"amount":1,"currency":"chaos"}},"account":{{"name":"a"}}}},
                "item":{{"extended":{{"text":"{}"}},"explicitMods":{mods}}}}}"#,
            STANDARD.encode(GLOVES_TEXT)
        );
        let entry: FetchEntry = serde_json::from_str(&json).unwrap();
        entry.into_listing(GameVersion::Poe1, &mirrorsight_parser::ClipboardItemParser::default()).unwrap()
    }

    #[test]
    fn enriches_mods_with_tier_affix_and_range() {
        let item = fetched(MOD_LINES).item.unwrap();
        let by_kind = |kind| item.modifiers.iter().find(|m| m.kind == kind).unwrap();
        let speed = by_kind(ModifierKind::Fractured);
        assert_eq!((speed.affix, speed.tier), (Some(Affix::Suffix), Some(1)));
        let roll = speed.roll.unwrap();
        assert_eq!((roll.min, roll.max), (Some(14.0), Some(16.0)));

        let life = item.modifiers.iter().find(|m| m.trade_id == "explicit.stat_3299347043").unwrap();
        assert_eq!((life.affix, life.tier), (Some(Affix::Prefix), Some(1)));
        // Nome do afixo: identifica o mod na base de tiers.
        assert_eq!(life.mod_name.as_deref(), Some("Athlete's"));

        // "Adds # to #": média das magnitudes (6–9 e 13–16 → 9.5–12.5), número ou string.
        let adds = item.modifiers.iter().find(|m| m.trade_id == "explicit.stat_4067062424").unwrap();
        let roll = adds.roll.unwrap();
        assert_eq!((roll.value, roll.min, roll.max), (11.0, Some(9.5), Some(12.5)));
        assert_eq!(adds.tier, Some(3));

        // Bancada: rank não é tier; o sufixo sai do nome "of Craft".
        let crafted = by_kind(ModifierKind::Crafted);
        assert_eq!((crafted.affix, crafted.tier), (Some(Affix::Suffix), None));
        assert_eq!(crafted.rank, Some(3));

        assert_eq!(item.affix_slots, Some(AffixSlots { prefixes: 2, suffixes: 2 }));
    }

    #[test]
    fn unique_mods_get_ranges_from_magnitudes() {
        // Mod de único: sem tier P/S, mas com faixa nas magnitudes.
        let lines = r#"[{"domain":"explicit","hash":"stat.explicit.stat_3299347043","description":"+122 to maximum Life",
            "mods":[{"name":"","tier":"","magnitudes":[{"min":"100","max":"130"}]}]}]"#;
        let item = fetched(lines).item.unwrap();
        let life = item.modifiers.iter().find(|m| m.trade_id == "explicit.stat_3299347043").unwrap();
        let roll = life.roll.unwrap();
        assert_eq!((roll.min, roll.max), (Some(100.0), Some(130.0)));
        assert_eq!((life.tier, life.affix, life.mod_name.as_deref()), (None, None, None));
        // Sem afixo P/S, nenhum slot é contado.
        assert_eq!(item.affix_slots, None);
    }

    #[test]
    fn reads_defences_at_20_percent_quality() {
        // Formato real (nov/2026): números, sem texto; `ar_aug` é ignorado.
        let json = format!(
            r#"{{"listing":{{"indexed":"x","price":{{"amount":1,"currency":"chaos"}},"account":{{"name":"a"}}}},
                "item":{{"extended":{{"text":"{}","ar":1332,"ar_aug":true,"es":"272","base_defence_percentile":97}}}}}}"#,
            STANDARD.encode(GLOVES_TEXT)
        );
        let entry: FetchEntry = serde_json::from_str(&json).unwrap();
        let listing = entry.into_listing(GameVersion::Poe1, &mirrorsight_parser::ClipboardItemParser::default()).unwrap();
        assert_eq!(listing.max_quality.get("ar"), Some(&1332.0));
        assert_eq!(listing.max_quality.get("es"), Some(&272.0));
        assert!(!listing.max_quality.contains_key("ev"));
        assert!(!listing.at_max_quality);
    }

    #[test]
    fn implicit_mods_get_their_range() {
        // Formato real (nov/2026): `implicitMods` igual ao de `explicitMods`.
        let text = "Item Class: Rings\nRarity: Rare\nDoom Loop\nRuby Ring\n--------\nItem Level: 80\n--------\n+25% to Fire Resistance (implicit)\n--------\n+70 to maximum Life\n";
        let json = format!(
            r#"{{"listing":{{"indexed":"x","price":{{"amount":1,"currency":"chaos"}},"account":{{"name":"a"}}}},
                "item":{{"extended":{{"text":"{}"}},
                "implicitMods":[{{"description":"+25% to Fire Resistance","domain":"implicit","hash":"stat.implicit.stat_3372524247",
                  "mods":[{{"level":1,"magnitudes":[{{"max":"30","min":"20"}}]}}]}}]}}}}"#,
            STANDARD.encode(text)
        );
        let entry: FetchEntry = serde_json::from_str(&json).unwrap();
        let item = entry.into_listing(GameVersion::Poe1, &mirrorsight_parser::ClipboardItemParser::default()).unwrap().item.unwrap();
        let implicit = item.modifiers.iter().find(|m| m.kind == ModifierKind::Implicit).unwrap();
        let roll = implicit.roll.unwrap();
        assert_eq!((roll.min, roll.max), (Some(20.0), Some(30.0)));
        // Implícito não conta slot de afixo.
        assert_eq!(item.affix_slots, None);
    }

    #[test]
    fn line_with_two_source_mods_gets_no_range() {
        let lines = r#"[{"domain":"explicit","hash":"stat.explicit.stat_3299347043","mods":[
            {"name":"Athlete's","tier":"P1","magnitudes":[{"min":"115","max":"129"}]},
            {"name":"of the Whelpling","tier":"S9","magnitudes":[{"min":"3","max":"5"}]}]}]"#;
        let item = fetched(lines).item.unwrap();
        let life = item.modifiers.iter().find(|m| m.trade_id == "explicit.stat_3299347043").unwrap();
        assert_eq!(life.tier, None);
        assert_eq!(life.roll.unwrap().min, None);
        // Os dois mods ainda ocupam slot.
        assert_eq!(item.affix_slots, Some(AffixSlots { prefixes: 1, suffixes: 1 }));
    }

    #[test]
    fn hybrid_range_uses_only_magnitudes_of_its_own_stat() {
        // Híbrido armadura + vida com `hash` nas magnitudes: a linha de vida ignora a armadura.
        let lines = r#"[{"domain":"explicit","hash":"stat.explicit.stat_3299347043","mods":[
            {"name":"Rhino's","tier":"P3","level":40,"magnitudes":[
              {"hash":"explicit.stat_3484657501","min":"300","max":"400"},
              {"hash":"explicit.stat_3299347043","min":"110","max":"130"}]}]}]"#;
        let item = fetched(lines).item.unwrap();
        let life = item.modifiers.iter().find(|m| m.trade_id == "explicit.stat_3299347043").unwrap();
        let roll = life.roll.unwrap();
        assert_eq!((roll.min, roll.max), (Some(110.0), Some(130.0)));
    }

    #[test]
    fn hybrid_counts_one_slot_and_crafted_mods_with_same_name_count_apart() {
        // Formato real: o híbrido "Abbot's" aparece em duas linhas (cada uma com as próprias
        // magnitudes); os dois "Upgraded" de bancada são mods diferentes.
        let lines = r#"[
          {"domain":"explicit","hash":"stat.explicit.stat_4052037485",
           "mods":[{"level":62,"magnitudes":[{"max":"25","min":"16"}],"name":"Abbot's","tier":"P2"}]},
          {"domain":"explicit","hash":"stat.explicit.stat_3299347043",
           "mods":[{"level":62,"magnitudes":[{"max":"33","min":"29"}],"name":"Abbot's","tier":"P2"}]},
          {"domain":"crafted","hash":"stat.crafted.stat_1050105434",
           "mods":[{"level":60,"magnitudes":[{"max":"54","min":"45"}],"name":"Upgraded","tier":"R3"}]},
          {"domain":"crafted","hash":"stat.crafted.stat_3240769289",
           "mods":[{"level":60,"magnitudes":[{"max":"25","min":"20"}],"name":"Upgraded","tier":"R3"}]}
        ]"#;
        let item = fetched(lines).item.unwrap();
        assert_eq!(item.affix_slots, Some(AffixSlots { prefixes: 3, suffixes: 0 }));
    }

    /// Formato real do fetch do PoE2 (jan/2027): sem `extended.text`.
    const POE2_STAFF: &str = r#"{"listing":{"indexed":"x","price":{"amount":1,"currency":"exalted"},"account":{"name":"a"}},
      "item":{"realm":"poe2","name":"Torment Mast","typeLine":"Striking Quarterstaff","baseType":"Striking Quarterstaff",
       "rarity":"Rare","ilvl":81,"identified":true,"desecrated":true,
       "properties":[
        {"name":"[Quarterstaff]","values":[],"displayMode":0,"type":109},
        {"name":"[Physical] Damage","values":[["130-272",1]],"displayMode":0,"type":9},
        {"name":"[Critical|Critical Hit] Chance","values":[["10.00%",0]],"displayMode":0,"type":12},
        {"name":"Attacks per Second","values":[["1.66",1]],"displayMode":0,"type":13}],
       "implicitMods":[{"description":"16% increased [Melee] [Strike] Range with this weapon","domain":"implicit",
         "hash":"stat.implicit.stat_548198834","mods":[{"magnitudes":[{"min":"16","max":"16"}]}]}],
       "explicitMods":[
        {"description":"71% increased [Physical] Damage","domain":"explicit","hash":"stat.explicit.stat_1509134228",
         "mods":[{"name":"Emperor's","tier":"P2","level":70,"magnitudes":[{"min":"65","max":"74"}]}]},
        {"description":"120% increased [ElementalDamage|Elemental] Damage with [Attack|Attacks]","domain":"explicit",
         "hash":"stat.explicit.stat_387439868","mods":[{"name":"Devastating","tier":"P1","level":81,"magnitudes":[{"min":"120","max":"139"}]}]},
        {"description":"23% increased [Attack] Speed","domain":"explicit","hash":"stat.explicit.stat_210067635",
         "mods":[{"name":"of Infamy","tier":"S2","level":60,"magnitudes":[{"min":"23","max":"25"}]}]},
        {"description":"35% reduced [Attributes|Attribute] Requirements","domain":"explicit","hash":"stat.explicit.stat_3639275092",
         "mods":[{"name":"of the Proficient","tier":"S1","level":60,"magnitudes":[{"min":"-35","max":"-35"}]}]},
        {"description":"83% increased [Physical] Damage","domain":"desecrated","hash":"stat.desecrated.stat_1509134228",
         "mods":[{"name":"Wicked","tier":"P6","level":16,"magnitudes":[{"min":"65","max":"84"}]}]}],
       "extended":{"dps":399.23,"pdps":399.23,"edps":0,"dps_aug":true,"hashes":{}}}}"#;

    #[test]
    fn poe2_item_is_rebuilt_from_structured_data() {
        let entry: FetchEntry = serde_json::from_str(POE2_STAFF).unwrap();
        let listing = entry.into_listing(GameVersion::Poe2, &mirrorsight_parser::ClipboardItemParser::default()).unwrap();
        let item = listing.item.expect("sem o item a linha perde o iLvl e o olho");
        assert_eq!((item.item_level, item.name.as_deref()), (Some(81), Some("Torment Mast")));
        assert_eq!(item.base_type, "Striking Quarterstaff");
        assert!(item.unknown_lines.is_empty(), "{:?}", item.unknown_lines);

        let property = |id: &str| item.properties.iter().find(|p| p.trade_id == id).and_then(|p| p.roll).map(|r| r.value);
        assert_eq!(property("property.pdps"), Some(333.7));
        assert_eq!(property("property.crit"), Some(10.0));

        let found = |id: &str, kind| item.modifiers.iter().find(|m| m.trade_id == id && m.kind == kind).unwrap();
        // Mesmo stat local que o seu bastão usa: os dois lados da comparação casam.
        let speed = found("explicit.stat_210067635", ModifierKind::Explicit);
        assert_eq!((speed.affix, speed.tier), (Some(Affix::Suffix), Some(2)));
        let reduced = found("explicit.stat_3639275092", ModifierKind::Explicit).roll.unwrap();
        assert_eq!((reduced.value, reduced.min, reduced.max), (-35.0, Some(-35.0), Some(-35.0)));
        // O desecrated repete o stat do explícito, mas cada um fica com o próprio tier.
        let physical = |kind| item.modifiers.iter().find(|m| m.kind == kind && m.text.contains("Physical")).unwrap();
        assert_eq!(physical(ModifierKind::Explicit).tier, Some(2));
        assert_eq!(physical(ModifierKind::Desecrated).tier, Some(6));
        assert_eq!(item.affix_slots, Some(AffixSlots { prefixes: 3, suffixes: 2 }));
    }

    #[test]
    fn poe2_mods_outside_the_catalog_are_kept_by_hash() {
        // Um mod de várias linhas e um implícito que o catálogo não tem: nenhum some do detalhe.
        let json = r#"{"listing":{"indexed":"x","price":{"amount":1,"currency":"exalted"},"account":{"name":"a"}},
          "item":{"typeLine":"Tribal Bow","name":"Storm Reach","rarity":"Rare","ilvl":58,
           "properties":[{"name":"[Bow]","values":[],"displayMode":0}],
           "implicitMods":[{"description":"[Mark|Mark] Skills xyz +1","domain":"implicit","hash":"stat.implicit.stat_1","mods":[]}],
           "explicitMods":[
            {"description":"+10 to [Strength|Strength]","domain":"explicit","hash":"stat.explicit.stat_4080418644","mods":[]},
            {"description":"Inflict xyz\nfor 4 seconds xyz","domain":"explicit","hash":"stat.explicit.stat_2",
             "mods":[{"name":"of Xyz","tier":"S3","level":1}]}]}}"#;
        let entry: FetchEntry = serde_json::from_str(json).unwrap();
        let listing = entry.into_listing(GameVersion::Poe2, &mirrorsight_parser::ClipboardItemParser::default()).unwrap();
        let item = listing.item.unwrap();
        assert!(item.unknown_lines.is_empty(), "{:?}", item.unknown_lines);
        let by_id = |id: &str| item.modifiers.iter().find(|m| m.trade_id == id).unwrap();
        assert_eq!((by_id("implicit.stat_1").kind, by_id("implicit.stat_1").text.as_str()), (ModifierKind::Implicit, "Mark Skills xyz +1"));
        assert_eq!(by_id("explicit.stat_2").text, "Inflict xyz\nfor 4 seconds xyz");
        assert_eq!(by_id("explicit.stat_2").tier, Some(3));
        assert_eq!(item.modifiers.len(), 3);
    }

    #[test]
    fn without_mod_objects_nothing_is_known() {
        let item = fetched("null").item.unwrap();
        assert!(item.modifiers.iter().all(|m| m.tier.is_none() && m.affix.is_none()));
        assert_eq!(item.affix_slots, None);
    }
}
