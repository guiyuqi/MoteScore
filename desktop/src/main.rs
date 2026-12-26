#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(any(windows, test))]
mod placement;
mod studio;
mod view;

#[cfg(windows)]
fn show_error(error: &eframe::Error) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let message: Vec<_> = format!(
        "MCFX Studio {} 无法运行\n\n{error}\0",
        env!("CARGO_PKG_VERSION")
    )
    .encode_utf16()
    .collect();
    // Both UTF-16 strings remain valid until the modal dialog returns.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            windows_sys::core::w!("MCFX Studio"),
            MB_ICONERROR,
        );
    }
}

const MIN_SIZE: [f32; 2] = [940., 640.];

fn main() -> eframe::Result {
    let viewport = eframe::egui::ViewportBuilder::default().with_inner_size([1230., 790.]);
    #[cfg(not(windows))]
    let viewport = viewport.with_min_inner_size(MIN_SIZE);
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "MCFX Studio",
        options,
        Box::new(|cc| {
            #[cfg(windows)]
            placement::place(cc);
            Ok(Box::new(studio::Application::new(cc)?))
        }),
    );
    #[cfg(windows)]
    if let Err(error) = &result {
        show_error(error);
    }
    result
}
