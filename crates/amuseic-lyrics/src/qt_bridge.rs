use std::pin::Pin;

use crate::youly::frame_engine::YouLyFrameEngine;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, frame_json)]
        #[qproperty(QString, assembled_json)]
        #[qproperty(f64, target_scroll_top)]
        #[qproperty(i32, primary_active_index)]
        #[qproperty(bool, is_dual_side)]
        #[qproperty(bool, is_word_by_word)]
        #[qproperty(i32, layout_generation)]
        #[qproperty(f64, user_offset_ms)]
        type YouLyRendererBridge = super::YouLyRendererBridgeRust;

        #[qinvokable]
        fn load_lyrics_json(self: Pin<&mut YouLyRendererBridge>, json: &QString);

        #[qinvokable]
        fn set_measured_geometry(
            self: Pin<&mut YouLyRendererBridge>,
            words_json: &QString,
            lines_json: &QString,
            scroll_height: f64,
            client_height: f64,
            scroll_top: f64,
            scroll_padding_top: f64,
            font_size_px: f64,
        );

        #[qinvokable]
        fn invalidate_layout(self: Pin<&mut YouLyRendererBridge>);

        #[qinvokable]
        fn sync_scroll_top_after_reflow(self: Pin<&mut YouLyRendererBridge>, scroll_top: f64);

        #[qinvokable]
        fn apply_user_offset_ms(self: Pin<&mut YouLyRendererBridge>, offset_ms: f64);

        #[qinvokable]
        fn set_user_scrolled(self: Pin<&mut YouLyRendererBridge>, scrolled: bool);

        #[qinvokable]
        fn notify_lyric_click(
            self: Pin<&mut YouLyRendererBridge>,
            target_ms: f64,
            wall_time_ms: f64,
        );

        #[qinvokable]
        fn tick_playback(
            self: Pin<&mut YouLyRendererBridge>,
            position_ms: f64,
            wall_time_ms: f64,
            scroll_top: f64,
            is_force_scroll: bool,
            is_relax_scroll: bool,
            is_lightweight: bool,
        );

        #[qinvokable]
        fn eval_char_emphasis(
            self: &YouLyRendererBridge,
            word_duration_ms: f64,
            char_count: i32,
            char_index: i32,
            elapsed_ms: f64,
        ) -> QString;

        #[qinvokable]
        fn is_debug_deactivate(self: &YouLyRendererBridge) -> bool;
    }
}

pub struct YouLyRendererBridgeRust {
    frame_json: QString,
    assembled_json: QString,
    target_scroll_top: f64,
    primary_active_index: i32,
    is_dual_side: bool,
    is_word_by_word: bool,
    layout_generation: i32,
    user_offset_ms: f64,
    engine: YouLyFrameEngine,
}

impl Default for YouLyRendererBridgeRust {
    fn default() -> Self {
        Self {
            frame_json: QString::from("{}"),
            assembled_json: QString::from("{}"),
            target_scroll_top: 0.0,
            primary_active_index: -1,
            is_dual_side: false,
            is_word_by_word: true,
            layout_generation: 0,
            user_offset_ms: 0.0,
            engine: YouLyFrameEngine::new(),
        }
    }
}

impl qobject::YouLyRendererBridge {
    pub fn load_lyrics_json(mut self: Pin<&mut Self>, json: &QString) {
        let raw = json.to_string();
        let Some(res) = self.as_mut().rust_mut().engine.load_lyrics_json(&raw) else {
            return;
        };
        self.as_mut().set_frame_json(QString::from("{}"));
        self.as_mut().set_is_dual_side(res.is_dual_side);
        self.as_mut().set_is_word_by_word(res.is_word_by_word);
        self.as_mut()
            .set_assembled_json(QString::from(&res.assembled_json));
        let next_gen = *self.layout_generation() + 1;
        self.as_mut().set_layout_generation(next_gen);
    }

    pub fn invalidate_layout(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().engine.invalidate_layout();
        let next_gen = *self.layout_generation() + 1;
        self.as_mut().set_layout_generation(next_gen);
    }

    pub fn sync_scroll_top_after_reflow(mut self: Pin<&mut Self>, scroll_top: f64) {
        self.as_mut()
            .rust_mut()
            .engine
            .sync_scroll_top_after_reflow(scroll_top);
        if scroll_top.is_finite() {
            self.as_mut().set_target_scroll_top(scroll_top.max(0.0));
        }
    }

    pub fn apply_user_offset_ms(mut self: Pin<&mut Self>, offset_ms: f64) {
        let rounded = self
            .as_mut()
            .rust_mut()
            .engine
            .set_user_offset_ms(offset_ms);
        self.as_mut().set_user_offset_ms(rounded);
    }

    pub fn set_user_scrolled(mut self: Pin<&mut Self>, scrolled: bool) {
        self.as_mut().rust_mut().engine.set_user_scrolled(scrolled);
    }

    pub fn notify_lyric_click(mut self: Pin<&mut Self>, target_ms: f64, wall_time_ms: f64) {
        self.as_mut()
            .rust_mut()
            .engine
            .notify_lyric_click(target_ms, wall_time_ms);
    }

    pub fn set_measured_geometry(
        mut self: Pin<&mut Self>,
        words_json: &QString,
        lines_json: &QString,
        scroll_height: f64,
        client_height: f64,
        scroll_top: f64,
        scroll_padding_top: f64,
        font_size_px: f64,
    ) {
        let words_str = words_json.to_string();
        let lines_str = lines_json.to_string();
        self.as_mut().rust_mut().engine.set_measured_geometry_json(
            &words_str,
            &lines_str,
            scroll_height,
            client_height,
            scroll_top,
            scroll_padding_top,
            font_size_px,
        );
    }

    pub fn tick_playback(
        mut self: Pin<&mut Self>,
        position_ms: f64,
        wall_time_ms: f64,
        scroll_top: f64,
        is_force_scroll: bool,
        is_relax_scroll: bool,
        is_lightweight: bool,
    ) {
        let Some(res) = self.as_mut().rust_mut().engine.tick_playback(
            position_ms,
            wall_time_ms,
            scroll_top,
            is_force_scroll,
            is_relax_scroll,
            is_lightweight,
        ) else {
            return;
        };
        self.as_mut().set_target_scroll_top(res.target_scroll_top);
        self.as_mut()
            .set_primary_active_index(res.primary_active_index);
        if res.has_frame_update {
            self.as_mut().set_frame_json(QString::from(&res.frame_json));
        }
    }

    pub fn eval_char_emphasis(
        &self,
        word_duration_ms: f64,
        char_count: i32,
        char_index: i32,
        elapsed_ms: f64,
    ) -> QString {
        let json = self.rust().engine.eval_char_emphasis_json(
            word_duration_ms,
            char_count,
            char_index,
            elapsed_ms,
        );
        QString::from(&json)
    }

    pub fn is_debug_deactivate(&self) -> bool {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ENABLED.get_or_init(|| std::env::var_os("YOULY_DEBUG_DEACTIVATE").is_some())
    }
}
