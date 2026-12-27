const VALUE_SCALE: f64 = 10000.0;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GrammarConfig {
    pub collocation_max_length: i32,
    pub collocation_min_length: i32,
    pub collocation_penalty: f64,
    pub non_collocation_penalty: f64,
    pub weak_collocation_penalty: f64,
    pub rear_penalty: f64,
}

#[cfg(feature = "evo")]
mod evo;
#[cfg(feature = "official")]
mod official;

#[cfg(feature = "evo")]
pub(crate) use evo::{EMPTY_SECTION, evo_exact_score_iter};
#[cfg(feature = "evo")]
pub use evo::{Section, evo_exact, evo_exact_score, evo_query};
#[cfg(feature = "official")]
pub use official::query;
