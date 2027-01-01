use serde::{Deserialize, Serialize};

use crate::hotkey::{Hotkey, HotkeyAction, HotkeyBinding};
use crate::item::ModifierKind;
use crate::GameVersion;

/// Versão atual do schema de configuração; incrementar a cada mudança incompatível e migrar.
pub const SETTINGS_SCHEMA_VERSION: u32 = 4;

/// Idiomas da interface (os mesmos dos READMEs). `None` em `ui_language` = idioma do sistema.
pub const UI_LANGUAGES: [&str; 7] = ["en", "pt-BR", "es", "de", "zh-CN", "ja", "ko"];

/// Nível do preço sugerido que vem selecionado e vai para a nota `~b/o`.
/// Compra = p25, Justo = mediana, Venda = p75 das listagens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SuggestedLevel {
    Buy,
    #[default]
    Fair,
    Sell,
}

/// Moeda em que a UI exibe preços convertidos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DisplayCurrency {
    #[default]
    Chaos,
    Divine,
}

/// Densidade das listas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Compact,
    #[default]
    Normal,
}

/// O que se escolhe por jogo e não vale no outro: a liga e o build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameChoices {
    /// `None` = o jogo ainda não foi usado (a UI escolhe a liga atual).
    pub league: Option<String>,
    pub build_path: Option<String>,
    pub build_item_set: Option<String>,
    pub build_skill_set: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    pub game: GameVersion,
    pub league: String,
    /// Idioma do cliente do jogo (como o PoE copia o item).
    pub language: String,
    /// v3: idioma da interface; `None` = automático (idioma do sistema).
    pub ui_language: Option<String>,
    pub restore_clipboard: bool,
    /// Ctrl+C sobre um item no jogo também abre o price check (com tiers e prefix/suffix).
    /// Arquivos antigos recebem `true` pelo `#[serde(default)]`.
    pub intercept_copy: bool,
    pub launch_on_startup: bool,
    /// Instala versões novas publicadas no GitHub (ao abrir) e avisa das que saírem durante a sessão.
    /// Arquivos antigos recebem `true` pelo `#[serde(default)]`.
    pub auto_update: bool,
    pub client_log_path: Option<String>,
    pub hotkeys: Vec<HotkeyBinding>,
    pub show_offline: bool,
    /// Mínimo pré-preenchido = valor rolado − este percentual.
    pub mod_range_percent: u8,
    /// Tipos de mod que já vêm marcados no filtro.
    pub default_filter_kinds: Vec<ModifierKind>,
    pub display_currency: DisplayCurrency,
    pub density: Density,
    pub ui_scale: f32,
    pub reduce_motion: bool,
    /// v2: nível padrão do preço sugerido.
    pub suggested_level: SuggestedLevel,
    /// Build do Path of Building (.xml) usado na relevância do upgrade; `None` = pesos genéricos.
    /// Arquivos antigos recebem `None` pelo `#[serde(default)]`.
    pub build_path: Option<String>,
    /// Item set e skill set do build (ids do PoB); `None` = o ativo quando o build foi salvo.
    pub build_item_set: Option<String>,
    pub build_skill_set: Option<String>,
    /// v4: liga e build do jogo que não está em uso; trocar de jogo troca com os campos acima.
    pub other_game: GameChoices,
}

impl Settings {
    /// Sobe um arquivo antigo para o schema atual. Campos novos já chegam com o
    /// padrão via `#[serde(default)]`; aqui só ficam ajustes que dependem da versão.
    #[must_use]
    pub fn migrate(mut self) -> Self {
        if self.schema_version < 2 {
            // v1 → v2: `suggested_level` entrou (padrão `Fair`).
            self.schema_version = 2;
        }
        if self.schema_version < 3 {
            // v2 → v3: `ui_language` entrou (padrão `None` = automático).
            self.schema_version = 3;
        }
        if self.schema_version < 4 {
            // v3 → v4: liga e build passaram a ser de cada jogo. Até aqui só havia builds do PoE1:
            // com o PoE2 em uso, o build salvo vai para o lado do PoE1.
            if self.game == GameVersion::Poe2 {
                self.other_game.build_path = self.build_path.take();
                self.other_game.build_item_set = self.build_item_set.take();
                self.other_game.build_skill_set = self.build_skill_set.take();
            }
            self.schema_version = 4;
        }
        self
    }
}

impl Default for Settings {
    fn default() -> Self {
        let bind = |action, key: &str| HotkeyBinding {
            action,
            hotkey: Hotkey::parse(key).unwrap_or_else(|_| unreachable!("hotkey padrão válida")),
        };
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            game: GameVersion::Poe1,
            league: "Standard".into(),
            language: "en".into(),
            ui_language: None,
            restore_clipboard: true,
            intercept_copy: true,
            launch_on_startup: false,
            auto_update: true,
            client_log_path: None,
            hotkeys: vec![
                bind(HotkeyAction::PriceCheck, "Ctrl + D"),
                bind(HotkeyAction::PriceCheckLocked, "Ctrl + Alt + D"),
                bind(HotkeyAction::ToggleOverlay, "Shift + Space"),
                bind(HotkeyAction::OpenSettings, "Ctrl + Shift + O"),
            ],
            show_offline: false,
            mod_range_percent: 10,
            default_filter_kinds: vec![ModifierKind::Explicit, ModifierKind::Fractured],
            display_currency: DisplayCurrency::Chaos,
            density: Density::Normal,
            ui_scale: 1.0,
            reduce_motion: false,
            suggested_level: SuggestedLevel::Fair,
            build_path: None,
            build_item_set: None,
            build_skill_set: None,
            other_game: GameChoices::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_file_migrates_to_v2_with_fair_level() {
        let raw = r#"{ "schema_version": 1, "league": "Mercenaries", "mod_range_percent": 15 }"#;
        let settings = serde_json::from_str::<Settings>(raw).unwrap().migrate();
        assert_eq!(settings.schema_version, SETTINGS_SCHEMA_VERSION);
        assert_eq!(settings.suggested_level, SuggestedLevel::Fair);
        assert_eq!(settings.league, "Mercenaries");
        assert_eq!(settings.mod_range_percent, 15);
    }

    #[test]
    fn v2_file_migrates_to_v3_with_automatic_ui_language() {
        let raw = r#"{ "schema_version": 2, "language": "pt" }"#;
        let settings = serde_json::from_str::<Settings>(raw).unwrap().migrate();
        assert_eq!(settings.schema_version, SETTINGS_SCHEMA_VERSION);
        assert_eq!(settings.ui_language, None);
        assert_eq!(settings.language, "pt");
    }

    #[test]
    fn v3_build_stays_with_poe1() {
        let load = |game: &str| {
            let raw = format!(r#"{{ "schema_version": 3, "game": "{game}", "build_path": "a.xml", "build_item_set": "2" }}"#);
            serde_json::from_str::<Settings>(&raw).unwrap().migrate()
        };
        let poe2 = load("poe2");
        assert_eq!((poe2.build_path, poe2.build_item_set), (None, None));
        assert_eq!(poe2.other_game.build_path.as_deref(), Some("a.xml"));
        assert_eq!(poe2.other_game.build_item_set.as_deref(), Some("2"));
        let poe1 = load("poe1");
        assert_eq!(poe1.build_path.as_deref(), Some("a.xml"));
        assert_eq!(poe1.other_game, GameChoices::default());
    }

    #[test]
    fn old_file_keeps_copy_interception_on() {
        let raw = r#"{ "schema_version": 3, "restore_clipboard": false }"#;
        let settings = serde_json::from_str::<Settings>(raw).unwrap().migrate();
        assert!(settings.intercept_copy);
        assert!(!settings.restore_clipboard);
    }

    #[test]
    fn old_file_gets_auto_update_on() {
        let raw = r#"{ "schema_version": 3, "launch_on_startup": true }"#;
        let settings = serde_json::from_str::<Settings>(raw).unwrap().migrate();
        assert!(settings.auto_update);
        assert!(settings.launch_on_startup);
    }
}
