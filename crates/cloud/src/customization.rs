use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    Oled,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeColors {
    pub base: u32,
    pub panel: u32,
    pub elevated: u32,
    pub accent: u32,
    pub text: u32,
    pub muted: u32,
    pub border: u32,
}

impl ThemeColors {
    pub fn values(self) -> [u32; 7] {
        [
            self.base,
            self.panel,
            self.elevated,
            self.accent,
            self.text,
            self.muted,
            self.border,
        ]
    }
    pub fn from_values(v: [u32; 7]) -> Self {
        Self {
            base: v[0],
            panel: v[1],
            elevated: v[2],
            accent: v[3],
            text: v[4],
            muted: v[5],
            border: v[6],
        }
    }
}

/// A gradient behind the app's glass, going from one color to another.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeGradient {
    /// Direction in degrees, like CSS: 0 points up, 90 right.
    pub angle: f32,
    /// Where along the way the first color starts giving way and where the second is
    /// reached, from 0 to 1.
    pub start: f32,
    pub end: f32,
    /// How much of it shows, from 0 to 1.
    pub strength: f32,
    /// The two colors in dark themes (OLED darkens them) and in light ones.
    pub dark: [u32; 2],
    pub light: [u32; 2],
}

impl ThemeGradient {
    pub fn colors(&self, mode: ThemeMode) -> [u32; 2] {
        match mode {
            ThemeMode::Light => self.light,
            ThemeMode::Dark => self.dark,
            ThemeMode::Oled => self.dark.map(|color| darken(color, 0.45)),
        }
    }

    fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            (0.0..=360.0).contains(&self.angle)
                && (0.0..=1.0).contains(&self.start)
                && (0.0..=1.0).contains(&self.end)
                && self.start < self.end
                && (0.0..=1.0).contains(&self.strength),
            "O gradiente precisa de um ângulo de 0 a 360° e começar antes de terminar."
        );
        anyhow::ensure!(
            self.dark.into_iter().chain(self.light).all(|v| v <= 0xFFFFFF),
            "Use cores RGB válidas no gradiente."
        );
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeDesign {
    pub name: String,
    pub dark: ThemeColors,
    pub light: ThemeColors,
    /// Left out when there is none, so themes without one read as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<ThemeGradient>,
}

impl ThemeDesign {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            (1..=32).contains(&self.name.trim().chars().count()),
            "Use de 1 a 32 caracteres no nome do tema."
        );
        anyhow::ensure!(
            self.dark
                .values()
                .into_iter()
                .chain(self.light.values())
                .all(|v| v <= 0xFFFFFF),
            "Use cores RGB válidas."
        );
        if let Some(gradient) = &self.gradient {
            gradient.validate()?;
        }
        Ok(())
    }
    pub fn colors(&self, mode: ThemeMode) -> ThemeColors {
        match mode {
            ThemeMode::Light => self.light,
            ThemeMode::Dark => self.dark,
            // OLED keeps the dark accent and text but pulls surfaces toward black.
            ThemeMode::Oled => ThemeColors {
                base: 0,
                panel: darken(self.dark.panel, 0.55),
                elevated: darken(self.dark.elevated, 0.45),
                border: darken(self.dark.border, 0.3),
                muted: darken(self.dark.muted, 0.1),
                ..self.dark
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Appearance {
    pub mode: ThemeMode,
    pub design: ThemeDesign,
    pub custom_themes: Vec<ThemeDesign>,
}

impl Appearance {
    pub fn validate(&self) -> anyhow::Result<()> {
        self.design.validate()?;
        anyhow::ensure!(
            self.custom_themes.len() <= 24,
            "Você pode salvar até 24 temas personalizados."
        );
        for theme in &self.custom_themes {
            theme.validate()?;
        }
        Ok(())
    }
}

/// Scales each RGB channel toward black by `amount` (0 = unchanged, 1 = black).
fn darken(color: u32, amount: f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let channel = ((color >> shift) & 255) as f32 * (1. - amount.clamp(0., 1.));
        out | ((channel.round() as u32) << shift)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn design(gradient: Option<ThemeGradient>) -> ThemeDesign {
        let colors = ThemeColors::from_values([1, 2, 3, 4, 5, 6, 7]);
        ThemeDesign { name: "Tema".into(), dark: colors, light: colors, gradient }
    }

    const GRADIENT: ThemeGradient = ThemeGradient {
        angle: 135.,
        start: 0.,
        end: 1.,
        strength: 0.85,
        dark: [0x6D45D1, 0x1A1030],
        light: [0xC9B8F5, 0xF5F2FC],
    };

    #[test]
    fn themes_without_a_gradient_read_and_write_as_before() {
        let plain = design(None);
        let json = serde_json::to_string(&plain).unwrap();
        assert!(!json.contains("gradient"), "{json}");
        assert_eq!(serde_json::from_str::<ThemeDesign>(&json).unwrap(), plain);
    }

    #[test]
    fn gradients_round_trip_and_are_checked() {
        let with = design(Some(GRADIENT));
        assert!(with.validate().is_ok());
        let json = serde_json::to_string(&with).unwrap();
        assert_eq!(serde_json::from_str::<ThemeDesign>(&json).unwrap(), with);
        for bad in [
            ThemeGradient { start: 0.6, end: 0.4, ..GRADIENT },
            ThemeGradient { angle: 400., ..GRADIENT },
            ThemeGradient { strength: 1.5, ..GRADIENT },
            ThemeGradient { dark: [0x1000000, 0], ..GRADIENT },
        ] {
            assert!(design(Some(bad)).validate().is_err());
        }
        assert_eq!(GRADIENT.colors(ThemeMode::Light), GRADIENT.light);
        assert_eq!(GRADIENT.colors(ThemeMode::Oled), GRADIENT.dark.map(|c| darken(c, 0.45)));
    }
}
