//! Casamento de linhas de mod com stats da trade API.
//!
//! Para cada linha (ou bloco de até [`MAX_SPAN`] linhas, para stats multi-linha)
//! gera variantes do template e procura no catálogo, na ordem:
//!
//! 1. texto exato;
//! 2. `-#` → `+#`;
//! 3. sem sinal (`+#`/`-#` → `#`), como o PoE2 escreve seus templates;
//! 4. `reduced`→`increased` / `less`→`more` (valor negado).
//!
//! Cada uma também com o sufixo ` (Local)` — testado primeiro quando o stat age no próprio
//! item: ataque em armas, defesa em armaduras (ver [`LocalScope`]).

use mirrorsight_domain::item::{Affix, ModOrigin, Modifier, ModifierKind, StatRoll};

use crate::catalog::StatCatalog;
use crate::mod_line::{strip_markers, tokenize};

/// Maior número de linhas que um único stat ocupa no texto do item.
const MAX_SPAN: usize = 3;

/// Trechos (minúsculos) das classes de arma. O jogo manda o plural: "Quarterstaves", "Warstaves".
const WEAPON_CLASS_HINTS: &[&str] = &[
    "sword", "axe", "mace", "bow", "claw", "dagger", "wand", "staff", "stave", "sceptre",
    "flail", "spear", "talisman",
];

/// Trechos (minúsculos) das classes com defesas próprias ("Foci" é o plural de Focus).
const ARMOUR_CLASS_HINTS: &[&str] = &[
    "body armour", "helmet", "glove", "boot", "shield", "buckler", "focus", "foci",
];

/// Palavras dos stats de defesa; os demais stats com variante local são de arma.
const DEFENCE_WORDS: &[&str] = &["Armour", "Evasion", "Energy Shield", "Block"];

/// Quais stats são "locais" (agem no próprio item) numa classe. Ataque só é local em armas
/// (attack speed de luva ou aljava é global) e defesa só em armaduras: com o id errado a trade
/// não devolve nenhum anúncio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LocalScope {
    Attack,
    Defence,
    None,
}

impl LocalScope {
    fn of(item_class: &str) -> Self {
        let class = item_class.to_lowercase();
        let has = |hints: &[&str]| hints.iter().any(|h| class.contains(h));
        if has(WEAPON_CLASS_HINTS) {
            Self::Attack
        } else if has(ARMOUR_CLASS_HINTS) {
            Self::Defence
        } else {
            Self::None
        }
    }

    fn covers(self, template: &str) -> bool {
        let defence = DEFENCE_WORDS.iter().any(|w| template.contains(w));
        match self {
            Self::Attack => !defence,
            Self::Defence => defence,
            Self::None => false,
        }
    }
}

const NEGATING_SWAPS: &[(&str, &str)] = &[("reduced", "increased"), ("less", "more")];

/// Contexto vindo do cabeçalho avançado `{ Prefix Modifier "X" (Tier: 2) — ... }`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModContext {
    pub kind: Option<ModifierKind>,
    pub tier: Option<u32>,
    pub affix: Option<Affix>,
    /// "(Rank: 3)" dos mods de bancada.
    pub rank: Option<u32>,
    /// Nome entre aspas: `"Fecund"`.
    pub mod_name: Option<String>,
    pub origin: Option<ModOrigin>,
}

pub struct StatMatcher<'a> {
    catalog: &'a StatCatalog,
}

/// Um mod reconhecido e quantas linhas ele consumiu.
pub struct Matched {
    pub modifier: Modifier,
    pub lines: usize,
}

struct Candidate {
    template: String,
    negate: bool,
}

impl<'a> StatMatcher<'a> {
    pub const fn new(catalog: &'a StatCatalog) -> Self {
        Self { catalog }
    }

    /// Tenta casar `lines[0..]` (1 até MAX_SPAN linhas). `item_class` decide a preferência por stats locais.
    pub fn match_at(&self, lines: &[&str], ctx: &ModContext, item_class: &str) -> Option<Matched> {
        let scope = LocalScope::of(item_class);
        (1..=MAX_SPAN.min(lines.len()))
            .find_map(|span| self.match_span(&lines[..span], ctx, scope, item_class))
    }

    fn match_span(&self, lines: &[&str], ctx: &ModContext, scope: LocalScope, item_class: &str) -> Option<Matched> {
        let mut marker_kind = None;
        let texts: Vec<&str> = lines
            .iter()
            .map(|l| {
                let (text, kind) = strip_markers(l);
                marker_kind = marker_kind.or(kind);
                text
            })
            .collect();
        let kind = marker_kind.or(ctx.kind).unwrap_or(ModifierKind::Explicit);
        let tokens = tokenize(&texts.join("\n"));

        for candidate in candidates(&tokens.template, scope, item_class) {
            let Some(id) = self.lookup(kind, &candidate.template) else { continue };
            let roll = tokens.roll().map(|r| if candidate.negate { negate(r) } else { r });
            return Some(Matched {
                modifier: Modifier {
                    trade_id: id.to_owned(),
                    text: tokens.display.clone(),
                    kind,
                    roll,
                    tier: ctx.tier,
                    affix: ctx.affix,
                    rank: ctx.rank,
                    mod_name: ctx.mod_name.clone(),
                    origin: ctx.origin,
                },
                lines: lines.len(),
            });
        }
        None
    }

    /// Procura no grupo do tipo. Fractured/crafted/desecrated caem para explicit quando o
    /// stat não existe no próprio grupo (a trade API não lista todos — ex.: chaos res crafted).
    fn lookup(&self, kind: ModifierKind, template: &str) -> Option<&'a str> {
        self.catalog.lookup(kind, template).or_else(|| match kind {
            ModifierKind::Fractured | ModifierKind::Crafted | ModifierKind::Desecrated => {
                self.catalog.lookup(ModifierKind::Explicit, template)
            }
            _ => None,
        })
    }
}

fn candidates(template: &str, scope: LocalScope, item_class: &str) -> Vec<Candidate> {
    let mut base = vec![Candidate { template: template.to_owned(), negate: false }];
    if template.contains("-#") {
        base.push(Candidate { template: template.replace("-#", "+#"), negate: false });
    }
    if template.contains("+#") || template.contains("-#") {
        base.push(Candidate { template: template.replace("+#", "#").replace("-#", "#"), negate: false });
    }
    for (from, to) in NEGATING_SWAPS {
        if template.contains(from) {
            base.push(Candidate { template: template.replacen(from, to, 1), negate: true });
        }
    }

    let local = |c: &Candidate| Candidate { template: format!("{} (Local)", c.template), negate: c.negate };
    // Alguns stats trazem a classe no texto: "+#% Chance to Block (Shields)".
    let by_class: Vec<Candidate> = base
        .iter()
        .map(|c| Candidate { template: format!("{} ({item_class})", c.template), negate: c.negate })
        .collect();
    let (first, second): (Vec<Candidate>, Vec<Candidate>) = if scope.covers(template) {
        (base.iter().map(local).collect(), base)
    } else {
        let locals = base.iter().map(local).collect();
        (base, locals)
    };
    first.into_iter().chain(second).chain(by_class).collect()
}

fn negate(roll: StatRoll) -> StatRoll {
    StatRoll {
        value: -roll.value,
        min: roll.max.map(|v| -v),
        max: roll.min.map(|v| -v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirrorsight_domain::GameVersion;

    fn matcher() -> StatMatcher<'static> {
        StatMatcher::new(StatCatalog::embedded(GameVersion::Poe1))
    }

    fn one(line: &str, class: &str) -> Modifier {
        matcher()
            .match_at(&[line], &ModContext::default(), class)
            .unwrap_or_else(|| panic!("não casou: {line}"))
            .modifier
    }

    #[test]
    fn matches_plain_explicit() {
        let m = one("+78 to maximum Life", "Gloves");
        assert_eq!(m.trade_id, "explicit.stat_3299347043");
        assert_eq!(m.kind, ModifierKind::Explicit);
        assert_eq!(m.roll.unwrap().value, 78.0);
    }

    #[test]
    fn marker_selects_group() {
        let m = one("+16% to Fire Resistance (crafted)", "Gloves");
        assert_eq!(m.trade_id, "crafted.stat_3372524247");
        assert_eq!(m.kind, ModifierKind::Crafted);
        assert_eq!(m.text, "+16% to Fire Resistance");
    }

    #[test]
    fn crafted_missing_from_group_falls_back_to_explicit() {
        let m = one("+16% to Chaos Resistance (crafted)", "Gloves");
        assert_eq!(m.trade_id, "explicit.stat_2923486259");
        assert_eq!(m.kind, ModifierKind::Crafted);
    }

    #[test]
    fn prefers_local_on_armour_and_global_elsewhere() {
        assert_eq!(one("+45 to maximum Energy Shield", "Gloves").trade_id, "explicit.stat_4052037485");
        assert_eq!(one("+45 to maximum Energy Shield", "Amulets").trade_id, "explicit.stat_3489782002");
    }

    fn poe2(line: &str, class: &str) -> String {
        StatMatcher::new(StatCatalog::embedded(GameVersion::Poe2))
            .match_at(&[line], &ModContext::default(), class)
            .unwrap_or_else(|| panic!("não casou: {line}"))
            .modifier
            .trade_id
    }

    #[test]
    fn attack_speed_is_local_on_every_weapon_class() {
        const LOCAL: &str = "explicit.stat_210067635";
        for class in ["Quarterstaves", "Staves", "Bows", "Crossbows", "One Hand Maces", "Spears", "Flails", "Talismans"] {
            assert_eq!(poe2("20% increased Attack Speed", class), LOCAL, "{class}");
        }
        for class in ["Warstaves", "Staves", "Rune Daggers", "Thrusting One Hand Swords", "Wands"] {
            assert_eq!(one("20% increased Attack Speed", class).trade_id, LOCAL, "{class}");
        }
    }

    #[test]
    fn attack_stats_are_global_outside_weapons() {
        const GLOBAL: &str = "explicit.stat_681332047";
        for class in ["Gloves", "Quivers", "Rings", "Jewels"] {
            assert_eq!(poe2("10% increased Attack Speed", class), GLOBAL, "{class}");
            assert_eq!(one("10% increased Attack Speed", class).trade_id, GLOBAL, "{class}");
        }
        assert_eq!(poe2("+120 to Accuracy Rating", "Helmets"), "explicit.stat_803737631");
    }

    #[test]
    fn defences_are_local_on_every_armour_class() {
        for class in ["Foci", "Body Armours", "Helmets", "Shields"] {
            assert_eq!(poe2("+45 to maximum Energy Shield", class), "explicit.stat_4052037485", "{class}");
        }
        assert_eq!(poe2("+45 to Evasion Rating", "Bucklers"), "explicit.stat_53045048");
        assert_eq!(poe2("+45 to maximum Energy Shield", "Rings"), "explicit.stat_3489782002");
    }

    #[test]
    fn defences_are_global_on_weapons() {
        // Conferido na trade: armas com o id local de defesa não têm nenhum anúncio.
        assert_eq!(one("+45 to maximum Energy Shield", "Wands").trade_id, "explicit.stat_3489782002");
        assert_eq!(one("+45 to Armour", "One Hand Swords").trade_id, "explicit.stat_809229260");
        assert_eq!(one("+45 to Evasion Rating", "Bows").trade_id, "explicit.stat_2144192055");
    }

    #[test]
    fn reduced_maps_to_increased_with_negative_value() {
        let m = one("10% reduced Movement Speed", "Boots");
        assert_eq!(m.trade_id, "explicit.stat_2250533757");
        assert_eq!(m.roll.unwrap().value, -10.0);
    }

    #[test]
    fn negative_resistance_uses_plus_template() {
        let m = one("-12% to Fire Resistance", "Rings");
        assert_eq!(m.trade_id, "explicit.stat_3372524247");
        assert_eq!(m.roll.unwrap().value, -12.0);
    }

    #[test]
    fn advanced_line_keeps_range_and_tier() {
        let ctx = ModContext { tier: Some(2), affix: Some(Affix::Prefix), ..ModContext::default() };
        let m = matcher()
            .match_at(&["+78(70-79) to maximum Life (fractured)"], &ctx, "Gloves")
            .unwrap()
            .modifier;
        assert_eq!(m.kind, ModifierKind::Fractured);
        assert!(m.trade_id.starts_with("fractured."));
        assert_eq!(m.tier, Some(2));
        assert_eq!(m.affix, Some(Affix::Prefix));
        let roll = m.roll.unwrap();
        assert_eq!((roll.min, roll.max), (Some(70.0), Some(79.0)));
        assert_eq!(m.text, "+78 to maximum Life");
    }

    #[test]
    fn unknown_line_does_not_match() {
        assert!(matcher().match_at(&["A sombra da forja"], &ModContext::default(), "Gloves").is_none());
    }
}
