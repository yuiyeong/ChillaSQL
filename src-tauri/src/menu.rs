//! 앱 menu. Tauri의 기본 menu에서 `File`과 `Window`의 "Close Window"를 뺀 것이다.
//! Cmd+W를 화면이 받아 editor tab을 닫게 하려는 것이다(창을 닫는 항목이 있으면 menu가 먼저 가져간다).
//! `View`에는 창 전체의 확대(Cmd+=), 축소(Cmd+-), 실제 크기(Cmd+0)가 있다. 화면의 keydown이 아니라
//! menu가 키를 받으므로 focus와 입력 소스에 상관없이 동작한다.

use chilla_core::domain::{Language, ZoomChange};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};

/// Quit 항목의 id. 기본 Quit 항목은 `ExitRequested` 없이 앱을 끝내므로 직접 만들어
/// 화면이 열린 트랜잭션을 확인하게 한다.
pub const QUIT_ID: &str = "quit";

pub const ZOOM_IN_ID: &str = "zoom_in";
pub const ZOOM_OUT_ID: &str = "zoom_out";
pub const ACTUAL_SIZE_ID: &str = "actual_size";

/// 확대 항목이면 그 변경, 아니면 `None`.
pub fn zoom_change(id: &str) -> Option<ZoomChange> {
    match id {
        ZOOM_IN_ID => Some(ZoomChange::In),
        ZOOM_OUT_ID => Some(ZoomChange::Out),
        ACTUAL_SIZE_ID => Some(ZoomChange::Reset),
        _ => None,
    }
}

/// 직접 만드는 항목의 label. Predefined 항목은 macOS가 그리는 기본 label을 둔다.
struct Labels {
    quit: &'static str,
    edit: &'static str,
    view: &'static str,
    zoom_in: &'static str,
    zoom_out: &'static str,
    actual_size: &'static str,
    window: &'static str,
}

impl Labels {
    fn of(language: Language) -> Self {
        match language {
            Language::En => Self {
                quit: "Quit ChillaSQL",
                edit: "Edit",
                view: "View",
                zoom_in: "Zoom In",
                zoom_out: "Zoom Out",
                actual_size: "Actual Size",
                window: "Window",
            },
            Language::Ko => Self {
                quit: "ChillaSQL 종료",
                edit: "편집",
                view: "보기",
                zoom_in: "확대",
                zoom_out: "축소",
                actual_size: "실제 크기",
                window: "윈도우",
            },
        }
    }
}

pub fn build<R: Runtime>(handle: &AppHandle<R>, language: Language) -> tauri::Result<Menu<R>> {
    let labels = Labels::of(language);
    Menu::with_items(
        handle,
        &[
            &Submenu::with_items(
                handle,
                handle.package_info().name.clone(),
                true,
                &[
                    &PredefinedMenuItem::about(handle, None, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::services(handle, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::hide(handle, None)?,
                    &PredefinedMenuItem::hide_others(handle, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &MenuItem::with_id(handle, QUIT_ID, labels.quit, true, Some("CmdOrCtrl+Q"))?,
                ],
            )?,
            &Submenu::with_items(
                handle,
                labels.edit,
                true,
                &[
                    &PredefinedMenuItem::undo(handle, None)?,
                    &PredefinedMenuItem::redo(handle, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::cut(handle, None)?,
                    &PredefinedMenuItem::copy(handle, None)?,
                    &PredefinedMenuItem::paste(handle, None)?,
                    &PredefinedMenuItem::select_all(handle, None)?,
                ],
            )?,
            &Submenu::with_items(
                handle,
                labels.view,
                true,
                &[
                    &MenuItem::with_id(
                        handle,
                        ZOOM_IN_ID,
                        labels.zoom_in,
                        true,
                        Some("CmdOrCtrl+="),
                    )?,
                    &MenuItem::with_id(
                        handle,
                        ZOOM_OUT_ID,
                        labels.zoom_out,
                        true,
                        Some("CmdOrCtrl+-"),
                    )?,
                    &MenuItem::with_id(
                        handle,
                        ACTUAL_SIZE_ID,
                        labels.actual_size,
                        true,
                        Some("CmdOrCtrl+0"),
                    )?,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::fullscreen(handle, None)?,
                ],
            )?,
            &Submenu::with_items(
                handle,
                labels.window,
                true,
                &[
                    &PredefinedMenuItem::minimize(handle, None)?,
                    &PredefinedMenuItem::maximize(handle, None)?,
                ],
            )?,
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_the_language() {
        let en = Labels::of(Language::En);
        assert_eq!(
            (en.quit, en.edit, en.view, en.window),
            ("Quit ChillaSQL", "Edit", "View", "Window")
        );
        assert_eq!(
            (en.zoom_in, en.zoom_out, en.actual_size),
            ("Zoom In", "Zoom Out", "Actual Size")
        );
        let ko = Labels::of(Language::Ko);
        assert_eq!(
            (ko.quit, ko.edit, ko.view, ko.window),
            ("ChillaSQL 종료", "편집", "보기", "윈도우")
        );
        assert_eq!(
            (ko.zoom_in, ko.zoom_out, ko.actual_size),
            ("확대", "축소", "실제 크기")
        );
    }

    #[test]
    fn zoom_items_map_to_changes() {
        assert_eq!(zoom_change(ZOOM_IN_ID), Some(ZoomChange::In));
        assert_eq!(zoom_change(ZOOM_OUT_ID), Some(ZoomChange::Out));
        assert_eq!(zoom_change(ACTUAL_SIZE_ID), Some(ZoomChange::Reset));
        assert_eq!(zoom_change(QUIT_ID), None);
        assert_eq!(
            (ZOOM_IN_ID, ZOOM_OUT_ID, ACTUAL_SIZE_ID),
            ("zoom_in", "zoom_out", "actual_size")
        );
    }
}
