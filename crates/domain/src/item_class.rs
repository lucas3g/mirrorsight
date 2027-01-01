//! Nomes das classes de equipamento.
//!
//! O texto do jogo usa o plural ("Quarterstaves"); a trade do PoE2 manda o tipo no singular,
//! às vezes com a origem na frente ("Ezomyte Tower Shield"). Para comparar um anúncio com o
//! seu item, os dois viram o nome do jogo.

/// Nome na trade → nome no texto do jogo. Os nomes compostos vêm antes dos simples.
const CLASSES: &[(&str, &str)] = &[
    ("One Hand Mace", "One Hand Maces"),
    ("Two Hand Mace", "Two Hand Maces"),
    ("One Hand Sword", "One Hand Swords"),
    ("Two Hand Sword", "Two Hand Swords"),
    ("One Hand Axe", "One Hand Axes"),
    ("Two Hand Axe", "Two Hand Axes"),
    ("Body Armour", "Body Armours"),
    ("Life Flask", "Life Flasks"),
    ("Mana Flask", "Mana Flasks"),
    ("Fishing Rod", "Fishing Rods"),
    // O jogo tem uma classe só para os três escudos.
    ("Tower Shield", "Shields"),
    ("Crest Shield", "Shields"),
    ("Targe", "Shields"),
    ("Shield", "Shields"),
    ("Buckler", "Bucklers"),
    ("Focus", "Foci"),
    ("Helmet", "Helmets"),
    ("Gloves", "Gloves"),
    ("Boots", "Boots"),
    ("Belt", "Belts"),
    ("Amulet", "Amulets"),
    ("Ring", "Rings"),
    ("Quiver", "Quivers"),
    ("Quarterstaff", "Quarterstaves"),
    ("Staff", "Staves"),
    ("Crossbow", "Crossbows"),
    ("Bow", "Bows"),
    ("Wand", "Wands"),
    ("Sceptre", "Sceptres"),
    ("Spear", "Spears"),
    ("Flail", "Flails"),
    ("Claw", "Claws"),
    ("Dagger", "Daggers"),
    ("Talisman", "Talismans"),
    ("Trap", "Traps"),
    ("Jewel", "Jewels"),
    ("Charm", "Charms"),
    ("Relic", "Relics"),
];

/// Nome da classe como no texto do jogo; classe desconhecida volta como veio.
pub fn canonical(class: &str) -> &str {
    let class = class.trim();
    CLASSES
        .iter()
        .find(|(listed, _)| {
            class == *listed || class.strip_suffix(listed).is_some_and(|origin| origin.ends_with(' '))
        })
        .map_or_else(
            || match class {
                "Tower Shields" | "Crest Shields" | "Targes" => "Shields",
                other => other,
            },
            |(_, game)| game,
        )
}

/// Joias têm no máximo 2 prefixos e 2 sufixos.
pub fn is_jewel(class: &str) -> bool {
    canonical(class).ends_with("Jewels")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_names_become_game_names() {
        for (listed, game) in [
            ("Quarterstaff", "Quarterstaves"),
            ("Ezomyte Tower Shield", "Shields"),
            ("Ezomyte Buckler", "Bucklers"),
            ("Socketless Boots", "Boots"),
            ("Crossbow", "Crossbows"),
            ("Two Hand Mace", "Two Hand Maces"),
            ("Focus", "Foci"),
        ] {
            assert_eq!(canonical(listed), game);
        }
    }

    #[test]
    fn game_names_stay_the_same() {
        for class in ["Rune Daggers", "Warstaves", "Shields", "Thrusting One Hand Swords", "Abyss Jewels", "Stackable Currency", "Rings"] {
            assert_eq!(canonical(class), class);
        }
        assert!(is_jewel("Jewels") && is_jewel("Abyss Jewels") && is_jewel("Jewel") && !is_jewel("Rings"));
    }
}
