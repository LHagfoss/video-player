//! Taps from the Force Touch trackpad. macOS plays them only while a finger
//! rests on it, and never when the user turned haptics off in System Settings.

use serde::Deserialize;

/// Mirrored in `src/lib/haptics.ts`.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Haptic {
    /// The pointer reached a control.
    Hover,
    /// A control was pressed.
    Press,
    /// A drag hit an edge, a chapter or a snap point.
    Snap,
}

/// Call on the main thread.
pub fn perform(haptic: Haptic) {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{
            NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
            NSHapticFeedbackPerformer,
        };
        let pattern = match haptic {
            Haptic::Hover | Haptic::Snap => NSHapticFeedbackPattern::Alignment,
            Haptic::Press => NSHapticFeedbackPattern::LevelChange,
        };
        NSHapticFeedbackManager::defaultPerformer()
            .performFeedbackPattern_performanceTime(pattern, NSHapticFeedbackPerformanceTime::Now);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = haptic;
}
