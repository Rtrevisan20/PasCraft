//! View: o que o egui não faz com as janelas do Windows.

use std::ffi::c_void;

type Handle = *mut c_void;

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumThreadWindows(thread: u32, each: unsafe extern "system" fn(Handle, isize) -> i32, data: isize) -> i32;
    fn GetWindowTextW(window: Handle, text: *mut u16, size: i32) -> i32;
    fn SetWindowLongPtrW(window: Handle, index: i32, value: isize) -> isize;
    fn MonitorFromPoint(point: Point, flags: u32) -> Handle;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}

/// A janela desta IDE com este título.
fn find(title: &str) -> Option<Handle> {
    struct Search {
        title: Vec<u16>,
        found: Handle,
    }
    unsafe extern "system" fn each(window: Handle, data: isize) -> i32 {
        // SAFETY: `data` é o `Search` de `find`, vivo durante toda a enumeração.
        let search = unsafe { &mut *(data as *mut Search) };
        let mut text = [0u16; 512];
        // SAFETY: o tamanho passado é o do vetor.
        let size = unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) };
        if text[..size.max(0) as usize] == search.title[..] {
            search.found = window;
            return 0;
        }
        1
    }
    let mut search = Search { title: title.encode_utf16().take(511).collect(), found: std::ptr::null_mut() };
    // SAFETY: a função e o ponteiro valem até a chamada voltar.
    unsafe { EnumThreadWindows(GetCurrentThreadId(), each, &raw mut search as isize) };
    (!search.found.is_null()).then_some(search.found)
}

/// Prende uma janela a outra: fica sempre por cima dela, e minimiza e volta junto.
pub fn keep_above(window: &str, owner: &str) -> bool {
    const OWNER: i32 = -8;
    let Some((window, owner)) = find(window).zip(find(owner)).filter(|(a, b)| a != b) else { return false };
    // SAFETY: as duas janelas são desta thread e estão vivas.
    unsafe { SetWindowLongPtrW(window, OWNER, owner as isize) };
    true
}

/// Este ponto, em pixels, está em algum monitor ligado.
pub fn on_a_monitor(x: f32, y: f32) -> bool {
    // SAFETY: só recebe números.
    unsafe { !MonitorFromPoint(Point { x: x as i32, y: y as i32 }, 0).is_null() }
}
