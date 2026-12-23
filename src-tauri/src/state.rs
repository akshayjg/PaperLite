use crate::monitors::Monitor;
use crate::occlusion::SystemState;
use crate::settings::Settings;

#[derive(Debug, Default)]
pub struct AppState {
    pub settings: Settings,
    pub error: Option<String>,
    pub monitors: Vec<Monitor>,
    pub manual_pause: bool,
    pub paused: Vec<bool>,
    pub sys: SystemState,
}
