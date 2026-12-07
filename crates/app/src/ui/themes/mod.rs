//! Each profile theme's art in a module of its own: the nameplate scene, the avatar
//! border (behind and in front of the photo) and the animated layer of the profile card.
//! Every piece is vector art drawn with `art::Pen` and driven by the elapsed time `t`.

use crate::ui::art::Pen;

pub mod galaxia;
pub mod aurora;
pub mod por_do_sol;
pub mod brasas;
pub mod oceano;
pub mod sakura;
pub mod neon;
pub mod vagalumes;
pub mod ouro;
pub mod coracoes;
pub mod neve;
pub mod tempestade;
pub mod arcade;
pub mod arco_iris;
pub mod eclipse;
pub mod gatinho;
pub mod hacker;
pub mod astrolabio;

/// What a theme draws.
pub struct Art {
    /// The scene behind a name in lists and on the card's banner: `(pen, corner radius, t)`.
    pub nameplate: fn(&mut Pen, f32, f32),
    /// The avatar border for an avatar `s` wide whose top-left is the pen's origin:
    /// `(pen, front, s, t)`; `front` layers go over the photo, the rest behind it.
    pub decoration: fn(&mut Pen, bool, f32, f32),
    /// The card's animated layer, behind its content: `(pen, corner radius, t)`.
    pub ambience: fn(&mut Pen, f32, f32),
}

macro_rules! art {
    ($module:ident) => {
        Art { nameplate: $module::nameplate, decoration: $module::decoration, ambience: $module::ambience }
    };
}

/// (theme and nameplate id, decoration id, art)
static ALL: [(&str, &str, Art); 18] = [
    ("galaxia", "galaxia", art!(galaxia)),
    ("aurora", "aurora", art!(aurora)),
    ("por-do-sol", "por-do-sol", art!(por_do_sol)),
    ("brasas", "fogo", art!(brasas)),
    ("oceano", "oceano", art!(oceano)),
    ("sakura", "sakura", art!(sakura)),
    ("neon", "neon", art!(neon)),
    ("vagalumes", "vagalumes", art!(vagalumes)),
    ("ouro", "ouro", art!(ouro)),
    ("coracoes", "coracoes", art!(coracoes)),
    ("neve", "neve", art!(neve)),
    ("tempestade", "tempestade", art!(tempestade)),
    ("arcade", "arcade", art!(arcade)),
    ("arco-iris", "arco-iris", art!(arco_iris)),
    ("eclipse", "eclipse", art!(eclipse)),
    ("gatinho", "gatinho", art!(gatinho)),
    ("hacker", "hacker", art!(hacker)),
    ("astrolabio", "astrolabio", art!(astrolabio)),
];

/// The static id in `list` (pairs of id and name) equal to `id`.
pub fn known(list: &'static [(&'static str, &'static str)], id: &str) -> Option<&'static str> {
    list.iter().map(|(key, _)| *key).find(|key| *key == id)
}

/// The art of theme (or nameplate) `id`.
pub fn by_theme(id: &str) -> Option<&'static Art> {
    ALL.iter().find(|(key, ..)| *key == id).map(|(.., art)| art)
}

/// The art whose avatar border is decoration `id`.
pub fn by_decoration(id: &str) -> Option<&'static Art> {
    ALL.iter().find(|(_, key, _)| *key == id).map(|(.., art)| art)
}
