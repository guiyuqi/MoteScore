//! Fit the decorated window once, before eframe shows the first frame.
//! All desktop coordinates here are physical pixels, including negative origins.
use super::MIN_SIZE;

#[derive(Debug)]
struct Placement {
    position: [i32; 2],
    size: [i32; 2],
    zoom: f32,
}

fn fit(work: [i32; 4], outer: [i32; 2], inner: [i32; 2], dpi: u32) -> Option<Placement> {
    if dpi == 0 {
        return None;
    }
    let scale = dpi as f32 / 96.;
    let mut result = Placement {
        position: [0; 2],
        size: outer,
        zoom: 1.,
    };
    for axis in 0..2 {
        let span = work[axis + 2] - work[axis];
        let frame = outer[axis] - inner[axis];
        if frame < 0 || inner[axis] <= 0 || span <= frame {
            return None;
        }
        let available = span - frame;
        let min_px = MIN_SIZE[axis] * scale;
        // Preserve the editor's minimum content size before reserving a margin.
        let margin = ((available - min_px.ceil() as i32) / 2).clamp(0, (8. * scale).round() as i32);
        let content = inner[axis].min(available - 2 * margin);
        result.size[axis] = content + frame;
        result.position[axis] = work[axis] + (span - result.size[axis]) / 2;
        result.zoom = result.zoom.min(content as f32 / min_px);
    }
    Some(result)
}

#[cfg(windows)]
pub(super) fn place(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                GetClientRect, GetWindowRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
            },
        },
    };
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get() as HWND;
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut outer = RECT::default();
    let mut inner = RECT::default();
    let dimensions = |r: RECT| [r.right - r.left, r.bottom - r.top];
    // SAFETY: the creation context owns this live HWND on the event-loop thread.
    // All output buffers outlive the synchronous Win32 calls.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut info) == 0
            || GetWindowRect(hwnd, &mut outer) == 0
            || GetClientRect(hwnd, &mut inner) == 0
        {
            return;
        }
        let w = info.rcWork;
        let Some(layout) = fit(
            [w.left, w.top, w.right, w.bottom],
            dimensions(outer),
            dimensions(inner),
            GetDpiForWindow(hwnd),
        ) else {
            return;
        };
        let [x, y] = layout.position;
        let [width, height] = layout.size;
        if SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        ) == 0
        {
            return;
        }
        if layout.zoom < 1. {
            cc.egui_ctx.set_zoom_factor(layout.zoom);
        }
    }
    // A fixed minimum during creation would prevent fitting short work areas.
    cc.egui_ctx
        .send_viewport_cmd(eframe::egui::ViewportCommand::MinInnerSize(MIN_SIZE.into()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_original_size_and_center_above_taskbar_at_175_percent() {
        let p = fit([0, 0, 2560, 1516], [2177, 1447], [2153, 1383], 168).unwrap();
        assert_eq!(p.position, [191, 34]);
        assert_eq!(p.size, [2177, 1447]);
        assert_eq!(p.zoom, 1.);
    }

    #[test]
    fn small_or_offset_work_areas_fit_both_decorations_and_controls() {
        for (work, dpi, outer, inner) in [
            ([0, 0, 1366, 728], 96, [1246, 829], [1230, 790]),
            ([-1920, 64, 0, 1080], 144, [1868, 1244], [1845, 1185]),
            ([-1230, -720, 0, -36], 120, [1558, 1036], [1538, 988]),
            ([72, 0, 1280, 684], 192, [2492, 1658], [2460, 1580]),
        ] {
            let p = fit(work, outer, inner, dpi).unwrap();
            for j in 0..2 {
                let start = p.position[j] - work[j];
                let end = work[j + 2] - p.position[j] - p.size[j];
                assert!(start >= 0 && end >= 0 && (start - end).abs() <= 1);
                let px = p.size[j] - (outer[j] - inner[j]);
                assert!(px as f32 + 0.001 >= MIN_SIZE[j] * p.zoom * dpi as f32 / 96.);
            }
            assert!((0.0..=1.).contains(&p.zoom));
        }
    }

    #[test]
    fn invalid_measurements_leave_placement_to_windows() {
        assert!(fit([0, 0, 0, 0], [110, 140], [100, 100], 96).is_none());
        assert!(fit([0, 0, 1920, 1080], [110, 140], [100, 100], 0).is_none());
    }
}
