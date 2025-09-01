#![windows_subsystem = "windows"]

use std::{mem::size_of, ptr::null_mut};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Performance::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WND_TEXT: &str = "GDIDemo";
const WIDTH: i32 = 800;
const HEIGHT: i32 = 600;

static mut G_HBITMAP: HBITMAP = HBITMAP(null_mut());
static mut G_PIXELS: *mut u8 = null_mut();
static mut G_MEMDC: HDC = HDC(null_mut());

#[allow(unused_must_use)]
fn main() -> Result<()> {
    unsafe {
        let hwnd = wnd_create(WND_TEXT)?;

        // ---- crea DIB section ----
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = WIDTH;
        bmi.bmiHeader.biHeight = -HEIGHT;       // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let hdc = GetDC(Some(hwnd));
        let mut pixels: *mut core::ffi::c_void = null_mut();
        G_HBITMAP = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut pixels, None, 0)?;
        G_PIXELS = pixels as *mut u8;

        G_MEMDC = CreateCompatibleDC(Some(hdc));
        SelectObject(G_MEMDC, G_HBITMAP.into());
        ReleaseDC(Some(hwnd), hdc);

        // ---- message loop + rendering ----
        let mut msg = MSG::default();
        let mut frame: i32 = 0;

        let mut freq = 0i64;
        QueryPerformanceFrequency(&mut freq);
        let (mut ms_msg, mut ms_upd, mut ms_idl, mut ms_frm) = (0.0, 0.0, 0.0, 0.0);
        let mut tm: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(G_MEMDC, &mut tm);

        loop {
            let mut time = (0i64, 0i64, 0i64, 0i64);
            QueryPerformanceCounter(&mut time.0);

            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).into() {
                if msg.message == WM_QUIT {
                    goto_exit();
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            QueryPerformanceCounter(&mut time.1);

            // aggiorna i pixel
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let offset = ((y * WIDTH + x) * 4) as isize;
                    let p = G_PIXELS.offset(offset);
                    *p.offset(0) = ((x + frame) % 256) as u8; // B
                    *p.offset(1) = ((y + frame) % 256) as u8; // G
                    *p.offset(2) = (frame % 256) as u8;       // R
                    *p.offset(3) = 255;
                }
            }
            frame += 1;
            InvalidateRect(Some(hwnd), None, BOOL(0).into());

            QueryPerformanceCounter(&mut time.2);

            QueryPerformanceCounter(&mut time.3);
            while (time.3 - time.0) < (freq / 60) {
                QueryPerformanceCounter(&mut time.3);
            }


            if frame % 10 == 0 {
                ms_msg = (time.1 - time.0) as f64 * 1000.0 / freq as f64;
                ms_upd = (time.2 - time.1) as f64 * 1000.0 / freq as f64;
                ms_idl = (time.3 - time.2) as f64 * 1000.0 / freq as f64;
                ms_frm = ms_msg + ms_upd + ms_idl;
            }
            let str = format!("Frame time: {ms_frm:.3} ms ({:.02} FPS)  |  Msg loop: {ms_msg:.3}  Update: {ms_upd:.3}  Idle: {ms_idl:.3} [ms]", 1000.0/ms_frm).encode_utf16().collect::<Vec<u16>>();
            
            TextOutW(G_MEMDC, 0, HEIGHT - tm.tmHeight, &str);
        }

        fn goto_exit() {
            unsafe {
                DeleteDC(G_MEMDC);
                DeleteObject(G_HBITMAP.into());
                std::process::exit(0);
            }
        }
    }
}

#[allow(unused_must_use)]
extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);

                let (mut start, mut end, mut freq) = (0i64, 0i64, 0i64);
                QueryPerformanceCounter(& mut start);

                BitBlt(hdc, 0, 0, WIDTH, HEIGHT, Some(G_MEMDC), 0, 0, SRCCOPY);

                QueryPerformanceCounter(& mut end);
                QueryPerformanceFrequency(& mut freq);
                let ms = ((end - start) as f64) * 1000.0 / (freq as f64);
                SetWindowTextW(hwnd, PCWSTR(format!("{WND_TEXT} | BitBlt time: {ms:.1} ms").encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>().as_ptr()));

                EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn wnd_create(window_text: &str) -> Result<HWND> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;

        let class_name = PCWSTR(format!("{window_text} Window Class").encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>().as_ptr());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            hCursor: LoadCursorW(None, IDC_HAND)?,
            ..Default::default()
        };
        RegisterClassW(&wc);

        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            PCWSTR(window_text.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>().as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            WIDTH,
            HEIGHT,
            None,
            None,
            None,
            None,
        )
    }
}